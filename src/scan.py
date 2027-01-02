"""Connected planar support for metric scans. Executed in the offline spatial worker."""
import numpy as np
from scipy.spatial import cKDTree


def local_rows(points,eps,budget=350000):
    """Consider every scanner row. Preserve actual measurements and their native row IDs.
    A spatial sample keeps sparse areas. Random rows retain local evidence of point density.
    """
    n=len(points)
    if n<=budget:
        return np.arange(n),None
    lower=np.min(points,axis=0)
    size=max(.04,min(eps*3,.12))
    rng=np.random.default_rng(907)
    candidate=rng.choice(n,budget,replace=False)
    cap=budget//3
    cells=np.empty(0,dtype=np.int64)
    ids=np.empty(0,dtype=np.intp)
    # A stable random ranking for cells makes the sample independent of file chunks.
    for begin in range(0,n,400000):
        stop=min(n,begin+400000)
        voxel=np.floor((points[begin:stop]-lower)/size).astype(np.int64)
        # Input extent < 2000 m. Even at 40 mm a grid index fits into 16 bits.
        packed=voxel[:,2]*4294967296+voxel[:,1]*65536+voxel[:,0]
        code,indices=np.unique(np.concatenate([cells,packed]),return_index=True)
        indexes=np.concatenate([ids,np.arange(begin,stop)])[indices]
        if len(code)>cap:
            x=code.astype(np.uint64)
            x=(x^(x>>30))*np.uint64(0xbf58476d1ce4e5b9)
            x=(x^(x>>27))*np.uint64(0x94d049bb133111eb)
            rank=x^(x>>31)
            take=np.argpartition(rank,cap-1)[:cap]
            code,indexes=code[take],indexes[take]
        ids,cells=indexes,code
    remainder=candidate[~np.isin(candidate,ids)]
    return np.sort(np.concatenate([ids,remainder[:budget-len(ids)]])),size

