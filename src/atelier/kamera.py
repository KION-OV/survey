"""Lokaler Bildabgleich von SURVEY. Keine Dateisuche, kein Netz, keine Projektänderung."""
import json
import math
from copy import deepcopy
import sys
from itertools import combinations
import cv2 as cv
import numpy as np
from PIL import Image, ImageOps
from scipy.optimize import least_squares

cv.setNumThreads(1)
cv.setRNGSeed(123)
# Modell: Süden positiv. Für die optische Rotation rechtshändige Weltkoordinaten verwenden.
RECHTS = np.diag([1., -1., 1.])


def vom_agenten(marke):
    return marke.get("quelle") in ("KI-Agent", "Astra")  # alte Bildmarken


def norm(p):
    return float(np.linalg.norm(p))


def bildwerte(path):
    with Image.open(path) as src:
        if src.width * src.height > 70_000_000:
            raise ValueError("Bild zu groß für die Kamerarechnung.")
        mm = None
        try:
            q = src.getexif().get_ifd(0x8769).get(0xa405)
            if q and 8 <= float(q) <= 400:
                mm = float(q)
        except (ValueError, KeyError, TypeError, OSError, ZeroDivisionError):
            pass
        pic = ImageOps.exif_transpose(src).convert("L")
        w, h = pic.size
        pic.thumbnail((1800, 1800))
        g = np.asarray(pic)
    return np.array([w, h]), g, (mm * math.hypot(w, h) / math.hypot(36., 24.) if mm else None)


def proj(P, xyz):
    q = xyz @ P[:, :3].T + P[:, 3]
    return q[..., :2] / np.maximum(q[..., 2:], 1.e-9), q[..., 2]


def streuung(uv, d):
    return abs(cv.contourArea(cv.convexHull(uv.astype('float32')))) / (d*d)


def raum(xyz, uv, size, exif, schwelle, videostreuung=None):
    """Unbekannte Brennweite stufenweise initialisieren, nur mit Einpasspunkten verfeinern."""
    if len(xyz) < 6:
        return None
    d = norm(size)
    center = np.median(xyz, axis=0)
    x = (xyz - center) @ RECHTS
    def rang(a):
        s = np.linalg.svd(a-a.mean(0), compute_uv=False)
        return len(s) == 3 and s[2] > max(1.e-6, s[0]*.012)
    if not rang(x):
        return None
    def K(f):
        return np.array([[f, 0., size[0]/2], [0., f, size[1]/2], [0., 0., 1.]])
    def matrix(v):
        R = cv.Rodrigues(v[:3])[0] @ RECHTS
        return K(math.exp(v[6])) @ np.column_stack((R, v[3:6]-R@center))
    def rest(v, keep):
        p, z = proj(matrix(v), xyz[keep])
        return (p-uv[keep]).ravel()
    forderung = max(6, math.ceil(len(x)*.52))
    best = None
    startwerte=([exif] if exif else []) + [d*k for k in (.85, .62, 1.15, .45, 1.55, .33, 2.2, 3.2)]
    if videostreuung is not None:
        startwerte=[exif*math.exp(j*videostreuung) for j in (0,-1,1,-2,2)]
    for f in startwerte:
        try:
            ok, r, t, ix = cv.solvePnPRansac(x, uv, K(f), None, iterationsCount=540,
                reprojectionError=schwelle*1.35, confidence=.999, flags=cv.SOLVEPNP_EPNP)
            if not ok or ix is None or len(ix) < 5:
                continue
            v = np.r_[r.ravel(), t.ravel(), math.log(f)]
            p, z = proj(matrix(v), xyz)
            score = np.minimum(np.linalg.norm(p-uv,axis=1),schwelle*1.5).sum()
            if np.median(z) <= 0 or best is not None and best[0] <= score:
                continue
            best = (score, v)
        except cv.error:
            continue
    if best is None:
        return None
    def opt(v, keep):
        def fehler(v):
            r=rest(v,keep)
            if exif is not None:
                # Beschnitt und digitale Stabilisierung machen EXIF zum Anhaltspunkt.
                r=np.r_[r,(v[6]-math.log(exif))*schwelle/(videostreuung or .09)]
            return r
        lo,hi = math.log(d*.23), math.log(d*6.)
        if videostreuung is not None:
            lo=max(lo,math.log(exif)-3*videostreuung)
            hi=min(hi,math.log(exif)+3*videostreuung)
        v[6] = np.clip(v[6],lo,hi)
        return least_squares(fehler,v,loss="soft_l1",f_scale=schwelle*.36,
            bounds=(np.r_[[-np.inf]*6,lo],np.r_[[np.inf]*6,hi]),max_nfev=120,x_scale='jac')
    keep = np.ones(len(xyz), dtype=bool)
    v = best[1]
    for _ in range(3):
        fit=opt(v,keep)
        v=fit.x
        P=matrix(v)
        pred, depth=proj(P,xyz)
        err=np.linalg.norm(pred-uv,axis=1)
        keep=(err<schwelle)&(depth>0.)
        if keep.sum()<forderung or not rang(x[keep]):
            return None
    rms=float(np.sqrt(np.mean(err[keep]**2)))
    f=math.exp(v[6])
    if not .235*d<f<5.96*d or streuung(uv[keep],d)<.005:
        return None
    ort= -np.linalg.solve(P[:,:3],P[:,3])
    if np.max(abs(ort))>1.e6 or not np.isfinite(ort).all():
        return None
    # Lokale Sensitivität der Brennweite. Kein Ersatz für eine Kamerakalibrierung.
    jac=fit.jac
    cond = np.linalg.cond(jac / np.maximum(np.linalg.norm(jac,axis=0),1e-10))
    sigma = math.sqrt(max(0.,np.linalg.pinv(jac.T@jac)[6,6]))*max(rms,.0015*d)
    if cond>2000. or sigma>.6:
        return None
    if videostreuung is not None and abs(math.log(f/exif))>=2.95*videostreuung:
        return None
    optik="EXIF 35 mm und Bildpunkte" if exif else "Brennweite aus Bildpunkten"
    if videostreuung is not None:
        optik="Brennweite mit Vergleichsbildern desselben Videos"
    return dict(matrix=P, standort=ort.tolist(), brennweite_px=f, ebene=None,
        optik=optik+
            " · Hauptpunkt in Bildmitte, Verzeichnung offen",
        stabil=bool(cond<800 and sigma<.26 and (exif is None or abs(math.log(f/exif))<.32)),
        keep=keep, rms_px=rms)


