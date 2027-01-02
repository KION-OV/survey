"""Spatial survey pipeline. The UI supplies typed jobs and receives data only."""
import os
import subprocess
import tempfile
import shutil
import re
from scipy.spatial import cKDTree
from scipy.spatial.transform import Rotation


def require(condition, message):
    if not condition:
        raise ValueError(message)


def cache():
    base = Path(os.environ.get("LOCALAPPDATA", Path.home()/".cache"))/"KionovSurvey"/"clouds"
    base.mkdir(exist_ok=True, parents=True)
    return base


def store_cloud(points):
    require(len(points)>=12 and points.shape[1]==3 and np.isfinite(points).all(), "Ungültige Punktwolke")
    points = np.ascontiguousarray(points, dtype="<f8")
    key = hashlib.sha256(points.data).hexdigest()
    dest = cache()/(key+".npy")
    if not dest.exists():
        require(shutil.disk_usage(dest.parent).free > points.nbytes+150_000_000, "Zu wenig Platz für die Messpunkte")
        with tempfile.NamedTemporaryFile(dir=dest.parent, delete=False) as f:
            np.save(f, points)
        os.replace(f.name,dest)
    return key


def read_cloud(key):
    require(re.fullmatch("[0-9a-f]{64}",key), "Unbekannte Punktkennung")
    arr = np.load(cache()/(key+".npy"), mmap_mode="r")
    require(hashlib.sha256(arr.data).hexdigest()==key, "Punktbestand verändert. Neu aufbauen.")
    return arr


def sample(points, count=2000):
    ids = np.linspace(0,len(points)-1,min(count,len(points)),dtype=int)
    return np.column_stack([ids, points[ids]]).tolist()


def projected_plane(path,xyz,unit):
    # The first point is a point on the fitted plane, not the local UV origin.
    sidecar=path.with_name(path.stem+"_polygon_0.json")
    require(sidecar.is_file() and sidecar.stat().st_size<=65536,
            f"{path.name} · Ebenenbezug _polygon_0.json fehlt oder zu groß")
    blob=sidecar.read_bytes()
    meta=json.loads(blob)
    axes=np.array([meta[k] for k in ("u","v","normal")],dtype=float)
    require(axes.shape==(3,3) and np.allclose(axes@axes.T,np.eye(3),atol=1e-5)
            and np.linalg.det(axes)>.999,"Ebenenachsen sind nicht rechtshändig orthonormal")
    offset=float(meta["offset"])
    require(abs(np.dot(axes[2],meta["first_point"])-offset)<1e-4,"Ebenenversatz widersprüchlich")
    shift=axes[2]*offset/(1000 if unit=="mm" else 1)
    return xyz@axes+shift,dict(file=sidecar.name,sha=hashlib.sha256(blob).hexdigest(),
                                axes=axes.tolist(),translationM=shift.tolist())


def links_by_view(cameras, tracks):
    # Shared 3D points in adjacent registered views. Keep separate components separate.
    # Limit storage to a linear pass over the track table.
    ordered=sorted(cameras,key=lambda k:cameras[k]["view"])
    if not ordered:
        return
    by_id=np.array([int(key) for key in ordered])
    indices=np.argsort(by_id)
    data=np.asarray(tracks)
    shared=np.zeros(len(ordered),dtype=np.int64)
    totals=np.zeros(len(ordered),dtype=np.int64)
    if len(data):
        # Each retained point occurs once per camera. Two adjacent views
        # share a point exactly when their sorted rows touch at that point.
        view=indices[np.searchsorted(by_id[indices],data[:,1])]
        totals=np.bincount(view,minlength=len(ordered))
        order=np.lexsort((view,data[:,0]))
        rows=data[order,0]
        views=view[order]
        together=(rows[1:]==rows[:-1])&(views[1:]==views[:-1]+1)
        shared=np.bincount(views[:-1][together],minlength=len(ordered))
    for index,key in enumerate(ordered):
        cameras[key]["connections"]=[dict(view=cameras[ordered[j]]["view"],
            shared=int(shared[min(index,j)]),total=int(totals[index]))
            for j in [index-1,index+1] if 0<=j<len(ordered)]


def ingest(job):
    files, groups, views, last = [], [], {}, None
    spec=job.get("knownCamera")
    fixed=fixed_calibration(spec) if spec is not None else None
    if fixed:
        require(job.get("sameLens") is True,"Kalibrierung nur für die gemeinsame Kamera wählen.")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        folder = root/"views"
        folder.mkdir()
        seen = set()
        projected=[]
        spans=[]
        if job.get("planes"):
            require(len({Path(p).parent for p in job["paths"] if Path(p).suffix.lower()==".xyz"})==1,
                    "Für Ebenenbezüge XYZ aus einem gemeinsamen Ordner wählen")
        for filename in job["paths"]:
            p = Path(filename)
            sha = digest(p)
            if sha in seen:
                continue
            seen.add(sha)
            rec = dict(file=p.name, sha=sha)
            files.append(rec)
            ext = p.suffix.lower()
            if ext in SCANS:
                rec["unit"] = "m" if ext==".e57" else job["unit"]
                for i, points in enumerate(stations(p,job["unit"])):
                    size = np.linalg.norm(np.ptp(points,axis=0))
                    require(.05<size<2000, f"{p.name} · Einheit oder Ausreißer prüfen")
                    if ext==".xyz" and job.get("planes"):
                        world,basis=projected_plane(p,points,job["unit"])
                        rec["basis"]=basis
                        start=sum(len(q) for q in projected)
                        spans.append(dict(first=start,end=start+len(world),source=sha,basis=basis))
                        projected.append(world)
                        continue
                    groups.append(dict(source=sha, station=i, key=store_cloud(points), metric=True,
                                       size=len(points), sample=sample(points)))
            elif ext in PHOTOS+VIDEO:
                video=ext in VIDEO
                rec["observations"] = []
                last = None
                for im, meta in frames(p):
                    if video:
                        start,end=job.get("window",[0,0])
                        require(start>=0 and (end==0 or end>start),"Videozeitraum prüfen")
                        if end and meta["seconds"]>end:
                            break
                        if meta["seconds"]<start:
                            continue
                    rec["observations"].append(meta)
                    h,w = im.shape
                    if fixed:
                        require([w,h]==spec["imagePx"],"Pixelmaße und Ausrichtung weichen vom Kalibrierprotokoll ab.")
                        meta["sourceSize"]=[w,h]
                    scale = min(1.,2000/max(h,w))
                    im = cv.resize(im,None,fx=scale,fy=scale,interpolation=cv.INTER_AREA)
                    meta["scale"] = scale
                    meta["viewSize"] = [int(im.shape[1]),int(im.shape[0])]
                    meta["sharpness"] = float(cv.Laplacian(im,cv.CV_32F).var())
                    small = cv.resize(im,(100,75),interpolation=cv.INTER_AREA)
                    if meta["sharpness"]<12:
                        meta["reason"]="Unscharf"
                        continue
                    if last is not None and np.mean(cv.absdiff(last,small))<4:
                        meta["reason"]="Standbild"
                        continue
                    last=small
                    name=f"{len(views):06d}.jpg"
                    meta["view"]=name
                    views[name]=sha
                    require(shutil.disk_usage(root).free>250_000_000,"Zu wenig Platz für Bildabgleich")
                    (folder/name).write_bytes(cv.imencode(".jpg",im,[cv.IMWRITE_JPEG_QUALITY,96])[1].tobytes())
                if not rec["observations"]:
                    rec["review"]="Videofenster ohne Bild. Zeitraum und Clip prüfen."
            else:
                raise ValueError(f"{p.name} · {FORMATS} wählen")
            require(digest(p)==sha,"Quelle wurde während der Auswertung verändert")
        if projected:
            world=np.concatenate(projected)
            groups.append(dict(planes=spans,key=store_cloud(world),metric=True,
                               size=len(world),sample=sample(world)))
        unreliable=set()
        if len(views)>=3:
            exe=os.environ.get("SURVEY_SFM_PYTHON")
            if not exe:
                roots=Path(sys.executable).parents
                require(len(roots)>2, "Zweites Python über SURVEY_SFM_PYTHON angeben")
                exe=str(roots[2]/"venv"/("Scripts/python.exe" if os.name=="nt" else "bin/python"))
            shared=bool(job.get("sameLens"))
            if shared:
                sizes={tuple(o["viewSize"]) for r in files for o in r.get("observations",[]) if o.get("view")}
                require(len(sizes)==1,"Gemeinsame Kamera verlangt gleiche Bildgröße und Ausrichtung.")
            if fixed:
                cameras={o["camera"] for f in files for o in f.get("observations",[]) if o.get("camera")}
                focal={o["focalMm"] for f in files for o in f.get("observations",[]) if o.get("focalMm")}
                require(len(cameras)<=1 and len(focal)<=1,"Widersprüchliche Kamera oder Brennweite in den Bilddaten.")
                (root/"camera.json").write_text(json.dumps(fixed,allow_nan=False),encoding="utf-8")
            task=subprocess.run([exe,"-B","-I","-c",SFM,str(root),"shared" if shared else "auto"],stdout=subprocess.DEVNULL,
                                stderr=subprocess.PIPE,timeout=3600)
            require(task.returncode==0,task.stderr.decode(errors="replace")[-700:] or "Bildabgleich fehlgeschlagen")
            unreliable=set(json.loads((root/"unreliable.json").read_text()))
            for model in json.loads((root/"summary.json").read_text()):
                if shared:
                    model["sameLens"]=True
                if fixed:
                    model["knownCamera"]=spec
                k=model["index"]
                points=np.load(root/f"{k}.npy")
                tracks=np.load(root/f"{k}-tracks.npy")
                links_by_view(model["cameras"],tracks)
                for c in model["cameras"].values():
                    if fixed:
                        require(c["camera"]=="PINHOLE" and np.allclose(c["parameters"],fixed["parameters"],rtol=1.e-9,atol=1.e-9),
                                "Die vorgegebene Kalibrierung wurde verändert.")
                        c["rawCorrection"]=fixed["correction"]
                    c["sha"]=views[c["view"]]
                    pixels=np.frombuffer((folder/c["view"]).read_bytes(),dtype=np.uint8)
                    lines=frame_edges(cv.imdecode(pixels,cv.IMREAD_GRAYSCALE))
                    if lines:
                        c["imageEdges"]=lines
                groups.append(dict(**model,key=store_cloud(points), tracks=store_cloud_raw(tracks),
                                   metric=False,size=len(points),sample=sample(points)))
        require(groups or any("observations" in r for r in files),"Keine nutzbaren Aufnahmen")
        registered={cam["view"] for g in groups for cam in g.get("cameras",{}).values()}
        for rec in files:
            for obs in rec.get("observations",[]):
                if "view" in obs and obs["view"] not in registered:
                    if obs["view"] in unreliable:
                        obs["reason"]="Kameralösung unplausibel. Bildserie mit mehr Überdeckung aus seitlich versetzten Positionen wiederholen."
                        continue
                    obs["reason"]=("Mindestens drei scharfe Ansichten mit seitlichem Versatz aufnehmen."
                                   if len(views)<3 else "Kameraposition offen. Überschneidende Zwischenansicht aufnehmen.")
        return dict(groups=groups,files=files)


def store_cloud_raw(tracks):
    # Four columns encoded as triples, padded before storing.
    flat=tracks.flatten()
    return store_cloud(np.pad(flat,(0,(-len(flat))%3)).reshape(-1,3))


def verified_path(paths,rec):
    path=next((Path(f) for f in paths if Path(f).name==rec["file"] and Path(f).is_file()
               and digest(f)==rec["sha"]),None)
    require(path,"Quelle fehlt oder hat sich geändert")
    return path


