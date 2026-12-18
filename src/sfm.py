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
pc.extract_features(db, images, device=cpu, extraction_options=extract)
match = pc.FeatureMatchingOptions()
match.num_threads = 2
if len(list(images.glob("*.jpg")))>60:
    pc.match_sequential(db,device=cpu,matching_options=match)
else:
    pc.match_exhaustive(db, device=cpu, matching_options=match)
options = pc.IncrementalPipelineOptions()
options.num_threads = 2
options.min_model_size = 3
models = pc.incremental_mapping(db, images, out, options=options)
if not models:
    raise ValueError("Keine räumliche Lösung. Überlappung und seitlichen Versatz erhöhen.")
summary = []
for k, model in models.items():
    cameras = {}
    for key, im in model.images.items():
        camera = model.cameras[im.camera_id]
        cameras[str(key)] = dict(view=im.name, worldToCamera=im.cam_from_world().matrix().tolist(),
                                 center=im.projection_center().tolist(), camera=camera.model.name,
                                 parameters=camera.params.tolist())
    points = []
    tracks = []
    angles = []
    weak = 0
    rejected = 0
    for key, pt in model.points3D.items():
        if pt.error > 3 or len(pt.track.elements)<2:
            continue
        # A low average reprojection error can still hide a mismatched view.
        valid=[]
        used=set()
        for e in pt.track.elements:
            im=model.images[e.image_id]
            cam=model.cameras[im.camera_id]
            local=im.cam_from_world()*pt.xyz
            projected=cam.img_from_cam(local) if local[2]>0 else None
            if (e.image_id in used or projected is None or
                    not np.linalg.norm(projected-im.points2D[e.point2D_idx].xy)<=3):
                rejected+=1
                continue
            used.add(e.image_id)
            valid.append(e)
        if len(valid)<2:
            continue
        centers=np.array([cameras[str(e.image_id)]["center"] for e in valid])
        rays=pt.xyz-centers
        rays/=np.maximum(np.linalg.norm(rays,axis=1,keepdims=True),1e-10)
        angle=np.degrees(np.arccos(np.clip(np.abs(rays@rays.T).min(),0,1)))
        if angle<1.5:
            weak+=1
            continue
        angles.append(angle)
        row = len(points)
        points.append(pt.xyz)
        for link in valid:
            im = model.images[link.image_id]
            tracks.append((row, link.image_id, *im.points2D[link.point2D_idx].xy))
    if len(points)<12:
        continue
    np.save(root/f"{k}.npy", np.array(points))
    np.save(root/f"{k}-tracks.npy", np.array(tracks))
    summary.append(dict(index=k, cameras=cameras, errorPx=model.compute_mean_reprojection_error(),weakParallax=weak,rejectedObservations=rejected,medianAngle=float(np.median(angles))))
if not summary:
    raise ValueError("Zu wenige stabile 3D-Punkte")
(root/"summary.json").write_text(json.dumps(summary))