def ebene(xyz, uv, size, schwelle):
    """Beste einzelne vertikale Ebene. Keine aus einer Homografie erfundene Kameraposition."""
    if len(xyz)<4:
        return None
    d=norm(size)
    xy=xyz[:,:2]
    muster=np.unique(np.round(xy,5),axis=0)
    best=None
    plaene={}
    for a,b in combinations(muster[:80],2):
        v=b-a
        if norm(v)<1.e-4:
            continue
        v=v/norm(v)
        n=np.array([-v[1],v[0]])
        ii=np.flatnonzero(abs((xy-a)@n)<1.e-4)
        if len(ii)>=4:
            plaene[tuple(ii)]=(v,n,a)
    for ids,(v,n,a) in sorted(plaene.items(),key=lambda i:-len(i[0]))[:12]:
        ix=np.array(ids)
        if best and len(ix)<best[0]:
            continue
        M=np.array([[v[0],v[1],0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]])
        src=np.column_stack((xy[ix]@v,xyz[ix,2]))
        if streuung(uv[ix],d)<.002:
            continue
        H,mask=cv.findHomography(src,uv[ix],cv.RANSAC,schwelle,maxIters=1400,confidence=.999)
        if H is None or mask is None or abs(np.linalg.det(H))<1.e-12:
            continue
        P=H@M
        z=np.median(xyz[ix]@P[2,:3]+P[2,3])
        if abs(z)<1.e-8:
            continue
        P/=z
        pred,depth=proj(P,xyz[ix])
        err=np.linalg.norm(pred-uv[ix],axis=1)
        ok=(err<schwelle)&(depth>.08)
        if ok.sum()<max(4,len(ix)*.55):
            continue
        rms=float(np.sqrt(np.mean(err[ok]**2)))
        keep=np.zeros(len(xyz),dtype=bool)
        keep[ix[ok]]=True
        if best and (ok.sum(),-rms)<=best[:2]:
            continue
        best=(int(ok.sum()),-rms,dict(matrix=P, standort=None,brennweite_px=None,
            ebene=[float(n[0]),float(n[1]),0.,float(-n@a)],optik="Nur Fassadenebene · Kamerastand offen",
            stabil=bool(ok.sum()>=6),keep=keep,rms_px=rms))
    return best[2] if best else None


def punkt(id_, ecke, xyz, uv, rolle, quelle):
    return dict(id=id_,ecke=ecke,xyz=list(xyz),uv=list(uv),rolle=rolle,quelle=quelle,
                genutzt=False,rest_px=None)


def filmflaeche(xyz,uv,vertrauen,size,f,schwelle):
    """Planare Filmpose bei unabhängig gestützter Optik.

    Die Stützfläche wird vor der Anpassung nur aus Passpunkten bestimmt,
    die auch in mindestens zwei anderen räumlichen Lösungen tragen. Beide
    möglichen Posen prüfen. Kontroll- und Zielpunkte bleiben vollständig frei.
    """
    ix=np.flatnonzero(vertrauen)
    if len(ix)<8:
        return None
    d=norm(size)
    eb=ebene(xyz[ix],uv[ix],size,schwelle*.78)
    if eb is None:
        return None
    ix=ix[eb["keep"]]
    if len(ix)<8 or streuung(uv[ix],d)<.009:
        return None
    center=np.mean(xyz[ix],axis=0)
    # IPPE in der Stützfläche. Den Übergang zurück in das Modell einschließlich
    # der südpositiven Y-Achse erst an der äußeren Orientierung vornehmen.
    nx,ny=eb["ebene"][:2]
    u=RECHTS@np.array([ny,-nx,0.])
    v=np.array([0.,0.,1.])
    basis=np.column_stack((u,v,np.cross(u,v)))
    x=(xyz[ix]-center)@RECHTS@basis
    x[:,2]=0.
    k=np.array([[f,0.,size[0]/2],[0.,f,size[1]/2],[0.,0.,1.]])
    n,rot,ort,_=cv.solvePnPGeneric(x,uv[ix],k,None,flags=cv.SOLVEPNP_IPPE)
    if not n:
        return None
    varianten=[]
    for r,t in zip(rot,ort):
        r,t=cv.solvePnPRefineLM(x,uv[ix],k,None,r.copy(),t.copy())
        R=cv.Rodrigues(r)[0]@basis.T@RECHTS
        P=k@np.column_stack((R,t.ravel()-R@center))
        q,z=proj(P,xyz[ix])
        C= -np.linalg.solve(P[:,:3],P[:,3])
        err=np.linalg.norm(q-uv[ix],axis=1)
        if (min(z)<=0 or not np.isfinite(C).all() or np.max(abs(C))>1.e6 or
                max(err)>schwelle*1.1):
            continue
        varianten.append((float(np.sqrt(np.mean(err**2))),C,P))
    if not varianten:
        return None
    varianten.sort(key=lambda t:t[0])
    rms,C,P=varianten[0]
    if rms>.006*d:
        return None
    if len(varianten)>1:
        alt,ort,_=varianten[1]
        if alt-rms<max(.0015*d,rms*.3) and norm(ort-C)>.035*norm(center-C):
            return None
    maske=np.zeros(len(xyz),dtype=bool)
    maske[ix]=True
    return dict(matrix=P,standort=C.tolist(),brennweite_px=f,ebene=None,
        optik="Fassadenpunkte mit Brennweitenbezug aus demselben Video · Hauptpunkt in Bildmitte, Verzeichnung offen",
        stabil=True,keep=maske,rms_px=rms)


