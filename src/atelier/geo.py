"""Astra-Werkzeug für öffentliche Ortsdaten. Eingabe: eine Adresse, keine Projektdateien."""
import os
for v in ('OMP_NUM_THREADS','OPENBLAS_NUM_THREADS','MKL_NUM_THREADS'):
    os.environ[v]='1'
import sys, re, json, math, hashlib, io, time, unicodedata
from datetime import datetime, timezone
from urllib.parse import urlencode, urlsplit
from urllib.request import build_opener, HTTPRedirectHandler, Request

SOURCES = []
WARN = []
ALLOWED = {'geoservices3.civis.bz.it','geoservices9.civis.bz.it','overpass-api.de','overpass.private.coffee','tiles.openfreemap.org','re.jrc.ec.europa.eu'}
class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self,req,fp,code,msg,headers,newurl):
        raise ValueError('Unerwartete Weiterleitung')
def fetch(url, query, label, timeout=18):
    u=urlsplit(url)
    if u.scheme!='https' or u.netloc not in ALLOWED:
        raise ValueError('Unbekannter Kartendienst')
    full=url+('?'+urlencode(query,doseq=True) if query else '')
    req=Request(full,headers={'User-Agent':'KIONOV.survey/1.0 (desktop GIS; https://github.com/KION-OV/survey)'})
    with build_opener(NoRedirect()).open(req, timeout=timeout) as f:
        data=f.read(8_000_001)
    if not data or len(data)>8_000_000:
        raise ValueError('Ungeeignete Größe der Geodaten')
    if u.netloc.startswith('overpass') and not data.lstrip().startswith(b'{'):
        raise ValueError('OSM-Dienst meldet keine nutzbaren Daten')
    SOURCES.append(dict(name=label,url=full,sha256=hashlib.sha256(data).hexdigest(),
                        utc=datetime.now(timezone.utc).isoformat(timespec='seconds')))
    return data
def task(name,fn,*args):
    try:
        return fn(*args)
    except Exception as e:
        WARN.append(name+' · '+str(e)[:165])
def wfs(layer,**params):
    url='https://geoservices3.civis.bz.it/geoserver/wfs'
    q=dict(service='WFS',version='2.0.0',request='GetFeature',typeNames=layer,
           outputFormat='application/json',srsName='EPSG:25832',count=75)
    data=fetch(url,dict(q,**params),'Gemeindenverband · '+layer)
    if data.lstrip().startswith(b'<'):
        raise ValueError('WFS-Fehler '+re.sub('<[^>]*>',' ',data.decode(errors='replace')).strip()[:90])
    return json.loads(data)['features']
def norm(s):
    s=unicodedata.normalize('NFKD',str(s).casefold())
    return ''.join(k for k in s if k.isalnum())
def number(s):
    n=re.fullmatch(r'0*(\d+)([a-z]*)',norm(s))
    return (int(n[1]),n[2]) if n else None
def components(address):
    # Beide üblichen Reihenfolgen akzeptieren, auch mit PLZ und abgesetzter Nummer.
    parts=[s.strip() for s in address.split(',') if s.strip()]
    def street_number(s):
        return re.fullmatch(r"([\wÀ-ÿ' .-]+?)\s+(\d+\s*[/.-]?\s*[A-Za-z]?)",s)
    if len(parts)>=3 and re.fullmatch(r'\d+\s*[/.-]?\s*[A-Za-z]?',parts[1]):
        parts[:2]=[' '.join(parts[:2])]
    if len(parts)>=3 and re.fullmatch(r'\d+\s*[/.-]?\s*[A-Za-z]?',parts[2]):
        parts[1:3]=[' '.join(parts[1:3])]
    if len(parts)<2:
        raise ValueError('Straße Hausnummer, Gemeinde eingeben')
    if not street_number(parts[0]) and street_number(parts[1]):
        parts[0],parts[1]=parts[1],parts[0]
    match=street_number(parts[0])
    town=re.sub(r'^\d{4,5}\s*','',parts[1])
    if not match or not re.fullmatch(r"[\wÀ-ÿ' .-]{2,64}",town):
        raise ValueError('Straße, Hausnummer oder Ort nicht eindeutig')
    street, nr = match.groups()
    n=number(nr)
    if n is None:
        raise ValueError('Hausnummer prüfen')
    return street,n,town
