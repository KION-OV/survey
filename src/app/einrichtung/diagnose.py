"""Reine Funktionsproben im Speicher. Keine Medien, Projektpfade oder Netzaufrufe."""
import contextlib
import importlib.metadata as metadata
import io
import json
import struct
import sys
from pathlib import Path


def funktion(paket):
    if paket == "numpy":
        import numpy as np
        if not np.allclose(np.linalg.solve(np.eye(2), [2., 3.]), [2., 3.]):
            raise ArithmeticError
    elif paket == "opencv-python-headless":
        import cv2 as cv
        import numpy as np
        cv.setNumThreads(1)
        # Dieselben Schnittstellen wie in kamera.py, pilot.py und video.py.
        cv.SIFT_create()
        cv.ORB_create()
        cv.solvePnPRansac, cv.solvePnPGeneric, cv.solvePnPRefineLM, cv.SOLVEPNP_IPPE
        cv.triangulatePoints, cv.findHomography, cv.VideoCapture, cv.fillPoly
        # Vier synthetische Bildmarken. Die Gegenprobe ist vom Fit getrennt.
        xy = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], dtype=np.float64)
        matrix, _ = cv.findHomography(xy, xy * 40 + [9, 17])
        punkt = cv.perspectiveTransform(np.array([[[0.25, 0.5]]]), matrix)
        if not np.allclose(punkt, [[[19., 37.]]]):
            raise ArithmeticError
        ok, jpg = cv.imencode(".jpg", np.zeros((16, 16), np.uint8))
        if not ok or cv.imdecode(jpg, cv.IMREAD_GRAYSCALE).shape != (16, 16):
            raise ArithmeticError
    elif paket == "Pillow":
        from PIL import Image, ImageOps
        buf = io.BytesIO()
        Image.new("L", (2, 2)).save(buf, "JPEG")
        with Image.open(buf) as bild:
            ImageOps.exif_transpose(bild).load()
    elif paket == "av":
        import av
        av.open, av.VideoFrame.to_ndarray
        av.codec.Codec("h264", "r")
        av.AudioResampler(format="s16", layout="mono", rate=16000)
    elif paket == "scipy":
        from scipy.optimize import least_squares
        from scipy.spatial import cKDTree
        from scipy.spatial.transform import Rotation
        Rotation.identity().as_matrix()
        if not least_squares(lambda x: x - 1, [0.]).success or cKDTree([[0., 0.]]).query([0., 0.])[0] != 0:
            raise ArithmeticError
    elif paket == "pypcd4":
        from pypcd4 import PointCloud
        PointCloud.from_path, PointCloud.numpy
    elif paket == "laspy":
        import laspy
        laspy.read, laspy.LasData.xyz
    elif paket == "lazrs":
        import laspy
        if not laspy.LazBackend.Lazrs.is_available():
            raise ImportError
    elif paket == "plyfile":
        from plyfile import PlyData
        buf = io.BytesIO(b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nend_header\n1 2 3\n")
        if PlyData.read(buf)["vertex"]["z"][0] != 3:
            raise ArithmeticError
    elif paket == "pillow-heif":
        from pillow_heif import register_heif_opener, libheif_info
        from PIL import Image
        register_heif_opener()
        if not libheif_info()["decoders"] or "HEIF" not in Image.OPEN:
            raise ImportError
    elif paket == "pye57":
        import pye57
        pye57.E57.read_scan
    elif paket == "ifcopenshell":
        import ifcopenshell as ifc
        import ifcopenshell.api as api
        from ifcopenshell.api.geometry import add_wall_representation
        from ifcopenshell.api.feature import add_feature, add_filling
        from ifcopenshell.util.placement import get_local_placement
        from ifcopenshell.util.unit import calculate_unit_scale
        modell = ifc.file(schema="IFC4")
        api.run("root.create_entity", modell, ifc_class="IfcWall", name="Funktionsprobe")
        if len(ifc.file.from_string(modell.to_string()).by_type("IfcWall")) != 1:
            raise ArithmeticError
    elif paket == "jsonschema":
        import jsonschema
        jsonschema.validate({}, {"type": "object"})
    elif paket == "pycolmap":
        import pycolmap as pc
        pc.Device.cpu, pc.extract_features, pc.match_sequential, pc.match_exhaustive
        pc.incremental_mapping, pc.Camera.img_from_cam, pc.Image.cam_from_world
        pc.FeatureExtractionOptions().num_threads = 2
        pc.FeatureMatchingOptions().num_threads = 2
        optionen = pc.IncrementalPipelineOptions()
        optionen.num_threads = 2
        optionen.min_model_size = 3
    else:
        raise NotImplementedError


def pruefen(paket):
    stand = None
    fehler = None
    try:
        stand = metadata.version(paket)
        # Manche native Module melden beim Import optionale Erweiterungen.
        with contextlib.redirect_stdout(io.StringIO()):
            funktion(paket)
    except metadata.PackageNotFoundError:
        fehler = "Paket fehlt"
    except ModuleNotFoundError:
        fehler = "Python-Modul oder Abhängigkeit fehlt"
    except (ImportError, OSError):
        fehler = "Import fehlgeschlagen, Laufzeitbibliotheken prüfen"
    except (AttributeError, NotImplementedError):
        fehler = "Benötigte Schnittstelle fehlt"
    except Exception:
        fehler = "Funktionsprobe fehlgeschlagen"
    return dict(name=paket, version=stand, fehler=fehler)


exe = Path(sys.executable)
print(json.dumps(dict(
    python=list(sys.version_info[:3]), art=sys.implementation.name,
    bits=struct.calcsize("P") * 8, pfad=str(exe), umgebung=sys.prefix,
    sfm=str(exe.parents[2] / "venv" / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")) if len(exe.parents) > 2 else None,
    pakete=[pruefen(name) for name in sys.argv[1:]]
)))