def rechnen(bild,exif,videostreuung=None,auswahl=None):
    marken=bild["marken"]
    size=np.array(bild["pixel"])
    d=norm(size)
    schwelle=max(3.0,.013*d)
    ein=[m for m in marken if m['rolle']=='Passpunkt']
    if len(ein)<4:
        return "Zu wenige unabhängige Passpunkte. Zwei deutlich verschiedene Wandflächen mit gemeinsamen Ecken aufnehmen."
    xyz=np.array([p["xyz"] for p in ein],dtype=float)
    uv=np.array([p["uv"] for p in ein],dtype=float)*size
    if auswahl is None:
        fit=raum(xyz,uv,size,exif,schwelle,videostreuung)
        if not fit:
            fit=ebene(xyz,uv,size,schwelle)
    else:
        fit=filmflaeche(xyz,uv,[auswahl(p) for p in ein],size,exif,schwelle)
    if not fit:
        return "Keine stabile Zuordnung. Einen zweiten Standpunkt mit klarer Gebäudeecke und durchgehend sichtbaren Laibungen ergänzen."
    P=fit["matrix"]
    keep=fit.pop("keep")
    for p,ok in zip(ein,keep):
        p["genutzt"]=bool(ok)
    kontrolle=[]
    for p in marken:
        x=np.array(p["xyz"])
        if fit["ebene"] is not None and abs(np.r_[x,1.]@fit["ebene"])>.0001:
            continue
        q,z=proj(P,x)
        if z>0.:
            p["rest_px"]=norm(q-np.array(p["uv"])*size)
            if p["rolle"]=="Kontrolle" and p["quelle"]!="Bildspur":
                kontrolle.append(p["rest_px"])
    fit.update(passpunkte=int(keep.sum()),kontrollen=len(kontrolle),
               kontrolle_px=float(np.sqrt(np.mean(np.square(kontrolle)))) if kontrolle else None,
               spannweite=streuung(uv[keep],d))
    stabil=fit.pop("stabil")
    fit["belastbar"]=bool(stabil and len(kontrolle)>=2 and fit['rms_px']<.009*d and
        fit['kontrolle_px']<.015*d and max(kontrolle)<.026*d and fit['spannweite']>.006)
    fit["matrix"]=P.tolist()
    bild["projektion"]=fit
    if fit["standort"] and len(kontrolle)!=sum(m["rolle"]=="Kontrolle" for m in marken):
        fit["belastbar"]=False
        return "Kontrollpunkte hinter der Kamera. Richtung und Zuordnung der Aufnahmen prüfen."
    if not stabil or fit['spannweite']<=.006:
        return "Schwache räumliche Verteilung. Weitere Passpunkte an einer zurückspringenden Gebäudeseite aufnehmen."
    if len(kontrolle)<2:
        return "Eine weitere, vollständig sichtbare Öffnung für die unabhängige Kontrolle ergänzen."
    if not fit["belastbar"]:
        return "Abweichung zu groß. Maßstab, Bildzuordnung und Kontrollkanten vor einer Änderung prüfen."
    return "Räumlich eingepasst, keine Maßkontrolle." if fit["standort"] else "Nur in dieser Wandebene geprüft. Für den Kamerastand eine zweite Wandfläche aufnehmen."

def filmzeit(bild):
    t=bild.get("zeit")
    try:
        v=float(t.removesuffix(" s"))
        return v if v>=0 and math.isfinite(v) else None
    except (ValueError,TypeError,AttributeError):
        return None


def videooptik(bilder,optik):
    """Zweite Hypothese für instabile Einzelbilder, ohne Zwang einer starren Filmoptik."""
    def referenzen(b):
        return {q["id"] for q in b["marken"] if q["rolle"]=="Passpunkt"
                and vom_agenten(q)}
    # Keine Ketten aus bereits abgeleiteten Kalibrierungen. Geeignet sind
    # eigenständig eingepasste, kontrollierte Bilder mit verteilten Festpunkten.
    anker=[]
    for n,b in bilder.items():
        p=b["projektion"]
        t=filmzeit(b)
        if (t is not None and p and p["standort"] and p["belastbar"] and
                p["passpunkte"]>=10 and p["kontrollen"]>=2 and
                not any(q["genutzt"] and q["quelle"]=="Bildspur" for q in b["marken"])):
            anker.append((n,t,p["brennweite_px"],referenzen(b)))
    varianten={}
    if len(anker)<2:
        return varianten
    for n,b in bilder.items():
        p=b["projektion"]
        t=filmzeit(b)
        if t is None or optik[n] or (p and p["belastbar"]):
            continue
        ids=referenzen(b)
        if len(ids)<3 or sum(q["rolle"]=="Kontrolle" for q in b["marken"])<2:
            continue
        nah=[(m,u,f) for m,u,f,z in anker if m!=n and abs(t-u)<=4.
             and b["sha"]==bilder[m]["sha"] and b["pixel"]==bilder[m]["pixel"] and len(ids&z)>=3]
        nahe=sorted(nah,key=lambda a:abs(t-a[1]))[:6]
        if len(nahe)<2:
            continue
        zeiten=[u for _,u,_ in nahe]
        werte=np.log([f for _,_,f in nahe])
        if max(zeiten)-min(zeiten)<.08 or np.ptp(werte)>.09:
            continue
        f=math.exp(float(np.median(werte)))
        sigma=max(.02,float(np.std(werte))*1.5)
        # Gemeinsame, in mehreren räumlichen Aufnahmen tatsächlich verwendete
        # Festpunkte. Ein systematisch verschobenes Nachbarfeld darf die
        # Filmpose nicht in Richtung der eigenen Modellabweichung ziehen.
        stuetzen=[{(q["id"],q["ecke"]) for q in bilder[m]["marken"]
                   if q["genutzt"] and vom_agenten(q)} for m,_,_ in nahe]
        def gemeinsam(q):
            return (vom_agenten(q) and
                sum((q["id"],q["ecke"]) in gruppe for gruppe in stuetzen)>=2)
        for flaechig in (False,True):
            extra=deepcopy(b)
            extra["projektion"]=None
            for q in extra["marken"]:
                q["genutzt"]=False
                q["rest_px"]=None
            try:
                extra["befund"]=rechnen(extra,f,sigma,gemeinsam if flaechig else None)
            except (ValueError,cv.error,np.linalg.LinAlgError,OverflowError,FloatingPointError):
                continue
            k=extra["projektion"]
            if (not k or not k["standort"] or
                    k["kontrollen"]!=sum(q["rolle"]=="Kontrolle" for q in b["marken"])):
                continue
            if flaechig:
                if len({q["id"] for q in extra["marken"] if q["genutzt"]})<3:
                    continue
                # Die Position bleibt eine Hypothese bis zur unabhängigen
                # Prüfung über weitere Bildmerkmale in den Nachbaraufnahmen.
                varianten[n]=(b,{m for m,_,_ in nahe})
            else:
                if not k["belastbar"]:
                    continue
                if p and p["standort"]:
                    d=norm(b["pixel"])
                    if (k["passpunkte"]<.85*p["passpunkte"] or
                            k["rms_px"]>max(.006*d,p["rms_px"]*1.25) or
                            (p["kontrolle_px"] is not None and k["kontrolle_px"]>=p["kontrolle_px"])):
                        continue
            nummern=", ".join(f"#{m}" for m,_,_ in nahe)
            k["optik"]+=f" · {nummern}, Median {f:.1f} px"
            if p and p["standort"]:
                k["optik"]+=f" · Einzelbild zuvor {p['brennweite_px']:.1f} px"
            extra["befund"]=("Mit eigener Bildkontrolle und benachbarten Filmaufnahmen eingepasst. Keine Maßkontrolle."
                if k["belastbar"] else "Filmposition über eine Stützfläche. Kontrolle der übrigen Punkte offen.")
            bilder[n]=extra
            optik[n]=f
            break
    return varianten