def lookup(address):
    # Der Ort und die volle Nummer einschließlich Zusatz müssen übereinstimmen.
    street,n,town=components(address)
    tok=max(re.findall(r"[^\W_]+",street),key=len,default='')
    if len(tok)<3: raise ValueError('Straßenname nicht eindeutig')
    city=town.replace("'","''").replace('_',' ')
    cql=(f"(MUNI_DE ILIKE '{city}' OR MUNI_IT ILIKE '{city}') AND "
         f"(STRT_DE ILIKE '%{tok}%' OR STRT_IT ILIKE '%{tok}%') AND HOUSENUMBER LIKE '{n[0]}%'")
    fields='UUID,MUNI_DE,MUNI_IT,STRT_DE,STRT_IT,HOUSENUMBER,GEOMETRY'
    feats=wfs('gvcc-Address:Addresses',CQL_FILTER=cql,propertyName=fields)
    real=[]
    neben=[]
    skip={'via','della','del','delle','di','dei','strada','straße','piazza','da','viale','vicolo'}
    def road(t):
        return ''.join(sorted(norm(i) for i in re.findall(r'[^\W_]+',str(t)) if i.casefold() not in skip))
    for f in feats:
        p=f['properties']
        nr=number(p['HOUSENUMBER'])
        if not nr or nr[0]!=n[0] or norm(town) not in [norm(p['MUNI_DE']),norm(p['MUNI_IT'])]:
            continue
        if not any(norm(street)==norm(t) or (road(t) and road(t)==road(street))
                   for t in (p['STRT_IT'],p['STRT_DE'])):
            continue
        g=f.get('geometry') or {}
        coords=g.get('coordinates')
        if g.get('type')=='MultiPoint' and len(coords)==1:coords=coords[0]
        if not coords or not isinstance(coords[0],(int,float)): continue
        x,y=coords[:2]
        if not (500000<x<800000 and 5e6<y<5.4e6):continue
        (real if nr==n else neben).append(dict(id=f.get('id'),uid=p['UUID'],ost=round(x,3),nord=round(y,3),
                         strasse=p['STRT_IT'],gemeinde=p['MUNI_IT'],nummer=p['HOUSENUMBER']))
    if len(real)!=1:
        if feats:
            WARN.append('Gefundene Namensvarianten: '+', '.join(sorted(set(str(a['properties'].get('STRT_IT')) for a in feats)))[:130])
        raise ValueError(f'{len(real)} eindeutige Hausnummern. Keine Lage angenommen.')
    return real[0],neben

def zugaenge(p,neben,geos):
    """Gleiche Straße und Stammnummer. Die Ergänzung bleibt ein eigener Punkt."""
    out=[]
    for q in neben:
        x,y=lf((q['ost'],q['nord']),p['ost'],p['nord'])
        if math.hypot(x,y)>75: continue
        kandidaten=[]
        for g in geos:
            innen=False
            mind=float('inf')
            for ring in [g['kontur']]+g['loecher']:
                r=[[u-x,v-y] for u,v in ring]
                for a,b in zip(r,r[1:]+r[:1]):
                    mind=min(mind,distance(a,b))
                    if (a[1]>0)!=(b[1]>0) and (a[0]*b[1]-b[0]*a[1])/(b[1]-a[1])>0:
                        innen=not innen
            if innen or mind<5:
                kandidaten.append(dict(id=g['id'],im_umriss=innen,rand_m=round(mind,2)))
        out.append(dict(id=q['id'],uid=q['uid'],nummer=q['nummer'],xy=[x,y],kandidaten=kandidaten))
    return sorted(out,key=lambda a:(str(a['nummer']),str(a['id'])))[:40]
def lf(p,x,y):
    return [round(p[0]-x,2),round(y-p[1],2)]
def polyarea(r):
    return abs(sum(a[0]*b[1]-b[0]*a[1] for a,b in zip(r,r[1:]+r[:1]))/2)
def distance(p,q):
    d=[q[k]-p[k] for k in (0,1)]
    f=max(0,min(1,-sum(x*y for x,y in zip(p,d))/max(1e-12,sum(k*k for k in d))))
    return math.hypot(*(x+y*f for x,y in zip(p,d)))
def outlines(x,y):
    delta=145
    data=wfs('gvcc-BasicCore:BuilBuilding-Polygon',
             count=320,bbox=f'{x-delta},{y-delta},{x+delta},{y+delta},EPSG:25832',
             propertyName='ID,IDED,USE_DE,METI_BEGIN,METI_END,SHAPE')
    found=[]
    for f in data:
        g=f.get('geometry') or {}
        if g.get('type') not in ('Polygon','MultiPolygon'): continue
        shapes=g['coordinates'] if g['type']=='MultiPolygon' else [g['coordinates']]
        p=f['properties']
        for j,rings in enumerate(shapes):
            outer=[[lf(point,x,y) for point in r[:-1]] for r in rings if len(r)>3]
            if not outer or sum(map(len,outer))>2000: continue
            r=outer[0]
            lines=list(zip(r,r[1:]+r[:1]))
            inside=sum((a[1]>0)!=(b[1]>0) and (a[0]*b[1]-b[0]*a[1])/(b[1]-a[1])>0 for a,b in lines)%2==1
            near=min(distance(a,b) for a,b in lines)
            found.append(dict(id=f"{f['id']}/{j}",bestand=p.get('METI_BEGIN'),ende=p.get('METI_END'),
                              nutzung=p.get('USE_DE'),distanz_m=round(near,2),eingang_im_umriss=inside,
                              flaeche_m2=round(polyarea(r)-sum(map(polyarea,outer[1:])),2),
                              kontur=r,loecher=outer[1:]))
    found.sort(key=lambda p:(not p['eingang_im_umriss'],p['distanz_m']))
    if not found: raise ValueError('Keine Gebäudeumrisse im Kartenausschnitt')
    if len(data)>=320: WARN.append('Dichte Bebauung · Ausschnitt des Gebäuderegisters möglicherweise unvollständig.')
    return found
