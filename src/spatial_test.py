"""Temporary, synthetic measurements. No data leaves this process tree."""
from pathlib import Path
import tempfile
import numpy as np
import cv2 as cv
import av
import json
import pye57
import sys

with tempfile.TemporaryDirectory() as work:
    folder=Path(work)
    rng=np.random.default_rng(108)
    # Parallel surveyed walls with measured gaps, plus a rotated station.
    x,z=np.meshgrid(np.linspace(0,5,126),np.linspace(0,3,76))
    keep=~((x>1)&(x<2.1)&(z>.9)&(z<2.25))
    points=np.vstack([np.column_stack([x[keep],z[keep]*0+y,z[keep]]) for y in range(0,27,3)])
    np.savetxt(folder/"a.xyz",points)
    # Different containers for the same measured vertices, including nonzero LAS offsets.
    from plyfile import PlyData,PlyElement
    import laspy
    from PIL import Image
    from pillow_heif import register_heif_opener
    register_heif_opener()
    raw=np.rint(points[:400]*1000)
    vertices=np.empty(len(raw),dtype=[(k,'f8') for k in "zxy"])
    for k,key in enumerate("xyz"):
        vertices[key]=raw[:,k]
    PlyData([PlyElement.describe(vertices,"vertex")],byte_order=">").write(folder/"c.ply")
    las=laspy.create(point_format=3)
    las.header.offsets=np.array([100.,200.,-50.])
    las.header.scales=np.ones(3)*.125
    las.xyz=raw
    las.write(folder/"c.laz",laz_backend=laspy.LazBackend.Lazrs)
    refs=[]
    with pye57.E57(str(folder/"b.e57"),mode="w") as file:
        for i in [1,2]:
            angle=i*.34
            c,s=np.cos(angle),np.sin(angle)
            local=points@np.array([[c,-s,0],[s,c,0],[0,0,1]])+[i,i,0]
            file.write_scan_raw({"cartesian"+axis:local[:,k].copy() for k,axis in enumerate("XYZ")})
    for group in range(3):
        for j,index in enumerate([0,125,len(points)-1,len(points)//2]):
            refs.append(dict(group=group,index=index,label=f"P{j}",target=points[index].tolist(),check=j==3))
    # A translated pinhole camera observes differently textured layers.
    layers=[rng.integers(0,256,(200,1600),dtype=np.uint8) for _ in range(4)]
    with av.open(str(folder/"tour.mp4"), mode="w") as video:
        stream=video.add_stream("mpeg4",rate=2)
        stream.width,stream.height=1000,800
        stream.pix_fmt="yuv420p"
        for i in range(9):
            view=np.vstack([a[:,i*stride:i*stride+1000] for a,stride in zip(layers,[21,33,45,58])])
            if i==3:
                Image.fromarray(view).convert("RGB").save(folder/"c.heic",format="HEIF",quality=95)
            if i%2==0:
                (folder/f"{i}.jpg").write_bytes(cv.imencode(".jpg",view)[1].tobytes())
            video.mux(stream.encode(av.VideoFrame.from_ndarray(view,format="gray")))
        video.mux(stream.encode())
    print(json.dumps(dict(root=work,refs=refs)),flush=True)
    input()