def filmauswahl(bilder,paare,varianten,optik):
    """Wahl allein mit Passpaaren. Unabhängige Kontrollpaare bleiben zurückgestellt."""
    def kamera(b):
        p=b["projektion"]
        if not p or not p["standort"]:
            return None
        return np.array(p["matrix"])[:,:3],np.array(p["standort"])
    pruefen={}
    for n,(alt,anker) in varianten.items():
        neue,alte=kamera(bilder[n]),kamera(alt)
        ok=[]
        for q in paare:
            i,j=q["bilder"]
            if n not in (i,j):
                continue
            m=i if n==j else j
            if m not in anker:
                continue
            a=kamera(bilder[m])
            if not a:
                continue
            def vergleich(k):
                if not k:
                    return float("inf")
                x,y=(k,a) if n==i else (a,k)
                if sichtbare_paare(x,y,q["ein"])<.75:
                    return float("inf")
                return float(np.median(np.abs(relativ(x,y,q["ein"]))))
            neu,vorher=vergleich(neue),vergleich(alte)
            if neu<=q["grenze_px"]*1.8 and neu<=max(q["grenze_px"],vorher):
                ok.append(m)
        if len(ok)>=2:
            pruefen[n]=set(ok)
        else:
            bilder[n]=alt
            optik[n]=None
    return pruefen


def filmkontrolle(bilder,paare,pruefen,offen):
    for n,anker in pruefen.items():
        b=bilder[n]
        passend=[m for m in sorted(anker) if any(q["konsistent"] and n in q["bilder"] and m in q["bilder"] for q in paare)]
        k=b["projektion"]
        k["belastbar"]=bool(k["belastbar"] and len(passend)>=2)
        abweichend=sorted({q["id"] for q in b["marken"] if q["rolle"]=="Kontrolle" and
                           (q["rest_px"] is None or q["rest_px"]>.015*norm(b["pixel"]))})
        b["befund"]=f"Filmposition über eine Fassade · {len(passend)} von {len(anker)} Bildpaaren bestätigt."
        if abweichend:
            b["befund"]+=" Auffällige Kontrollfelder "+", ".join(abweichend)+"."
        if not k["belastbar"]:
            b["befund"]+=" Vorläufiger Standort. Keine automatische Änderung."
            offen.append(f"#{n} · "+b["befund"])
        else:
            b["befund"]+=" Bildkontrolle bestanden. Keine Maßkontrolle."


def spuren(bilder, grau):
    """Übertrage nur lokale, wechselseitige SIFT-Treffer. Keine Spur wird zur Kontrolle."""
    s= cv.SIFT_create(nfeatures=1700)
    cache={}
    def merkmale(n):
        if n not in cache:
            kp,des=s.detectAndCompute(grau[n],None)
            cache[n]=(np.array([k.pt for k in kp]),des)
        return cache[n]
    bf=cv.BFMatcher()
    def paare(a,b):
        return {(m.queryIdx,m.trainIdx) for m,n in bf.knnMatch(a,b,k=2) if m.distance<.74*n.distance}
    quellbilder=[b for b in bilder if sum(p["rolle"]=="Passpunkt" for p in b["marken"])>=6]
    for b in bilder:
        nr=b["bild"]
        w=np.array(grau[nr].shape[::-1])
        if sum(p["rolle"]=="Passpunkt" for p in b["marken"])>=16:
            continue
        def abstand(q):
            a,c=filmzeit(b),filmzeit(q)
            if a is not None and c is not None and b['sha']==q['sha']:
                return (0,abs(a-c))
            return (1,abs(q['bild']-nr))
        quellen=sorted((q for q in quellbilder if q!=b),key=abstand)[:4]
        for q in quellen:
            src=q["bild"]
            a,da=merkmale(src)
            c,dc=merkmale(nr)
            if da is None or dc is None or min(len(da),len(dc))<20:
                continue
            links=sorted(paare(da,dc).intersection((j,i) for i,j in paare(dc,da)))
            if len(links)<18:
                continue
            ia,ic=zip(*links)
            a,c=a[list(ia)],c[list(ic)]
            # Epipolare Kontrolle verhindert einen ungeprüften Sprung auf Nachbarachsen.
            _,maske=cv.findFundamentalMat(a,c,cv.FM_RANSAC,max(1.5,norm(w)*.002),.999)
            if maske is None or maske.sum()<16:
                continue
            valid=maske.ravel().astype(bool)
            a,c=a[valid],c[valid]
            global_n=0
            for p in q["marken"]:
                if p["rolle"]!="Passpunkt" or p["quelle"]=="Bildspur":
                    continue
                x=np.array(p["xyz"])
                if any(norm(x-k["xyz"])<1.e-4 for k in b["marken"]):
                    continue
                size=np.array(grau[src].shape[::-1])
                pt=p["uv"]*size
                dist=np.linalg.norm(a-pt,axis=1)
                ix=np.argsort(dist)[:24]
                if dist[ix[0]]>.052*norm(size) or dist[ix[7]]>.2*norm(size):
                    continue
                # Lokale Homografie nur innerhalb der Hülle der Stützmerkmale.
                H,ii=cv.findHomography(a[ix],c[ix],cv.RANSAC,max(2.,norm(w)*.0026))
                if H is None or ii is None or ii.sum()<max(8,len(ix)*.56):
                    continue
                ok=ix[ii.ravel().astype(bool)]
                if cv.pointPolygonTest(cv.convexHull(a[ok].astype("float32")),tuple(pt),True)<0:
                    continue
                y=H@np.r_[pt,1.]
                if abs(y[2])<1e-8:
                    continue
                uv=y[:2]/y[2]/w
                if np.any((uv<0)|(uv>1)) or any(norm(uv-m["uv"])<.002 for m in b["marken"]):
                    continue
                b["marken"].append(punkt(p['id'],p['ecke'],x,uv,"Passpunkt","Bildspur"))
                global_n+=1
                if global_n>=24:
                    break
            if len(b["marken"])>56:
                break