def osm(point):
    import time
    x,y=point['ost'],point['nord']
    uid=str(point['uid'])
    if not re.fullmatch(r'\d+(\.0+)?',uid):raise ValueError('Ortskennung nicht numerisch')
    a=wfs('gvcc-Address:Addresses',CQL_FILTER='UUID='+uid,srsName='EPSG:4326',propertyName='GEOMETRY')
    if len(a)!=1: raise ValueError('Hausnummer ist nicht eindeutig referenziert')
    v=a[0]['geometry']['coordinates']
    if isinstance(v[0],list):v=v[0]
    lon,lat=v[:2]
    if not (9<lon<14 and 45<lat<48): raise ValueError('WGS84-Punkt prüfen')
    point['wgs84']=[lon,lat]
    bb=f'{lat-.00068:.7f},{lon-.00092:.7f},{lat+.00068:.7f},{lon+.00092:.7f}'
    query=f'[out:json][timeout:25];(way["building"]({bb});way["building:part"]({bb}););out body geom 48;'
    for host in ('overpass.private.coffee','overpass-api.de'):
        try:
            data=json.loads(fetch('https://'+host+'/api/interpreter',{'data':query},
                            '© OpenStreetMap-Mitwirkende · ODbL 1.0',29))
            break
        except Exception:
            if host=='overpass-api.de': raise
    if data.get('remark'): WARN.append('Overpass · '+data['remark'][:120])
    result=[]
    for obj in data.get('elements',[]):
        keys=['building','building:part','building:levels','height','roof:height','roof:shape','addr:housenumber','roof:levels','roof:colour']
        tags={k:obj['tags'][k] for k in keys if k in obj.get('tags',{})}
        if 'id' not in obj: continue
        # Längen und Breiten in WGS84 bleiben eigenständig. Keine scheinpräzise Überlagerung mit UTM.
        pts=[[round(p['lon'],7),round(p['lat'],7)] for p in obj.get('geometry',[])[:130]]
        if pts:result.append(dict(way=obj['id'],tags=tags,wgs84=pts,kontur=[lonlat_nach_karte(a,b,point) for a,b in pts]))
    result.sort(key=lambda t:min(math.hypot((a-lon)*math.cos(math.radians(lat)),b-lat) for a,b in t['wgs84']))
    return result[:18]
def lonlat_nach_karte(lon,lat,point):
    # Visuelle Näherung ETRS89 / UTM 32N für einen lokalen OSM-Abgleich.
    lam,phi=math.radians(lon-9),math.radians(lat)
    fl=1/298.257222101
    e2=fl*(2-fl)
    e4=e2*e2
    e6=e2*e4
    a=6378137.
    c=e2/(1-e2)*math.cos(phi)**2
    t=math.tan(phi)**2
    u=lam*math.cos(phi)
    n=a/math.sqrt(1-e2*math.sin(phi)**2)
    m=a*((1-e2/4-3*e4/64-5*e6/256)*phi-
         (3*e2/8+3*e4/32+45*e6/1024)*math.sin(2*phi)+
         (15*e4/256+45*e6/1024)*math.sin(4*phi)-(35*e6/3072)*math.sin(6*phi))
    east=500000+.9996*n*(u+(1-t+c)*u**3/6+(5-18*t+t*t+72*c-58*e2/(1-e2))*u**5/120)
    north=.9996*(m+n*math.tan(phi)*(u*u/2+(5-t+9*c+4*c*c)*u**4/24+
                     (61-58*t+t*t+600*c-330*e2/(1-e2))*u**6/720))
    return [round(east-point['ost'],2),round(point['nord']-north,2)]

def varint(buf,i):
    v=0
    for bit in range(0,70,7):
        if i>=len(buf):raise ValueError('Unvollständige Kachel')
        b=buf[i]
        i+=1
        v|=(b&127)<<bit
        if b&128==0:return v,i
    raise ValueError('Ungültige Ganzzahl in der Kachel')

