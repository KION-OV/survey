"""Local facade pilot. Coordinates in the reference image are relative to its width."""
import hashlib
import json
import sys
from pathlib import Path

import cv2 as cv
import numpy as np
from PIL import Image, ImageOps

cv.setNumThreads(1)


def digest(path):
    with open(path, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


SCANS = (".xyz", ".e57", ".pcd", ".las", ".laz", ".ply")
PHOTOS = (".jpg", ".jpeg", ".png", ".heic", ".heif")
VIDEO = (".mp4", ".mov", ".webm")
FORMATS = "JPEG, PNG, HEIC/HEIF, MP4, MOV, WebM, E57, PCD, LAS, LAZ, PLY oder XYZ"


def frames(path):
    if path.suffix.lower() in VIDEO:
        import av
        with av.open(str(path), format="webm" if path.suffix.lower()==".webm" else "mp4", options={"protocol_whitelist": "file"}) as video:
            stream = video.streams.video[0]
            start = None
            due = 0
            for frame in video.decode(stream):
                if frame.pts is None:
                    raise ValueError("Zeitstempel fehlen")
                t = float(frame.pts * frame.time_base)
                if start is None:
                    start = t
                if t - start >= due:
                    due = t - start + .4
                    yield frame.to_ndarray(format="gray"), dict(seconds=t-start, pts=frame.pts,
                            timeBase=str(frame.time_base), codec=stream.codec_context.name)
            if start is None:
                raise ValueError("Keine Videobilder")
    else:
        heif = path.suffix.lower() in (".heic", ".heif")
        if heif:
            try:
                from pillow_heif import register_heif_opener
            except ImportError as err:
                raise ValueError("HEIC/HEIF · Rechenwerkzeuge um pillow-heif ergänzen") from err
            register_heif_opener()
        # libheif resolves irot/imir on the primary image and normalizes EXIF.
        # Auxiliary depth or burst images are not independent observations.
        with Image.open(path, formats=["HEIF"] if heif else ["JPEG","PNG"]) as im:
            exif = im.getexif()
            inner = exif.get_ifd(34665)
            orientation = im.info.get("original_orientation") or exif.get(274)
            pixels = im if heif else ImageOps.exif_transpose(im)
            yield np.asarray(pixels.convert("L")), dict(
                camera=exif.get(272), orientation=orientation, captured=inner.get(36867),
                focalMm=float(inner[37386]) if inner.get(37386) else None)


class Registration:
    def __init__(self):
        self.detector = cv.ORB_create(3000)
        self.refs = []
        self.image = None

    def add(self, gray, row):
        h, w = gray.shape
        im = cv.resize(gray, (min(w, 1200), max(1, round(h*min(w, 1200)/w))), interpolation=cv.INTER_AREA)
        row["size"] = im.shape[::-1]
        row["sharpness"] = round(float(cv.Laplacian(im, cv.CV_32F).var()), 2)
        if row["sharpness"] < 15:
            return "Unscharf"
        kp, des = self.detector.detectAndCompute(im, None)
        if len(kp) < 16:
            return "Zu wenige Merkmale"
        xy = np.float32([p.pt for p in kp])
        H = np.eye(3)
        for ref, desc, transform in reversed(self.refs):
            pairs = cv.BFMatcher(cv.NORM_HAMMING).knnMatch(des, desc, k=2)
            matches = [(m.queryIdx, m.trainIdx) for m, n in pairs if m.distance < .75*n.distance]
            if len(matches) < 12:
                continue
            a, b = np.array(matches).T
            local, mask = cv.findHomography(xy[a], ref[b], cv.RANSAC, 3.)
            if local is None or mask.sum() < max(12, .45*len(a)):
                continue
            good = mask.ravel().astype(bool)
            src, dst = xy[a[good]], ref[b[good]]
            coverage = cv.contourArea(cv.convexHull(src)) / im.size
            if coverage < .04:
                continue
            row.update(inliers=len(src), coverage=round(coverage, 3),
                       errorPx=float(np.median(np.linalg.norm(cv.perspectiveTransform(src[None], local)[0]-dst, axis=1))))
            if np.median(np.linalg.norm(src-dst, axis=1)) < 3:
                return "Gleiche Ansicht"
            H = transform @ local
            H /= H[2, 2]
            break
        else:
            if self.refs:
                return "Kein Anschluss"
            self.image = im
        row["toReference"] = H.tolist()
        self.refs = (self.refs + [(xy, des, H)])[-8:]
        return "Registriert"


def stations(path, unit):
    if path.suffix.lower() in (".pcd", ".las", ".laz", ".ply"):
        if unit not in ("m", "mm"):
            raise ValueError("Einheit der Punktwolke wählen")
        if path.suffix.lower()==".pcd":
            from pypcd4 import PointCloud
            cloud=PointCloud.from_path(path)
            xyz=cloud.numpy(("x","y","z")).astype(float)
        elif path.suffix.lower()==".ply":
            try:
                from plyfile import PlyData
            except ImportError as err:
                raise ValueError("PLY · Rechenwerkzeuge um plyfile ergänzen") from err
            # Keep original vertex order. Do not sample mesh faces as measurements.
            with path.open("rb") as file:
                ply=PlyData.read(file)
                if "vertex" not in ply:
                    raise ValueError("PLY · Punktliste vertex fehlt")
                v=ply["vertex"].data
                if any(k not in v.dtype.names or v[k].dtype.kind not in "iuf" for k in "xyz"):
                    raise ValueError("PLY · x, y und z als einzelne Zahlen je Punkt erforderlich")
                xyz=np.column_stack([v[k] for k in "xyz"]).astype(np.float64,copy=False)
        else:
            import laspy
            with laspy.open(path,laz_backend=laspy.LazBackend.Lazrs) as source:
                if source.header.are_points_compressed and not laspy.LazBackend.Lazrs.is_available():
                    raise ValueError("LAZ · Rechenwerkzeuge um lazrs ergänzen")
                cloud=source.read()
                if len(cloud.points)!=source.header.point_count:
                    raise ValueError("LAS/LAZ · Punktfolge unvollständig")
                xyz=cloud.xyz
        if not len(xyz) or not np.isfinite(xyz).all():
            raise ValueError(f"{path.name} · Punktfolge leer oder nicht endlich")
        yield xyz/1000 if unit=="mm" else xyz
    elif path.suffix.lower() == ".e57":
        import pye57
        data = pye57.E57(str(path))
        for index in range(data.scan_count):
            scan = data.read_scan(index, transform=True, ignore_missing_fields=True)
            yield np.column_stack([scan["cartesian"+axis] for axis in "XYZ"])
    else:
        if unit not in ("m", "mm"):
            raise ValueError("Einheit für XYZ wählen")
        yield np.loadtxt(path, usecols=(0, 1, 2), ndmin=2) / (1000 if unit == "mm" else 1)


def plane(points):
    if len(points) < 100 or not np.isfinite(points).all():
        raise ValueError("Ungültige Station")
    # Vertical wall, project along the principal horizontal direction.
    center = np.median(points[:, :2], axis=0)
    xy = points[:, :2] - center
    axis = np.linalg.eigh(np.cov(xy.T))[1][:, -1]
    if axis[np.argmax(abs(axis))] < 0:
        axis *= -1
    dist = xy @ np.array([-axis[1], axis[0]])
    keep = abs(dist - np.median(dist)) <= .025
    if keep.mean() < .75:
        raise ValueError("Wandbereich enger zuschneiden oder Einheit prüfen")
    x, z = (xy @ axis)[keep], points[keep, 2]
    width, height = float(np.ptp(x)), float(np.ptp(z))
    if not (.3 < width < 100 and .3 < height < 20):
        raise ValueError("Unplausible Maße · m/mm prüfen")
    raster = np.zeros((max(2, round(height/width*400)), 400), np.uint8)
    raster[np.rint((z.max()-z)/height*(len(raster)-1)).astype(int),
           np.rint((x-x.min())/width*399).astype(int)] = 255
    raster = cv.morphologyEx(raster, cv.MORPH_CLOSE, np.ones((11, 11), np.uint8))
    return raster, dict(width=width, height=height, axis=axis.tolist(), center=center.tolist(),
                        xMin=float(x.min()), zMin=float(z.min()), points=len(points), used=int(keep.sum()),
                        residual95=float(np.percentile(abs(dist[keep]-np.median(dist)), 95)))


def opening(image):
    h, w = image.shape
    contours, _ = cv.findContours(cv.Canny(image, 40, 120), cv.RETR_LIST, cv.CHAIN_APPROX_SIMPLE)
    boxes = []
    for c in contours:
        x, y, a, b = cv.boundingRect(c)
        if x > 1 and x+a < w-1 and y > 1 and y+b < h-1 and cv.contourArea(c) > .7*a*b > .015*w*h:
            boxes.append((a*b, [x/w, (h-y-b)/w, a/w, b/w]))
    return max(boxes)[1] if boxes else [0.]*4


def analyze(job):
    reg = Registration()
    rows, scans, files = [], [], []
    for path in map(Path, job["paths"]):
        if path.suffix.lower() not in SCANS+PHOTOS+VIDEO:
            raise ValueError(f"{path.name} · {FORMATS} wählen")
        if not path.is_file():
            raise ValueError(f"{path.name} fehlt")
        sha = digest(path)
        if sha in files:
            rows.append(dict(file=path.name, sha=sha, status="Duplikat"))
            continue
        files.append(sha)
        if path.suffix.lower() in SCANS:
            for i, points in enumerate(stations(path, job["unit"])):
                raster, meta = plane(points)
                scans.append((raster, meta))
                rows.append(dict(file=path.name, sha=sha, station=i, status="Station",
                                 planeOffset=float(np.median((points[:, :2]-meta["center"]) @
                                     np.array([-meta["axis"][1],meta["axis"][0]]))), **meta))
        else:
            for im, meta in frames(path):
                row = dict(file=path.name, sha=sha, **meta)
                row["status"] = reg.add(im, row)
                rows.append(row)
                if len(rows) > 800:
                    raise ValueError("Bitte kürzeren Ausschnitt wählen")
        if digest(path) != sha:
            raise ValueError("Quelle wurde geändert")
    if any(not any(row["status"] in ("Registriert","Gleiche Ansicht") and row["sha"] == sha for row in rows)
           for sha in {r["sha"] for r in rows if "seconds" in r}):
        raise ValueError("Video ohne verwertbaren Anschluss · separat auswerten")
    if not scans and reg.image is None:
        raise ValueError("Keine geeignete Wandansicht")
    ref = reg.image if reg.image is not None else scans[0][0]
    ratio = len(ref)/ref.shape[1]
    width = scans[0][1]["width"] if scans else 0
    for _, m in scans:
        m_error = max(abs(m["width"]-width), abs(m["height"]-ratio*width))
        if m_error > .05:
            raise ValueError("Wandgrenzen passen nicht zusammen · Zuschnitt und Maßstab prüfen")
    preview = cv.resize(ref, (540, max(1, round(540*ratio))))
    return dict(rows=rows, ratio=ratio, width=width, box=opening(ref),
                preview=cv.imencode(".jpg", preview)[1].tobytes().hex())


def export_ifc(job):
    import ifcopenshell as ifc
    import ifcopenshell.api as api
    import uuid
    model = ifc.file(schema="IFC4")

    def create(kind, name):
        obj = api.run("root.create_entity", model, ifc_class="Ifc"+kind, name=name)
        obj.GlobalId = ifc.guid.compress(uuid.uuid5(uuid.NAMESPACE_URL, job["id"]+"/"+kind).hex)
        return obj

    project = create("Project", "Survey")
    api.run("unit.assign_unit", model, units=[api.run("unit.add_si_unit", model, unit_type="LENGTHUNIT")])
    context = api.run("context.add_context", model, context_type="Model")
    body = api.run("context.add_context", model, context_type="Model", context_identifier="Body",
                   target_view="MODEL_VIEW", parent=context)
    parent = project
    for kind in ("Site", "Building", "BuildingStorey"):
        child = create(kind, job["level"] if kind == "BuildingStorey" else kind)
        api.run("aggregate.assign_object", model, products=[child], relating_object=parent)
        parent = child
    width, height, depth, x, z, a, b = job["geometry"]
    wall = create("Wall", job["id"])
    hole = create("OpeningElement", job["id"]+"/O")
    api.run("spatial.assign_container", model, products=[wall], relating_structure=parent)
    for obj, length, high, thick, offset in [(wall, width, height, depth, (0,0,0)),
                                              (hole, a, b, depth+.02, (x,-.01,z))]:
        rep = api.run("geometry.add_wall_representation", model, context=body, length=length,
                      height=high, thickness=thick)
        api.run("geometry.assign_representation", model, product=obj, representation=rep)
        matrix = np.eye(4)
        matrix[:3, 3] = offset
        api.run("geometry.edit_object_placement", model, product=obj, matrix=matrix)
    api.run("feature.add_feature", model, feature=hole, element=wall)
    text = model.to_string()
    back = ifc.file.from_string(text)
    assert back.by_guid(hole.GlobalId).VoidsElements[0].RelatingBuildingElement == back.by_guid(wall.GlobalId)
    return dict(text=text, wall=wall.GlobalId, opening=hole.GlobalId)


if __name__ == "__main__":
    try:
        job = json.loads(sys.stdin.buffer.read())
        result = export_ifc(job) if "geometry" in job else analyze(job)
        print(json.dumps(result, allow_nan=False))
    except Exception as error:
        print(json.dumps(dict(error=str(error) or type(error).__name__)))