def patch_seeds(points,eps):
    """Sample actual observations, then link planar neighbourhoods, not entire depth bands."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    n=len(points)
    rng=np.random.default_rng(855)
    budget=min(n,600000)
    rows=np.arange(n) if budget==n else rng.choice(n,budget,replace=False)
    cell=max(.025,min(.07,2*eps))
    voxel=np.floor((points[rows]-points[rows].min(0))/cell).astype(np.int64)
    stride=voxel.max(0)+1
    packed=(voxel[:,2]*stride[1]+voxel[:,1])*stride[0]+voxel[:,0]
    rows=rows[np.unique(packed,return_index=True)[1]]
    if len(rows)>165000:
        rows=rng.choice(rows,165000,replace=False)
    if len(rows)<120:
        return
    q=points[rows]
    idx=cKDTree(q)
    d,neigh=idx.query(q,k=16,workers=1)
    centered=q[neigh]
    centered-=centered.mean(axis=1,keepdims=True)
    s,v=np.linalg.eigh(np.swapaxes(centered,1,2)@centered)
    del centered
    normals=v[:,:,0]
    # Avoid plane normals inferred from a single scan line or different rooms.
    flat=(s[:,0]<s[:,1]*.15)&(s[:,1]>s[:,2]*.08)&(d[:,10]<.42)
    flat&=(s[:,0]<16*(max(.007,eps)*1.2)**2)
    for slab in (False,True):
        valid=flat&((abs(normals[:,2])>.975) if slab else (abs(normals[:,2])<.20))
        ii,jj=np.nonzero(valid[:,None]&(d<.40)&valid[neigh])
        jj=neigh[ii,jj]
        sel=ii!=jj
        ii,jj=ii[sel],jj[sel]
        a,b=normals[ii],normals[jj]
        sep=q[ii]-q[jj]
        threshold=min(.04,1.3*eps)+.06*np.linalg.norm(sep,axis=1)
        use=((np.abs(np.einsum("ij,ij->i",a,b))>.96)&
             (np.abs(np.einsum("ij,ij->i",a,sep))<threshold)&
             (np.abs(np.einsum("ij,ij->i",b,sep))<threshold))
        graph=coo_matrix((np.ones(int(use.sum()),dtype=np.uint8),(ii[use],jj[use])),shape=(len(q),len(q)))
        _,labels=connected_components(graph,directed=False)
        del graph,ii,jj,sel,a,b,sep,use,threshold
        keep=np.flatnonzero(valid)
        sizes=np.bincount(labels[keep])
        keep=keep[sizes[labels[keep]]>=24]
        if not len(keep):
            continue
        order=keep[np.argsort(labels[keep],kind="stable")]
        parts=np.split(order,np.flatnonzero(np.diff(labels[order]))+1)
        for part in sorted(parts,key=len,reverse=True):
            yield slab,rows[part]


def grow_patch(p,center,axis,normal,eps,near,seeds):
    # Vertical wall evidence must continue in several height bands. The floor,
    # ceiling or a single crossing edge cannot connect two separate surfaces.
    from scipy.ndimage import binary_dilation,label,maximum_filter1d
    e=abs((p[near]-center)@normal)<=eps+1.e-10
    idx=near[e]
    if len(idx)<40:
        return idx
    uv=np.column_stack(((p[idx]-center)@axis,p[idx,2]))
    lower=uv.min(0)
    cell=max(.055,min(.10,3*eps),np.max(np.ptp(uv,axis=0))/1024)
    bins=np.floor((uv-lower)/cell).astype(np.int32)
    cells=np.zeros(bins.max(0)+1,dtype=bool)
    cells[tuple(bins.T)]=True
    # Demand contiguous evidence in the projected column, with a small
    # neighbourhood to allow nonuniform scan spacing.
    band=maximum_filter1d(cells,3,axis=0)
    vertical=(band[:,:-2]&band[:,1:-1]&band[:,2:]).any(axis=1)
    horizontal=(band.sum(axis=0)>=min(5,max(2,len(band)//5)))
    cells&=vertical[:,None]&horizontal[None,:]
    if not cells.any():return np.empty(0,dtype=np.intp)
    labels,_=label(binary_dilation(cells),structure=np.ones((3,3)))
    active=labels[tuple(bins.T)]*cells[tuple(bins.T)]
    votes=np.bincount(active[np.isin(idx,seeds)],minlength=int(labels.max())+1)
    votes[0]=0
    take=votes>=max(2,votes.max()*.08)
    return idx[take[active]]

def patch_frame(p,slab,eps):
    center=p.mean(0)
    if slab:
        # Use the measured perimeter rather than PCA on an almost square footprint.
        rect=cv.minAreaRect(np.asarray(p[:,:2]-center[:2],dtype=np.float32))
        a=np.radians(rect[2]+(90 if rect[1][1]>rect[1][0] else 0.))
        axis=np.array([np.cos(a),np.sin(a),0.])
        normal=np.array([0.,0.,1.])
        center[2]=np.median(p[:,2])
    else:
        xy=p[:,:2]-center[:2]
        axis=np.r_[np.linalg.eigh(xy.T@xy)[1][:,-1],0.]
        normal=np.array([-axis[1],axis[0],0.])
        center+=normal*np.median((p-center)@normal)
    if axis[np.argmax(abs(axis))]<0:
        axis=-axis
    return center,axis,normal


def patch_clusters(points,eps):
    clusters=[]
    for slab,idx in patch_seeds(points,eps):
        p=points[idx]
        center,axis,normal=patch_frame(p,slab,eps)
        if slab:
            if min(np.ptp(p@axis),np.ptp(p@np.cross(normal,axis)))>=.45:
                clusters.append([True,idx,center,axis,normal])
            continue
        if np.ptp(p[:,2])<.45 or np.ptp(p@axis)<.22:
            continue
        best=None
        for j,(s,other,base,ax,norm) in enumerate(clusters):
            if s or abs(ax@axis)<.9986 or abs((center-base)@norm)>eps*1.6:
                continue
            q=points[other]
            u,v=(p-base)@ax,(q-base)@ax
            gap=max(u.min(),v.min())-min(u.max(),v.max())
            if gap>.45 or max(p[:,2].min(),q[:,2].min())>min(p[:,2].max(),q[:,2].max())+.30:
                continue
            # A change in the wall offset must stay visible even next to an opening.
            if np.median(abs((p-base)@norm))>eps*1.2:
                continue
            score=(gap,j)
            best=min(best,score) if best is not None else score
        if best is None:
            clusters.append([slab,idx,center,axis,normal])
        else:
            j=best[1]
            group=np.concatenate([clusters[j][1],idx])
            clusters[j]=[False,group,*patch_frame(points[group],False,eps)]
    return clusters


def patch_surfaces(points,refs,eps):
    patches=patch_clusters(points,eps)
    if not patches:return []
    tree=cKDTree(points[:,:2])
    result=[]
    for slab,seeds,center,axis,normal in patches:
        sample=points[seeds]
        vertical=np.cross(normal,axis) if slab else np.array([0.,0.,1.])
        size=np.column_stack(((sample-center)@axis,(sample-center)@vertical))
        left,bottom=size.min(0)
        right,top=size.max(0)
        if right-left<.24 or top-bottom<.43 or len(seeds)<25:
            continue
        near=tree.query_ball_point(center[:2],max(abs(left),abs(right))+
                                  (max(abs(bottom),abs(top)) if slab else 0.)+(1. if slab else 3.))
        select=np.asarray(near,dtype=np.intp)
        rel=points[select]-center
        along,up,depth=rel@axis,rel@vertical,rel@normal
        margin=max(.20,min(.40,10*eps))
        keep=(along>=left-margin)&(along<=right+margin)&(up>=bottom-margin)&(up<=top+margin)
        whole=select[keep]
        for it in range(2):
            depth=(points[whole]-center)@normal
            idx=whole[abs(depth)<=eps*(1.35 if not it else 1.)]
            if len(idx)<40:break
            center,axis,normal=patch_frame(points[idx],slab,eps)
        if len(idx)<40:continue
        vertical=np.cross(normal,axis) if slab else np.array([0.,0.,1.])
        use=abs((points[whole]-center)@normal)<=eps+1e-10
        idx=whole[use]
        if not slab:
            idx=grow_patch(points,center,axis,normal,eps,select,seeds)
            if len(idx)>=40:
                center,axis,normal=patch_frame(points[idx],False,eps)
                idx=idx[abs((points[idx]-center)@normal)<=eps+1.e-10]
        if len(idx)<40:continue
        p=points[idx]
        u=(p-center)@axis
        v=(p-center)@vertical
        grid=np.histogram2d(u,v,bins=(12,10))[0]
        occupied=grid>=max(1,len(idx)/2100)
        if occupied.mean() < (.48 if slab else .31) or np.count_nonzero(occupied.any(axis=0))<7:
            continue
        bounds=face_extent(u,v,eps,slab)
        if not bounds:continue
        (left,bottom,w,h),holes,quality=bounds
        # A single vertical outlier is not a measured storey height.
        if not slab and quality["z"].get("weak") and "extent" in quality["z"]:
            lo,hi=quality["z"]["extent"]
            if hi-lo>=.55 and hi-lo>h*.55:
                bottom,h=lo,hi-lo
        if w<.35 or h<.55:continue
        origin=center+axis*left+vertical*bottom
        error=float(np.percentile(abs((p-center)@normal),95))
        evidence=[]
        for k in np.unique(refs[idx,0]):
            rows=refs[idx,1][refs[idx,0]==k]
            evidence.append(dict(group=int(k),count=len(rows),indices=rows[:32].tolist()))
        # A small upright return or a horizontal shelf remains a measured patch.
        # These display thresholds never establish its role in the building.
        limited=(min(w,h)<1.2 or occupied.mean()<.65) if slab else (w<.6 or h<1.4 or occupied.mean()<.48)
        quality["patch"]=dict(samples=len(seeds),coverage=float(occupied.mean()),limited=bool(limited))
        if limited:
            quality["sparse"]=True
        result.append(dict(kind="Decke" if slab else "Wand",geom=[*origin,
                        np.degrees(np.arctan2(axis[1],axis[0])),w,h,0.],
                        patchRows=idx,holes=holes,quality=quality,error=error,evidence=evidence))
    # A divided surface may grow from several local seeds. Reusing the same
    # measured rows does not justify a second surface.
    keep=[]
    used=set()
    for item in sorted(result,key=lambda d:len(d["patchRows"]),reverse=True):
        idx=item.pop("patchRows")
        if sum(i in used for i in idx)>.5*len(idx):
            continue
        used.update(idx)
        keep.append(item)
    return keep


def scan_surfaces(points,refs,eps):
    # For single walls or very sparse shots the established fit retains the
    # supported common rims. Use connected support for complex multi-plane scans.
    if len(points)>=12000:
        patches=patch_surfaces(points,refs,eps)
        if len(patches)>=6:
            return patches
    return segment(points,refs,eps)


def local_station(job):
    """One metric station, still in its native frame. No transform, closure or control report."""
    group=job["group"]
    eps=job["resolution"]
    require(group.get("metric") and not group.get("tracks") and not group.get("planes")
            and group.get("source") and .001<=eps<=.15,
            "Einzelne Scan-Station und Ebenentoleranz von 1 bis 150 mm wählen.")
    rec=job["file"]
    require(rec.get("sha")==group["source"] and rec.get("unit") in ("m","mm"),
            "Scan und Quelle passen nicht zusammen.")
    path=verified_path(job["paths"],rec)
    original=read_cloud(group["key"])
    source=Source(group,dict(maximum=None),0,set(),original,capture_metadata([rec]))
    n=len(original)
    # Inspect only real rows. Keep original IDs through any subsampling.
    rows,grid=local_rows(original,eps)
    pts=original[rows]
    refs=np.column_stack([np.zeros(len(rows),dtype=np.int64),rows])
    slopes,inside=inclined_surfaces(pts,refs,eps,[dict(checkMax=None)])
    items=scan_surfaces(pts[~inside],refs[~inside],eps)
    fuse_surfaces(items,pts,refs,{0:source},eps)
    for d in items:
        d["quality"].update(local=True,controlMaxM=None)
        require(not d["holes"],"Ungeprüfte Öffnung in der lokalen Vorschau.")
    require(digest(path)==rec["sha"],"Quelle wurde während der Auswertung verändert")
    show=np.linspace(0,len(rows)-1,min(len(rows),3500),dtype=int)
    preview=np.column_stack([rows[show],pts[show]]).tolist()
    return dict(key=group["key"],source=rec["sha"],station=group["station"],size=n,
                resolution=eps,grid=grid,used=len(rows),items=items,preview=preview,
                inclines=len(slopes),frame="station",passed=False)