def felder(buf):
    i=0
    while i<len(buf):
        head,i=varint(buf,i)
        art=head&7
        if art==0:
            val,i=varint(buf,i)
        else:
            if art==2:n,i=varint(buf,i)
            elif art in (1,5):n=8 if art==1 else 4
            else:raise ValueError('Falscher Datentyp in der Kachel')
            if n>len(buf)-i:raise ValueError('Abgeschnittene Kachel')
            val=buf[i:i+n]
            i+=n
        yield head>>3,val

def umrisse(buf):
    i=0
    x=y=0
    ring=[]
    while i<len(buf):
        cmd,i=varint(buf,i)
        n=cmd>>3
        if n>5000:raise ValueError('Zu viele Kachelpunkte')
        if cmd&7==7:
            if len(ring)>=3:yield ring
            ring=[]
        elif cmd&7 in (1,2):
            for _ in range(n):
                u,i=varint(buf,i)
                v,i=varint(buf,i)
                x+=(u>>1)^-(u&1)
                y+=(v>>1)^-(v&1)
                ring.append((x,y))
        else:raise ValueError('Unbekannter Geometriebefehl')

def ersatz(point):
    import gzip
    lon,lat=point['wgs84']
    label='OpenFreeMap · © OpenMapTiles · OpenStreetMap-Mitwirkende, ODbL'
    basis=json.loads(fetch('https://tiles.openfreemap.org/planet',{},label,12))
    endpoint=basis['tiles'][0]
    if not re.fullmatch(r'https://tiles\.openfreemap\.org/planet/[\w.-]+/\{z\}/\{x\}/\{y\}\.pbf',endpoint):
        raise ValueError('Nicht unterstützte Vektorquelle')
    z=min(14,int(basis['maxzoom']))
    if z<13:raise ValueError('Kartendaten nicht detailliert genug')
    n=2**z
    x=int((lon+180)/360*n)
    y=int((1-math.asinh(math.tan(math.radians(lat)))/math.pi)/2*n)
    tile=fetch(endpoint.format(x=x,y=y,z=z),{},label,18)
    if tile[:2]==bytes((31,139)):
        with gzip.GzipFile(fileobj=io.BytesIO(tile)) as f:tile=f.read(24_000_001)
    if len(tile)>24_000_000:raise ValueError('Kachel zu groß')
    result=[]
    for field,layer in felder(tile):
        if field!=3:continue
        if next((v for k,v in felder(layer) if k==1),b'')!=b'building':continue
        scale=next((v for k,v in felder(layer) if k==5),4096)
        if not (256<=scale<=131072):raise ValueError('Kachelmaßstab nicht unterstützt')
        anchor=((lon+180)/360*n-x,(1-math.asinh(math.tan(math.radians(lat)))/math.pi)/2*n-y)
        limit=170/(40075017*math.cos(math.radians(lat))/n)
        for k,raw in felder(layer):
            if k!=2:continue
            entries=dict(felder(raw))
            if entries.get(3)!=3:continue
            for j,ring in enumerate(umrisse(entries.get(4,b''))):
                if len(ring)>300 or not any(abs(a/scale-anchor[0])<limit and abs(b/scale-anchor[1])<limit for a,b in ring):continue
                pts=[]
                for u,v in ring:
                    east=(x+u/scale)*360/n-180
                    north=math.degrees(math.atan(math.sinh(math.pi*(1-2*(y+v/scale)/n))))
                    pts.append(lonlat_nach_karte(east,north,point))
                d=min(distance(a,b) for a,b in zip(pts,pts[1:]+pts[:1]))
                if d<=75:
                    result.append(dict(kachel_id=str(entries.get(1,'-'))+'/'+str(j),kontur=pts,distanz_m=round(d,2),
                          angeschnitten=any(min(a,b)<=0 or max(a,b)>=scale for a,b in ring)))
    result.sort(key=lambda t:t['distanz_m'])
    if not result:raise ValueError('Keine Gebäude nahe der Hausnummer in dieser Kachel')
    return result[:12]

