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
    clouds, ids, reports=[],[],[]
    for number,group in enumerate(job["groups"]):
        points=read_cloud(group["key"])
        refs=[r for r in job["refs"] if r["group"]==number]
        fit=[r for r in refs if not r["check"]]
        check=[r for r in refs if r["check"]]
        require(len(fit)>=3 and check, f"Gruppe {number+1} · drei Passpunkte und unabhängigen Kontrollpunkt wählen")
        require(len(set(r["index"] for r in refs))==len(refs) and
                len(set(tuple(r["target"]) for r in refs))==len(refs),"Kontrollpunkte und Passpunkte müssen verschieden sein")
        src=points[[r["index"] for r in fit]]
        dst=np.array([r["target"] for r in fit])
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
            errors.append(dict(**r, delta=delta.tolist(),residual=float(np.linalg.norm(delta))))
        overlap=None
        if clouds:
            tree=cKDTree(np.concatenate(clouds))
            dist=tree.query(aligned[::max(1,len(aligned)//5000)])[0]
            overlap=float(np.mean(dist<max(.05,job["limit"])))
        reports.append(dict(matrix=mat.tolist(),scale=float(np.linalg.norm(mat[:3,0])),
                            overlap=overlap,errors=errors,
                            median=float(np.median([e["residual"] for e in errors])),
                            p95=float(np.percentile([e["residual"] for e in errors],95)) if len(errors)>=20 else None,
                            maximum=max(e["residual"] for e in errors)))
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
        if len(job["groups"])==1 and job["groups"][0].get("planes"):
            # Preserve the measured extent of each face at intersecting edges.
            for span in job["groups"][0]["planes"]:
                mask=(indices[:,1]>=span["first"])&(indices[:,1]<span["end"])
                detected=face_candidate(points[mask],indices[mask],job["resolution"],
                                        span,np.array(reports[0]["matrix"]))
                if detected:
                    candidates.append(detected)
        else:
            candidates=segment(points,indices,job["resolution"])
    return dict(registration=reports,passed=passed,items=candidates,preview=sample(points,3500))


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
    origin=base+x.min()*horizontal+z.min()*vertical
    w,h=float(np.ptp(x)),float(np.ptp(z))
    if min(w,h)<.35:
        return None
    holes=[] if slab else gaps(x-x.min(),z-z.min(),w,h,eps)
    residual=np.abs(relative@normal)
    return dict(kind="Decke" if slab else "Wand",geom=[*origin,
                float(np.degrees(np.arctan2(horizontal[1],horizontal[0]))),w,h,0.],
                holes=holes,error=float(np.percentile(residual,95)),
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
            base=center[:2]+left*axis+(bottom*yaxis if slab else 0)
            z=center[2] if slab else bottom
            residual=plane[part,2]-z if slab else xy[part]@yaxis
            evidence=[]
            rows=refs[idx[part]]
            for group in np.unique(rows[:,0]):
                rr=rows[rows[:,0]==group,1]
                evidence.append(dict(group=int(group),count=len(rr),indices=rr[:32].tolist()))
            items.append(dict(kind="Decke" if slab else "Wand",geom=[*base,z,np.degrees(np.arctan2(axis[1],axis[0])),w,h,0.],
                              holes=[] if slab else gaps(u[part]-left,v[part]-bottom,w,h,eps),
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


def spatial(job):
    return {"capture":ingest,"fit":register,"observe":observe,"ifc":export_model}[job["action"]](job)
