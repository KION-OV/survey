"""Calibrated image edges only locate search regions, never openings.

Executed beside spatial.py in the isolated survey worker. No image data is
read during registration. Line identifiers refer to one checked source view.
"""
import cv2 as cv
import numpy as np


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


def project_lines(camera,matrix,axes,base):
    """Rectify the calibrated rays on the measured plane, including radial distortion."""
    kind=camera.get("camera")
    lines=camera.get("imageEdges",[])
    if not lines or kind not in ("SIMPLE_RADIAL","SIMPLE_PINHOLE","PINHOLE","RADIAL"):
        return None
    pars=camera.get("parameters",[])
    if len(pars)!={"SIMPLE_RADIAL":4,"SIMPLE_PINHOLE":3,"PINHOLE":4,"RADIAL":5}[kind]:
        return None
    if kind=="PINHOLE":
        fx,fy,x,y=pars
        k=k2=0.
    else:
        fx,x,y=pars[:3]
        fy=fx
        k=0. if kind=="SIMPLE_PINHOLE" else pars[3]
        k2=pars[4] if kind=="RADIAL" else 0.
    if min(fx,fy)<=0 or not np.isfinite(pars).all():
        return None
    pose=np.asarray(camera.get("worldToCamera",[]),dtype=float)
    xy=np.asarray(lines[:48],dtype=float)
    if pose.shape!=(3,4) or xy.ndim!=2 or xy.shape[1]!=4 or not np.isfinite(xy).all():
        return None
    rot=pose[:,:3]
    center=np.asarray(camera["center"])
    if not np.allclose(rot@rot.T,np.eye(3),atol=1.e-6) or np.linalg.norm(rot@center+pose[:,3])>1.e-5:
        return None
    origin=(matrix[:3,:3]@center+matrix[:3,3]-base)@axes
    if not np.isfinite(origin).all() or abs(origin[2])<.15:
        return None
    xy=xy.reshape(-1,2)
    intrinsic=np.array([[fx,0.,x],[0.,fy,y],[0.,0.,1.]])
    uv=cv.undistortPoints(xy,intrinsic,np.array([k,k2,0.,0.,0.])).reshape(-1,2)
    r2=np.sum(uv**2,axis=1)
    check=(uv*(1+r2*(k+k2*r2))[:,None])*[fx,fy]+[x,y]
    ok=np.linalg.norm(check-xy,axis=1)<.25
    rays=np.column_stack([uv,np.ones(len(uv))])@rot@matrix[:3,:3].T@axes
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
