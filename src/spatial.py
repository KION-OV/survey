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


def ingest(job):
    files, groups, views, last = [], [], {}, None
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
            if ext in (".xyz",".e57",".pcd",".las"):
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
            elif ext in (".jpg",".jpeg",".mp4"):
                rec["observations"] = []
                last = None
                for im, meta in frames(p):
                    if ext==".mp4":
                        start,end=job.get("window",[0,0])
                        require(start>=0 and (end==0 or end>start),"Videozeitraum prüfen")
                        if end and meta["seconds"]>end:
                            break
                        if meta["seconds"]<start:
                            continue
                    rec["observations"].append(meta)
                    h,w = im.shape
                    scale = min(1.,2000/max(h,w))
                    im = cv.resize(im,None,fx=scale,fy=scale,interpolation=cv.INTER_AREA)
                    meta["scale"] = scale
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
                require(any(m.get("view") for m in rec["observations"]) or ext!=".mp4","Video ohne scharfes Bild")
            else:
                raise ValueError(f"{p.name} · JPEG, MP4, E57, PCD, LAS oder XYZ wählen")
            require(digest(p)==sha,"Quelle wurde während der Auswertung verändert")
        if projected:
            world=np.concatenate(projected)
            groups.append(dict(planes=spans,key=store_cloud(world),metric=True,
                               size=len(world),sample=sample(world)))
        if any("observations" in r for r in files):
            require(len(views)>=3,"Mindestens drei scharfe, versetzte Aufnahmen erforderlich")
            exe=os.environ.get("SURVEY_SFM_PYTHON",str(Path(sys.executable).parents[2]/"venv"/"Scripts"/"python.exe"))
            task=subprocess.run([exe,"-I","-c",SFM,str(root)],stdout=subprocess.DEVNULL,
                                stderr=subprocess.PIPE,timeout=3600)
            require(task.returncode==0,task.stderr.decode(errors="replace")[-700:] or "Bildabgleich fehlgeschlagen")
            for model in json.loads((root/"summary.json").read_text()):
                k=model["index"]
                points=np.load(root/f"{k}.npy")
                tracks=np.load(root/f"{k}-tracks.npy")
                for c in model["cameras"].values():
                    c["sha"]=views[c["view"]]
                groups.append(dict(**model,key=store_cloud(points), tracks=store_cloud_raw(tracks),
                                   metric=False,size=len(points),sample=sample(points)))
        require(groups,"Keine nutzbaren Aufnahmen")
        return dict(groups=groups,files=files)


def store_cloud_raw(tracks):
    # Four columns encoded as triples, padded before storing.
    flat=tracks.flatten()
    return store_cloud(np.pad(flat,(0,(-len(flat))%3)).reshape(-1,3))