def image_evidence(paths,rec,obs,pixel=None,edge=None,marking=None):
    """Decode only a verified original, with the original presentation timestamp."""
    path=verified_path(paths,rec)
    for im,meta in frames(path):
        if meta.get("pts")!=obs.get("pts"):
            continue
        require(meta.get("timeBase")==obs.get("timeBase") and
                abs(meta.get("seconds",0)-obs.get("seconds",0))<1e-6,
                "Zeitbezug des Videobilds stimmt nicht überein.")
        ratio=min(1.,960/im.shape[1],720/im.shape[0])
        if marking is not None:
            require(marking["view"]==obs.get("view") and marking["sha"]==rec["sha"] and
                    marking.get("pts")==obs.get("pts") and not obs.get("reason"),
                    "Bildmarke doppelt oder einer anderen Aufnahme zugeordnet.")
            ratio=min(1.,2000/max(im.shape))
            require(abs(ratio-obs.get("scale",0.))<1.e-9,"Bildmaßstab fehlt.")
        small=cv.resize(im,None,fx=ratio,fy=ratio,interpolation=cv.INTER_AREA)
        if marking is not None:
            require(list(small.shape[::-1])==obs.get("viewSize"),
                    "Bildmarke außerhalb der Aufnahme oder Bildgröße fehlt. Aufnahme erneut auswerten.")
        rgb=cv.cvtColor(small,cv.COLOR_GRAY2BGR)
        if edge is not None:
            require(edge["view"]==obs.get("view") and edge["sha"]==rec["sha"] and
                    edge.get("pts")==obs.get("pts") and 0<=edge["side"]<4,
                    "Bildkante gehört zu einer anderen Aufnahme.")
            scale=obs["scale"]
            require(0<scale<=1 and abs(scale-min(1.,2000/max(im.shape)))<1.e-9,"Bildmaßstab fehlt.")
            view=cv.resize(im,None,fx=scale,fy=scale,interpolation=cv.INTER_AREA)
            jpg=cv.imencode(".jpg",view,[cv.IMWRITE_JPEG_QUALITY,96])[1]
            current=np.asarray(frame_edges(cv.imdecode(jpg,cv.IMREAD_GRAYSCALE)))
            lines=edge["segments"]
            require(len(current)>0 and 1<=len(lines)<=48,"Bildkante nicht wiedergefunden.")
            for line in lines:
                points=np.asarray(line,dtype=float)
                require(points.shape==(4,) and np.isfinite(points).all(),"Bildkante fehlt.")
                # Re-detect on the checked frame. OpenCV can reverse the endpoints.
                d=np.min([np.max(abs(current-p),axis=1).min() for p in (points,np.roll(points,2))])
                require(d<=1.,"Bildkante nicht wiedergefunden.")
                q=np.round((points.reshape(-1,2)-.5)*ratio/scale).astype(int)
                a,b=tuple(q[0]),tuple(q[1])
                cv.line(rgb,a,b,(15,30,44),5,cv.LINE_AA)
                cv.line(rgb,a,b,(20,200,255),2,cv.LINE_AA)
        if pixel is not None:
            scale=obs["scale"]
            require(0<scale<=1,"Bildmaßstab fehlt.")
            xy=tuple(round(pixel[k]*ratio/scale) for k in ("x","y"))
            cv.circle(rgb,xy,9,(15,30,44),4)
            cv.circle(rgb,xy,9,(20,200,255),2)
        require(digest(path)==rec["sha"],"Quelle wurde während der Auswertung verändert")
        return dict(image=cv.imencode(".jpg",rgb)[1].tobytes().hex(),file=path.name,
                    seconds=meta.get("seconds"),pts=meta.get("pts"),timeBase=meta.get("timeBase"),
                    source=rec["sha"],sharpness=obs.get("sharpness"),reason=obs.get("reason"))
    raise ValueError("Das ursprüngliche Videobild fehlt.")


def frame_evidence(job):
    rec=job["file"]
    i=job["frame"]
    require(0<=i<len(rec["observations"]),"Videobild fehlt.")
    edge=job.get("edge")
    marking=job.get("marking")
    require(not (marking and edge),"Bildmarke doppelt oder einer anderen Aufnahme zugeordnet.")
    image=image_evidence(job["paths"],rec,rec["observations"][i],edge=edge,marking=marking)
    if marking:
        image["marking"]=marking
    if edge:
        image.update(side=edge["side"],edgeRun=edge.get("run"),key=edge["key"],view=edge["view"])
    return image


