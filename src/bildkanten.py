"""Calibrated image edges only locate search regions, never openings.

Executed beside spatial.py in the isolated survey worker. No image data is
read during registration. Line identifiers refer to one checked source view.
"""
import cv2 as cv
import numpy as np
import math


def frame_edges(im):
    """Bound work on large photos and retain original COLMAP pixel centres."""
    scale=min(1.,1000/max(im.shape))
    view=cv.resize(im,None,fx=scale,fy=scale,interpolation=cv.INTER_AREA) if scale<1. else im
    if min(view.shape)<96:
        return []
    smooth=cv.GaussianBlur(view,(7,7),1.2)
    edges=cv.Canny(smooth,80,170,L2gradient=True)
    m=max(35,.12*min(view.shape))
    long=cv.HoughLinesP(edges,1,np.pi/360,max(26,int(m*.52)),minLineLength=m,maxLineGap=6)
    local=cv.createLineSegmentDetector(cv.LSD_REFINE_STD).detect(cv.GaussianBlur(view,(3,3),.6))[0]
    pieces=[v.reshape(-1,4).astype(float) for v in (long,local) if v is not None]
    if not pieces:
        return []
    lines=np.concatenate(pieces)
    lengths=np.linalg.norm(lines[:,:2]-lines[:,2:],axis=1)
    take=np.argsort(-lengths,kind="stable")
    keep=take[lengths[take]>=max(32,.075*min(view.shape))][:48]
    factor=np.array([im.shape[1]/view.shape[1],im.shape[0]/view.shape[0]]*2)
    return np.round((lines[keep]+.5)*factor,2).tolist()


def image_intersection(ref,cameras,views):
    """Intersect observed rays first. Surveyed XYZ and the pass/check role never enter this fit."""
    from scipy.optimize import least_squares
    marks=ref["marks"]
    require(ref.get("index") is None and 3<=len(marks)<=32,
            "Denselben Punkt in drei bis 32 verschiedenen Ansichten markieren.")
    rays=[]
    used=set()
    observations=[]
    for mark in marks:
        name=mark["view"]
        cam=cameras.get(name)
        rec,obs=views.get(name,({},{}))
        key=(mark.get("sha"),mark.get("pts"))
        require(cam and key[0] and key[0]==cam["sha"]==rec.get("sha") and key[1]==obs.get("pts")
                and obs.get("timeBase")==mark.get("timeBase") and key not in used and not obs.get("reason"),
                "Bildmarke doppelt oder einer anderen Aufnahme zugeordnet.")
        used.add(key)
        xy=np.asarray(mark["xy"],dtype=float)
        dims=np.asarray(obs.get("viewSize",[]))
        require(xy.shape==(2,) and dims.shape==(2,) and np.all((0<=xy)&(xy<dims)) and np.max(dims)<=2000,
                "Bildmarke außerhalb der Aufnahme oder Bildgröße fehlt. Aufnahme erneut auswerten.")
        cal=calibration(cam)
        require(cal is not None,"Kamerakalibrierung fehlt oder ist unplausibel.")
        ray,ok=unproject(xy.reshape(1,2),cal)
        require(ok[0],"Bildmarke kann mit dieser Kamera nicht sicher zugeordnet werden.")
        rays.append(ray[0]/np.linalg.norm(ray[0]))
        observations.append((*cal,xy))
    rays=np.array(rays)
    angles=np.degrees(np.arccos(np.clip(abs(rays@rays.T),0,1)))
    # Three observations from one position or a rotating phone are insufficient.
    i,j=np.unravel_index(angles.argmax(),angles.shape)
    angle=float(angles[i,j])
    require(angle>=3. and np.any(np.minimum(angles[i],angles[j])>=1.5),
            "Für den Bildpunkt fehlt ein dritter seitlich versetzter Blick.")
    centers=np.asarray([o[1] for o in observations])
    projection=np.eye(3)-rays[:,:,None]*rays[:,None,:]
    initial=np.linalg.solve(projection.sum(axis=0),np.einsum("ijk,ik->j",projection,centers))
    def residual(point):
        result=[]
        for rot,center,intrinsic,coeffs,pixel in observations:
            q=rot@(point-center)
            require(q[2]>1.e-9,"Bildpunkt liegt hinter der Kamera. Markierungen prüfen.")
            result.extend(camera_pixels(q[:2]/q[2],intrinsic,coeffs)-pixel)
        return np.array(result)
    fit=least_squares(residual,initial,max_nfev=32)
    require(fit.success and np.isfinite(fit.x).all(),"Bildpunkt nicht eindeutig. Markierungen prüfen.")
    errors=np.linalg.norm(residual(fit.x).reshape(-1,2),axis=1)
    # Check angle at the recovered point rather than on the supplied rays alone.
    directions=fit.x-centers
    directions/=np.linalg.norm(directions,axis=1)[:,None]
    actual=np.degrees(np.arccos(np.clip(abs(directions@directions.T),0,1)))
    i,j=np.unravel_index(actual.argmax(),actual.shape)
    angle=float(actual[i,j])
    require(angle>=3. and np.any(np.minimum(actual[i],actual[j])>=1.5),
            "Für den Bildpunkt fehlt ein dritter seitlich versetzter Blick.")
    return fit.x,dict(angleDeg=angle,maxPx=float(errors.max()),errorsPx=errors.tolist(),
                      worstView=marks[int(errors.argmax())]["view"],limitPx=3.)