def tile(kind,product,xy,step):
    from PIL import Image
    import numpy as np
    url='https://geoservices9.civis.bz.it/geoserver/wcs'
    x,y,r=xy
    layer='p_bz-Elevation__Digital'+kind+'Model-'+product
    data=fetch(url,dict(service='WCS',version='2.0.1',request='GetCoverage',coverageId=layer,
                         subset=[f'E({x-r},{x+r})',f'N({y-r},{y+r})'],format='image/tiff;application=geotiff'),
               'Autonome Provinz Bozen · '+layer,30)
    if not data.startswith((b'II',b'MM')): raise ValueError('Kein GeoTIFF')
    with Image.open(io.BytesIO(data)) as img:
        if img.width*img.height>2500000:raise ValueError('Raster zu groß')
        tags=img.tag_v2
        geo=tags.get(34735,())
        keys={geo[k]:geo[k+3] for k in range(4,len(geo)-3,4) if geo[k+1]==0}
        if keys.get(3072)!=25832:raise ValueError('EPSG:25832 ist nicht bestätigt')
        if 34264 in tags:
            mat=tags[34264]
            if len(mat)!=16 or any(abs(mat[k])>1e-10 for k in (1,2,4,6,12,13,14)):
                raise ValueError('Gedrehtes oder perspektivisches GeoTIFF')
            dx,dy,e,n=mat[0],-mat[5],mat[3],mat[7]
            i=j=0
        else:
            dx,dy,_=tags[33550]
            i,j,_,e,n,_=tags[33922]
        pixels=np.asarray(img,dtype=float)
        if pixels.ndim!=2 or abs(dx-step)>1e-5 or abs(dy-step)>1e-5:raise ValueError('Unerwartetes Raster')
        offset=0 if keys.get(1025)==2 else 0.5
        east=e+dx*(np.arange(img.width)-i+offset)
        north=n-dy*(np.arange(img.height)-j+offset)
        if min(abs(east-x))>step or min(abs(north-y))>step: raise ValueError('GeoTIFF liegt außerhalb des Ausschnitts')
    return pixels,east,north
def sample(a,x,y):
    import numpy as np
    v,e,n=a
    i=np.rint((x-e[0])/(e[1]-e[0])).astype(int)
    j=np.rint((y-n[0])/(n[1]-n[0])).astype(int)
    ok=(0<=i)&(i<len(e))&(0<=j)&(j<len(n))
    s=v[j.clip(0,len(n)-1),i.clip(0,len(e)-1)]
    return np.where(ok&(s>100)&(s<4000),s,np.nan)
def relief(x,y,a,dem,step):
    """Jede n-te Originalzelle, keine geglätteten Höhen, kein Auffüllen von Fehlstellen."""
    import numpy as np
    sprung=max(1,int(round(1/step)))
    size=min(68,int(68/(sprung*step)))
    i,j=int(np.argmin(abs(a[1]-x))),int(np.argmin(abs(a[2]-y)))
    u=i+np.arange(-size,size+1)*sprung
    v=j+np.arange(-size,size+1)*sprung
    u=u[(u>=0)&(u<len(a[1]))]
    v=v[(v>=0)&(v<len(a[2]))]
    if len(u)<8 or len(v)<8 or not np.isfinite(dem[j,i]):return None
    basis=round(float(dem[j,i]),2)
    def rows(r):
        z=r[np.ix_(v,u)]
        valid=np.isfinite(z)&(z>100)&(z<4000)
        return np.where(valid,np.rint((np.where(valid,z,basis)-basis)*100).astype(int),None).tolist()
    return dict(ost_m=round(float(a[1][u[0]]-x),3),sued_m=round(float(y-a[2][v[0]]),3),
                schritt_m=round(sprung*step,3),basis_m=basis,dgm_cm=rows(dem),dom_cm=rows(a[0]),
                bezug='Zellmitten ab Hausnummer, X Ost, Y Süd. Zentimeterdifferenz zu basis_m, null bei Fehlstelle. Nur zur räumlichen Kontrolle.')
def gebirgshorizont(point):
    """PVGIS für die Fernverschattung. Das Ausgabemaß A zählt ab Süd nach Westen."""
    if not point.get('wgs84'):raise ValueError('Geographischer Hausnummernpunkt fehlt')
    lon,lat=point['wgs84']
    url='https://re.jrc.ec.europa.eu/api/v5_3/printhorizon'
    raw=fetch(url,dict(lat=f'{lat:.6f}',lon=f'{lon:.6f}',outputformat='json'),
              'Europäische Kommission · JRC PVGIS 5.3 · Geländehorizont')
    info=json.loads(raw)
    loc=info['inputs']['location']
    if abs(float(loc['latitude'])-lat)>0.002 or abs(float(loc['longitude'])-lon)>0.002:
        raise ValueError('Abweichender Standort im Geländehorizont')
    ring={}
    for v in info['outputs']['horizon_profile']:
        a,h=float(v['A']),float(v['H_hor'])
        if not (-180<=a<=180 and -15<=h<=90):raise ValueError('Unplausibler Horizontwinkel')
        az=round((a+180)%360,6)
        if az in ring and ring[az]!=h:raise ValueError('Widersprüchliche Horizontwinkel')
        ring[az]=h
    angles=sorted(ring)
    if not (12<=len(ring)<=720) or max(b-a for a,b in zip(angles,angles[1:]+[360+angles[0]]))>30.001:
        raise ValueError('Unvollständiges Geländeprofil')
    return dict(quelle='JRC PVGIS 5.3 · DHM ca. 90 m',ort=loc,
                nord_hoehe_grad=[[a,ring[a]] for a in angles],
                hinweis='Geländehorizont am Hausnummernpunkt. Keine Höhenkorrektur je Etage. Gebäudenähe gesondert berechnet.')