"""Gemeinsame Orientierung bereits eingepasster Kameras mit eigenen Kontrollspuren."""
def bildpaare(bilder, grau):
    # Keine doppelte Verwertung der Punkte, die schon zum Übertragen von
    # Bildmarken dienten. Ziele und Kontrollen mit ihrem Bildumfeld freihalten.
    kandidaten={n:b for n,b in bilder.items() if b['projektion'] and b['projektion']['standort']
        and not any(q['quelle']=='Bildspur' and q['genutzt'] for q in b['marken'])}
    if len(kandidaten)<2:
        return []
    sift=cv.SIFT_create(nfeatures=3500)
    cache={}
    def merkmale(n):
        if n not in cache:
            bild=kandidaten[n]
            img=grau[n]
            aufloesung=np.array(img.shape[::-1])
            maske=np.full(img.shape,255,np.uint8)
            schutz=max(5,int(.009*norm(aufloesung)))
            felder={}
            for q in bild['marken']:
                if q['rolle'] not in ('Kontrolle','Ziel'):
                    continue
                x,y=np.round(aufloesung*np.array(q['uv'])).astype(int)
                cv.circle(maske,(int(x),int(y)),schutz,0,-1)
                if vom_agenten(q):
                    felder.setdefault(q['id'],[]).append((x,y))
            for feld in felder.values():
                if len(feld)>1:
                    a=np.min(feld,0)-schutz
                    b=np.max(feld,0)+schutz
                    cv.rectangle(maske,tuple(a),tuple(b),0,-1)
            kp,des=sift.detectAndCompute(img,maske)
            if des is not None:
                # RootSIFT dämpft einzelne dominante Kontrastkanten bei
                # wechselnder Belichtung. Die wechselseitige Prüfung bleibt.
                des=np.sqrt(des/np.maximum(np.sum(des,axis=1,keepdims=True),1.e-8))
            pts=np.array([k.pt for k in kp]).reshape(-1,2)
            cache[n]=(pts/aufloesung*np.array(bild["pixel"]),des)
        return cache[n]
    # Mehrdeutige wiederholte Fensterachsen verwerfen. Ein Matcher-Treffer
    # ist noch kein Passpunkt und erzeugt keine neue Bauteilkennung.
    bf=cv.BFMatcher()
    def paare(a,b):
        return {(m.queryIdx,m.trainIdx) for m,n in bf.knnMatch(a,b,k=2) if m.distance<.78*n.distance}
    aktiv={n:{q['id'] for q in b['marken'] if q['genutzt']} for n,b in kandidaten.items()}
    keys=set()
    for n in aktiv:
        def abstand(m):
            a,c=filmzeit(bilder[n]),filmzeit(bilder[m])
            t=abs(a-c) if a is not None and c is not None and bilder[n]["sha"]==bilder[m]["sha"] else abs(n-m)
            return (-len(aktiv[n]&aktiv[m]),t)
        order=sorted([m for m in aktiv if m!=n],key=abstand)
        keys.update(tuple(sorted((m,n))) for m in order[:4])
    result=[]
    for i,j in sorted(keys):
        a,da=merkmale(i)
        b,db=merkmale(j)
        if da is None or db is None or min(len(da),len(db))<30:
            continue
        links=sorted(paare(da,db).intersection((r,q) for q,r in paare(db,da)))
        if len(links)<26:
            continue
        ia,ib=zip(*links)
        a,b=a[list(ia)],b[list(ib)]
        di,dj=norm(bilder[i]["pixel"]),norm(bilder[j]["pixel"])
        d=max(di,dj)
        # Eine Stimme pro Ort. SIFT kann dieselbe Ecke in mehreren Skalen melden.
        _,ix=np.unique(np.round(np.column_stack((a,b))/max(1.,d*.002)),axis=0,return_index=True)
        a,b=a[ix],b[ix]
        if len(a)<26:
            continue
        F,ok=cv.findFundamentalMat(a,b,cv.FM_RANSAC,max(1.25,d*.0015),.999,5000)
        if F is None or ok is None or ok.sum()<max(24,.5*len(a)):
            continue
        a,b=a[ok.ravel()>0],b[ok.ravel()>0]
        if min(streuung(a,di),streuung(b,dj))<.012:
            continue
        # Eine einzelne ebene Textur bestimmt keine räumliche Relativlage.
        H,on=cv.findHomography(a,b,cv.RANSAC,max(2.,d*.0021))
        if H is None or on is None or (on==0).sum()<max(6,.12*len(a)):
            continue
        ix=np.random.default_rng(42).permutation(len(a))
        pruef=ix[::4]
        if min(streuung(a[pruef],di),streuung(b[pruef],dj))<.003:
            continue
        fit=np.delete(ix,np.arange(0,len(ix),4))[:80]
        a=np.column_stack((a,np.ones(len(a))))
        b=np.column_stack((b,np.ones(len(b))))
        result.append(dict(bilder=(i,j),passpaare=len(fit),kontrollpaare=len(pruef),
            ein=(a[fit],b[fit]),test=(a[pruef],b[pruef]),grenze_px=max(2.5,d*.004)))
    return result


def relativ(eins,zwei,punkte):
    # X wächst nach rechts, Y nach Süden. F wird direkt aus den beiden
    # Projektionsmatrizen aufgebaut und ist vom Geschossnullpunkt unabhängig.
    A,C=eins
    B,D=zwei
    x,y,z=B@(C-D)
    F=np.array([[0.,-z,y],[z,0.,-x],[-y,x,0.]])@B@np.linalg.inv(A)
    a,b=punkte
    v=a@F.T
    w=b@F
    laenge=np.sqrt(np.sum(v[:,:2]**2+w[:,:2]**2,axis=1))
    return np.divide(np.sum(v*b,axis=1),laenge,out=np.full(len(v),1.e4),where=laenge>1.e-9)


def sichtbare_paare(eins,zwei,punkte):
    # Ein mathematisch passender Strahl hinter der Kamera zählt nicht.
    P=[np.column_stack((A,-A@C)) for A,C in (eins,zwei)]
    a,b=punkte
    q=cv.triangulatePoints(*P,a[:,:2].T.copy(),b[:,:2].T.copy())
    vor=(P[0][2]@q*q[3]>0)&(P[1][2]@q*q[3]>0)
    return float(np.mean(vor))


def kamera_aktualisieren(b,AC):
    A,C=AC
    P=np.column_stack((A,-A@C))
    p=b['projektion']
    p['matrix']=P.tolist()
    p['standort']=C.tolist()
    p['brennweite_px']=float(norm(A[0]-A[2]*b['pixel'][0]/2))
    p['optik']+=' · gemeinsamer Bildverband'
    ein=[]
    test=[]
    for q in b["marken"]:
        uv,z=proj(P,np.array(q["xyz"]))
        q["rest_px"]=norm(uv-np.array(q["uv"])*b["pixel"]) if z>0 else None
        if q["genutzt"]:
            ein.append(q["rest_px"])
        elif q["rolle"]=="Kontrolle":
            test.append(q["rest_px"])
    p["rms_px"]=float(np.sqrt(np.mean(np.square(ein))))
    p["kontrollen"]=sum(q is not None for q in test)
    p["kontrolle_px"]=float(np.sqrt(np.mean(np.square([q for q in test if q is not None])))) if p["kontrollen"] else None
    d=norm(b["pixel"])
    # Ein nachträglicher Abgleich darf eine vorher unsichere Aufnahme nicht
    # ohne erneute unabhängige Bestimmung zum Maßstab für Änderungen machen.
    p["belastbar"]=bool(p["belastbar"] and p["rms_px"]<.009*d and p["kontrollen"]>=2 and
        None not in test and p["kontrolle_px"]<.015*d and max(test)<.026*d)
    b["befund"]=("Räumlich im Bildverband eingepasst. Keine Maßkontrolle." if p["belastbar"]
        else "Bildverband berechnet. Einpassung oder Kontrolle unsicher, keine automatische Änderung.")