def observe(job):
    group=job["group"]
    require(0<=job["point"]<group["size"],"Punktnummer prüfen")
    xyz=read_cloud(group["key"])[job["point"]]
    result=dict(original=xyz.tolist(),index=job["point"],source=group.get("source"),key=group["key"])
    for span in group.get("planes",[]):
        if span["first"]<=job["point"]<span["end"]:
            result["source"]=span["source"]
            result["fileIndex"]=job["point"]-span["first"]
    if "tracks" in group:
        flat=read_cloud(group["tracks"]).ravel()
        tracks=flat[:len(flat)//4*4].reshape(-1,4)
        result["pixels"]=[dict(view=group["cameras"][str(int(cam))]["view"],x=x,y=y)
                          for i,cam,x,y in tracks[tracks[:,0]==job["point"]]]
        # Legacy inspection without an original returns only the cached measurements.
        if not job.get("paths") and not job.get("files"):
            return dict(result,metadataOnly=True)
        selection=job.get("viewIndex",0)
        require(0<=selection<len(result["pixels"]),"Bildbezug des Messpunkts fehlt.")
        pixel=result["pixels"][selection]
        camera=next((c for c in group["cameras"].values() if c["view"]==pixel["view"]),None)
        matches=[(r,o) for r in job["files"] for o in r.get("observations",[])
                 if o.get("view")==pixel["view"] and camera and r["sha"]==camera["sha"]]
        require(len(matches)==1,"Bildbezug des Messpunkts fehlt.")
        rec,obs=matches[0]
        result.update(image_evidence(job["paths"],rec,obs,pixel))
        result["viewIndex"]=selection
    else:
        if not job.get("paths") and not job.get("files"):
            return dict(result,metadataOnly=True)
        rec=next((r for r in job["files"] if r["sha"]==result["source"]),None)
        require(rec,"Quelle fehlt oder hat sich geändert")
        result["file"]=verified_path(job["paths"],rec).name
    return result


def similarity(src,dst,metric):
    x=src-src.mean(0)
    y=dst-dst.mean(0)
    require(min(np.linalg.matrix_rank(x),np.linalg.matrix_rank(y))>=2,"Passpunkte liegen auf einer Linie")
    u,_,vt=np.linalg.svd(x.T@y)
    rot=vt.T@np.diag([1,1,np.linalg.det(vt.T@u.T)])@u.T
    scale=np.sum((x@rot.T)*y)/np.sum(x*x)
    require(scale>0 and (not metric or abs(scale-1)<.01),"Scanmaßstab falsch · Einheit prüfen")
    if metric:
        scale=1.
    mat=np.eye(4)
    mat[:3,:3]=scale*rot
    mat[:3,3]=dst.mean(0)-scale*rot@src.mean(0)
    return mat


def transform(points,m):
    return points@m[:3,:3].T+m[:3,3]


def capture_metadata(files):
    """Resolve generated view names only in their own capture. Never pass on paths."""
    names,views={},{}
    for rec in files:
        sha=rec["sha"]
        if rec.get("file"):
            names[sha]=Path(rec["file"].replace("\\","/")).name
        for obs in rec.get("observations",[]):
            name=obs.get("view")
            if not name:
                continue
            details={k:obs[k] for k in ("pts","seconds") if obs.get(k) is not None}
            if sha in names:
                details["file"]=names[sha]
            require(views.setdefault(name,(sha,details))==(sha,details),
                    "Bildname im Messlauf ist nicht eindeutig")
    return names,views


class ImageTracks:
    """Local XYZ row -> usable image observations. Camera IDs belong to one model."""
    def __init__(self, group, views, claimed, points, joint):
        flat=read_cloud(group["tracks"]).ravel()
        data=flat[:len(flat)//4*4].reshape(-1,4)
        size=len(points)
        require(np.all((data[:,0]>=0)&(data[:,0]<size)) and
                np.all(data[:,:2]==np.floor(data[:,:2])), "Bildspur ohne gültigen Modellpunkt")
        # An image reused in a later reconstruction supplies no second vote.
        # Within a single capture the generated file names are unique. Across
        # visits only the original file and video PTS identify a view.
        cameras=group["cameras"]
        keys=sorted(map(int,cameras))
        keep=[]
        centers=[]
        self.names=[]
        self.details=[]
        for key in keys:
            c=cameras[str(key)]
            sha,meta=views.get(c["view"],(c["sha"],{}))
            require(sha==c["sha"], "Bildspur und Aufnahme passen nicht zusammen")
            token=("view",sha,meta.get("pts") if joint or c["view"] in views else c["view"])
            keep.append(token not in claimed)
            claimed.add(token)
            centers.append(c["center"])
            self.names.append(c["view"])
            self.details.append(meta)
        centers=np.asarray(centers,dtype=float)
        require(centers.shape==(len(keys),3) and np.isfinite(centers).all(),
                "Kamerastandpunkte fehlen oder sind ungültig")
        self.centers=centers
        camera=np.searchsorted(keys,data[:,1])
        require(np.all(camera<len(keys)) and np.all(np.asarray(keys)[camera]==data[:,1]),
                "Bildspur verweist auf eine andere Kameralösung")
        take=np.asarray(keep,dtype=bool)[camera]
        rows=data[take,0].astype(np.intp)
        camera=camera[take]
        # Older cached tracks need not be sorted by camera. A repeated pixel
        # in one view is one observation of its point.
        order=np.lexsort((camera,rows))
        rows,camera=rows[order],camera[order]
        if len(rows):
            unique=np.r_[True,(np.diff(rows)!=0)|(np.diff(camera)!=0)]
            rows,camera=rows[unique],camera[unique]
        self.offset=np.r_[0,np.cumsum(np.bincount(rows,minlength=size))]
        self.camera=camera
        self.angle=np.zeros(size)
        # Recheck the *remaining* rays. A fresh frame plus several old ones
        # cannot establish independent parallax in a follow-up.
        multi=np.flatnonzero(np.diff(self.offset)>=2)
        for chunk in range(0,len(multi),8192):
            idx=multi[chunk:chunk+8192]
            row,cam=self.links(idx)
            rays=points[row]-centers[cam]
            lengths=np.linalg.norm(rays,axis=1)
            rays/=np.maximum(lengths[:,None],1e-10)
            counts=np.diff(self.offset)[idx]
            start=np.r_[0,counts.cumsum()[:-1]]
            first=np.repeat(rays[start],counts,axis=0)
            cosine=np.minimum.reduceat(abs(np.einsum("ij,ij->i",first,rays)),start)
            # The first camera may lie between two widely separated views.
            for i in np.flatnonzero((cosine>np.cos(np.deg2rad(1.5)))&(counts>2)):
                unit=rays[start[i]:start[i]+counts[i]]
                cosine[i]=min(np.min(abs(unit[n:n+64]@unit[n:].T))
                              for n in range(0,len(unit),64))
            cosine[np.minimum.reduceat(lengths,start)<=1e-10]=1.
            self.angle[idx]=np.degrees(np.arccos(np.clip(cosine,0,1)))
        self.usable=self.angle>=1.5

    def links(self, idx):
        counts=self.offset[idx+1]-self.offset[idx]
        start=self.offset[idx]-np.cumsum(counts)+counts
        at=np.repeat(start,counts)+np.arange(counts.sum())
        return np.repeat(idx,counts),self.camera[at]

    def views(self, idx):
        if not len(idx):
            return []
        # For a rim idx contains at most one point per occupied strip.
        counts=np.zeros(len(self.names),dtype=np.int64)
        for start in range(0,len(idx),8192):
            _,cam=self.links(idx[start:start+8192])
            counts+=np.bincount(cam,minlength=len(counts))
        return self.view_counts(counts)

    def view_counts(self,counts):
        return [dict(view=self.names[i],observations=int(counts[i]),**self.details[i])
                for i in np.argsort(-counts,kind="stable")[:8] if counts[i]]

    def lower_views(self,centers,midpoint,orientation,hits,chunks):
        # A proposed next viewpoint is a hint, never a measurement. Opposite
        # faces, mixed directions, a repeated camera or an incomplete sample
        # give no basis for choosing a side. Positive means right when facing
        # the wall, including when a segment uses a reversed plane normal.
        hint=dict(rays=hits)
        if hits>65536 or not chunks:
            return hint
        point,cam=np.concatenate(chunks).T
        views=np.unique(cam)
        x,_,depth=centers[views].T
        if len(views)<2 or abs(orientation)<.99 or np.min(abs(depth))<.2 or np.min(depth)*np.max(depth)<=0:
            return hint
        angles=np.degrees(np.arctan2(-np.sign(depth*orientation)*(x-midpoint),abs(depth)))
        lo,hi=int(angles.argmin()),int(angles.argmax())
        if (min(abs(angles))<5. or max(abs(angles))>75. or angles[lo]*angles[hi]<=0
                or angles[hi]-angles[lo]<3.):
            return hint
        first,last=views[lo],views[hi]
        common=np.intersect1d(point[cam==first],point[cam==last])
        if len(common)<3:
            return hint
        hint.update(points=len(common),indices=common[:3].tolist(),views=[
            dict(view=self.names[views[k]],observations=len(common),angleDeg=float(angles[k]),
                 **self.details[views[k]]) for k in (lo,hi)])
        return hint

    def sight(self,centers,idx,local,rect,step,orientation=1.):
        """Only rays with an actual image observation can contribute here."""
        l,r,s,t=rect
        result={}
        hits=0
        lower=[]
        if not len(idx):
            return result
        # A camera and a return on the same side of the wall can mask it.
        # A ray crossing the wall before its return is a different finding.
        for start in range(0,len(idx),8192):
            ids=idx[start:start+8192]
            row,cam=self.links(ids)
            origin=centers[cam]
            target=np.repeat(local[start:start+len(ids)],self.offset[ids+1]-self.offset[ids],axis=0)
            ray=target-origin
            ratio=np.divide(-origin[:,2],ray[:,2],out=np.zeros(len(row)),where=abs(ray[:,2])>1.e-9)
            hit=origin[:,:2]+ray[:,:2]*ratio[:,None]
            u,v=hit.T
            inside=(u>l+step/2)&(u<r-step/2)&(v>s+step/2)&(v<t-step/2)
            for name,mask in (("foreground",ratio>1.),("through",(ratio>0.)&(ratio<1.))):
                pick=np.flatnonzero(inside&mask)
                if not len(pick):
                    continue
                entry=result.setdefault(name,dict(points=0,rays=0,counts=np.zeros(len(self.names),dtype=int)))
                if name=="foreground":
                    # The bottom third is a search region, not a sill height.
                    chosen=pick[(v[pick]<s+(t-s)/3.)&self.usable[row[pick]]]
                    hits+=len(chosen)
                    if len(chosen) and hits<=65536:
                        lower.append(np.column_stack([row[chosen],cam[chosen]]))
                entry["points"]+=len(np.unique(row[pick]))
                entry["rays"]+=len(pick)
                entry["counts"]+=np.bincount(cam[pick],minlength=len(self.names))
                dist=(u[pick]-(l+r)/2)**2+(v[pick]-(s+t)/2)**2
                p=int(np.argmin(dist))
                if dist[p]<entry.get("distance",np.inf):
                    j=pick[p]
                    entry.update(index=int(row[j]),view=self.names[cam[j]],aimM=hit[j].tolist(),
                                 distance=dist[p])
        if hits:
            result["foreground"]["lower"]=self.lower_views(centers,(l+r)/2,orientation,hits,lower)
        for entry in result.values():
            del entry["distance"]
            entry["views"]=self.view_counts(entry.pop("counts"))
        return result


class Source:
    """One registered station or image model, with the original point numbering."""
    def __init__(self, group, report, number, claimed, points, metadata, run=None):
        require(group.get("size",len(points))==len(points),
                "Punktanzahl und gespeicherter Messbestand stimmen nicht überein")
        self.group=group
        self.report=report
        self.number=number
        self.run=run
        self.files,views=metadata
        self.images=None
        self.mask=None
        key=("cloud",group["key"])
        if key in claimed:
            self.mask=np.zeros(len(points),dtype=bool)
            return
        claimed.add(key)
        if group.get("tracks"):
            self.images=ImageTracks(group,views,claimed,points,run is not None)
            self.mask=self.images.usable
        elif group.get("planes"):
            self.mask=np.zeros(len(points),dtype=bool)
            for span in group["planes"]:
                token=("plane",span["source"])
                if token not in claimed:
                    self.mask[span["first"]:span["end"]]=True
                    claimed.add(token)
        else:
            require(group["metric"], "Bildverband ohne prüfbare Bildspuren. Erneut rekonstruieren.")

    def describe(self, k):
        g=self.group
        info=dict(group=int(k),key=g["key"],kind="images" if self.images else "scan",
                  residualM=self.report["maximum"])
        if self.run is not None:
            info.update(run=self.run,sourceGroup=self.number)
        if self.images:
            info.update(model=g.get("index"),tracks=g["tracks"])
        elif g.get("planes"):
            info["kind"]="planes"
        else:
            info.update(source=g.get("source"),station=g.get("station"))
            if g.get("source") in self.files:
                info["file"]=self.files[g["source"]]
        return info


def overlap_reports(clouds,reports,limit):
    """Same nearest-neighbour test as before, building each station tree only once."""
    samples=[cloud[::max(1,len(cloud)//5000)] for cloud in clouds]
    covered=[np.zeros(len(s),dtype=bool) for s in samples]
    for k,cloud in enumerate(clouds):
        if k and len(samples[k]):
            reports[k]["overlap"]=float(covered[k].mean())
        if k+1==len(clouds) or not len(cloud):
            continue
        tree=cKDTree(cloud)
        for j in range(k+1,len(samples)):
            unseen=~covered[j]
            if unseen.any():
                nearest=tree.query(samples[j][unseen],distance_upper_bound=limit)[0]
                covered[j][unseen]=nearest<limit


def selection(points, focus, eps):
    """Clip the search only. Never transfer an old wall height or thickness into a fit."""
    origin=np.asarray(focus["geom"],dtype=float)
    require(origin.shape==(7,) and np.isfinite(origin).all() and
            min(origin[4:6])>0 and origin[6]>=0 and focus["id"], "Messziel prüfen")
    angle=np.radians(origin[3])
    horizontal=np.array([np.cos(angle),np.sin(angle),0])
    lateral=np.array([-horizontal[1],horizontal[0],0])
    delta=points-origin[:3]
    x,y,z=delta@horizontal,delta@lateral,delta[:,2]
    # The window is a search parameter. No unmeasured model depth is added.
    margin=4*max(.04,2*eps)
    return ((x>=-margin)&(x<=origin[4]+margin)&(z>=-margin)&(z<=origin[5]+margin)&
            (y>=-margin)&(y<=origin[6]+margin))


def register(job):
    require(0<job["limit"] and .001<=job["resolution"]<=.15,"Grenzwerte prüfen")
    distances=job.get("distances",[])
    stations=job["groups"]
    for group in stations:
        check_fixed_group(group,job.get("files",[]))
    require(stations and all(0<=r["group"]<len(stations) for r in job["refs"]+distances),
            "Messpunkt oder Strecke ohne gültige Station")
    identifiers={}
    for r in job["refs"]:
        label=r["label"].strip().casefold()
        require(label and len(r["target"])==3 and all(isinstance(v,(int,float)) and np.isfinite(v) for v in r["target"]),
                "Messpunkt-ID und alle drei PLAN-Koordinaten eintragen")
        identity=(r["check"],tuple(r["target"]))
        require(identifiers.setdefault(label,identity)==identity,
                "Gleiche Punktkennung hat unterschiedliche Rollen oder Zielkoordinaten")
    pairs=set()
    for r in distances:
        key=r["label"].strip().casefold()
        a,b=r["indices"]
        group=stations[r["group"]]
        pair=(group["key"],min(a,b),max(a,b))
        require(key and key not in identifiers and pair not in pairs and a!=b and
                0<=min(a,b)<=max(a,b)<group["size"] and (r["measured"] or 0)>0,
                "Unabhängige Kontrollstrecke braucht eigene ID, zwei verschiedene Punkte und ein positives Feldmaß")
        pairs.add(pair)
        identifiers[key]=None
    all_fit=[r for r in job["refs"] if not r["check"]]
    fit_sources={(stations[f["group"]]["key"],f["index"]) for f in all_fit if f.get("index") is not None}
    marked={m["sha"] for r in job["refs"] for m in r.get("marks",[])}
    if marked:
        sources={f["sha"]:f for f in job.get("files",[])}
        require(marked.issubset(sources),"Quelle fehlt oder hat sich geändert")
        for key in marked:
            verified_path(job.get("paths",[]),sources[key])
    for line in distances:
        require(all((stations[line["group"]]["key"],ix) not in fit_sources for ix in line["indices"]),
                "Für eine unabhängige Kontrollstrecke zwei Punkte außerhalb der Einpassung wählen")
    for r in job["refs"]:
        if r["check"]:
            require(r.get("index") is None or (stations[r["group"]]["key"],r["index"]) not in fit_sources,
                    "Kontrollpunkt ist bereits ein Passpunkt der Aufnahme")
            require(not any(np.linalg.norm(np.subtract(r["target"],f["target"]))<1e-6 or
                            (r.get("label") and r["label"].strip().casefold()==f.get("label","").strip().casefold())
                            for f in all_fit),"Kontrolle wurde auch als Passpunkt verwendet")
    clouds, ids, reports=[],[],[]
    sources={}
    claimed=set()
    metadata=capture_metadata(job.get("files",[]))
    for number,group in enumerate(job["groups"]):
        points=read_cloud(group["key"])
        refs=[r for r in job["refs"] if r["group"]==number]
        fit=[r for r in refs if not r["check"]]
        check=[r for r in refs if r["check"]]
        require(len(fit)>=3 and check, f"Gruppe {number+1} · drei Passpunkte und unabhängigen Kontrollpunkt wählen")
        require(len(set(tuple(r["target"]) for r in refs))==len(refs),"Kontrollpunkte und Passpunkte müssen verschieden sein")
        labels=[r["label"].strip().casefold() for r in refs]
        require(all(labels) and len(set(labels))==len(refs),"Jeden Punkt der Station eindeutig benennen")
        independent=[r for r in distances if r["group"]==number]
        xyz,extra=locate_references(refs,independent,group,job.get("files",[]),points)
        control=np.array([r["check"] for r in refs],dtype=bool)
        src=xyz[~control]
        dst=np.array([r["target"] for r in fit])
        spread=np.linalg.svd(dst-dst.mean(0),compute_uv=False)
        require(spread[1] > max(2*job["limit"],spread[0]*.01),
                "Passpunkte stärker verteilen. Ihre Querstreuung reicht für die geforderte Genauigkeit nicht.")
        for point in list(xyz[control])+[points[ix] for line in independent for ix in line["indices"]]:
            require(np.min(np.linalg.norm(src-point,axis=1))>1.e-9,
                    "Kontrolle und Einpassung verwenden denselben Quellpunkt")
        mat=similarity(src,dst,group["metric"])
        # Robust diagnostic fit. All submitted points still count for acceptance.
        if len(src)>3:
            rng=np.random.default_rng(42)
            def score(m):
                return np.median(np.linalg.norm(transform(src,m)-dst,axis=1))
            for _ in range(60):
                take=rng.choice(len(src),3,replace=False)
                try:
                    candidate=similarity(src[take],dst[take],group["metric"])
                    if score(candidate)<score(mat):
                        mat=candidate
                except ValueError:
                    pass
            good=np.linalg.norm(transform(src,mat)-dst,axis=1)<=job["limit"]
            # A diagnostic consensus must not silently omit measured targets.
            # Only keep the robust candidate if the worst submitted point improves.
            full=similarity(src,dst,group["metric"])
            mat=similarity(src[good],dst[good],group["metric"]) if good.sum()>=3 else full
            if (np.max(np.linalg.norm(transform(src,full)-dst,axis=1)) <=
                    np.max(np.linalg.norm(transform(src,mat)-dst,axis=1))):
                mat=full
        aligned=transform(points,mat)
        errors=[]
        for r,origin,coord,more in zip(refs,xyz,transform(xyz,mat),extra):
            delta=coord-r["target"]
            errors.append(dict(**r,**more,source=origin.tolist(),alignedM=coord.tolist(),
                               delta=delta.tolist(),residual=float(np.linalg.norm(delta))))
        lines=[]
        for line in independent:
            ends=aligned[line["indices"]]
            length=float(np.linalg.norm(ends[0]-ends[1]))
            require(length>1e-9,"Kontrollstrecke hat zusammenfallende Endpunkte")
            lines.append(dict(**line,source=points[line["indices"]].tolist(),endsM=ends.tolist(),
                              lengthM=length,deltaM=length-line["measured"]))
        line_max=max((abs(v["deltaM"]) for v in lines),default=0.)
        def summary(control):
            norms=np.array([v["residual"] for v in errors if v["check"]==control])
            return dict(count=len(norms),rmsM=float(np.sqrt(np.mean(norms**2))),
                        maxM=float(norms.max()),medianM=float(np.median(norms)))
        holdout=max(e["residual"] for e in errors if e["check"])
        fitting=max(e["residual"] for e in errors if not e["check"])
        reports.append(dict(matrix=mat.tolist(),scale=float(np.linalg.norm(mat[:3,0])),
                            overlap=None,errors=errors,checkMax=holdout,fitMax=fitting,spreadM=spread.tolist(),
                            fitSummary=summary(False),checkSummary=summary(True),distances=lines,
                            limitM=job["limit"],distanceMaxM=line_max if lines else None,
                            median=float(np.median([e["residual"] for e in errors])),
                            p95=float(np.percentile([e["residual"] for e in errors],95)) if len(errors)>=20 else None,
                            maximum=max(fitting,holdout,line_max)))
        source=Source(group,reports[-1],number,claimed,points,metadata)
        sources[number]=source
        rows=np.arange(len(points))
        if source.mask is not None:
            rows=rows[source.mask]
            aligned=aligned[rows]
        clouds.append(aligned)
        ids.append(np.column_stack([np.full(len(rows),number),rows]))
    overlap_reports(clouds,reports,max(.05,job["limit"]))
    points=np.concatenate(clouds)
    indices=np.concatenate(ids)
    del clouds,ids
    if job.get("bounds"):
        low,high=np.asarray(job["bounds"])
        require(np.all(high>low),"Bereichsgrenzen prüfen")
        keep=np.all((points>=low)&(points<=high),axis=1)
        require(keep.sum()>=30,"Zu wenige Punkte im gewählten Bereich")
        points,indices=points[keep],indices[keep]
    passed=all(r["maximum"]<=job["limit"] and
               all(e.get("triangulation",{}).get("maxPx",0.)<=3. for e in r["errors"]) for r in reports)
    if passed and job.get("focus"):
        focus=job["focus"]
        keep=selection(points,focus,job["resolution"])
        require(keep.sum()>=30,"Zu wenige Punkte nahe der gewählten Wand. Ziel, Lage und Überdeckung prüfen.")
        for k,r in enumerate(reports):
            r["focus"]=dict(**focus,retained=int(np.count_nonzero(keep&(indices[:,0]==k))),
                            marginM=4*max(.04,2*job["resolution"]))
        points,indices=points[keep],indices[keep]
    candidates=[]
    slopes=[]
    if passed:
        available=np.ones(len(points),dtype=bool)
        if not job.get("focus"):
            slopes,on_slope=inclined_surfaces(points,indices,job["resolution"],reports)
            available=~on_slope
        scans=[]
        for k,g in enumerate(job["groups"]):
            if g.get("planes"):
                for span in g["planes"]:
                    mask=(indices[:,0]==k)&(indices[:,1]>=span["first"])&(indices[:,1]<span["end"])
                    detected=face_candidate(points[mask],indices[mask],job["resolution"],
                                            span,np.array(reports[k]["matrix"]))
                    if detected:
                        candidates.append(detected)
            elif g["metric"]:
                scans.append(k)
        # Sparse triangulations can corroborate edges but must not punch holes in scans.
        if scans:
            use=available&np.isin(indices[:,0],scans)
            candidates.extend(scan_surfaces(points[use],indices[use],job["resolution"]))
        if any(not g["metric"] for g in job["groups"]):
            use=available&np.isin(indices[:,0],[k for k,g in enumerate(job["groups"]) if not g["metric"]])
            image_planes=segment(points[use],indices[use],job["resolution"])
            for obj in image_planes:
                if not any(same_face(obj,other,job["resolution"]/2) for other in candidates):
                    candidates.append(obj)
        if job.get("focus"):
            candidates=[o for o in candidates if o["kind"]=="Wand"]
        fuse_surfaces(candidates,points,indices,sources,job["resolution"])
        for obj in candidates:
            obj["quality"]["controlMaxM"]=max(reports[e["group"]]["checkMax"] for e in obj["evidence"])
            obj["quality"]["alternatives"]=[j for j,other in enumerate(candidates)
                if obj is not other and same_face(obj,other,job["resolution"])]
    return dict(registration=reports,passed=passed,items=candidates,slopes=slopes,preview=sample(points,3500))


def same_face(first,second,eps):
    if first["kind"]!=second["kind"]:
        return False
    x,y,z,a,w,h,_=first["geom"]
    X,Y,Z,A,W,H,_=second["geom"]
    s,c=np.sin(np.radians(a)),np.cos(np.radians(a))
    diff=np.radians(A-a)
    d=(X-x)*c+(Y-y)*s
    offset=(Y-y)*c-(X-x)*s
    if abs(np.sin(diff))>.05:
        return False
    def overlap(a,b,start,end):
        return min(a,max(start,end))-max(0,min(start,end))>.45*min(a,b)
    if first["kind"]=="Decke":
        return abs(z-Z)<2*eps and overlap(w,W,d,d+W*np.cos(diff)) and overlap(h,H,offset,offset+H*np.cos(diff))
    end=d+W*np.cos(diff)
    low,high=max(0.,min(d,end)),min(w,max(d,end))
    return (overlap(w,W,d,end) and overlap(h,H,Z-z,Z-z+H) and
            max(abs(offset+(u-d)*np.tan(diff)) for u in (low,high))<2*eps)


def gaps(x,z,width,height,eps):
    # A missing patch is only a request for evidence, never an approved opening.
    step=max(.04,eps*2,width/900,height/900)
    nx,nz=int(width/step)+1,int(height/step)+1
    grid=np.zeros((nz,nx),np.uint8)
    # A rigid rotation followed by registration can move a point a few ulps
    # across a cell boundary. Keep raster seeding stable without moving points.
    grid[np.clip(np.floor(z/step+1e-8).astype(int),0,nz-1),
         np.clip(np.floor(x/step+1e-8).astype(int),0,nx-1)]=1
    # A targeted visit can be small compared with the entire wall.
    _,_,sx,sz=cv.boundingRect(grid)
    if not sx or not sz or int(grid.sum())<.12*sx*sz:
        return []
    mask=1-cv.morphologyEx(grid,cv.MORPH_CLOSE,np.ones((3,3),np.uint8))
    _,_,stats,_=cv.connectedComponentsWithStats(mask)
    holes=[]
    for i,j,w,h,area in stats[1:]:
        # A patch ending at the observed floor or roof is a search region.
        # Its missing boundary must not be interpreted as a zero sill.
        if i>0 and i+w<nx and (j>0 or j+h<nz) and min(w,h)*step>.25 and area>.72*w*h:
            holes.append([i*step,j*step,w*step,min(h*step,height-j*step)])
    return holes


def face_candidate(points,refs,eps,span,matrix):
    # A segmented plane already has a measured normal. Do not lose reveals and edge
    # observations by fitting another strip of fixed depth to these points.
    if len(points)<30:
        return None
    basis=span["basis"]
    axes=np.asarray(basis["axes"])@matrix[:3,:3].T
    normal=axes[2]
    base=transform(np.asarray(basis["translationM"]),matrix)
    slab=abs(normal[2])>np.cos(np.deg2rad(3))
    if not slab and abs(normal[2])>np.sin(np.deg2rad(3)):
        return None
    horizontal=axes[0].copy() if slab else np.cross([0,0,1],normal)
    horizontal[2]=0
    horizontal/=np.linalg.norm(horizontal)
    if np.dot(horizontal,axes[0])<0:
        horizontal*=-1
    vertical=np.cross(normal,horizontal)
    if not slab and vertical[2]<0:
        vertical*=-1
    relative=points-base
    x,z=relative@horizontal,relative@vertical
    residual=relative@normal
    analysis=face_extent(x,z,eps,slab)
    if not analysis:
        return None
    (left,bottom,w,h),holes,quality=analysis
    origin=base+left*horizontal+bottom*vertical
    residual=np.abs(residual)
    return dict(kind="Decke" if slab else "Wand",geom=[*origin,
                float(np.degrees(np.arctan2(horizontal[1],horizontal[0]))),w,h,0.],
                holes=holes,quality=quality,error=float(np.percentile(residual,95)),
                evidence=[dict(group=int(refs[0,0]),source=span["source"],count=len(points),
                               indices=refs[:32,1].tolist(),normal=normal.tolist(),
                               tiltDeg=float(np.degrees(np.arccos(np.clip(abs(normal[2] if slab else vertical[2]),0,1)))))])


def inclined_surfaces(points, refs, eps, reports):
    """Estimate *observed* inclined patches. A plane by itself is not a roof.
    Do not turn strips of a wall or edge points into a ridge. Work on a capped
    sample for hypothesis generation and check source indices at full resolution.
    """
    from scipy.spatial import cKDTree
    n=len(points)
    used=np.zeros(n,dtype=bool)
    interior=np.zeros(n,dtype=bool)
    if n<64:
        return [],used
    rng=np.random.default_rng(907)
    subset=rng.choice(n, min(n,40000),replace=False)
    sample=points[subset]
    tree=cKDTree(sample)
    neighbors=sample[tree.query(sample,k=14,workers=1)[1]]
    local=neighbors-neighbors.mean(axis=1,keepdims=True)
    cov=np.swapaxes(local,1,2)@local
    vals,vecs=np.linalg.eigh(cov)
    normals=vecs[:,:,0]
    normals*=np.where(normals[:,2:]<0,-1.,1.)
    # Suppress edges, duplicate measurements and near-vertical/horizontal faces.
    valid=((vals[:,1]>np.maximum(vals[:,2]*.035,1e-10))&
           (vals[:,0]<vals[:,1]*.075)&
           (normals[:,2]>.26)&(normals[:,2]<.996))
    del neighbors,local,tree,cov,vals,vecs
    found=[]
    for _ in range(18):
        rows=np.flatnonzero(valid)
        if len(rows)<40: break
        sub=rows if len(rows)<4000 else rng.choice(rows,4000,replace=False)
        choose=rng.choice(rows,min(80,len(rows)),replace=False)
        v=normals[choose]
        offsets=(sample[choose]*v).sum(axis=1)
        scores=np.sum((np.abs(sample[sub]@v.T-offsets)<eps)&(normals[sub]@v.T>.98),axis=0)
        k=choose[np.argmax(scores)]
        same=(np.abs((sample[rows]-sample[k])@normals[k])<eps)&(normals[rows]@normals[k]>.98)
        group=rows[same]
        valid[group]=False
        if len(group)<40: continue
        near=sample[group]
        center=near.mean(axis=0)
        normal=np.linalg.eigh(np.cov((near-center).T))[1][:,0]
        if normal[2]<0: normal=-normal
        if not .26<normal[2]<.996: continue
        up=-normal[:2]/np.linalg.norm(normal[:2])
        across=np.array([-up[1],up[0]])
        # Split separated stretches in both directions. The coarse orientation
        # only partitions neighbours. Refit each continuous patch individually.
        pieces=[group]
        for direction in (up,across):
            split=[]
            for g in pieces:
                seq=g[np.argsort(sample[g,:2]@direction)]
                gaps=np.where(np.diff(sample[seq,:2]@direction)>.7)[0]+1
                split.extend(z for z in np.split(seq,gaps) if len(z)>=40)
            pieces=split
        for g in pieces:
            near=sample[g]
            center=near.mean(axis=0)
            normal=np.linalg.eigh(np.cov((near-center).T))[1][:,0]
            if normal[2]<0: normal=-normal
            if not .26<normal[2]<.996: continue
            up=-normal[:2]/np.linalg.norm(normal[:2])
            across=np.array([-up[1],up[0]])
            uv=np.column_stack([up,across])
            hull=(near[:,:2]-center[:2])@uv
            span=np.ptp(hull,axis=0)
            if np.min(span)<max(.5,8*eps):continue
            # Bound expansion at the edges. Do not extrapolate to an unmeasured
            # intersection with another plane or an assumed storey height.
            low,high=hull.min(0)-.30,hull.max(0)+.30
            mask=np.flatnonzero(~used&(np.abs(points@normal-center@normal)<=eps))
            st=(points[mask,:2]-center[:2])@uv
            mask=mask[np.all((st>=low)&(st<=high),axis=1)]
            if len(mask)<64: continue
            plane=points[mask]
            st=(plane[:,:2]-center[:2])@uv
            left,bottom=st.min(0)
            length,width=np.ptp(st,axis=0)
            rise=length*np.linalg.norm(normal[:2])/normal[2]
            if min(length,width)<.55 or rise<max(.18,eps*6):continue
            grid=np.histogram2d(st[:,0],st[:,1],bins=10)[0]
            covered=grid>0
            if covered.mean()<.6 or min(covered.sum(0).min(),covered.sum(1).min())<3:continue
            if not all(covered[i:i+2,j:j+2].any() for i in (0,8) for j in (0,8)):continue
            base=center[:2]+uv@[left,bottom]
            tip=base+up*length
            z=center[2]+left*rise/length
            error=float(np.percentile(abs((plane-center)@normal),95))
            evidence=[]
            rows=refs[mask]
            for group in np.unique(rows[:,0]):
                rr=rows[rows[:,0]==group,1]
                shown=rr[np.linspace(0,len(rr)-1,min(len(rr),32),dtype=int)]
                evidence.append(dict(group=int(group),count=len(rr),indices=shown.tolist()))
            control=max(reports[e["group"]]["checkMax"] for e in evidence)
            found.append(dict(axis=[*base,z,*tip],width=width,rise=rise,
                              angle=float(np.degrees(np.arctan2(rise,length))),
                              coverage=float(covered.mean()),error=error,control=control,
                              evidence=evidence))
            used[mask]=True
            # A shared edge is still evidence for the wall below the plane.
            border=np.minimum(st-st.min(0),st.max(0)-st)
            interior[mask[np.all(border>max(.06,3*eps),axis=1)]]=True
            valid[used[subset]]=False
            if len(found)==16: return found,interior
    return found,interior


def shared_rims(points,seen,part,origin,ex,ey,eps,quality):
    """Reuse measured intersection rows removed by earlier plane extraction.

    The fit and the independent checks remain unchanged. A neighbouring face
    can only contribute a repeatedly observed rim, never an extrapolated corner.
    """
    if not seen:
        return None
    own=points[part]
    lower,upper=own.min(axis=0),own.max(axis=0)
    ranges=np.asarray([quality[k]['raw'] for k in ('x','z')])
    span=ranges[:,1]-ranges[:,0]
    # The first plane absorbs up to eps plus one sample interval of the second.
    padding=min(.15,eps+1.25*np.sqrt(span.prod()/len(part)))
    axes=np.stack((ex,ey),axis=1)
    normal=np.cross(ex,ey)
    observed=[]
    for lo,hi,perp,ids in seen:
        if (abs(normal@perp)>.25 or np.any(lo>upper+padding) or np.any(hi<lower-padding)):
            continue
        local=points[ids]-origin
        close=abs(local@normal)<=eps+1e-9
        if not close.any():
            continue
        uv=local[close]@axes
        ids=ids[close]
        for j in (0,1):
            t=1-j
            cross=(uv[:,t]-ranges[t,0])/span[t]
            for end in (0,1):
                dist=(uv[:,j]-ranges[j,end])*(1 if end else -1)
                mask=(dist>1e-6)&(dist<=padding)&(cross>=-1e-6)&(cross<=1+1e-6)
                if mask.sum()<8:
                    continue
                bins=np.clip((cross[mask]*10).astype(int),0,9)
                bands=np.unique(bins)
                if len(bands)<7:
                    continue
                ds=dist[mask]
                ds_by_band=np.array([np.median(ds[bins==b]) for b in bands])
                delta=float(np.quantile(ds_by_band,.5,method="nearest"))
                stable=mask & (abs(dist-delta)<=min(eps,padding*.4))
                support=np.unique(np.clip((cross[stable]*10).astype(int),0,9))
                if len(support)<7:
                    continue
                # Preserve actual point references. No new sample indices or
                # separate evidence votes for the same observations.
                hit=ids[stable]
                observed.append((j,end,delta,hit,int(len(support))))
    if not observed:
        return None
    return observed


def keep_shared_rims(bounds,quality,observed,refs,eps):
    x,z,w,h=bounds
    limits=[[x,x+w],[z,z+h]]
    for j in (0,1):
        for end in (0,1):
            matches=[r for r in observed if r[:2]==(j,end)]
            if not matches:
                continue
            q=quality[('x','z')[j]]
            q["weak"]=True
            if np.ptp([r[2] for r in matches])>eps:
                continue
            _,_,delta,ids,bands=min(matches,key=lambda r:r[2])
            measured=q["raw"][end]+delta*(1 if end else -1)
            limits[j][end]=measured
            rows=refs[ids]
            quality.setdefault("sharedRims",[]).append(dict(axis=j,end=end,extensionM=delta,
                bands=bands,indices=rows[:32].tolist(),count=len(rows)))
    a,b=limits[0]
    c,d=limits[1]
    return a,c,b-a,d-c


def segment(points,refs,eps):
    require(.001<=eps<=.15,"Ebenentoleranz zwischen 1 und 150 mm wählen")
    rng=np.random.default_rng(42)
    items=[]
    seen=[]
    remaining=np.arange(len(points))
    while len(remaining)>=30:
        p=points[remaining]
        sub=p[rng.choice(len(p),min(len(p),6000),replace=False)]
        pairs=sub[rng.integers(len(sub),size=(160,2))]
        d=pairs[:,1]-pairs[:,0]
        normals=np.column_stack([-d[:,1],d[:,0],np.zeros(len(d))])
        normals/=np.maximum(np.linalg.norm(normals,axis=1,keepdims=True),1e-10)
        normals[:40]=[0,0,1]
        scores=np.sum(abs(sub@normals.T-np.sum(pairs[:,0]*normals,axis=1))<eps,axis=0)
        scores[np.linalg.norm(normals,axis=1)<.99]=0
        best=np.argmax(scores)
        if scores[best]<max(20,len(sub)*.015):
            break
        normal=normals[best]
        use=abs((p-pairs[best,0])@normal)<eps
        idx=remaining[use]
        remaining=remaining[~use]
        if len(idx)<30:
            continue
        plane=points[idx]
        center=plane.mean(0)
        xy=plane[:,:2]-center[:2]
        axis=np.linalg.eigh(np.cov(xy.T))[1][:,-1]
        if axis[np.argmax(abs(axis))]<0:
            axis*=-1
        slab=bool(normal[2])
        yaxis=np.array([-axis[1],axis[0]])
        u=xy@axis
        v=xy@yaxis if slab else plane[:,2]
        # Split disjoint stretches instead of bridging gaps between buildings.
        order=np.argsort(u)
        for part in np.split(order,np.where(np.diff(u[order])>.7)[0]+1):
            if len(part)<30:
                continue
            left,bottom=u[part].min(),v[part].min()
            w,h=np.ptp(u[part]),np.ptp(v[part])
            if min(w,h)<.35:
                continue
            # Reject lines, isolated strips and sparse remnants of already extracted planes.
            grid=np.histogram2d(u[part],v[part],bins=(12,10))[0]
            occupied=grid>=max(1,len(part)/2400)
            if occupied.mean()<.30 or np.count_nonzero(occupied.any(axis=0))<6:
                continue
            if len(points)>10000 and len(part)<max(90,min(1200,.002*len(points))):
                continue
            residual=plane[part,2]-center[2] if slab else xy[part]@yaxis
            rows=refs[idx[part]]
            analysis=face_extent(u[part],v[part],eps,slab)
            if not analysis:
                continue
            (left,bottom,w,h),holes,quality=analysis
            ex=np.array([*axis,0.])
            ey=np.array([*yaxis,0.]) if slab else np.array([0.,0.,1.])
            origin=center if slab else np.array([*center[:2],0.])
            original=idx[part]
            observed=shared_rims(points,seen,original,origin,ex,ey,eps,quality)
            if observed:
                left,bottom,w,h=keep_shared_rims((left,bottom,w,h),quality,observed,refs,eps)
            seen.append((plane[part].min(0),plane[part].max(0),np.cross(ex,ey),original))
            base=center[:2]+left*axis+(bottom*yaxis if slab else 0)
            z=center[2] if slab else bottom
            evidence=[]
            for group in np.unique(rows[:,0]):
                rr=rows[rows[:,0]==group,1]
                evidence.append(dict(group=int(group),count=len(rr),indices=rr[:32].tolist()))
            items.append(dict(kind="Decke" if slab else "Wand",geom=[*base,z,np.degrees(np.arctan2(axis[1],axis[0])),w,h,0.],
                              holes=holes,quality=quality,
                              error=float(np.percentile(abs(residual),95)), evidence=evidence))
    return items

def export_model(job):
    import ifcopenshell as ifc
    import ifcopenshell.api as api
    import uuid
    model=ifc.file(schema="IFC4")
    mapping={}
    def create(kind,identifier):
        obj=api.run("root.create_entity",model,ifc_class="Ifc"+kind,name=identifier)
        obj.GlobalId=ifc.guid.compress(uuid.uuid5(uuid.NAMESPACE_URL,job["project"]+"/"+kind+"/"+identifier).hex)
        mapping[identifier]=obj.GlobalId
        return obj
    project=create("Project","Survey")
    api.run("unit.assign_unit",model,units=[api.run("unit.add_si_unit",model,unit_type="LENGTHUNIT")])
    context=api.run("context.add_context",model,context_type="Model")
    body=api.run("context.add_context",model,context_type="Model",context_identifier="Body",
                 target_view="MODEL_VIEW",parent=context)
    def child(parent,kind,name):
        obj=create(kind,name)
        api.run("aggregate.assign_object",model,products=[obj],relating_object=parent)
        return obj
    building=child(child(project,"Site","Site"),"Building","Building")
    levels={}
    def place(obj,mat,width,depth,height):
        rep=api.run("geometry.add_wall_representation",model,context=body,length=width,
                    height=height,thickness=depth)
        api.run("geometry.assign_representation",model,product=obj,representation=rep)
        api.run("geometry.edit_object_placement",model,product=obj,matrix=mat)
    links=[]
    for item in job["items"]:
        name=item["level"]
        if name not in levels:
            levels[name]=child(building,"BuildingStorey",name)
        slab=item["kind"]=="Decke"
        obj=create("Slab" if slab else "Wall",item["id"])
        api.run("spatial.assign_container",model,products=[obj],relating_structure=levels[name])
        x,y,z,angle,w,h,t=item["geom"]
        matrix=np.eye(4)
        matrix[:3,:3]=Rotation.from_euler("z",angle,degrees=True).as_matrix()
        matrix[:3,3]=[x,y,z]
        place(obj,matrix,w,h if slab else t,t if slab else h)
        for hole in item["holes"]:
            left,sill,a,b=hole["rect"]
            opening=create("OpeningElement",hole["id"])
            sub=matrix.copy()
            sub[:3,3]=(matrix@[left,-.01,sill,1])[:3]
            place(opening,sub,a,t+.02,b)
            api.run("feature.add_feature",model,feature=opening,element=obj)
            links.append((opening.GlobalId,obj.GlobalId))
            if hole["kind"] in ("Tür","Fenster"):
                filling=create("Door" if hole["kind"]=="Tür" else "Window",hole["id"]+"/fill")
                filling.OverallWidth=a
                filling.OverallHeight=b
                api.run("spatial.assign_container",model,products=[filling],relating_structure=levels[name])
                api.run("geometry.edit_object_placement",model,product=filling,matrix=sub)
                api.run("feature.add_filling",model,opening=opening,element=filling)
    text=model.to_string()
    back=ifc.file.from_string(text)
    for hole,wall in links:
        require(back.by_guid(hole).VoidsElements[0].RelatingBuildingElement==back.by_guid(wall),"IFC-Bezug fehlt")
    for item in job["items"]:
        require(back.by_guid(mapping[item["id"]]).Representation,"IFC-Geometrie fehlt")
    return dict(text=text,ids=mapping)


def check_model(job):
    import ifcopenshell as ifc
    from ifcopenshell.util.placement import get_local_placement
    from ifcopenshell.util.unit import calculate_unit_scale
    model=ifc.file.from_string(job["text"])
    ids=job["ifcIds"]
    require(model.schema=="IFC4" and calculate_unit_scale(model)==1,"IFC-Einheit oder Schema abweichend")
    seen=set()
    def find(name,kind):
        obj=model.by_guid(ids[name])
        require(obj.is_a()==kind and obj.Name==name and obj.id() not in seen,"IFC-Identität stimmt nicht")
        seen.add(obj.id())
        return obj
    def box(obj,mat,dim):
        actual=get_local_placement(obj.ObjectPlacement)
        require(np.allclose(actual,mat,rtol=0,atol=1e-6),"IFC-Lage stimmt nicht")
        rep,=obj.Representation.Representations
        solid,=rep.Items
        poly=solid.SweptArea.OuterCurve
        points=np.asarray(poly.Points.CoordList)
        require(np.allclose([*np.ptp(points,axis=0),solid.Depth],dim,rtol=0,atol=1e-6),
                "IFC-Abmessungen stimmen nicht")
    for item in job["items"]:
        slab=item["kind"]=="Decke"
        obj=find(item["id"],"IfcSlab" if slab else "IfcWall")
        require(obj.ContainedInStructure[0].RelatingStructure.Name==item["level"],"IFC-Geschoss stimmt nicht")
        x,y,z,angle,w,h,t=item["geom"]
        c,s=np.cos(np.radians(angle)),np.sin(np.radians(angle))
        mat=np.array([[c,-s,0,x],[s,c,0,y],[0,0,1,z],[0,0,0,1.]])
        box(obj,mat,[w,h,t] if slab else [w,t,h])
        for hole in item["holes"]:
            opening=find(hole["id"],"IfcOpeningElement")
            require(hole["host"]==item["id"] and opening.VoidsElements[0].RelatingBuildingElement==obj,
                    "IFC-Wandbezug stimmt nicht")
            left,sill,a,b=hole["rect"]
            sub=mat.copy()
            sub[:,3]=mat@[left,-.01,sill,1.]
            box(opening,sub,[a,t+.02,b])
            if hole["kind"] in ("Tür","Fenster"):
                filling=find(hole["id"]+"/fill","IfcDoor" if hole["kind"]=="Tür" else "IfcWindow")
                require(filling.FillsVoids[0].RelatingOpeningElement==opening and
                        np.allclose([filling.OverallWidth,filling.OverallHeight],[a,b],rtol=0,atol=1e-6),
                        "IFC-Füllung stimmt nicht")
    require(len(seen)==len(model.by_type("IfcElement")),"Zusätzliche IFC-Elemente")
    return dict(count=len(seen))


def component_mesh(geom):
    """Reuse the checked surfaces. Never cap pipes, openings or unobserved faces."""
    coords=[]
    lookup={}
    faces=[]
    unique=set()
    def index(p):
        key=tuple(float(v) for v in p)
        require(len(key)==3 and np.isfinite(key).all(),"Ungültige Koordinate")
        if key not in lookup:
            coords.append(key)
            lookup[key]=len(coords)
        return lookup[key]
    def triangle(a,b,c):
        f=[index(a),index(b),index(c)]
        key=tuple(sorted(f))
        require(len(set(f))==3 and key not in unique,"Doppelte oder entartete Dreiecksfläche")
        unique.add(key)
        faces.append(f)
    for quad in geom.get("faces",[]):
        a,b,c,d=quad
        triangle(a,b,c)
        triangle(a,c,d)
    for t in geom.get("triangles",[]):
        triangle(*t)
    require(faces and len(faces)<=500000,"Leeres oder zu großes Flächennetz")
    v=np.asarray(coords)[np.asarray(faces)-1]
    require(np.all(np.linalg.norm(np.cross(v[:,1]-v[:,0],v[:,2]-v[:,0]),axis=1)>1.e-12),
            "Dreiecksfläche ohne messbare Ausdehnung")
    return coords,faces


def components_ifc(job):
    """Export a reference model with permanent product GUIDs, in metres in PLAN XYZ."""
    import ifcopenshell as ifc
    import ifcopenshell.api as api
    from ifcopenshell.util import element,placement,unit
    import uuid
    types={"Decke":"IfcSlab","Dach":"IfcRoof","Treppe":"IfcStair",
           "Anlage":"IfcBuildingElementProxy","Heizkörper":"IfcSpaceHeater","Leitung":"IfcPipeSegment",
           "Fassade":"IfcBuildingElementProxy"}
    model=ifc.file(schema="IFC4")
    def create(kind,name):
        obj=api.run("root.create_entity",model,ifc_class=kind,name=name)
        text=json.dumps(["kionov-survey",job["project"],kind,name],ensure_ascii=False,separators=(",",":"))
        obj.GlobalId=ifc.guid.compress(uuid.uuid5(uuid.NAMESPACE_URL,text).hex)
        return obj
    def child(parent,kind,name):
        obj=create(kind,name)
        api.run("aggregate.assign_object",model,products=[obj],relating_object=parent)
        return obj
    project=create("IfcProject","SURVEY")
    api.run("unit.assign_unit",model,units=[api.run("unit.add_si_unit",model,unit_type="LENGTHUNIT")])
    context=api.run("context.add_context",model,context_type="Model")
    body=api.run("context.add_context",model,context_type="Model",context_identifier="Body",target_view="MODEL_VIEW",parent=context)
    building=child(child(project,"IfcSite","Site"),"IfcBuilding","Building")
    storeys,ids,expected={},{},{}
    for row in job["items"]:
        name,kind,level=row["id"],row["kind"],row["level"]
        require(kind in types and name and name not in ids and level,"Bauteilkennung oder Geschoss prüfen")
        if level not in storeys: storeys[level]=child(building,"IfcBuildingStorey",level)
        obj=create(types[kind],name)
        if kind=="Heizkörper":obj.PredefinedType="RADIATOR"
        obj.ObjectType="SURVEY "+kind
        obj.Tag=name
        api.run("spatial.assign_container",model,products=[obj],relating_structure=storeys[level])
        api.run("geometry.edit_object_placement",model,product=obj,matrix=np.eye(4))
        coord,faces=component_mesh(row["geometry"])
        positions=model.create_entity("IfcCartesianPointList3D",CoordList=coord)
        # Closed is optional. Measured faces alone do not attest a closed volume.
        mesh=model.create_entity("IfcTriangulatedFaceSet",Coordinates=positions,CoordIndex=faces)
        rep=model.create_entity("IfcShapeRepresentation",ContextOfItems=body,RepresentationIdentifier="Body",RepresentationType="Tessellation",Items=[mesh])
        api.run("geometry.assign_representation",model,product=obj,representation=rep)
        prop=api.run("pset.add_pset",model,product=obj,name="KIONOV_Survey")
        data={"SurveyId":name,"Kind":kind,"EvidenceSHA256":row["record"],"Approval":False,
              "ObservedSurfacesOnly":True,"UncertaintyMm":float(row["uncertainty"]),
              "ToleranceMm":float(row["tolerance"])}
        api.run("pset.edit_pset",model,pset=prop,properties=dict(data))
        ids[name]=obj.GlobalId
        expected[name]=(types[kind],coord,faces,level,data)
    require(ids and len(set(ids.values()))==len(ids),"Doppelte IFC-Kennung")
    text=model.to_string()
    back=ifc.file.from_string(text)
    require(unit.calculate_unit_scale(back)==1. and len(back.by_type("IfcElement"))==len(ids),
            "Einheit oder Bauteilanzahl hat sich beim IFC-Austausch geändert")
    counts={}
    for name,guid in ids.items():
        obj=back.by_guid(guid)
        kind,coords,faces,level,data=expected[name]
        require(obj.is_a()==kind and obj.Tag==name and element.get_container(obj).Name==level,"IFC-Zuordnung abweichend")
        if kind=="IfcSpaceHeater":
            require(obj.PredefinedType=="RADIATOR","IFC-Zuordnung des Heizkörpers fehlt.")
        actual=element.get_psets(obj,psets_only=True)["KIONOV_Survey"]
        require(all(actual.get(k)==v for k,v in data.items()),"IFC-Bezug oder Unsicherheit abweichend")
        rep,=obj.Representation.Representations
        mesh,=rep.Items
        loc=placement.get_local_placement(obj.ObjectPlacement)
        points=np.asarray(mesh.Coordinates.CoordList)@loc[:3,:3].T+loc[:3,3]
        require(mesh.is_a("IfcTriangulatedFaceSet") and mesh.Closed is None and
                np.array_equal(mesh.CoordIndex,faces) and np.allclose(points,coords,rtol=0.,atol=1.e-8),
                "IFC-Fläche, Öffnung oder Lage weicht vom geprüften Vorschlag ab")
        counts[name]=len(faces)
    return dict(text=text,ids=ids,triangles=counts)


def spatial(job):
    return {"local_scan":local_station,"components_ifc":components_ifc,"joint":joint,"check_model":check_model,"capture":ingest,"fit":register,"observe":observe,"frame":frame_evidence,"ifc":export_model}[job["action"]](job)

def supported_interval(values, cross, tolerance):
    """Estimate the envelope from repeated edge samples, retaining the raw extremes."""
    raw=[float(values.min()),float(values.max())]
    bands=np.clip(((cross-cross.min())/max(np.ptp(cross),1e-8)*24).astype(int),0,23)
    edges=[]
    for i in range(24):
        sample=values[bands==i]
        if len(sample)>=8:
            edges.append([sample.min(),sample.max()])
    if len(edges)<8:
        return raw,dict(raw=raw,weak=True,bands=len(edges))
    edges=np.array(edges)
    lo,hi=np.quantile(edges[:,0],.15),np.quantile(edges[:,1],.85)
    # A corner only observed in one strip remains a possible protrusion.
    robust=[float(lo),float(hi)]
    return robust,dict(raw=raw,extent=robust,bands=len(edges),
                       weak=bool(max(lo-raw[0],raw[1]-hi)>tolerance),
                       deviationsM=[float(lo-raw[0]),float(raw[1]-hi)])


def face_extent(x,z,eps,slab=False):
    """Keep perimeter estimation separate from evidence at opening edges."""
    (x0,x1),xe=supported_interval(x,z,eps)
    (z0,z1),ze=supported_interval(z,x,eps)
    # A sloping ground line or roof can reach its extreme at a single corner.
    # Preserve the measured vertical envelope and report the strip discrepancy.
    if not slab:
        z0,z1=ze["raw"]
    if min(x1-x0,z1-z0)<.35:
        return None
    return (x0,z0,x1-x0,z1-z0),[],dict(x=xe,z=ze,unresolved=[],edges=[])


def opening_seeds(x,z,rows,surface,width,height,eps,groups):
    """Keep holes seen by one source even when another one fills the raster."""
    proposals=[]

    def add(mask,group):
        if np.count_nonzero(mask)<30:
            return
        for rect in gaps(x[mask],z[mask],width,height,eps):
            x0,z0,w,h=rect
            best=None
            score=.45
            for seed in proposals:
                a,b,u,v=seed["rect"]
                overlap=max(0.,min(x0+w,a+u)-max(x0,a))*max(0.,min(z0+h,b+v)-max(z0,b))
                iou=overlap/(w*h+u*v-overlap)
                if iou>score:
                    best,score=seed,iou
            if best is None:
                best=dict(rect=rect,hints={})
                proposals.append(best)
            if group is not None:
                best["hints"][group]=rect

    scans=[k for k in groups if not groups[k].images]
    if len(scans)>1:
        add(surface&np.isin(rows[:,0],scans),None)
    for k in sorted(groups,key=lambda g:bool(groups[g].images)):
        add(surface&(rows[:,0]==k),k)
    if len(groups)>1 and len(scans)!=len(groups):
        add(surface,None)
    return proposals


def rim_vote(q,along,depth,rows,mask,border,start,length,sign,step,eps,source):
    """One vote per source, one measured terminal point per longitudinal strip."""
    delta=(q-border)*sign
    margin=min(.5*step,length/32)
    usable=mask&(delta>=-.60*step)&(delta<=2*step+1.e-8)
    usable&=(along>start+margin)&(along<start+length-margin)
    ix=np.flatnonzero(usable)
    if not len(ix):
        return None
    bands=np.clip(np.floor((along[ix]-start)*10/length).astype(int),0,9)
    # Point index resolves ties deterministically. Density cannot add votes.
    order=np.lexsort((rows[ix,1],delta[ix],bands))
    bins,first=np.unique(bands[order],return_index=True)
    picks=ix[order[first]]
    pos=q[picks]
    center=float(np.median(pos))
    mad=float(np.median(abs(pos-center)))
    p90=float(np.quantile(abs(pos-center),.90))
    nearest=picks[np.argmin(abs(pos-center))]
    original=rows[picks,1]
    result=dict(group=int(rows[nearest,0]),index=int(rows[nearest,1]),
                bins=len(picks),positionM=center,scatterM=mad,deviation90M=p90,
                offsetM=float(np.median(depth[picks])),
                strips=bins.tolist(),indices=original.tolist(),
                rangeM=[float(pos.min()),float(pos.max())])
    if source.run is not None:
        result.update(run=source.run,sourceGroup=source.number)
    if source.images:
        result.update(views=source.images.views(original),
                      minAngleDeg=float(source.images.angle[original].min()))
    # Estimate the local sampling distance from actual neighbours on the
    # solid side of the rim. Parallel points on the same line do not count.
    distances=[]
    sample=np.flatnonzero(mask&(delta>=-.60*step)&(delta<=3*step+1.e-8)&
                          (along>start)&(along<start+length))
    for p in picks:
        outward=(q[sample]-q[p])*sign
        lateral=abs(along[sample]-along[p])
        beyond=(outward>1.e-8)&(lateral<=outward)
        if beyond.any():
            distances.append(float(np.hypot(outward[beyond],lateral[beyond]).min()))
    result["samplingM"]=float(np.median(distances)) if len(distances)*2>=len(picks) else None
    result["residualM"]=source.report["maximum"]
    result["stable"]=bool(len(picks)>=6 and mad<=eps and p90<=2*eps)
    return result


def compare_rim(side,x,z,depth,rows,surface,seed,groups,step,eps):
    axis=side//2
    q,along=(x,z) if axis==0 else (z,x)
    votes=[]
    # Compare like strips, even if the other two rims disagree about the
    # length. Each source still has its own search position across the edge.
    rectangles=[seed["rect"],*seed["hints"].values()]
    start=max(rect[1-axis] for rect in rectangles)
    length=min(rect[1-axis]+rect[3-axis] for rect in rectangles)-start
    for k,source in groups.items():
        rect=seed["hints"].get(k,seed["rect"])
        border=rect[axis]+(rect[axis+2] if side%2 else 0.)
        vote=rim_vote(q,along,depth,rows,surface&(rows[:,0]==k),border,start,
                      length,1 if side%2 else -1,step,eps,source)
        if vote:
            votes.append(vote)
    stable=[v for v in votes if v["stable"]]
    # A shorter but repeatable edge can contradict a complete one. It
    # cannot by itself turn an unobserved span into a measured span.
    comparable=[v for v in votes if v["bins"]>=3 and v["scatterM"]<=eps and v["deviation90M"]<=2*eps]
    differences=[v["positionM"] for v in comparable]
    spread=float(np.ptp(differences)) if len(differences)>1 else None
    depth_spread=float(np.ptp([v["offsetM"] for v in comparable])) if len(comparable)>1 else None
    conflict=spread is not None and spread>eps+1.e-9
    status="missing"
    chosen=[]
    if conflict:
        status="conflict"
    elif depth_spread is not None and depth_spread>eps+1.e-9:
        status="planeConflict"
    elif stable:
        status="consistent" if len(stable)>1 else "single"
        chosen=stable
    elif votes:
        status="scattered" if any(v["bins"]>=6 for v in votes) else "partial"
        # Two partial observations can complete an edge only where their
        # measured strips overlap. Never bridge two disconnected fragments.
        for i,v in enumerate(comparable):
            for other in comparable[:i]:
                a,b=set(v["strips"]),set(other["strips"])
                if len(a&b)>=2 and len(a|b)>=6:
                    status="complementary"
                    chosen=[other,v]
                    break
            if chosen:
                break
    position=float(np.median([v["positionM"] for v in chosen])) if chosen else None
    uncertainty=None
    if chosen and all(v["samplingM"] is not None and v["residualM"] is not None for v in chosen):
        # Empirical search radius, not a confidence interval. Uncertainty
        # shared by all stations never decreases with the number of views.
        uncertainty=max(abs(v["positionM"]-position)+v["deviation90M"]+
                        v["samplingM"]+v["residualM"] for v in chosen)
    bins=set().union(*(v["strips"] for v in chosen))
    return dict(side=side,status=status,positionM=position,spreadM=spread,depthSpreadM=depth_spread,
                uncertaintyM=uncertainty,sources=votes,
                groups=[v["group"] for v in chosen],
                coverage=len(bins)/10 if bins else max((v["bins"] for v in votes),default=0)/10)


def secondary_lines(q,along,depth,rows,mask,axis,origin,start,span,length,step,eps):
    """Find several parallel returns without collapsing their positions to a median."""
    lines=[]
    use=np.flatnonzero(mask&(along>start+step)&(along<start+length-step))
    if len(use)<6:
        return lines
    # Two staggered grids avoid splitting a trace at a single cell edge.
    for phase in (0.,.5):
        cells=np.floor(np.column_stack([q[use],depth[use]])/eps+phase).astype(np.int64)
        _,inv,counts=np.unique(cells,axis=0,return_inverse=True,return_counts=True)
        inv=inv.ravel()
        order=np.argsort(inv,kind="stable")
        limits=np.r_[0,np.cumsum(counts)]
        for label in np.flatnonzero(counts>=6):
            ix=use[order[limits[label]:limits[label+1]]]
            along_bin=np.floor((along[ix]-start)*10/length).astype(int)
            bins=len(np.unique(along_bin))
            if bins<6:
                continue
            pos=float(np.median(q[ix]))
            offset=float(np.median(depth[ix]))
            if any(abs(line["positionM"]-pos)<=eps and abs(line["offsetM"]-offset)<=eps
                   for line in lines):
                continue
            point=ix[np.argmin(abs(q[ix]-pos)+abs(depth[ix]-offset))]
            lines.append(dict(axis=axis,positionM=pos,offsetM=offset,bins=bins,
                              interior=bool(min(pos-origin,origin+span-pos)>step),
                              group=int(rows[point,0]),index=int(rows[point,1])))
            # A broad plane is described by depthCoverage, not by thousands
            # of parallel frame elements in the saved project.
            if len(lines)>=12:
                return lines
    return lines


def search_instruction(record):
    labels=["Linke Laibung","Rechte Laibung","Unterkante","Oberkante"]
    actions=[
        "Die linke Laibung schräg von rechts erfassen und ihren Abstand vom Wandanfang messen.",
        "Die rechte Laibung schräg von links erfassen und ihren Abstand vom Wandanfang messen.",
        "Die Unterkante von oben und seitlich erfassen. Brüstung ab Wandfuß unabhängig messen.",
        "Die Oberkante von unten und seitlich erfassen. Sturzhöhe ab Wandfuß unabhängig messen."]
    x,z,w,h=record["rect"]
    aim=[x+w/2,z+h/2]
    side=None
    reasons=record["issues"]
    problem=next((v for v in record["rims"] if v["status"] in ("conflict","planeConflict")),None)
    if problem is None:
        problem=next((v for v in record["rims"] if v["positionM"] is None),None)
    if problem is None:
        problem=next((v for v in record["rims"] if v["uncertaintyM"] is None),None)
    if problem is not None:
        side=problem["side"]
        aim[side//2]=[x,x+w,z,z+h][side]
        if problem["status"]=="conflict":
            aim[side//2]=float(np.median([v["positionM"] for v in problem["sources"]]))
            reason=f'{labels[side]} · Messlagen unterscheiden sich um {problem["spreadM"]*1000:.1f} mm.'
        elif problem["status"]=="planeConflict":
            reason=f'{labels[side]} · Tiefen unterscheiden sich um {problem["depthSpreadM"]*1000:.1f} mm.'
        elif problem["positionM"] is not None:
            reason=f'{labels[side]} · zu wenige benachbarte Messpunkte für den Abtastabstand.'
        else:
            reason=f'{labels[side]} · kein durchgehend belegter Rand.'
        action=actions[side]
        if problem["status"]=="planeConflict":
            action="Flächenzuordnung und Einpassung prüfen. "+action
        if "sampling" in reasons:
            action+=" Auch die angrenzende Wandfläche aufnehmen."
    elif "imageConflict" in reasons:
        reason="Gerade Bildkanten und gemessene Ränder weichen voneinander ab."
        action="Rahmen und Laibung von beiden Seiten getrennt messen. Kameraeinpassung prüfen."
    elif "multipleEdges" in reasons:
        line=next(v for v in record["secondaryEdges"] if v["interior"] or "competingIndex" in v)
        aim[line["axis"]]=line["positionM"]
        reason="Mehrere Kanten auf unterschiedlicher Tiefe."
        action="Zwischenkante von links und rechts aufnehmen. Rahmen und freie Öffnung getrennt messen."
    elif "ambiguous" in reasons:
        reason="Mehrere Umrisse überlagern sich."
        action="Gesamte Öffnungsgruppe mit Zwischenstegen aufnehmen und jede Laibung einzeln messen."
    elif "infill" in reasons:
        reason="Messpunkte in der Wandebene widersprechen der freien Öffnung."
        action="Wand und vermutete Öffnung schräg von beiden Seiten erfassen. Durchgang und Füllung vor Ort prüfen."
    elif "foreground" in reasons:
        sight=max((v["sight"]["foreground"] for v in record["images"] if "foreground" in v["sight"]),
                  key=lambda v:v["points"])
        aim=sight["aimM"]
        reason="Mehrere Bildpunkte liegen vor der Öffnung und können die Sicht verdecken."
        action="Seitlich am Hindernis vorbei fotografieren. Die verdeckte Stelle mit den benachbarten Laibungen erfassen."
    elif "depth" in reasons:
        reason="Versetzte Messpunkte lassen die freie Sicht offen."
        action="Den Bereich aus einem seitlich versetzten Standpunkt mit freier Sicht auf alle vier Ränder erfassen."
    elif "imageOnly" in reasons:
        reason="Bildkontur ohne gesicherten Durchgang."
        action="Beide Laibungen schräg erfassen. Unterkante und Sturz ab Fertigfußboden unabhängig messen."
    else:
        reason="Bisherige Aufnahme und Nachaufnahme belegen keinen gemeinsamen Rand."
        action="Mindestens eine bereits gemessene Laibung zusammen mit der fehlenden Kante aufnehmen."
    return dict(side=side,aimM=aim,reason=reason,action=action)


def opening_record(seed,x,z,depth,rows,surface,groups,eps,step,joint,centers,orientation):
    rims=[compare_rim(i,x,z,depth,rows,surface,seed,groups,step,eps) for i in range(4)]
    a,b,w,h=seed["rect"]
    # A missing position remains null. The rectangle then denotes only the
    # search region used by the existing review workflow.
    l,r,s,t=[v["positionM"] if v["positionM"] is not None else fallback
             for v,fallback in zip(rims,(a,a+w,b,b+h))]
    issues=[]
    if any(v["status"]=="conflict" for v in rims):
        issues.append("conflict")
    if any(v["status"]=="planeConflict" for v in rims):
        issues.append("planeConflict")
    if any(v["positionM"] is None for v in rims):
        issues.append("openRim")
    if any(v["positionM"] is not None and v["uncertaintyM"] is None for v in rims):
        issues.append("sampling")
    if min(r-l,t-s)<=step:
        l,r,s,t=a,a+w,b,b+h
        issues.append("ambiguous")
    support=[v["groups"] for v in rims]
    if joint and not any({groups[k].run=="new" for k in ks}=={True,False} for ks in support):
        issues.append("noCommonRim")
    inner=(x>l+.5*step)&(x<r-.5*step)&(z>s+.5*step)&(z<t-.5*step)
    nearby=(x>=l-2*step)&(x<=r+2*step)&(z>=s-2*step)&(z<=t+2*step)&~inner
    interior_area=max(step**2,(r-l-step)*(t-s-step))
    rim_area=(r-l+4*step)*(t-s+4*step)-interior_area
    cells=np.floor((x-l)/step+1e-8)+(8+int((r-l)/step))*np.floor((z-s)/step+1e-8)
    def coverage(mask):
        return len(np.unique(cells[mask]))

    observations=[]
    images=[]
    infill=occlusion=0.
    for k,source in groups.items():
        local=rows[:,0]==k
        near=local&nearby
        inside=local&inner
        if not (near.any() or inside.any()):
            continue
        face=inside&surface
        behind=inside&~surface
        rim=near&surface
        expected=max(1.,coverage(rim)*interior_area/max(rim_area,step**2))
        area=coverage(face)/expected
        covered=coverage(behind)/expected
        infill=max(infill,area)
        occlusion=max(occlusion,covered)
        selected=rows[near if near.any() else inside,1]
        item=dict(group=k,count=int(near.sum()),index=int(selected[len(selected)//2]),
                  faceCoverage=area,depthCoverage=covered,
                  interior=int(face.sum()),obstructed=int(behind.sum()))
        for name,mask in (("faceIndex",face),("depthIndex",behind)):
            if mask.any():
                item[name]=int(rows[np.flatnonzero(mask)[0],1])
        observations.append(item)
        if source.images:
            off=local&~surface
            sight=source.images.sight(centers[k],rows[off,1],
                                       np.column_stack([x[off],z[off],depth[off]]),(l,r,s,t),step,orientation)
            images.append(dict(group=k,views=source.images.views(rows[rim,1]),
                               contrary=int(face.sum()),insideViews=source.images.views(rows[face,1]),
                               sight=sight))
    if infill>.05 or any(image["contrary"] for image in images):
        issues.append("infill")
    if occlusion>.25:
        issues.append("depth")
    if any(img["sight"].get("foreground",{}).get("points",0)>=3 for img in images):
        issues.append("foreground")
    offsets=[]
    for side,(q,along,border,start,length) in enumerate((
            (x,z,l,s,t-s),(x,z,r,s,t-s),(z,x,s,l,r-l),(z,x,t,l,r-l))):
        if rims[side]["positionM"] is not None:
            continue
        mask=~surface&(abs(q-border)<step)&(along>start)&(along<start+length)
        if not mask.any():
            continue
        for sign in (-1,1):
            ix=np.flatnonzero(mask&(sign*depth>eps))
            if len(ix)<6:
                continue
            shift=float(np.median(depth[ix]))
            ix=ix[abs(depth[ix]-shift)<=eps]
            bins=len(np.unique(np.floor((along[ix]-start)*10/length)))
            if bins>=6:
                p=ix[np.argmin(abs(depth[ix]-shift))]
                offsets.append(dict(side=side,offsetM=shift,bins=bins,count=len(ix),
                                    group=int(rows[p,0]),index=int(rows[p,1])))
    traces=[]
    if occlusion<=.25:
        for axis,(q,along,origin,start,span,length) in enumerate((
                (x,z,l,s,r-l,t-s),(z,x,s,l,t-s,r-l))):
            traces.extend(secondary_lines(q,along,depth,rows,inner&~surface,
                                          axis,origin,start,span,length,step,eps))
    if any(line["interior"] for line in traces):
        issues.append("multipleEdges")
    return dict(rect=[l,s,r-l,t-s],support=[v["coverage"] for v in rims],
                scatterM=[max((a["scatterM"] for a in v["sources"]),default=None) for v in rims],
                displacedRims=offsets,secondaryEdges=traces,
                depthCoverage=occlusion,faceCoverage=infill,obstructed=int((inner&~surface).sum()),
                interior=int((inner&surface).sum()),observations=observations,images=images,
                rimGroups=support,rims=rims,issues=issues)


def resolve_openings(records,stats,eps):
    # A trace continuing at a separate, unsupported opening is competing
    # evidence even when its offset from the first jamb is small.
    unsupported=[]
    for gap in records:
        for line in gap["secondaryEdges"]:
            axis=line["axis"]
            low=gap["rect"][axis]
            high=low+gap["rect"][axis+2]
            side=2*axis+int(line["positionM"]>(low+high)/2)
            if gap["rims"][side]["positionM"] is None:
                unsupported.append((line,gap["rect"]))
    for i,gap in enumerate(records):
        for line in gap["secondaryEdges"]:
            k=1-line["axis"]
            start=gap["rect"][k]
            end=start+gap["rect"][k+2]
            for other,rect in unsupported:
                if (line["axis"]==other["axis"] and (rect[k]>end or rect[k]+rect[k+2]<start)
                        and abs(other["positionM"]-line["positionM"])<=eps
                        and abs(other["offsetM"]-line["offsetM"])<=eps):
                    line.update(competingIndex=other["index"],competingGroup=other["group"])
                    if "multipleEdges" not in gap["issues"]:
                        gap["issues"].append("multipleEdges")
                    break
        for other in records[:i]:
            a,b=gap["rect"],other["rect"]
            if all(min(a[j]+a[j+2],b[j]+b[j+2])-max(a[j],b[j])>1.e-8 for j in (0,1)):
                for entry in (gap,other):
                    if "ambiguous" not in entry["issues"]:
                        entry["issues"].append("ambiguous")
    for gap in records:
        # Geometrical cues only. A floor-reaching gap never proves a door
        # and a visible parapet does not prove a window or a clear opening.
        l,s,w,h=gap["rect"]
        rims=gap["rims"]
        valid=[v["positionM"] is not None and v["uncertaintyM"] is not None for v in rims]
        clear=not set(gap["issues"]).difference({"openRim","sampling"})
        if clear and valid[0] and valid[1] and valid[3]:
            if valid[2] and s>eps+rims[2]["uncertaintyM"]:
                gap["typeHint"]="raised"
            elif not valid[2] and s<=eps:
                gap["typeHint"]="floor"
        if gap["issues"]:
            gap["retake"]=search_instruction(gap)
            if gap.get("typeHint")=="floor":
                gap["retake"]["action"]="Wandfuß, Schwelle und Fertigboden seitlich aufnehmen. Durchgang und Bodenbezug unabhängig messen."
            gap["openSides"]=[r["side"] for r in gap["rims"] if r["uncertaintyM"] is None]
            for line in gap["secondaryEdges"]:
                if line["interior"] or "competingIndex" in line:
                    gap["openSides"].extend([2*line["axis"],2*line["axis"]+1])
            if any(reason in gap["issues"] for reason in ("infill","depth","ambiguous","planeConflict",
                                                         "noCommonRim","foreground","imageOnly","imageConflict")):
                gap["openSides"]=list(range(4))
            gap["openSides"]=sorted(set(gap["openSides"]))
            stats["unresolved"].append(gap)
        else:
            stats["edges"].append(gap)


def inspect_face(coords,refs,geom,eps,stats,sources,joint=False,normal=None,slab=False):
    """Use one measured face frame for all stations and all camera models."""
    x,z,depth=coords.T
    width,height=geom[4:6]
    surface=abs(depth)<=eps+1.e-9
    groups={int(k):sources[int(k)] for k in np.unique(refs[:,0])}
    step=max(.04,eps*2,width/900,height/900)
    stats["edges"]=[]
    stats["unresolved"]=[]
    summary=[]
    centers={}
    axes=face_axes(geom,normal)
    orientation=np.cross(axes[:,0],axes[:,2])[2]
    for k,source in groups.items():
        use=refs[:,0]==k
        on=use&surface
        info=source.describe(k)
        info.update(points=int(on.sum()),context=int((use&~surface).sum()))
        if source.images and not slab:
            world=transform(source.images.centers,np.asarray(source.report["matrix"]))
            centers[k]=(world-geom[:3])@axes
        if on.any():
            idx=refs[on,1]
            info.update(index=int(idx[0]),offsetM=float(np.median(depth[on])),
                        residual95M=float(np.percentile(abs(depth[on]),95)))
            if source.images:
                info.update(medianAngleDeg=float(np.median(source.images.angle[idx])))
                stats.setdefault("images",[]).append(dict(group=k,views=source.images.views(idx)))
            if source.group.get("planes"):
                info["planes"]=[]
                ordered=np.sort(idx)
                for span in source.group["planes"]:
                    lo,hi=np.searchsorted(ordered,[span["first"],span["end"]])
                    if hi>lo:
                        info["planes"].append(dict(source=span["source"],file=source.files.get(span["source"]),
                                                   points=int(hi-lo),
                                                   index=int(ordered[lo]),fileIndex=int(ordered[lo]-span["first"])))
        summary.append(info)
    stats["fusion"]=dict(sources=summary,toleranceM=eps,rasterM=step,
                         depthWindowM=4*step,version=1)
    occupied=np.unique(np.floor(x[surface]/step+1.e-8)+
                       np.floor(z[surface]/step+1.e-8)*(1+int(width/step+1.e-8)))
    stats["sparse"]=bool(len(occupied)*step**2/(width*height)<.12)
    if slab:
        return []
    ends=[]
    for sign,level in ((1,0.),(-1,height)):
        band=surface&((z-level)*sign<=eps+1.e-9)
        positions=np.flatnonzero(band)
        end=dict(count=len(positions),bins=int(len(np.unique(np.floor(10*x[band]/width).clip(0,9)))))
        if len(positions):
            ix=positions[np.argmin(sign*z[positions])]
            end.update(stationM=float(x[ix]),heightM=float(z[ix]),group=int(refs[ix,0]),index=int(refs[ix,1]))
        ends.append(end)
    stats["verticalEnds"]=ends
    if stats["sparse"]:
        stats["fusion"]["retake"]="Zu wenige verteilte Messpunkte. Wand mit seitlichem Versatz und sichtbaren Rändern erneut erfassen."
    seeds=opening_seeds(x,z,refs,surface,width,height,eps,groups)
    views={v["group"]:v["views"] for v in stats.get("images",[]) if v["group"] in groups}
    image_seeds(seeds,groups,views,geom,axes,eps,x,z,surface,step)
    records=[]
    # Restrict all strip and depth diagnostics to a local window, including
    # displaced rims seen only in an individual station.
    if seeds:
        order=np.argsort(x)
        sorted_x=x[order]
    for seed in seeds:
        boxes=np.array([seed["rect"],*seed["hints"].values()])
        left,bottom=boxes[:,:2].min(0)-3*step-1.e-8
        right,top=(boxes[:,:2]+boxes[:,2:]).max(0)+3*step+1.e-8
        idx=order[np.searchsorted(sorted_x,left):np.searchsorted(sorted_x,right,side="right")]
        idx=idx[(z[idx]>=bottom)&(z[idx]<=top)]
        selected={int(k):groups[int(k)] for k in np.unique(refs[idx,0])}
        record=opening_record(seed,x[idx],z[idx],depth[idx],refs[idx],surface[idx],selected,eps,step,joint,centers,orientation)
        attach_contours(record,seed,eps)
        records.append(record)
    resolve_openings(records,stats,eps)
    return [edge["rect"] for edge in stats["edges"]]


def face_axes(geom,normal):
    a=np.deg2rad(geom[3])
    axis=np.array([np.cos(a),np.sin(a),0.])
    if normal is None:
        normal=np.array([-axis[1],axis[0],0.])
    up=np.cross(normal,axis)
    if up[2]<0:
        up*=-1
    return np.column_stack([axis,up,normal])


def face_window(points,geom,eps,normal=None):
    """Project into the chosen plane, retaining nearby depth evidence."""
    w,h=geom[4:6]
    local=(points-geom[:3])@face_axes(geom,normal)
    u,v,d=local.T
    window=4*max(.04,eps*2,w/900,h/900)
    keep=(u>=-1.e-8)&(u<=w+1.e-8)&(v>=-1.e-8)&(v<=h+1.e-8)&(abs(d)<=window)
    return local[keep],keep


def fuse_surfaces(items,points,refs,sources,eps):
    """Re-use the cropped, registered cloud. Never reopen an uncropped image model."""
    tree=cKDTree(points[:,:2]) if len(items)>2 else None
    for item in items:
        geom=item["geom"]
        w,h=geom[4:6]
        slab=item["kind"]=="Decke"
        normal=item["evidence"][0].get("normal",[0.,0.,1.] if slab else None)
        if tree is None:
            local,keep=face_window(points,geom,eps,normal)
            rows=refs[keep]
        else:
            axes=face_axes(geom,normal)
            center=np.asarray(geom[:2])+axes[:2,:2]@[w*.5,h*.5]
            window=4*max(.04,eps*2,w/900,h/900)
            radius=w*.5+h*.5*np.linalg.norm(axes[:2,1])+window
            near=tree.query_ball_point(center,radius+1.e-8)
            local,keep=face_window(points[near],geom,eps,normal)
            rows=refs[np.asarray(near,dtype=np.intp)[keep]]
        on=abs(local[:,2])<=eps+1.e-9
        known={e["group"] for e in item["evidence"]}
        for k in np.unique(rows[on,0]):
            if k not in known:
                ids=rows[on&(rows[:,0]==k),1]
                item["evidence"].append(dict(group=int(k),count=len(ids),indices=ids[:32].tolist()))
        item["holes"]=inspect_face(local,rows,geom,eps,item["quality"],sources,normal=normal,slab=slab)


def joint(job):
    """Re-observe an explicit wall in its own frame, without changing its perimeter."""
    geom=job["geom"]
    w,h=geom[4:6]
    eps=job["resolution"]
    require(len(geom)==7 and np.isfinite(geom).all() and .001<=eps<=.15 and min(w,h)>.35,
            "Wand und Ebenentoleranz prüfen")
    blocks=job["blocks"]
    runs=[b["run"] for b in blocks]
    require(job["base"]!="new" and job["base"] in runs and "new" in runs and len(set(runs))==len(runs),
            "Bisherige Messung und Nachaufnahme müssen eindeutig zugeordnet sein")
    sources={}
    samples=[]
    refs=[]
    evidence=[]
    claimed=set()
    # Resolve duplicate captures in favour of the base even if a caller
    # supplies the blocks in a different order.
    for block in sorted(blocks,key=lambda b:(b["run"]=="new",b["run"]!=job["base"])):
        require(len(block["groups"])==len(block["registration"]),
                "Einpassung und Aufnahmegruppen passen nicht zusammen")
        metadata=capture_metadata(block.get("files",[]))
        count=0
        for n,(g,r) in enumerate(zip(block["groups"],block["registration"])):
            check_fixed_group(g,block.get("files",[]))
            matrix=np.asarray(r["matrix"],dtype=float)
            require(matrix.shape==(4,4) and np.isfinite(matrix).all() and
                    np.isfinite(r["maximum"]) and 0<=r["maximum"]<=r.get("limitM",np.inf),
                    "Einpassung der Messung prüfen. Kontrollgrenze überschritten oder Bezug fehlt.")
            rot=matrix[:3,:3]
            scale=np.linalg.norm(rot[:,0])
            require(scale>0 and np.linalg.det(rot)>0 and np.allclose(matrix[3],[0,0,0,1]) and
                    np.allclose((rot/scale).T@(rot/scale),np.eye(3),atol=1.e-7) and
                    (not g["metric"] or abs(scale-1.)<1.e-7) and
                    ("scale" not in r or np.isclose(scale,r["scale"],rtol=1.e-7)),
                    "Maßstab und Achsen der gespeicherten Einpassung prüfen")
            original=read_cloud(g["key"])
            source=Source(g,r,n,claimed,original,metadata,block["run"])
            if source.mask is not None and not source.mask.any():
                continue
            points=transform(original,matrix)
            q,keep=face_window(points,geom,eps)
            ids=np.flatnonzero(keep)
            if source.mask is not None:
                fresh=source.mask[ids]
                q,ids=q[fresh],ids[fresh]
            if block.get("bounds"):
                low,high=np.asarray(block["bounds"])
                require(np.all(high>low),"Bereichsgrenzen prüfen")
                within=np.all((points[ids]>=low)&(points[ids]<=high),axis=1)
                q,ids=q[within],ids[within]
            if not len(ids):
                continue
            on=abs(q[:,2])<=eps+1.e-9
            k=len(sources)
            sources[k]=source
            samples.append(q)
            refs.append(np.column_stack([np.full(len(ids),k),ids]))
            count+=int(on.sum())
            evidence.append(dict(run=block["run"],group=n,jointGroup=k,key=g["key"],
                                 count=int(on.sum()),indices=ids[on][:32].tolist(),
                                 context=int((~on).sum()),
                                 offsetM=float(np.median(q[on,2])) if on.any() else None))
        if block["run"] in ("new",job["base"]):
            require(count>=3,"Zu wenige eigenständige Punkte an der Wand. Zuordnung, Einpassung und neue Blickwinkel prüfen.")
    q=np.concatenate(samples)
    rows=np.concatenate(refs)
    on=abs(q[:,2])<=eps+1.e-9
    require(on.sum()>=30,"Zu wenig gemeinsame Flächenbelege")
    cells=np.floor(q[on,:2]/max(.001,eps/2)+1.e-8)
    require(len(np.unique(cells,axis=0))>=30,"Zu wenig verteilte Messpunkte")
    analysis=face_extent(q[on,0],q[on,1],eps)
    require(analysis,"Keine zusammenhängende Wandfläche im Messbereich")
    _,_,quality=analysis
    quality["joint"]=True
    quality["frame"]=geom
    quality["controlMaxM"]=max(source.report["maximum"] for source in sources.values())
    holes=inspect_face(q,rows,geom,eps,quality,sources,joint=True)
    return dict(kind="Wand",geom=[*geom[:6],0.],quality=quality,holes=holes,
                error=float(np.percentile(abs(q[on,2]),95)),evidence=evidence)
