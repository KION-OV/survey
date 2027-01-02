"""Geometrischer Vergleich einer XYZ-Station mit unabhängigen IFC-Wandkörpern.

Beide Dateien müssen bereits in demselben rechtshändigen metrischen Bezug liegen.
Der Vergleich erfolgt nach der Erkennung. Die Referenz gelangt weder in die
Aufnahme noch in die Auswertung. Kein Ersatz für geodätische Kontrollpunkte.
"""

import argparse
import hashlib
import json
from pathlib import Path
import tempfile
import zipfile

import cv2 as cv
import ifcopenshell
import ifcopenshell.geom
import numpy as np


def originals(path):
    if path.suffix.casefold() == ".zip":
        with zipfile.ZipFile(path) as archive:
            choice = [name for name in archive.namelist()
                      if Path(name).name.casefold().startswith("pointcloud")
                      and name.casefold().endswith((".txt", ".xyz"))]
            if len(choice) != 1:
                raise ValueError("Eine eindeutige Datei pointcloud*.txt oder pointcloud*.xyz angeben.")
            with archive.open(choice[0]) as stream:
                return np.loadtxt(stream, usecols=(0, 1, 2), ndmin=2)
    with path.open("rb") as stream:
        return np.loadtxt(stream, usecols=(0, 1, 2), ndmin=2)


def scan(path, resolution):
    cv.setNumThreads(1)
    src = Path(__file__).resolve().parents[1] / "src"
    worker = {"__name__": "probe", "SFM": (src / "sfm.py").read_text("utf8")}
    for name in ("pilot.py", "spatial.py", "bildkanten.py", "scan.py"):
        file = src / name
        exec(compile(file.read_text("utf8"), str(file), "exec"), worker)
    points = originals(path)
    if (len(points) < 12 or not np.isfinite(points).all()
            or not .05 < np.linalg.norm(np.ptp(points, axis=0)) < 2000):
        raise ValueError("Ungültige Koordinaten oder Maßstab der Station.")
    rows, grid = worker["local_rows"](points, resolution)
    stats = dict(originalRows=len(points), usedRows=len(rows), gridM=grid,
                 rowHash=hashlib.sha256(rows.astype("<i8").tobytes()).hexdigest())
    # Nur die gewählten Originalzeilen durch den Dateileser schicken. Damit
    # bleibt der temporäre Plattenbedarf auch für große Archive begrenzt.
    with tempfile.TemporaryDirectory(prefix="survey-scan-") as directory:
        worker["cache"] = lambda: Path(directory)
        xyz = Path(directory) / "station.xyz"
        np.savetxt(xyz, points[rows], fmt="%.17g")
        del points
        paths = [str(xyz)]
        capture = worker["spatial"](dict(action="capture", paths=paths, unit="m"))
        result = worker["spatial"](dict(action="local_scan", group=capture["groups"][0],
                                        file=capture["files"][0], paths=paths, resolution=resolution))
    if (result["passed"] or result["frame"] != "station" or result["used"] != len(rows)
            or any(i["holes"] or i["quality"]["controlMaxM"] is not None for i in result["items"])):
        raise ValueError("Unzulässige Freigabe oder abweichende Stichprobe in der Stationsvorschau.")
    stats["openGaps"] = sum(len(i["quality"].get("unresolved", [])) for i in result["items"])
    return stats, [i["geom"] for i in result["items"] if i["kind"] == "Wand"]


def reference(path):
    file = ifcopenshell.open(str(path))
    settings = ifcopenshell.geom.settings()
    settings.set(settings.USE_WORLD_COORDS, True)
    walls = []
    for wall in file.by_type("IfcWall"):
        # Geometrie in Weltkoordinaten, Länge und Dicke aus dem kleinsten
        # umschließenden Rechteck. Die Kennzahl gilt für gerade Wandkörper.
        shape = ifcopenshell.geom.create_shape(settings, wall)
        xyz = np.asarray(shape.geometry.verts, dtype=float).reshape(-1, 3)
        lower, upper = xyz[:, 2].min(), xyz[:, 2].max()
        center, span, angle = cv.minAreaRect(np.asarray(xyz[:, :2], np.float32))
        if min(span) <= 0 or upper <= lower:
            raise ValueError(f"Wand #{wall.id()} hat keinen auswertbaren Körper.")
        heading = np.radians(angle + (90 if span[0] < span[1] else 0))
        tangent = np.array([np.cos(heading), np.sin(heading)])
        walls.append((np.asarray(center), tangent, max(span), min(span), lower, upper))
    if not walls:
        raise ValueError("Keine IFC-Wandkörper.")
    return walls


def union_length(parts):
    length = end = 0.
    for a, b in sorted(parts):
        length += max(0., b - max(a, end))
        end = max(b, end)
    return length


def compare(proposals, walls):
    matches = set()
    lengths, overlap, errors = [], [], []
    for center, tangent, length, thickness, lower, upper in walls:
        normal = np.array([-tangent[1], tangent[0]])
        segments = []
        for i, (x, y, z, angle, width, height, _) in enumerate(proposals):
            u = np.array([np.cos(np.radians(angle)), np.sin(np.radians(angle))])
            if abs(normal @ u) > np.sin(np.radians(3.)):
                continue
            if min(upper, z + height) - max(lower, z) < .5 * (upper - lower):
                continue
            origin = np.array([x, y]) - center
            start = tangent @ origin + length / 2
            left, right = sorted((start, start + width * (tangent @ u)))
            a, b = max(0., left), min(length, right)
            if b - a < min(.6, length / 2):
                continue
            midpoint = origin + u * (((a + b) / 2 - start) / (tangent @ u))
            error = abs(abs(normal @ midpoint) - thickness / 2)
            if error > .1:
                continue
            segments.append((a, b))
            matches.add(i)
            errors.append(error)
        lengths.append(length)
        overlap.append(union_length(segments))
    return dict(verticalSurfaces=len(proposals), matchedSurfaces=len(matches),
                referenceWalls=len(walls),
                halfCovered=int(np.count_nonzero(np.array(overlap) >= .5 * np.array(lengths) - 1e-8)),
                coveredM=round(sum(overlap), 3), referenceM=round(sum(lengths), 3),
                coveredFraction=round(sum(overlap) / sum(lengths), 5),
                medianLateralMm=round(float(np.median(errors)) * 1000, 1) if errors else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("station", type=Path, help="XYZ in Metern oder ISPRS-Archiv mit einer Punktwolke")
    parser.add_argument("ifc", type=Path, help="IFC im selben Bezug")
    parser.add_argument("--toleranz-mm", type=float, required=True, help="Ebenentoleranz in Millimetern")
    args = parser.parse_args()
    if not 1 <= args.toleranz_mm <= 150:
        parser.error("Ebenentoleranz zwischen 1 und 150 mm erforderlich.")
    stats, proposals = scan(args.station, args.toleranz_mm / 1000)
    stats.update(compare(proposals, reference(args.ifc)))
    print(json.dumps(dict(previewOnly=True, toleranceMm=args.toleranz_mm, **stats), indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