def gemeinsam(bilder,paare,exif):
    if not paare:
        return []
    kameras={n:(np.array(b["projektion"]["matrix"])[:,:3],np.array(b["projektion"]["standort"])) for n,b in bilder.items()
        if b["projektion"] and b["projektion"]["standort"]}
    def kontrolle(q,kam):
        i,j=q["bilder"]
        return float(np.median(np.abs(relativ(kam[i],kam[j],q["test"]))))
    for q in paare:
        q["vorher_px"]=kontrolle(q,kameras)
        q["gemeinsam"]=False
    def optimieren(teil):
        ids=sorted({n for q in teil for n in q["bilder"]})
        if len(ids)>10:
            # Die Prüfung bleibt für alle Verbindungen aktiv. Die gleichzeitige
            # Optimierung sehr großer Serien ist auf Teilverbände begrenzt.
            teile=[set(ids[k:k+8]) for k in range(0,len(ids),8)]
            for block in teile:
                gruppe=[q for q in teil if set(q["bilder"])<=block]
                if gruppe:
                    optimieren(gruppe)
            return
        start=[]
        projekte={}
        K={}
        for n in ids:
            b=bilder[n]
            A,C=kameras[n]
            d=norm(b["pixel"])
            x,y=b["pixel"]
            f=b["projektion"]["brennweite_px"]
            K[n]=np.array([[f,0.,x*.5],[0.,f,y*.5],[0.,0.,1.]])
            rot=cv.Rodrigues(np.linalg.solve(K[n],A)@RECHTS)[0].ravel()
            start.append(np.r_[rot,C,math.log(f)])
            original=[m for m in b["marken"] if m["genutzt"]]
            xyz=np.array([m["xyz"] for m in original])
            uv=np.array([m["uv"] for m in original])*b["pixel"]
            projekte[n]=(xyz,uv,d,max(1.e-4,norm(C-np.median(xyz,0))))
        def model(v):
            out={}
            for n,r in zip(ids,v.reshape(-1,7)):
                k=K[n].copy()
                k[0,0]=k[1,1]=math.exp(np.clip(r[6],-5,20))
                out[n]=(k@cv.Rodrigues(r[:3])[0]@RECHTS,r[3:6])
            return out
        def fehler(v):
            kam=model(v)
            werte=[]
            for n,r,alt in zip(ids,v.reshape(-1,7),start):
                A,C=kam[n]
                xyz,uv,d,weite=projekte[n]
                uv2,depth=proj(np.column_stack((A,-A@C)),xyz)
                werte.extend([((uv2-uv)/max(1.,d*.005)).ravel(),(C-alt[3:6])/(weite*.22),
                    np.array([(r[6]-alt[6])/.25])])
                if exif[n]:
                    werte.append(np.array([(r[6]-math.log(exif[n]))/.09]))
            for q in teil:
                i,j=q["bilder"]
                werte.append(relativ(kam[i],kam[j],q["ein"])/(q['grenze_px']*.45))
            return np.concatenate(werte)
        vec=np.concatenate(start)
        ergebnis=least_squares(fehler,vec,loss="soft_l1",f_scale=1.,max_nfev=55,x_scale='jac')
        if not ergebnis.success or not np.isfinite(ergebnis.x).all():
            return
        kam=model(ergebnis.x)
        for n,alt in zip(ids,start):
            A,C=kam[n]
            xyz,uv,d,weite=projekte[n]
            p=bilder[n]["projektion"]
            f=norm(A[0]-A[2]*bilder[n]["pixel"][0]*.5)
            if not .235*d<f<5.96*d or abs(math.log(f)-alt[6])>.38 or norm(C-alt[3:6])>weite*.34:
                return
            pred,depth=proj(np.column_stack((A,-A@C)),xyz)
            rms=float(np.sqrt(np.mean(np.sum((pred-uv)**2,axis=1))))
            if min(depth)<=0 or rms>min(.013*d,max(.004*d,p["rms_px"]*1.35)):
                return
        a,b=0.,0.
        for q in teil:
            i,j=q["bilder"]
            vorher=q["vorher_px"]
            nachher=kontrolle(q,kam)
            if nachher>max(q["grenze_px"]*.75,vorher*1.1) or sichtbare_paare(kam[i],kam[j],q["test"])<.80:
                return
            a+=vorher
            b+=nachher
        if b>=a*.85 or a-b<len(teil)*.25:
            return
        for n in ids:
            kamera_aktualisieren(bilder[n],kam[n])
        kameras.update(kam)
        for q in teil:
            q["gemeinsam"]=True

    # Getrennte Gebäudeseiten dürfen sich nicht gegenseitig beeinflussen.
    rest=list(paare)
    while rest:
        gruppe=[rest.pop()]
        ids=set(gruppe[0]["bilder"])
        while True:
            neu=[q for q in rest if not ids.isdisjoint(q["bilder"])]
            if not neu:
                break
            rest=[q for q in rest if ids.isdisjoint(q["bilder"])]
            gruppe.extend(neu)
            ids.update(n for q in neu for n in q["bilder"])
        try:
            optimieren(gruppe)
        except (ValueError,cv.error,np.linalg.LinAlgError,OverflowError,FloatingPointError):
            pass
    for q in paare:
        i,j=q["bilder"]
        q["nachher_px"]=kontrolle(q,kameras)
        q["konsistent"]=q["nachher_px"]<=q["grenze_px"] and sichtbare_paare(kameras[i],kameras[j],q["test"])>=.8
        del q["ein"],q["test"]
    return paare