def observe(job):
    group=job["group"]
    xyz=read_cloud(group["key"])[job["point"]]
    result=dict(original=xyz.tolist(),index=job["point"],source=group.get("source"))
    for span in group.get("planes",[]):
        if span["first"]<=job["point"]<span["end"]:
            result["source"]=span["source"]
            result["fileIndex"]=job["point"]-span["first"]
    if "tracks" in group:
        flat=read_cloud(group["tracks"]).ravel()
        tracks=flat[:len(flat)//4*4].reshape(-1,4)
        result["pixels"]=[dict(view=group["cameras"][str(int(cam))]["view"],x=x,y=y)
                          for i,cam,x,y in tracks[tracks[:,0]==job["point"]]]
        if result["pixels"]:
            pixel=result["pixels"][0]
            for rec in job["files"]:
                obs=next((x for x in rec.get("observations",[]) if x.get("view")==pixel["view"]),None)
                if obs is None:
                    continue
                path=next((Path(f) for f in job["paths"] if Path(f).name==rec["file"] and digest(f)==rec["sha"]),None)
                require(path,"Quelle fehlt oder hat sich geändert")
                for im,meta in frames(path):
                    if meta.get("pts")!=obs.get("pts"):
                        continue
                    ratio=min(1.,640/im.shape[1])
                    small=cv.resize(im,None,fx=ratio,fy=ratio,interpolation=cv.INTER_AREA)
                    rgb=cv.cvtColor(small,cv.COLOR_GRAY2BGR)
                    xy=tuple(round(pixel[k]*ratio/obs["scale"]) for k in ("x","y"))
                    cv.circle(rgb,xy,8,(20,200,255),2)
                    result["image"]=cv.imencode(".jpg",rgb)[1].tobytes().hex()
                    result["file"]=path.name
                    result["seconds"]=meta.get("seconds")
                    break
                break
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


def register(job):
    require(0<job["limit"] and .001<=job["resolution"]<=.15,"Grenzwerte prüfen")
    distances=job.get("distances",[])
    stations=job["groups"]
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
    fit_sources={(stations[f["group"]]["key"],f["index"]) for f in all_fit}
    for line in distances:
        require(all((stations[line["group"]]["key"],ix) not in fit_sources for ix in line["indices"]),
                "Für eine unabhängige Kontrollstrecke zwei Punkte außerhalb der Einpassung wählen")
    for r in job["refs"]:
        if r["check"]:
            require((stations[r["group"]]["key"],r["index"]) not in fit_sources,
                    "Kontrollpunkt ist bereits ein Passpunkt der Aufnahme")
            require(not any(np.linalg.norm(np.subtract(r["target"],f["target"]))<1e-6 or
                            (r.get("label") and r["label"].strip().casefold()==f.get("label","").strip().casefold())
                            for f in all_fit),"Kontrolle wurde auch als Passpunkt verwendet")
    clouds, ids, reports=[],[],[]
    for number,group in enumerate(job["groups"]):
        points=read_cloud(group["key"])
        refs=[r for r in job["refs"] if r["group"]==number]
        fit=[r for r in refs if not r["check"]]
        check=[r for r in refs if r["check"]]
        require(len(fit)>=3 and check, f"Gruppe {number+1} · drei Passpunkte und unabhängigen Kontrollpunkt wählen")
        require(len(set(r["index"] for r in refs))==len(refs) and
                len(set(tuple(r["target"]) for r in refs))==len(refs),"Kontrollpunkte und Passpunkte müssen verschieden sein")
        require(all(0<=r["index"]<len(points) for r in refs),"Punktnummer prüfen")
        labels=[r["label"].strip().casefold() for r in refs]
        require(all(labels) and len(set(labels))==len(refs),"Jeden Punkt der Station eindeutig benennen")
        src=points[[r["index"] for r in fit]]
        dst=np.array([r["target"] for r in fit])
        spread=np.linalg.svd(dst-dst.mean(0),compute_uv=False)
        require(spread[1] > max(2*job["limit"],spread[0]*.01),
                "Passpunkte stärker verteilen. Ihre Querstreuung reicht für die geforderte Genauigkeit nicht.")
        independent=[r for r in distances if r["group"]==number]
        for ix in [r["index"] for r in check]+[ix for line in independent for ix in line["indices"]]:
            require(np.min(np.linalg.norm(src-points[ix],axis=1))>1.e-9,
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
            if good.sum()>=3:
                mat=similarity(src[good],dst[good],group["metric"])
        aligned=transform(points,mat)
        errors=[]
        for r in refs:
            delta=aligned[r["index"]]-r["target"]
            errors.append(dict(**r,source=points[r["index"]].tolist(),alignedM=aligned[r["index"]].tolist(),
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
        overlap=None
        if clouds:
            tree=cKDTree(np.concatenate(clouds))
            dist=tree.query(aligned[::max(1,len(aligned)//5000)])[0]
            overlap=float(np.mean(dist<max(.05,job["limit"])))
        reports.append(dict(matrix=mat.tolist(),scale=float(np.linalg.norm(mat[:3,0])),
                            overlap=overlap,errors=errors,checkMax=holdout,fitMax=fitting,spreadM=spread.tolist(),
                            fitSummary=summary(False),checkSummary=summary(True),distances=lines,
                            limitM=job["limit"],distanceMaxM=line_max if lines else None,
                            median=float(np.median([e["residual"] for e in errors])),
                            p95=float(np.percentile([e["residual"] for e in errors],95)) if len(errors)>=20 else None,
                            maximum=max(fitting,holdout,line_max)))
        clouds.append(aligned)
        ids.append(np.column_stack([np.full(len(points),number),np.arange(len(points))]))
    points=np.concatenate(clouds)
    indices=np.concatenate(ids)
    if job.get("bounds"):
        low,high=np.asarray(job["bounds"])
        require(np.all(high>low),"Bereichsgrenzen prüfen")
        keep=np.all((points>=low)&(points<=high),axis=1)
        require(keep.sum()>=30,"Zu wenige Punkte im gewählten Bereich")
        points,indices=points[keep],indices[keep]
    passed=all(r["maximum"]<=job["limit"] for r in reports)
    candidates=[]
    if passed:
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
            use=np.isin(indices[:,0],scans)
            candidates.extend(segment(points[use],indices[use],job["resolution"]))
        if any(not g["metric"] for g in job["groups"]):
            use=np.isin(indices[:,0],[k for k,g in enumerate(job["groups"]) if not g["metric"]])
            image_planes=segment(points[use],indices[use],job["resolution"])
            for obj in image_planes:
                if not any(same_face(obj,other,job["resolution"]) for other in candidates):
                    candidates.append(obj)
        annotate_visibility(candidates,job["groups"],reports)
        for obj in candidates:
            obj["quality"]["controlMaxM"]=max(r["checkMax"] for r in reports)
            obj["quality"]["alternatives"]=[j for j,other in enumerate(candidates)
                if obj is not other and same_face(obj,other,job["resolution"])]
    return dict(registration=reports,passed=passed,items=candidates,preview=sample(points,3500))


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
    return (abs(offset)<2*eps and overlap(w,W,d,d+W*np.cos(diff)) and overlap(h,H,Z-z,Z-z+H))


def gaps(x,z,width,height,eps):
    # A missing patch is only a request for evidence, never an approved opening.
    step=max(.04,eps*2,width/900,height/900)
    nx,nz=int(width/step)+1,int(height/step)+1
    grid=np.zeros((nz,nx),np.uint8)
    grid[(z/step).astype(int),(x/step).astype(int)]=1
    if grid.mean()<.12:
        return []
    mask=1-cv.morphologyEx(grid,cv.MORPH_CLOSE,np.ones((3,3),np.uint8))
    _,_,stats,_=cv.connectedComponentsWithStats(mask)
    holes=[]
    for i,j,w,h,area in stats[1:]:
        if i>0 and i+w<nx and j+h<nz and min(w,h)*step>.25 and area>.72*w*h:
            holes.append([i*step,j*step,w*step,h*step])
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
    analysis=inspect_face(x,z,residual,refs,eps,slab)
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


def segment(points,refs,eps):
    require(.001<=eps<=.15,"Ebenentoleranz zwischen 1 und 150 mm wählen")
    rng=np.random.default_rng(42)
    items=[]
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
            analysis=inspect_face(u[part],v[part],residual,rows,eps,slab)
            if not analysis:
                continue
            (left,bottom,w,h),holes,quality=analysis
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


def spatial(job):
    return {"joint":joint,"check_model":check_model,"capture":ingest,"fit":register,"observe":observe,"ifc":export_model}[job["action"]](job)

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


def inspect_face(x,z,depth,refs,eps,slab=False):
    """Measure facade support independently of the raster used to seed openings."""
    (x0,x1),xe=supported_interval(x,z,eps)
    (z0,z1),ze=supported_interval(z,x,eps)
    # A sloping ground line or roof can reach its extreme at a single corner.
    # Preserve the measured vertical envelope and report the strip discrepancy.
    if not slab:
        z0,z1=ze["raw"]
    if min(x1-x0,z1-z0)<.35:
        return None
    width,height=x1-x0,z1-z0
    x=x-x0
    z=z-z0
    inside=(x>=0)&(x<=width)&(z>=0)&(z<=height)
    holes=[]
    visible=[]
    doubtful=[]
    stats=dict(x=xe,z=ze,unresolved=doubtful,edges=visible)
    if slab or not inside.any():
        return (x0,z0,width,height),holes,stats
    # Compare each rim in strips along its length. The median resists single returns
    # from hardware, vegetation and other foreground objects.
    signed=depth-np.median(depth)
    normal=np.abs(signed)
    limit=max(eps,2.5*np.median(normal))
    surface=inside&(normal<=limit)
    step=max(.04,eps*2,width/900,height/900)
    sparse=not surface.any()
    if not sparse:
        occupied=np.unique(np.floor(x[surface]/step)+np.floor(z[surface]/step)*(1+int(width/step)))
        sparse=len(occupied)*step**2/(width*height)<.12
    stats["sparse"]=bool(sparse)
    # Endpoints describe observed bounds only. Even a well sampled edge may
    # terminate at the crop boundary rather than at the physical roof line.
    ends=[]
    for sign,level in ((1,0.),(-1,height)):
        band=surface&((z-level)*sign<=eps)
        positions=np.flatnonzero(band)
        end=dict(count=len(positions),bins=int(len(np.unique(np.floor(10*x[band]/width).clip(0,9)))))
        if len(positions):
            ix=positions[np.argmin(sign*z[positions])]
            end.update(stationM=float(x[ix]),heightM=float(z[ix]),group=int(refs[ix,0]),index=int(refs[ix,1]))
        ends.append(end)
    stats["verticalEnds"]=ends
    if sparse:
        return (x0,z0,width,height),holes,stats
    for rect in gaps(x[inside],z[inside],width,height,eps):
        a,b,w,h=rect
        def rim(q,t,border,start,length,sign):
            delta=(q-border)*sign
            ok=surface&(delta>=-step*.35)&(delta<=step*1.7)&(t>start)&(t<start+length)
            bins=((t[ok]-start)*10/length).astype(int)
            vals=np.full(10,np.inf)
            np.minimum.at(vals,bins,delta[ok])
            found=vals[np.isfinite(vals)]
            if not len(found):
                return border,0.,None
            median=np.median(found)
            return float(border+sign*median),len(found)/10,float(np.median(abs(found-median)))
        edges=[rim(x,z,a,b,h,-1),rim(x,z,a+w,b,h,1),
               rim(z,x,b,a,w,-1),rim(z,x,b+h,a,w,1)]
        (l,r,s,t),support,spread=zip(*edges)
        opening=[l,s,r-l,t-s]
        inner=(x>l+step*.5)&(x<r-step*.5)&(z>s+step*.5)&(z<t-step*.5)
        obstructed=int(np.sum(inner&~surface))
        filled=int(np.sum(inner&surface))
        nearby=(x>=l-2*step)&(x<=r+2*step)&(z>=s-2*step)&(z<=t+2*step)&~inner
        observations=[]
        for group in np.unique(refs[nearby,0]):
            rows=refs[(refs[:,0]==group)&nearby,1]
            observations.append(dict(group=int(group),count=len(rows),index=int(rows[len(rows)//2])))
        # A few isolated returns or a narrow reveal do not occlude the whole aperture.
        # Estimate support relative to the measured density on the surrounding face.
        def coverage(mask):
            ix=np.floor((x[mask]-l)/step)
            iz=np.floor((z[mask]-s)/step)
            return len(np.unique(ix+(2+int(width/step))*iz))
        interior_area=max(step**2,(r-l-step)*(t-s-step))
        rim_area=(r-l+4*step)*(t-s+4*step)-interior_area
        density=coverage(nearby&surface)/max(rim_area,step**2)
        expected=max(1.,density*interior_area)
        occlusion=coverage(inner&~surface)/expected
        infill=coverage(inner&surface)/expected
        # Test missing rims separately. A coherent return at another depth
        # can explain an apparent edge but cannot supply a sill measurement.
        offsets=[]
        for side,(q,along,border,start,length) in enumerate((
                (x,z,l,s,t-s),(x,z,r,s,t-s),(z,x,s,l,r-l),(z,x,t,l,r-l))):
            if support[side]>=.6 or length<=0:
                continue
            mask=inside&~surface&(abs(q-border)<step)&(along>start)&(along<start+length)
            if not mask.any():
                continue
            shift=float(np.median(signed[mask]))
            rows=np.flatnonzero(mask&(abs(signed-shift)<=eps))
            bins=len(np.unique(np.floor((along[rows]-start)*10/length)))
            if bins>=6 and abs(shift)>limit:
                ix=rows[np.argmin(abs(signed[rows]-shift))]
                offsets.append(dict(side=side,offsetM=shift,bins=bins,count=len(rows),
                                    group=int(refs[ix,0]),index=int(refs[ix,1])))
        # A thin, continuous secondary edge can occupy little area yet
        # contradict the clear width. Check repeatability in both directions.
        traces=[]
        for axis,(q,along,origin,start,span,length) in enumerate((
                (x,z,l,s,r-l,t-s),(z,x,s,l,t-s,r-l))):
            if min(span,length)<=2*step:
                continue
            mid=inner&~surface&(along>start+step)&(along<start+length-step)
            indexes=np.flatnonzero(mid)
            if len(indexes)<6:
                continue
            # The outermost half cell is already excluded by the interior mask.
            # Group returns in lateral and depth space before counting strips.
            for direction in (1,-1):
                rows=indexes[direction*signed[indexes]>limit]
                if len(rows)<6:
                    continue
                pos=np.median(q[rows])
                shift=np.median(signed[rows])
                rows=rows[(abs(q[rows]-pos)<=eps/2)&(abs(signed[rows]-shift)<=eps/2)]
                bins=len(np.unique(np.floor((along[rows]-start)*10/length)))
                if bins>=6:
                    ix=rows[len(rows)//2]
                    traces.append(dict(axis=axis,positionM=float(pos),offsetM=float(shift),bins=bins,
                                       interior=bool(min(pos-origin,origin+span-pos)>step),
                                       group=int(refs[ix,0]),index=int(refs[ix,1])))
        record=dict(rect=opening,support=support,scatterM=spread,obstructed=obstructed,
                    displacedRims=offsets,secondaryEdges=traces,
                    depthCoverage=occlusion,faceCoverage=infill,
                    interior=filled,observations=observations)
        if any(line["interior"] for line in traces) or b==0 or min(support)<.6 or occlusion>.25 or infill>.05 or any(v is None or v>eps for v in spread):
            doubtful.append(record)
        else:
            visible.append(record)
    # Returns within a raster cell of a rim can be the frame itself. Flag
    # only a competing line that continues at a separate, unsupported jamb
    # or sill at the same depth. Do not cascade newly raised conflicts.
    unsupported=[]
    for gap in doubtful:
        for line in gap["secondaryEdges"]:
            axis=line["axis"]
            low=gap["rect"][axis]
            high=low+gap["rect"][axis+2]
            side=2*axis+int(line["positionM"]>(low+high)/2)
            if gap["support"][side]<.6:
                unsupported.append((line,gap["rect"]))
    for gap in visible[:]:
        for line in gap["secondaryEdges"]:
            k=1-line["axis"]
            start=gap["rect"][k]
            end=start+gap["rect"][k+2]
            for other,rect in unsupported:
                if (line["axis"]==other["axis"] and (rect[k]>end or rect[k]+rect[k+2]<start)
                        and abs(other["positionM"]-line["positionM"])<=eps
                        and abs(other["offsetM"]-line["offsetM"])<=eps):
                    line["competingIndex"]=other["index"]
                    line["competingGroup"]=other["group"]
                    break
        if any("competingIndex" in line for line in gap["secondaryEdges"]):
            visible.remove(gap)
            doubtful.append(gap)
    holes=[gap["rect"] for gap in visible]
    return (x0,z0,width,height),holes,stats


def annotate_visibility(items,groups,reports):
    """Only claim image support for reconstructed observations at measured edges."""
    for k,group in enumerate(groups):
        if not group.get("tracks"):
            continue
        tracks=read_cloud(group["tracks"]).ravel()
        tracks=tracks[:len(tracks)//4*4].reshape(-1,4)
        matrix=np.array(reports[k]["matrix"])
        points=transform(read_cloud(group["key"]),matrix)
        for obj in items:
            if obj["kind"]!="Wand":
                continue
            x,y,z,angle,w,h,_=obj["geom"]
            axis=np.array([np.cos(np.radians(angle)),np.sin(np.radians(angle))])
            rel=points[:,:2]-[x,y]
            u=rel@axis
            v=points[:,2]-z
            distance=rel@np.array([-axis[1],axis[0]])
            band=max(.02,reports[k]["maximum"])
            on=(abs(distance)<band)&(u>=0)&(u<=w)&(v>=0)&(v<=h)
            if not on.any():
                continue
            def views(mask):
                subset=tracks[mask[tracks[:,0].astype(int)]]
                ids,counts=np.unique(subset[:,1],return_counts=True)
                return [dict(view=group["cameras"][str(int(ids[i]))]["view"],observations=int(counts[i]))
                        for i in np.argsort(-counts)[:8]]
            obj["quality"].setdefault("images",[]).append(dict(group=k,views=views(on)))
            for edge in obj["quality"]["edges"]+obj["quality"]["unresolved"]:
                l,b,a,r=edge["rect"]
                near=(u>=l-band)&(u<=l+a+band)&(v>=b-band)&(v<=b+r+band)
                inner=(u>l+band)&(u<l+a-band)&(v>b+band)&(v<b+r-band)
                edge.setdefault("images",[]).append(dict(group=k,views=views(near&~inner&on),
                                                        contrary=int(np.sum(inner&on))))
    for item in items:
        quality=item["quality"]
        kept=[]
        for edge in quality["edges"]:
            if any(view["contrary"] for view in edge.get("images",[])):
                quality["unresolved"].append(edge)
            else:
                kept.append(edge)
        quality["edges"]=kept
        item["holes"]=[edge["rect"] for edge in kept]


def joint(job):
    """Re-observe an explicit wall in its own frame, without changing its perimeter."""
    x,y,z,angle,w,h,_=job["geom"]
    eps=job["resolution"]
    require(.001<=eps<=.15 and min(w,h)>.35,"Wand und Ebenentoleranz prüfen")
    axis=np.array([np.cos(np.radians(angle)),np.sin(np.radians(angle))])
    normal=np.array([-axis[1],axis[0]])
    groups=[]
    reports=[]
    samples=[]
    refs=[]
    evidence=[]
    seen=set()
    used_views=set()
    used_planes=set()
    for block in job["blocks"]:
        # View names are local to each reconstruction. Re-identify observations
        # by source content and presentation timestamp across repeated visits.
        view_ids={o["view"]:(f["sha"],o.get("pts")) for f in block.get("files",[])
                  for o in f.get("observations",[]) if o.get("view")}
        count=0
        for n,(g,r) in enumerate(zip(block["groups"],block["registration"])):
            if g["key"] in seen:
                continue
            seen.add(g["key"])
            points=transform(read_cloud(g["key"]),np.array(r["matrix"]))
            rel=points[:,:2]-[x,y]
            u,v,d=rel@axis,points[:,2]-z,rel@normal
            keep=(u>=-eps)&(u<=w+eps)&(v>=-eps)&(v<=h+eps)&(abs(d)<=eps)
            if block.get("bounds"):
                low,high=block["bounds"]
                keep &= np.all((points>=low)&(points<=high),axis=1)
            if g.get("tracks"):
                cameras={int(k):view_ids.get(c["view"],(c["sha"],None)) for k,c in g["cameras"].items()}
                fresh=[k for k,identity in cameras.items() if identity not in used_views]
                used_views.update(cameras.values())
                tracks=read_cloud(g["tracks"]).ravel()
                tracks=tracks[:len(tracks)//4*4].reshape(-1,4)
                fresh_rows=tracks[np.isin(tracks[:,1],fresh),0].astype(int)
                mask=np.zeros(len(points),dtype=bool)
                mask[fresh_rows]=True
                keep &= mask
            for span in g.get("planes",[]):
                if span["source"] in used_planes:
                    keep[span["first"]:span["end"]]=False
                used_planes.add(span["source"])
            ids=np.flatnonzero(keep)
            if len(ids)<3:
                continue
            k=len(groups)
            groups.append(g)
            reports.append(r)
            samples.append(np.column_stack([u[ids],v[ids],d[ids]]))
            refs.append(np.column_stack([np.full(len(ids),k),ids]))
            count+=len(ids)
            evidence.append(dict(run=block["run"],group=n,jointGroup=k,key=g["key"],
                                 count=len(ids),indices=ids[:32].tolist(),
                                 offsetM=float(np.median(d[ids]))))
        if block["run"] in ("new",job["base"]):
            require(count>=3,"Zu wenige neue oder bisherige Punkte an der Wand. Zuordnung, Seite und Einpassung prüfen.")
    q=np.concatenate(samples)
    rows=np.concatenate(refs)
    require(len(q)>=30,"Zu wenig gemeinsame Flächenbelege")
    # Keep one representative per station and surface cell. Repeated dense
    # returns should not outweigh several distinct stations along a rim.
    grid=np.column_stack([rows[:,0],np.floor(q[:,:2]/max(.001,eps/2))])
    ix=np.unique(grid,axis=0,return_index=True)[1]
    q,rows=q[ix],rows[ix]
    require(len(q)>=30,"Zu wenig verteilte Messpunkte")
    analysis=inspect_face(*q.T,rows,eps)
    require(analysis,"Keine zusammenhängende Wandfläche im Messbereich")
    (l,b,width,height),_,quality=analysis
    base=np.array([x,y])+axis*l
    quality["joint"]=True
    quality["frame"]=job["geom"]
    quality["controlMaxM"]=max(r["maximum"] for r in reports)
    result=dict(kind="Wand",geom=[*base,z+b,angle,width,height,0.],quality=quality,
                error=float(np.percentile(abs(q[:,2]),95)),evidence=evidence)
    annotate_visibility([result],groups,reports)
    for edge in quality["edges"][:]:
        a,c,s,t=edge["rect"]
        u,v=q[:,0]-l,q[:,1]-b
        band=max(2*eps,.04)
        masks=[(abs(u-p)<=band)&(v>c)&(v<c+t) for p in (a,a+s)]
        masks.extend((abs(v-p)<=band)&(u>a)&(u<a+s) for p in (c,c+t))
        support=[np.unique(rows[m,0]).tolist() for m in masks]
        edge["rimGroups"]=support
        # A second station must actually see a rim. A missing sill stays open.
        roles={evidence[k]["run"]=="new" for k in sum(support,[])}
        if not all(support) or len(roles)<2:
            quality["edges"].remove(edge)
            quality["unresolved"].append(edge)
    result["holes"]=[e["rect"] for e in quality["edges"]]
    return result
