"""Synthetic fixtures only. Used by the optional integrated Rust test."""
from pathlib import Path
import tempfile
import numpy as np
import cv2 as cv
import av

with tempfile.TemporaryDirectory() as root:
    folder = Path(root)
    image = np.random.default_rng(42).integers(135, 205, (360, 640), dtype=np.uint8)
    image[90:270, 200:350] = 15
    with av.open(str(folder/"film.mp4"), mode="w") as video:
        stream = video.add_stream("mpeg4", rate=5)
        stream.width, stream.height = 640, 360
        stream.pix_fmt = "yuv420p"
        for i in range(12):
            frame = np.roll(image, 0 if i<5 else 15, axis=1)
            if i in (0, 7):
                (folder/f"{i}.jpg").write_bytes(cv.imencode(".jpg", frame)[1].tobytes())
            video.mux(stream.encode(av.VideoFrame.from_ndarray(frame, format="gray")))
        video.mux(stream.encode())
    x,z = np.meshgrid(np.linspace(0,6.4,161),np.linspace(0,3.6,91))
    keep = ~((x>2)&(x<3.5)&(z>.9)&(z<2.7))
    np.savetxt(folder/"wand.xyz",np.column_stack([x[keep],z[keep]*0,z[keep]]))
    print(json.dumps({"paths":[str(folder/n) for n in ("0.jpg","7.jpg","film.mp4","wand.xyz")]}),flush=True)
    input()