def auslesen(eingabe):
    teile={t["id"]:t for t in eingabe["teile"]}
    bilder={}
    grau={}
    optik={}
    offen=[]
    for q in eingabe["bilder"]:
        nr=q["bild"]
        size,img,f=bildwerte(q["pfad"])
        bilder[nr]=dict(bild=nr,sha=q["sha"],zeit=q["zeit"],pixel=size.tolist(),marken=[],projektion=None,befund="")
        grau[nr]=img
        optik[nr]=f
    messungen={}
    ziele=set()
    for i,feld in enumerate(eingabe['felder'][:500]):
        try:
            nr,id_,art,seite,*punkte=feld
            if type(nr)!=int or nr not in bilder or id_ not in teile or art not in ("P","K","Z") or seite not in ("A","B") or len(punkte)!=4:
                raise ValueError()
            if (nr,id_) in messungen:
                raise ValueError()
            if seite=="B":
                punkte=[punkte[j] for j in [1,0,3,2]]
            ecken={}
            for j,xy in enumerate(punkte):
                if xy is None:
                    continue
                if not isinstance(xy,list) or len(xy)!=2 or not all(type(v) in (float,int) and 0<=v<=1000 for v in xy):
                    raise ValueError()
                ecken[j]=np.array(xy,dtype=float)*.001
            if not ecken or any(norm(p-q)<.0008 for p,q in combinations(ecken.values(),2)):
                raise ValueError()
            messungen[nr,id_]=(art,ecken)
            if art=="Z":
                ziele.add(id_)
        except (ValueError,TypeError,KeyError):
            offen.append(f"Bildzuordnung {i+1} hat keine gültigen Ecken, Bildnummer oder Bauteilkennung.")
    rollen={(nr,id_,j):r for nr,id_,j,r in eingabe.get("rollen",[])}
    for (nr,id_),(art,ecken) in messungen.items():
        t=teile[id_]
        liste=bilder[nr]["marken"]
        for j,uv in ecken.items():
            x=t["ecken"][j]
            rolle="Ziel" if id_ in ziele else rollen.get((nr,id_,j),"Passpunkt" if art=="P" else "Kontrolle")
            if not any(norm(np.array(x)-p["xyz"])<1.e-5 or norm(uv-p["uv"])<.001 for p in liste):
                liste.append(punkt(id_,j,x,uv,rolle,"KI-Agent"))
    for ref in eingabe["bezug"]:
        nr=ref['bild']
        if nr not in bilder:
            continue
        liste=bilder[nr]["marken"]
        for i,(xyz,uv,k) in enumerate(ref["punkte"]):
            if any(norm(np.array(xyz)-p["xyz"])<.005 or norm(np.array(uv)-p["uv"])<.003 for p in liste):
                continue
            liste.append(punkt("Fassade-"+str(nr),i,xyz,uv,"Kontrolle" if k else "Passpunkt","Bildbezug"))
    # Auch gespeicherte Fassadenecken in der Umgebung einer Zielöffnung dürfen
    # deren Ist-Lage nicht unbemerkt in die Kamerabestimmung zurückspielen.
    for b in bilder.values():
        for id_ in ziele:
            e=np.array(teile[id_]["ecken"])
            p,q=e.min(0),e.max(0)
            tol=max(.01,norm(q-p)*.08)
            b["marken"]=[a for a in b["marken"] if a["rolle"]=="Ziel" or
                         np.any(a["xyz"]<p-tol) or np.any(a["xyz"]>q+tol)]
        marken=b["marken"]
        if sum(m["rolle"]=="Kontrolle" for m in marken)<2:
            ein=[m for m in marken if m["rolle"]=="Passpunkt"]
            # Vor der Schätzung reservieren, unabhängig vom späteren Bildfehler.
            if len(ein)>=10:
                for m in ein[2::4][:4]:
                    m["rolle"]="Kontrolle"
    if len(bilder)>1:
        spuren(list(bilder.values()),grau)
    for nr,b in bilder.items():
        # Gleiche Einpasspunkte sollen unabhängig von anderen Bildpaaren
        # und der Reihenfolge immer dieselben RANSAC-Startwerte bekommen.
        cv.setRNGSeed(123)
        try:
            b["befund"]=rechnen(b,optik[nr])
        except (np.linalg.LinAlgError,ValueError,cv.error,OverflowError,FloatingPointError):
            b["befund"]="Keine eindeutige Lösung. Passpunkte räumlich weiter verteilen und erneut prüfen."
            b["projektion"]=None
    varianten=videooptik(bilder,optik)
    kandidaten=bildpaare(bilder,grau)
    pruefen=filmauswahl(bilder,kandidaten,varianten,optik)
    raumkameras={n for n,b in bilder.items() if b["projektion"] and b["projektion"]["standort"]}
    paare=gemeinsam(bilder,[q for q in kandidaten if set(q["bilder"])<=raumkameras],optik)
    filmkontrolle(bilder,paare,pruefen,offen)
    for q in paare:
        if not q["konsistent"]:
            a,b=q["bilder"]
            offen.append(f"#{a} und #{b} · Die Kamerastände widersprechen den gemeinsamen Bildmerkmalen. Zweite Gebäudekante, Aufnahmehöhe und Blickrichtung prüfen.")
    return bilder,grau,teile,ziele,offen,paare


def richtung(a,b):
    v=b-a
    return v/max(norm(v),1e-9)


def bildkante(img, a, b):
    """Prüfe Stützung der vom KI-Agenten benannten Laibung am lokalen Grauwertgradienten."""
    w=np.array(img.shape[::-1])
    a,b=a*w,b*w
    if norm(b-a)<10:
        return None
    t=richtung(a,b)
    n=np.array([-t[1],t[0]])
    r=max(3,min(12,int(.005*norm(w))))
    f=np.linspace(.09,.91,min(100,max(12,int(norm(b-a)/1.8))))[:,None,None]
    xy=(1-f)*a+f*b+np.arange(-r-3,r+4)[None,:,None]*n
    if np.any(xy<0) or np.any(xy>=w-1):
        return None
    s=cv.remap(img,xy.astype("float32"),None,cv.INTER_LINEAR).astype(float)
    g=s[:,4:]-s[:,:-4]
    # Verlangen über die Kante hinweg einheitliche Polarität. Kein Springen
    # zwischen Rahmen, Schatten und Sprossen entlang einzelner Bildzeilen.
    profiles=[]
    for sign in (-1,1):
        v=g*sign
        profiles.append(np.maximum(0.,np.minimum(80.,v)).mean(axis=0))
    score=np.maximum(*profiles)
    cost=score*np.exp(-.5*(np.arange(-r-1,r+2)/max(1.5,r*.7))**2)
    j=int(cost.argmax())
    g0=g[:,max(0,j-1):j+2]
    treffer=float(max(np.mean(np.max(g0,axis=1)>=16.),np.mean(np.min(g0,axis=1)<=-16.)))
    if j<1 or j+1>=len(score) or score[j]<12 or treffer<.5:
        return None
    delta=j-r-1
    # Zentroid des lokalen Maximums in einem kleinen Intervall um die Sichtmarke.
    sub=(score[j+1]-score[j-1])/max(1.,sum(score[j-1:j+2]))
    v=n*(delta+sub)
    return (a+v)/w,(b+v)/w,treffer