def umfeld(x,y,a,dem,step,objects,radius):
    """Dachstützpunkte nur innerhalb der amtlichen Kontur. Keine Höhe aus einer Typologie."""
    import numpy as np
    import cv2
    s=a[0]
    links,oben=float(a[1][0]-x),float(y-a[2][0])
    breite=s.shape[1]
    hoehe=s.shape[0]
    objekte=[]
    for obj in objects:
        umriss=[np.rint((np.asarray(r)-[links,oben])/step).astype(np.int32) for r in [obj['kontur']]+obj['loecher']]
        if not umriss or len(umriss[0])<3:continue
        eintrag={k:obj[k] for k in ('id','kontur','loecher','distanz_m','flaeche_m2','bestand','ende')}
        objekte.append(eintrag)
        if obj.get('ende'):
            eintrag['offen']='Bestandsende im Register eingetragen'
            continue
        i,j,w,h=cv2.boundingRect(umriss[0])
        if i<0 or j<0 or i+w>breite or j+h>hoehe:
            eintrag['offen']='Dach ragt über die Rastergrenze'
            continue
        innen=np.zeros((h,w),np.uint8)
        for k,r in enumerate(umriss):cv2.fillPoly(innen,[(r-[i,j]).astype(np.int32)],int(k==0))
        rand=max(1,int(round(0.65/step)))
        maske=cv2.erode(innen,np.ones((rand*2+1,rand*2+1),np.uint8),
                        borderType=cv2.BORDER_CONSTANT,borderValue=0).astype(bool)
        if maske.sum()*step*step<1.5:
            eintrag['offen']='Zu kleine Innenfläche nach Randabzug'
            continue
        d=dem[j:j+h,i:i+w]
        o=s[j:j+h,i:i+w]
        ok=maske&(o>100)&(o<4000)&(d>100)&(d<4000)&(o-d>0)&(o-d<200)
        eintrag.update(n=int(ok.sum()),abdeckung=round(float(ok.sum()/maske.sum()),3))
        if eintrag['abdeckung']<0.7:
            eintrag['offen']='Zu wenige gültige Rasterwerte in der Innenfläche'
            continue
        diff=o[ok]-d[ok]
        if np.percentile(diff,50)<1:
            eintrag['offen']='Kein ausgeprägter Körper im Oberflächenraster'
            continue
        med=float(np.median(o[ok]))
        z0=float(np.median(d[ok]))
        eintrag.update(terrain_m=round(z0,2),dom_m=round(med,2),
                       p10_p90_m=[round(float(t),2)for t in np.percentile(o[ok],[10,90])],
                       dom_dgm_m=[round(float(t),2)for t in np.percentile(diff,[10,50,90])])
        # Lokale Mediane auf dem Raster, mit Schwerpunkt der tatsächlich verwendeten Zellen.
        # Position und Höhe in cm mit demselben Bezug wie das Geländemodell.
        schritt=max(2,int(round((2 if obj['distanz_m']<65 else 3.5)/step)))
        punkte=[]
        for v in range(0,h,schritt):
            for u in range(0,w,schritt):
                q=ok[v:v+schritt,u:u+schritt]
                if not q.any():continue
                yy,xx=np.where(q)
                z=float(np.median(o[v:v+schritt,u:u+schritt][q]))
                punkte.append([round(100*(links+(i+u+float(xx.mean()))*step)),
                               round(100*(oben+(j+v+float(yy.mean()))*step)),round(100*z)])
        eintrag['punkte_cm']=punkte
    # Grobes Geländeraster über den Nahbereich hinaus, ab derselben Zellmitte.
    i,j=int(np.argmin(abs(a[1]-x))),int(np.argmin(abs(a[2]-y)))
    schritt=int(round(4/step))
    size=int((radius-1)/4)
    u=i+np.arange(-size,size+1)*schritt
    v=j+np.arange(-size,size+1)*schritt
    u=u[(u>=0)&(u<breite)]
    v=v[(v>=0)&(v<hoehe)]
    z=dem[np.ix_(v,u)]
    valid=np.isfinite(z)&(z>100)&(z<4000)
    fern=dict(ost_m=round(float(a[1][u[0]]-x),3),sued_m=round(float(y-a[2][v[0]]),3),
              schritt_m=round(schritt*step,3),hoehen_cm=np.where(valid,np.rint(np.where(valid,z,0)*100).astype(int),None).tolist())
    return dict(halbweite_m=radius,gebaeude=objekte,fern=fern,
                methode='Amtliche Umrisse mit Innenhöfen. DOM-Mediane der Innenzellen, Randabzug ca. 0,65 m. X Ost, Y Süd ab Hausnummer, Z absolut in cm. Modellierung der Schattenkörper, keine aktuellen Aufmaße.')