def locate_references(refs,distances,group,files,points):
    """Keep marked points separate from the cloud. They provide no extra surface or opening votes."""
    manual=[r for r in refs if r.get("index") is None]
    indexed=[r["index"] for r in refs if r.get("index") is not None]
    require(len(set(indexed))==len(indexed) and all(0<=idx<len(points) for idx in indexed)
            and all(not r.get("marks") for r in refs if r.get("index") is not None),"Punktnummer prüfen")
    if not manual:
        return np.array([points[r["index"]] for r in refs]),[{} for _ in refs]
    require(not group["metric"] and group.get("tracks") and all(r.get("marks") for r in manual),
            "Bildmarken brauchen einen gemeinsamen Bildverband.")
    cameras=group["cameras"]
    by_name={c["view"]:c for c in cameras.values()}
    views=[(o["view"],(r,o)) for r in files for o in r.get("observations",[]) if o.get("view")]
    require(len(by_name)==len(cameras) and len(views)==len(dict(views)),
            "Bildname im Messlauf ist nicht eindeutig")
    views=dict(views)
    # Prevent a second use of the same pixels as a manual point and an indexed
    # tie point (or endpoint of an independent check distance).
    occupied={}
    ids=set(indexed)|{i for d in distances for i in d["indices"]}
    if ids:
        flat=read_cloud(group["tracks"]).ravel()
        tracks=flat[:len(flat)//4*4].reshape(-1,4)
        for _,id_,x,y in tracks[np.isin(tracks[:,0],list(ids))]:
            occupied.setdefault(cameras[str(int(id_))]["view"],[]).append([x,y])
    raw=[]
    diagnostics=[]
    for r in refs:
        if r.get("index") is not None:
            raw.append(points[r["index"]])
            diagnostics.append({})
            continue
        pt,details=image_intersection(r,by_name,views)
        for mark in r["marks"]:
            others=occupied.setdefault(mark["view"],[])
            require(all(math.dist(mark["xy"],p)>1.5 for p in others),
                    "Ein Bildpunkt wurde mehrfach verwendet. Verschiedene Punkte wählen.")
            others.append(mark["xy"])
        raw.append(pt)
        diagnostics.append({"triangulation":details})
    return np.array(raw),diagnostics


def fixed_calibration(spec):
    """Photogrammetric radial correction from sensor coordinates to ideal rays.

    mm measurements use the top left of the oriented image. Only the keypoint
    positions are rectified. Source images, observations and marked edges stay
    in the original distorted pixel system.
    """
    problem="Kalibrierprotokoll, Bildformat und radiale Korrektur prüfen."
    require(isinstance(spec,dict) and set(spec)=={"source","sensorMm","focalMm",
            "imagePx","principalMm","correctionMm"} and isinstance(spec["source"],str)
            and spec["source"]==spec["source"].strip() and 0<len(spec["source"])<=100 and spec["source"].isprintable(),problem)
    size=spec["imagePx"]
    require(isinstance(size,list) and len(size)==2 and all(type(i) is int and 16<=i<=100000 for i in size),problem)
    for k in ("sensorMm","principalMm","correctionMm"):
        require(isinstance(spec[k],list) and len(spec[k])==2 and all(type(v) in (float,int) and math.isfinite(v) for v in spec[k]),problem)
    f=spec["focalMm"]
    require(type(f) in (int,float) and math.isfinite(f) and 0.<f<=10000,problem)
    w,h=spec["sensorMm"]
    x,y=spec["principalMm"]
    require(.01<=w<=1000 and .01<=h<=1000 and 0<x<w and 0<y<h,problem)
    # This is the scale used to generate the COLMAP input in ingest().
    scale=min(1.,2000/max(size))
    sx,sy=size[0]*scale/w,size[1]*scale/h
    a,b=spec["correctionMm"]
    r=math.hypot(max(x,w-x),max(y,h-y))/f
    correction=[a*f**2,b*f**4,r]
    require(valid_radius(correction),problem)
    return dict(parameters=[f*sx,f*sy,x*sx,y*sy],correction=correction)


def check_fixed_group(group,files):
    problem="Die vorgegebene Kalibrierung wurde verändert."
    cameras=group.get("cameras",{})
    if "knownCamera" not in group:
        require(not any("rawCorrection" in c for c in cameras.values()),problem)
        return
    spec=group["knownCamera"]
    fixed=fixed_calibration(spec)
    require(group.get("metric") is False and group.get("sameLens") is True
            and len(cameras)>=3,problem)
    views={}
    scale=min(1.,2000/max(spec["imagePx"]))
    size=[round(d*scale) for d in spec["imagePx"]]
    for f in files:
        for obs in f.get("observations",[]):
            view=obs.get("view")
            if view is not None:
                require(view not in views and obs.get("sourceSize")==spec["imagePx"]
                        and obs.get("viewSize")==size and abs(obs.get("scale",0)-scale)<1.e-10
                        and f.get("sha"),problem)
                views[view]=f["sha"]
    for c in cameras.values():
        require(c.get("camera")=="PINHOLE" and c.get("sha") and
                views.pop(c.get("view"),None)==c["sha"],problem)
        for actual,expected in (("parameters","parameters"),("rawCorrection","correction")):
            values=c.get(actual,[])
            require(np.shape(values)==np.shape(fixed[expected]) and
                    np.allclose(values,fixed[expected],rtol=1.e-9,atol=1.e-9),problem)


def valid_radius(correction):
    if len(correction)!=3 or not np.isfinite(correction).all():
        return False
    a,b,r=map(float,correction)
    if not 0<r<20:
        return False
    # r -> r + a*r³ + b*r⁵ must be one-to-one all the way to the corner.
    critical=[0.,r*r]
    if b>0:
        critical.append(min(r*r,max(0.,-.3*a/b)))
    slopes=[1.+x*(3*a+5*b*x) for x in critical]
    return np.isfinite(slopes).all() and min(slopes)>1.e-6


def radial_inverse(ideal,coeffs):
    a,b,last=coeffs
    high=np.full_like(ideal,last)
    low=np.zeros_like(ideal)
    def forward(x):
        return x*(1.+x*x*(a+b*x*x))
    require(np.all(ideal<=forward(last)+1.e-8),"Bildpunkt außerhalb des Kalibrierbereichs.")
    for _ in range(52):
        mid=(low+high)*.5
        use=forward(mid)<ideal
        low=np.where(use,mid,low)
        high=np.where(use,high,mid)
    return (low+high)*.5


def calibration(camera):
    kind=camera.get("camera")
    counts={"SIMPLE_RADIAL":4,"SIMPLE_PINHOLE":3,"PINHOLE":4,"RADIAL":5}
    pars=camera.get("parameters",[])
    if kind not in counts or len(pars)!=counts[kind] or not np.isfinite(pars).all():
        return None
    if kind=="PINHOLE":
        fx,fy,x,y=pars
        k=k2=0.
    else:
        fx,x,y=pars[:3]
        fy=fx
        k=0. if kind=="SIMPLE_PINHOLE" else pars[3]
        k2=pars[4] if kind=="RADIAL" else 0.
    if min(fx,fy)<=0 or max(abs(k),abs(k2))>1.:
        return None
    pose=np.asarray(camera.get("worldToCamera",[]),dtype=float)
    center=np.asarray(camera.get("center",[]),dtype=float)
    if pose.shape!=(3,4) or center.shape!=(3,) or not np.isfinite(pose).all() or not np.isfinite(center).all():
        return None
    rot=pose[:,:3]
    if (not np.allclose(rot@rot.T,np.eye(3),atol=1.e-6) or np.linalg.det(rot)<0 or
            np.linalg.norm(rot@center+pose[:,3])>1.e-5):
        return None
    coeffs=np.array([k,k2,0.,0.,0.])
    if "rawCorrection" in camera:
        if kind!="PINHOLE" or not valid_radius(camera["rawCorrection"]):
            return None
        coeffs=np.asarray(camera["rawCorrection"],dtype=float)
    return rot,center,np.array([[fx,0.,x],[0.,fy,y],[0.,0.,1.]]),coeffs


def camera_pixels(uv,intrinsic,coeffs):
    if len(coeffs)==3:
        ideal=np.linalg.norm(uv,axis=-1,keepdims=True)
        radius=radial_inverse(ideal,coeffs)
        return (uv*(radius/np.maximum(ideal,1.e-14)))*intrinsic.diagonal()[:2]+intrinsic[:2,2]
    r2=np.sum(uv**2,axis=-1,keepdims=True)
    return (uv*(1+r2*(coeffs[0]+coeffs[1]*r2)))*intrinsic.diagonal()[:2]+intrinsic[:2,2]


def unproject(xy,cal):
    rot,_,intrinsic,coeffs=cal
    if len(coeffs)==3:
        uv=(xy-intrinsic[:2,2])/intrinsic.diagonal()[:2]
        r2=np.sum(uv**2,axis=1,keepdims=True)
        ok=r2[:,0]<=coeffs[2]**2+1.e-10
        rays=uv*(1+r2*(coeffs[0]+coeffs[1]*r2))
        return np.column_stack([rays,np.ones(len(rays))])@rot,ok
    uv=cv.undistortPoints(xy,intrinsic,coeffs).reshape(-1,2)
    ok=np.linalg.norm(camera_pixels(uv,intrinsic,coeffs)-xy,axis=1)<.25
    # In a folded radial model a single pixel has several possible rays.
    r2=np.sum(uv**2,axis=1)
    ok&=1+3*coeffs[0]*r2+5*coeffs[1]*r2*r2>0
    return np.column_stack([uv,np.ones(len(uv))])@rot,ok


def project_lines(camera,matrix,axes,base):
    """Rectify the calibrated rays on the measured plane, including radial distortion."""
    xy=np.asarray(camera.get("imageEdges",[])[:48],dtype=float)
    cal=calibration(camera)
    if cal is None or xy.ndim!=2 or xy.shape[1]!=4 or not np.isfinite(xy).all():
        return None
    origin=(matrix[:3,:3]@cal[1]+matrix[:3,3]-base)@axes
    if not np.isfinite(origin).all() or abs(origin[2])<.15:
        return None
    rays,ok=unproject(xy.reshape(-1,2),cal)
    rays=rays@matrix[:3,:3].T@axes
    ok&=np.abs(rays[:,2])>.25*np.linalg.norm(rays,axis=1)
    scale=np.divide(-origin[2],rays[:,2],out=np.zeros(len(rays)),where=ok)
    uv=origin[:2]+scale[:,None]*rays[:,:2]
    ok=(scale>0)&np.isfinite(uv).all(axis=1)
    return origin,uv.reshape(-1,4),ok.reshape(-1,2).all(axis=1)


def image_bands(segments,tol):
    """Cluster positions without chaining across close parallel edges."""
    clusters=[]
    for row in sorted(segments,key=lambda r:r[0]):
        if not clusters or row[0]-clusters[-1][0][0]>tol:
            clusters.append([])
        clusters[-1].append(row)
    result=[]
    for group in clusters:
        # A long video, several fragments and both sides of a colour transition
        # must not multiply one view's weight.
        views={}
        for pos,lo,hi,name,index in group:
            views.setdefault(name,[]).append((pos,lo,hi,index))
        if len(views)<2:
            continue
        coords=[float(np.median([s[0] for s in v])) for v in views.values()]
        result.append((float(np.median(coords)),views))
    return sorted(result,key=lambda r:-len(r[1]))[:18]


def edge_support(band,start,end,which,info,tol):
    """Count covered strips only where a line actually spans the candidate rim."""
    value,views=band
    span=end-start
    margin=max(tol,span*.24)
    evidence=[]
    support=set()
    bins=set()
    positions=[]
    directions=[]
    for name,pieces in views.items():
        local=set()
        which_lines=[]
        coords=[]
        for pos,lo,hi,k in pieces:
            if lo<start-margin or hi>end+margin or hi<=start or lo>=end:
                continue
            for b in range(12):
                if lo <= start+(b+.5)*span/12 <= hi:
                    local.add(b)
            which_lines.append(k)
            coords.append(pos)
        if len(local)<2:
            continue
        c,view=info[name]
        point=np.array([value,(start+end)/2,0.]) if which<2 else np.array([(start+end)/2,value,0.])
        ray=point-c
        ray/=np.linalg.norm(ray)
        directions.append(ray)
        support.add(name)
        positions.append(float(np.median(coords)))
        bins.update(local)
        evidence.append(dict(**view,lines=which_lines,bins=sorted(local),positionM=positions[-1]))
    if len(bins)<6 or len(support)<2:
        return None
    directions=np.asarray(directions)
    # Require parallax from distinct camera centres, on the same side of the wall.
    pairs=directions@directions.T
    ok=(directions[:,2,None]*directions[None,:,2]>0.)
    cosine=float(np.clip(pairs[ok].min(),-1.,1.))
    if cosine>np.cos(np.deg2rad(3.)):
        return None
    return dict(side=which,positionM=float(np.median(positions)),
                spreadM=float(np.ptp(positions)),angleDeg=float(np.degrees(np.arccos(cosine))),
                bins=sorted(bins),views=evidence)


def rectangles_in_views(group,source,wall_views,geom,axes,eps):
    """Both jambs and horizontal boundaries need independent, overlapping segments."""
    if not any(c.get("imageEdges") for c in source.group["cameras"].values()):
        return []
    matrix=np.asarray(source.report["matrix"])
    tol=max(.012,min(.04,eps))
    strands=[[],[]]
    evidence={}
    cameras={c["view"]:c for c in source.group["cameras"].values()}
    w,h=geom[4:6]
    for view in wall_views:
        if view["observations"]<12:
            continue
        name=view["view"]
        cam=cameras[name]
        image=project_lines(cam,matrix,axes,geom[:3])
        if image is None:
            continue
        origin,positions,keep=image
        evidence[name]=(origin,dict(view=name,sha=cam["sha"],**{k:view[k] for k in ("file","seconds","pts") if k in view}))
        for k in np.flatnonzero(keep):
            x0,y0,x1,y1=positions[k]
            for a,(p,q,u,v,length) in enumerate(((x0,x1,y0,y1,w),(y0,y1,x0,x1,h))):
                length_v=abs(u-v)
                if length_v<max(.18,eps*4) or abs(p-q)>min(.065*length_v,1.3*tol):
                    continue
                pos=(p+q)/2
                if pos<0. or pos>length or (a==0 and min(pos,length-pos)<tol):
                    continue
                strands[a].append((float(pos),float(min(u,v)),float(max(u,v)),name,int(k)))
    if len(evidence)<3:
        return []
    vertical,horizontal=[image_bands(v,tol) for v in strands]
    if len(vertical)<2 or len(horizontal)<2:
        return []
    # Cap the search even on large grids or structured cladding.
    candidates=[]
    for left in vertical:
        for right in vertical:
            l,r=left[0],right[0]
            if r-l<max(.25,6*eps):
                continue
            # Cheap extent test before considering a pair of horizontal bands.
            across=[line for line in horizontal if sum(any(u<r and v>l and u>=l-(r-l)*.24 and v<=r+(r-l)*.24 for _,u,v,_ in parts) for parts in line[1].values())>=2]
            for bottom in across:
                for top in across:
                    s,t=bottom[0],top[0]
                    if t-s<max(.25,6*eps):
                        continue
                    edges=[]
                    for side,(line,low,high) in enumerate(((left,s,t),(right,s,t),(bottom,l,r),(top,l,r))):
                        vote=edge_support(line,low,high,side,evidence,tol)
                        if vote is None:
                            break
                        edges.append(vote)
                    if len(edges)!=4:
                        continue
                    names=[{v["view"] for v in e["views"]} for e in edges]
                    if (len(set.union(*names))<3 or any(not names[i]&names[j] for i in [0,1] for j in [2,3])):
                        continue
                    a,b,c,d=[e["positionM"] for e in edges]
                    candidates.append(dict(rect=[a,c,b-a,d-c],group=group,key=source.group.get("key"),sides=edges))
                    if len(candidates)>=24:
                        return candidates
    return candidates

def image_seeds(seeds,groups,views,geom,axes,eps,x,z,surface,step):
    """Add an image search only inside the supported part of this cropped face."""
    for k in sorted(views):
        source=groups[k]
        if not source.images:
            continue
        for contour in rectangles_in_views(k,source,views[k],geom,axes,eps):
            rect=contour["rect"]
            a,b,w,h=rect
            # The crop is authoritative. Image rays alone cannot enlarge it.
            margin=2*step
            nearby=(x>a-margin)&(x<a+w+margin)&(z>b-margin)&(z<b+h+margin)&surface
            if (int(nearby.sum())<24 or any(np.count_nonzero(nearby&(np.abs(q-v)<margin)&
                    (along>=lo)&(along<=hi))<4 for q,along,v,lo,hi in
                    ((x,z,a,b,b+h),(x,z,a+w,b,b+h),(z,x,b,a,a+w),(z,x,b+h,a,a+w)))):
                continue
            match=None
            score=.45
            for seed in seeds:
                u,v,p,q=seed["rect"]
                overlap=max(0.,min(u+p,a+w)-max(u,a))*max(0.,min(v+q,b+h)-max(v,b))
                iou=overlap/(p*q+w*h-overlap)
                if iou>score:
                    match,score=seed,iou
            if match is None:
                # A line on a dense, unbroken plane (e.g. paint) is not a gap.
                inside=(x>a+step)&(x<a+w-step)&(z>b+step)&(z<b+h-step)&surface
                inside_area=max(step**2,(w-2*step)*(h-2*step))
                ratio=int(inside.sum())/inside_area
                border=nearby&~inside
                surround=int(border.sum())/max(step**2,(w+2*margin)*(h+2*margin)-inside_area)
                if ratio>.18*surround:
                    continue
                match=dict(rect=rect,hints={},fromImages=True)
                seeds.append(match)
            # Do not silently average an image edge with a scan rim.
            evidence=match.setdefault("imageContours",[])
            if len(evidence)<4:
                evidence.append(contour)


def attach_contours(record,seed,eps):
    observed=seed.get("imageContours",[])
    if not observed:
        return
    record["imageContours"]=observed
    if seed.get("fromImages"):
        record["issues"].append("imageOnly")
    else:
        for c in observed:
            for e in c["sides"]:
                rim=record["rims"][e["side"]]
                if rim["positionM"] is None or rim["uncertaintyM"] is None:
                    continue
                delta=e["positionM"]-rim["positionM"]
                e["offsetM"]=delta
                if abs(delta)>eps+e["spreadM"]+rim["uncertaintyM"] and "imageConflict" not in record["issues"]:
                    record["issues"].append("imageConflict")
