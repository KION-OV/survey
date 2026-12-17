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
    for key, pt in model.points3D.items():
        if pt.error > 3 or len(pt.track.elements)<2:
            continue
        row = len(points)
        points.append(pt.xyz)
        for link in pt.track.elements:
            im = model.images[link.image_id]
            tracks.append((row, link.image_id, *im.points2D[link.point2D_idx].xy))
    if len(points)<12:
        continue
    np.save(root/f"{k}.npy", np.array(points))
    np.save(root/f"{k}-tracks.npy", np.array(tracks))
    summary.append(dict(index=k, cameras=cameras, errorPx=model.compute_mean_reprojection_error()))
if not summary:
    raise ValueError("Zu wenige stabile 3D-Punkte")
(root/"summary.json").write_text(json.dumps(summary))