def terrain(x,y,objects,addresses,umrisse):
    import numpy as np
    import cv2
    cv2.setNumThreads(1)
    for product,step in [('EtschAdige-0.2m-2024',0.2),('0.5m',0.5)]:
        # Grenzen aus DescribeCoverage, damit nur im erfassten Gebiet angefragt wird.
        if step==0.2 and not (659857.4948<=x<=678104.0949 and 5121953.5548<=y<=5172035.5549): continue
        try:
            radius=130 if step==0.2 else 160
            xy=round(x),round(y),radius
            try:
                a=tile('Elevation',product,xy,step)
                b=tile('Terrain',product,xy,step)
            except Exception:
                radius=80
                WARN.append('Weiter Umkreis nicht verfügbar. Abruf der Höhen auf den Nahbereich begrenzt.')
                xy=round(x),round(y),radius
                a=tile('Elevation',product,xy,step)
                b=tile('Terrain',product,xy,step)
            if not np.isfinite(sample(a,x,y)).any():continue
            if not np.isfinite(sample(b,x,y)).any():continue
            X,Y=np.meshgrid(a[1],a[2])
            dem=sample(b,X,Y)
            rel=a[0]-dem
            valid=(rel>-1)&(rel<120)&np.isfinite(rel)&(a[0]>100)
            if valid.mean()<0.1: continue
            budget=190000
            # Weitere Eingänge können auf einem eigenen Umriss desselben
            # Baukörpers liegen. Aus demselben Ausschnitt lesen und die
            # ursprüngliche Reihenfolge der Kartenobjekte beibehalten.
            anschluss={k['id'] for p in addresses for k in p['kandidaten'] if k['im_umriss']}
            def wichtig(obj):
                return obj['distanz_m']<8 or obj['eingang_im_umriss'] or obj['id'] in anschluss
            for obj in sorted(objects,key=lambda obj:not wichtig(obj))[:12]:
                img=np.zeros(valid.shape,np.uint8)
                for k,r in enumerate([obj['kontur']]+obj['loecher']):
                    pts=np.rint((np.array(r)+np.array([x-X[0,0],Y[0,0]-y]))/step).astype(np.int32)
                    cv2.fillPoly(img,[pts],1 if k==0 else 0)
                # Mehr als 1 m Abstand zum Umriss. Vegetation kann trotzdem im Raster liegen.
                mask=cv2.erode(img,np.ones([2*int(1/step)+1]*2,np.uint8)).astype(bool)
                if mask.sum()<20 or (mask & valid).sum()<mask.sum()*.7: continue
                q=mask & valid
                obj['raster_m']={'punkte':int(q.sum()),'abdeckung':round(q.sum()/mask.sum(),3),
                                 'dgm_median':round(float(np.median(dem[q])),2),
                                 'dom_median':round(float(np.median(a[0][q])),2),
                                 'differenz_p10_p50_p90':[round(float(t),2) for t in np.percentile(rel[q],[10,50,90])]}
                if wichtig(obj):
                    # Grobraster für den Agenten. Keine pauschale Gleichsetzung mit Gebäudehöhen.
                    mid=[]
                    surface=[]
                    for v in range(-75,76,3):
                        for u in range(-75,76,3):
                            i=int(round((x+u-a[1][0])/step))
                            j=int(round((a[2][0]-y+v)/step))
                            if i<2 or j<2 or i+2>=len(a[1]) or j+2>=len(a[2]) or not q[j,i]: continue
                            valid9=q[j-1:j+2,i-1:i+2]
                            z=rel[j-1:j+2,i-1:i+2][valid9]
                            mid.append([u,v,round(float(np.median(z)),1)])
                            # Getrennte Höhendaten am tatsächlichen Rasterzentrum für das Dachprofil.
                            dom=a[0][j-1:j+2,i-1:i+2][valid9]
                            dgm=dem[j-1:j+2,i-1:i+2][valid9]
                            surface.append([round(float(X[j,i]-x),3),round(float(y-Y[j,i]),3),
                                            round(float(np.median(dom)),2),round(float(np.median(dgm)),2),int(len(z))])
                    obj['raster_m']['x_y_dom_minus_dgm']=mid
                    obj['raster_m']['x_y_dom_dgm_n']=surface
                    obj['raster_m']['verfahren']='Drei-Meter-Stichprobe. X Ost und Y Süd ab Hausnummer, Z als Rasterwert in Metern. Median gültiger Nachbarn im 3×3-Feld, n als Anzahl der Zellen.'
                    # Originale DOM-Zellen für die Flächenanpassung. Keine Mittel-
                    # werte, keine künstliche Verdichtung und keine Lückenfüllung.
                    if q.sum()<=16000 and budget>0:
                        rows=[]
                        for j in np.nonzero(q.any(axis=1))[0]:
                            ends=np.diff(np.r_[0,q[j].astype(np.int8),0])
                            for l,r in zip(np.flatnonzero(ends==1),np.flatnonzero(ends==-1)):
                                rows.append([round(float(X[j,l]-x),3),round(float(y-Y[j,l]),3),
                                             np.round(a[0][j,l:r],3).tolist()])
                        size=len(json.dumps(rows,allow_nan=False))
                        if size<=budget:
                            obj['raster_m']['dom_zeilen']=rows
                            obj['raster_m']['schritt_m']=step
                            budget-=size
            meta={'katalog':'https://data.civis.bz.it/de/dataset/modello-digitale-della-superficie-dsm-05m',
                  'befliegung':'November 2013 · Solar Tirol',
                  'herkunft':'https://natur-raum.provinz.bz.it/de/solar-tirol'} if product=='0.5m' else {}
            return dict(datensatz=product,auflösung_m=step,gelände_am_adresspunkt=round(float(sample(b,x,y)),2),
                        relief=task('Relief',relief,x,y,a,dem,step),
                        umfeld=task('Umgebungsmodell',umfeld,x,y,a,dem,step,umrisse,radius),**meta,
                        hinweis='DOM minus DGM beschreibt die erfasste Oberfläche über Gelände. Keine Geschossmessung. Bäume, Anbauten und Datenstand prüfen.')
        except Exception as err:
            WARN.append('Raster '+product+' · '+str(err)[:160])
    raise ValueError('Keine überlappenden aktuellen Höhenraster')