def messwert(b,img,t,i):
    kamera=b["projektion"]
    nr=b["bild"]
    if not kamera or not kamera["belastbar"]:
        return None
    e=np.array(t["ecken"])
    P=np.array(kamera["matrix"])
    if kamera["ebene"] is not None and np.max(abs(np.column_stack((e,np.ones(4)))@kamera["ebene"]))>.0001:
        return None
    if kamera["standort"] and t["aussen"] and np.dot(np.array(kamera["standort"][:2])-e[0,:2],t["aussen"])<=0:
        return None
    marken={m['ecke']:np.array(m["uv"]) for m in b["marken"] if m["rolle"]=="Ziel" and m["id"]==t["id"]}
    j=(i+1)%4
    if i not in marken or j not in marken:
        return None
    spur=bildkante(img,marken[i],marken[j])
    if not spur:
        return None
    a,c,anteil=spur
    size=np.array(b["pixel"])
    a,c=a*size,c*size
    axis=richtung(e[0],e[1])
    x,l,z,h=t['lage']
    start=e[3]-axis*x-np.array([0,0,z])
    H=np.column_stack((P[:,:3]@axis,P[:,2],P[:,:3]@start+P[:,3]))
    if np.linalg.cond(H)>1e8:
        return None
    if not np.all(proj(P,e)[1]>0):
        return None
    uv=proj(P,e)[0]
    if norm(uv[i]-uv[j])<9 or np.dot(richtung(uv[i],uv[j]),richtung(a,c))<.978:
        return None
    # Die Bildnormale, nicht die Entfernung des nächstgelegenen Eckpunkts.
    n=np.array([-(c-a)[1],(c-a)[0]])/norm(c-a)
    delta=uv[[i,j]]-np.array([a,c])
    if max(np.linalg.norm(delta,axis=1))>norm(size)*.095:
        return None
    inv=np.linalg.inv(H)
    def zurueck(p):
        q=inv@np.r_[p,1.]
        if q[2]<=1e-9:
            raise ValueError()
        return q[1-i%2]/q[2]
    sigma=max(1.,kamera["rms_px"],kamera["kontrolle_px"]*.75)
    u,v=zurueck(a),zurueck(c)
    wert=.5*(u+v)
    fehler=max(abs(u-v)*.5,abs(zurueck(a+n*sigma)-u),abs(zurueck(c+n*sigma)-v))
    bezug=[z+h,x+l,z,x][i]
    if fehler<=0 or abs(wert-bezug)>max(h,l)*.45:
        return None
    return dict(bild=nr,lage=wert,rauschen=fehler,kantentreffer=anteil,normal=n,
                P=P,a=a,c=c,e=e,i=i,j=j,achse=axis,standort=kamera["standort"],
                mitte=(a+c)*.5/size,laenge=norm(a-c)/norm(size))

def kandidat(t,i,messungen):
    name=["Sturz","Ende","Brüstung","Anfang"][i]
    x,b,z,h=t['lage']
    alt=[z+h,x+b,z,x][i]
    if len(messungen)<2:
        return None
    ref=np.mean(t["ecken"],axis=0)
    # Nur wirklich getrennte Blickpunkte. Eine einzelne Aufnahme mit
    # anderem Ausschnitt ergibt auch bei zwei Quellen keinen zweiten Strahl.
    winkel=[]
    for a,c in combinations(messungen,2):
        if a["standort"] is not None and c["standort"] is not None:
            v=richtung(ref,np.array(a["standort"]))
            w=richtung(ref,np.array(c["standort"]))
            winkel.append(float(np.degrees(np.arccos(np.clip(v@w,-1,1)))))
    if not winkel or max(winkel)<3.:
        return None
    werte=np.array([v["lage"] for v in messungen])
    fehler=np.array([v["rauschen"] for v in messungen])
    gewicht=1./np.maximum(1.e-6,fehler)**2
    gewicht=np.minimum(gewicht,np.min(gewicht)*4.)
    neu=float(np.average(werte,weights=gewicht))
    streu=float(np.max(abs(werte-neu)))
    sigma=max(float(np.median(fehler)),streu)
    delta=neu-alt
    if abs(delta)<=2.*sigma or not np.all((werte-alt)*delta>0):
        return None
    if i==0:
        lage=[x,b,z,neu-z]
    elif i==1:
        lage=[x,neu-x,z,h]
    elif i==2:
        lage=[x,b,neu,h-delta]
    else:
        lage=[neu,b-delta,z,h]
    if min(lage)<0 or min(lage[1],lage[3])<=0. or lage[0]+lage[1]>t["laenge"]+1.e-8:
        return None
    pruefung=[]
    for m in messungen:
        e=m['e'][[i,m['j']]]
        w=m["achse"] if i%2 else np.array([0.,0.,1.])
        def bildfehler(d):
            q=proj(m["P"],e+w*d)[0]
            r=(q-[m['a'],m['c']])@m["normal"]
            return float(np.sqrt(np.mean(r**2)))
        vorher,nachher=bildfehler(0),bildfehler(delta)
        if vorher<2. or nachher>.68*vorher or bildfehler(float(np.median([q['lage'] for q in messungen if q is not m]))-alt)>=vorher:
            return None
        pruefung.append(dict(bild=m["bild"],vorher_px=vorher,nachher_px=nachher,
                             kantentreffer=m["kantentreffer"],lage=m["lage"]))
    return dict(id=t["id"],kante=name,bilder=[m["bild"] for m in messungen],alt=t["lage"],
        neu=lage,abweichung=delta,streuung=streu,unsicherheit=2.*sigma,blickwinkel_grad=max(winkel),pruefung=pruefung)


def main(eingabe):
    bilder,grau,teile,ziele,offen,paare=auslesen(eingabe)
    korrekturen=[]
    for id_ in sorted(ziele):
        t=teile[id_]
        if not t["aenderbar"]:
            offen.append(f"{id_} · Nur Vergleich. Fixierung, Aufmaß, Anschlag oder durchgehenden Wandbezug erhalten.")
            continue
        liste=[]
        for i in [2,0,3,1]:
            messungen=[]
            for n,b in bilder.items():
                try:
                    m=messwert(b,grau[n],t,i)
                    if m:
                        messungen.append(m)
                except (ValueError,cv.error,np.linalg.LinAlgError,ZeroDivisionError):
                    continue
            k=kandidat(t,i,messungen)
            if k and not any(not p['konsistent'] and set(p['bilder']).issubset(k['bilder']) for p in paare):
                liste.append(k)
        if liste:
            # Nur die bestgestützte Kante eines Bauteils pro Schritt ändern.
            korrekturen.append(max(liste,key=lambda k:abs(k["abweichung"])/k["unsicherheit"]))
        else:
            offen.append(f"{id_} · Keine übereinstimmende Korrektur oberhalb der Bildunsicherheit. Bei Bedarf beide Laibungen und die untere Kante von zwei seitlich getrennten Standpunkten samt Gebäudeecke aufnehmen.")
    return dict(basis=eingabe["basis"],stand=eingabe["basis"],lauf=eingabe["lauf"],
        bilder=list(bilder.values()),korrekturen=korrekturen,offen=offen,verbindungen=paare)


if __name__=="__main__":
    print(json.dumps(main(json.load(sys.stdin)),allow_nan=False,ensure_ascii=False))
