"""Isolated CPU reconstruction. No network, all scratch files under the job directory."""
import sys
import json
from pathlib import Path
import pycolmap as pc
import numpy as np

root = Path(sys.argv[1])
db = root/"matches.db"
images = root/"views"
out = root/"model"
out.mkdir()
cpu = pc.Device.cpu
extract = pc.FeatureExtractionOptions()
extract.num_threads = 2
shared=(len(sys.argv)>2 and sys.argv[2]=="shared")
known=(root/"camera.json").is_file()
reader=pc.ImageReaderOptions()
if known:
    calibration=json.loads((root/"camera.json").read_text(encoding="utf-8"))
    intrinsic=np.asarray(calibration["parameters"])
    reader.camera_model="PINHOLE"
    reader.camera_params=",".join(str(x) for x in intrinsic)
pc.extract_features(db,images,device=cpu,extraction_options=extract,reader_options=reader,
                    camera_mode=pc.CameraMode.SINGLE if shared else pc.CameraMode.AUTO)
if known:
    # Correct each raw feature exactly once, in this job's private database.
    # Descriptors and raw pixel witnesses keep their original indices.
    a,b,_=calibration["correction"]
    database=pc.Database.open(db)
    try:
        for image in database.read_all_images():
            keys=database.read_keypoints(image.image_id)
            np.save(root/f"original-{image.image_id}.npy",keys[:,:2])
            xy=keys[:,:2]-intrinsic[2:]
            r2=np.sum((xy/intrinsic[:2])**2,axis=1,keepdims=True)
            keys[:,:2]+=xy*r2*(a+r2*b)
            database.update_keypoints(image.image_id,keys)
    finally:
        database.close()
match = pc.FeatureMatchingOptions()
match.num_threads = 2
if len(list(images.glob("*.jpg")))>60:
    pc.match_sequential(db,device=cpu,matching_options=match)
else:
    pc.match_exhaustive(db, device=cpu, matching_options=match)
options = pc.IncrementalPipelineOptions()
options.num_threads = 2
options.min_model_size = 3
if known:
    options.ba_refine_focal_length=False
    options.ba_refine_extra_params=False
    options.ba_refine_principal_point=False
    options.mapper.abs_pose_refine_focal_length=False
    options.mapper.abs_pose_refine_extra_params=False
models = pc.incremental_mapping(db, images, out, options=options)
# Bei zu wenig Parallaxe dürfen bereits gelesene Scans getrennt geprüft werden.
# Eine leere Liste liefert dem Aufrufer ausdrücklich keine Bildgeometrie.
if models is None:
    models = {}


def baseline_angle(rays):
    """Largest acute ray angle, with bounded scratch space for long video tracks."""
    cosine = 1.
    for start in range(0, len(rays), 64):
        dots = rays[start:start+64] @ rays[start:].T
        cosine = min(cosine, float(np.min(np.abs(dots))))
    return float(np.degrees(np.arccos(np.clip(cosine, 0, 1))))


summary = []
unreliable = set()
for k, model in sorted(models.items()):
    # A bundle may converge on repeated windows with a small average pixel error
    # and impossible intrinsics. Do not retain any rays of that joint solution.
    registered = [im for im in model.images.values() if im.has_pose]
    if len(registered) < 3 or any(
        model.cameras[im.camera_id].has_bogus_params(
            options.min_focal_length_ratio, options.max_focal_length_ratio, options.max_extra_param
        ) for im in registered
    ):
        unreliable.update(im.name for im in registered)
        continue
    cameras = {}
    poses = {}
    for key, im in sorted(model.images.items()):
        if not im.has_pose:
            continue
        camera = model.cameras[im.camera_id]
        pose = im.cam_from_world()
        center = im.projection_center()
        if not (np.isfinite(center).all() and np.isfinite(pose.matrix()).all()
                and np.isfinite(camera.params).all()):
            continue
        poses[key] = (im, camera, pose, center)
        cameras[str(key)] = dict(view=im.name, worldToCamera=pose.matrix().tolist(),
                                 center=center.tolist(), camera=camera.model.name,
                                 parameters=camera.params.tolist())
    points = []
    tracks = []
    angles = []
    weak = 0
    rejected = 0
    # Keep one stable row number per point in *this* model. Tracks never
    # refer to a different model's image IDs or to discarded points.
    model_points = model.points3D
    for key in sorted(model_points.keys()):
        pt = model_points[key]
        if not pt.error <= 3 or not np.isfinite(pt.xyz).all() or len(pt.track.elements)<2:
            continue
        # A low average reprojection error can still hide a mismatched view.
        valid = {}
        for e in pt.track.elements:
            if e.image_id not in poses:
                rejected += 1
                continue
            im, cam, pose, _ = poses[e.image_id]
            local=pose*pt.xyz
            projected=cam.img_from_cam(local) if local[2]>0 else None
            pixel = im.points2D[e.point2D_idx].xy
            error = np.linalg.norm(projected-pixel) if projected is not None else np.inf
            if not error <= 3:
                rejected+=1
                continue
            if e.image_id in valid:
                rejected += 1
                if valid[e.image_id][0] <= error:
                    continue
            valid[e.image_id] = (error, pixel, e.point2D_idx)
        if len(valid)<2:
            continue
        centers=np.array([poses[view][3] for view in valid])
        rays=pt.xyz-centers
        lengths=np.linalg.norm(rays,axis=1,keepdims=True)
        if np.any(lengths<=1e-10):
            weak+=1
            continue
        angle=baseline_angle(rays/lengths)
        if not angle>=1.5:
            weak+=1
            continue
        angles.append(angle)
        row = len(points)
        points.append(pt.xyz)
        for view in sorted(valid):
            if known:
                tracks.append((row, view, valid[view][2], 0))
            else:
                tracks.append((row, view, *valid[view][1]))
    if len(points)<12:
        continue
    np.save(root/f"{k}.npy", np.array(points))
    tracks=np.asarray(tracks,dtype=np.float64)
    if known:
        # Keep the exact original witness pixel. Corrected points are only
        # used for matching, bundle adjustment and the residual above.
        order=np.argsort(tracks[:,1],kind="stable")
        for rows in np.split(order,np.flatnonzero(np.diff(tracks[order,1]))+1):
            view=int(tracks[rows[0],1])
            raw=np.load(root/f"original-{view}.npy",allow_pickle=False)
            tracks[rows,2:4]=raw[tracks[rows,2].astype(int)]
    np.save(root/f"{k}-tracks.npy", tracks)
    summary.append(dict(index=k, cameras=cameras, errorPx=model.compute_mean_reprojection_error(),weakParallax=weak,rejectedObservations=rejected,medianAngle=float(np.median(angles))))
(root/"unreliable.json").write_text(json.dumps(sorted(unreliable)))
(root/"summary.json").write_text(json.dumps(summary, allow_nan=False))