def main(address):
    p,neben=task('Hausnummer',lookup,address) or (None,[])
    data={'adresse':address,'treffer':p,'quellen':SOURCES,'offen':WARN,
          'bezug':'ETRS89 / UTM 32N (EPSG:25832). Lokale X nach Osten, Y nach Süden, Ursprung am amtlichen Hausnummernpunkt. Umrisse sind Zuordnungskandidaten.'}
    if p:
        x,y=p['ost'],p['nord']
        alle=task('Gebäude',outlines,x,y) or []
        geos=alle[:14]
        data['gebaeude']=geos
        data['weitere_adresspunkte']=zugaenge(p,neben,geos)
        data['hoehen']=task('Höhen',terrain,x,y,geos,data['weitere_adresspunkte'],alle)
        data['osm']=task('OpenStreetMap · Overpass',osm,p)
        if not data['osm'] and p.get('wgs84'):
            data['osm']=task('OpenStreetMap · OpenFreeMap',ersatz,p)
            if data['osm']:data['osm_hinweis']='OpenFreeMap · © OpenMapTiles · Daten von OpenStreetMap-Mitwirkenden (ODbL). Generalisierte Ausschnitte, keine gemessenen Höhen. IDs sind lokale Kachelobjekte, keine OSM-Ways.'
        if p.get('wgs84'):
            data['fernhorizont']=task('PVGIS',gebirgshorizont,p)
    def pack():return json.dumps(data,ensure_ascii=False,allow_nan=False,separators=(',',':'))
    # Vorrang für die belegten eigenen Dachflächen, das lokale Relief und
    # die nahen Hindernisse. Im Fernbereich ggf. den Medianblock verwenden.
    umg=((data.get('hoehen') or {}).get('umfeld') or {})
    if umg and len(pack().encode())>585000:
        b=umg['gebaeude']
        gekuerzt=0
        for i,k in enumerate(reversed(b)):
            if i%5==0 and len(pack().encode())<580000:break
            if k.pop('punkte_cm',None):gekuerzt+=1
        if gekuerzt: WARN.append(f'Datenumfang · {gekuerzt} Umgebungsdächer nur mit Medianhöhe.')
        while b and len(pack().encode())>580000:
            del b[-5:]
            umg['gekuerzt']=True
        if umg.get('gekuerzt'):WARN.append('Umgebungsmodell wegen Datenumfang am Rand gekürzt.')
    if len(pack().encode())>590000 and data.get('hoehen',{}):
        data['hoehen'].pop('relief',None)
        WARN.append('Relief zu groß. Gebäude- und Dachvergleich bleiben verfügbar.')
    print(pack())
if __name__=='__main__':
    main(json.load(sys.stdin)['adresse'])
