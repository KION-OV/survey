"""Lokale Auswertung von Herz-Jesu-P8 (Strecha et al., CVPR 2008).

https://documents.epfl.ch/groups/c/cv/cvlab-unit/www/data/multiview/denseMVS.html
Die Fotos gehen allein an SURVEY. Für einen eigenen Vergleich liefert die
publizierte Kamera von Bild 0003 die Verbindung zum Lasermodell. Das ist
keine Bewertung nach dem offiziellen Verfahren für dichte Dreiecksnetze.
"""
import argparse
import bz2
import hashlib
from pathlib import Path
import tarfile
import tempfile

import cv2 as cv
import numpy as np


source = Path(__file__).resolve().parents[1] / "src"
space = {"__name__": "probe", "SFM": (source / "sfm.py").read_text("utf8")}
for src in ("pilot.py", "spatial.py", "bildkanten.py", "scan.py"):
    exec(compile((source / src).read_text("utf8"), str(source / src), "exec"), space)
cv.setNumThreads(1)

files = {
    "herzjesu_dense_images.tar.gz": "875bc1fb0f928d39f6ebcbc5c62fd8fde379a059ce34be97b5e36f55cb5f07cd",
    "herzjesu_dense_cameras.tar.gz": "6362513b483ca75704f2e5600d7c715c9ba9d306c84c3e691802e7f99488cbcc",
    "herzjesu.ply.bz2": "2438fb1fce6e58299bde085dc4b2a536bfb86117eec59d7357573311a16e08a7",
}


def original(folder, name):
    path = folder / name
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(4 << 20), b""):
            digest.update(chunk)
    if digest.hexdigest() != files[name]:
        raise ValueError(f"{name} stimmt nicht mit der verwendeten Ausgabe überein.")
    return path


def photos(folder, work):
    prefix = "herzjesu_dense/urd/"
    paths = []
    with tarfile.open(original(folder, "herzjesu_dense_images.tar.gz"), "r:gz") as archive:
        for i in range(8):
            path = work / f"{i:04d}.png"
            path.write_bytes(archive.extractfile(prefix + path.name).read())
            paths.append(path)
    return paths


def reference(folder):
    with tarfile.open(original(folder, "herzjesu_dense_cameras.tar.gz"), "r:gz") as archive:
        text = archive.extractfile("herzjesu_dense/urd/0003.png.camera").read().decode("ascii")
    values = np.fromstring(text, sep=" ")
    if len(values) != 26 or values[9:12].any() or tuple(values[24:]) != (3072, 2048):
        raise ValueError("Kameraparameter für Bild 0003 prüfen.")
    k = values[:9].reshape(3, 3)
    r = values[12:21].reshape(3, 3)
    np.testing.assert_allclose(r.T @ r, np.eye(3), atol=4e-6)
    return k, r, values[21:24]


def measured(folder):
    with bz2.open(original(folder, "herzjesu.ply.bz2"), "rb") as f:
        header = [f.readline().strip() for _ in range(9)]
        if header[2] != b"element vertex 18101559" or header[-1] != b"end_header":
            raise ValueError("Unerwarteter Aufbau des Lasermodells.")
        vertices = np.loadtxt(f, dtype=np.float32, max_rows=18101559, encoding="ascii")
    if vertices.shape != (18101559, 3) or not np.isfinite(vertices).all():
        raise ValueError("Unvollständiges Lasermodell.")
    return vertices


def visible(points, k, r, center, width, height):
    # Pro Bildpixel nur der vorderste projizierte Netzknoten. Die
    # Dreiecksflächen werden weder geschnitten noch interpoliert.
    depth = np.full(width * height, np.inf)
    ids = np.full(width * height, -1, dtype=np.int32)
    for start in range(0, len(points), 250000):
        part = points[start:start + 250000]
        uvw = (part - center) @ r @ k.T
        z = uvw[:, 2]
        x, y = np.floor(uvw[:, :2] / np.maximum(z[:, None], 1e-8)).T
        use = np.flatnonzero((z > 0) & (x >= 0) & (x < width) & (y >= 0) & (y < height))
        pix = (y[use] * width + x[use]).astype(int)
        np.minimum.at(depth, pix, z[use])
        near = depth[pix] == z[use]
        ids[pix[near]] = start + use[near]
    return depth.reshape(height, width), ids.reshape(height, width)


def comparisons(capture, cloud, camera):
    group, = capture["groups"]
    cam, = [int(n) for n, v in group["cameras"].items() if v["view"] == "000003.jpg"]
    image = capture["files"][3]
    if len(group["cameras"]) != 8 or image["file"] != "0003.png":
        raise ValueError("Der Bildverband ist unvollständig oder anders geordnet.")
    k, r, center = camera
    width, height = 3072, 2048
    xyz = space["read_cloud"](group["key"])
    buf = space["read_cloud"](group["tracks"]).ravel()
    tracks = buf[:len(buf) // 4 * 4].reshape(-1, 4)
    images = space["ImageTracks"](group, space["capture_metadata"](capture["files"])[1], set(), xyz, False)
    rows = tracks[tracks[:, 1] == cam]
    indices = rows[:, 0].astype(int)
    if len(indices) != len(set(indices)):
        raise ValueError("Mehrfacher Bildpunkt in derselben Ansicht.")
    good = images.usable[indices] & (np.diff(images.offset)[indices] >= 3)
    size = image["observations"][0]["viewSize"]
    uv = rows[good, 2:4] * [width, height] / size
    print("Modellpunkte", len(xyz), "in Bild 0003", len(rows), "mindestens drei Ansichten", len(uv))
    depth, vertex = visible(cloud, k, r, center, width, height)
    matches = []
    # Nur die sichtbare Referenz und die gemessene Bildlage zur Auswahl
    # verwenden. Die 3D-Abweichung spielt hier noch keine Rolle.
    for i, (u, v) in zip(indices[good], uv):
        x, y = int(u), int(v)
        if not (1 <= x < width - 1 and 1 <= y < height - 1):
            continue
        patch = depth[y - 1:y + 2, x - 1:x + 2]
        depths = patch[np.isfinite(patch)]
        if len(depths) < 3 or np.ptp(depths) > .03:
            continue
        vs = vertex[y - 1:y + 2, x - 1:x + 2].ravel()
        vs = vs[vs >= 0]
        p = (cloud[vs] - center) @ r @ k.T
        err = np.linalg.norm(p[:, :2] / p[:, 2:] - [u, v], axis=1)
        j = err.argmin()
        if err[j] <= 1.5:
            matches.append((i, vs[j], u, v))
    if len(matches) < 10:
        raise ValueError("Zu wenige Referenzpunkte.")
    data = np.array(matches, dtype=float)
    grid = np.array([[x, y] for y in (.18, .5, .82) for x in (.18, .5, .82)])
    numbers = [int(np.argmin(np.linalg.norm(data[:, 2:4] / [width, height] - p, axis=1))) for p in grid]
    if len(set(data[numbers, 1])) != 9 or len(set(data[numbers, 0])) != 9:
        raise ValueError("Pass- und Kontrollpunkte sind nicht eindeutig getrennt.")
    return data, numbers


def evaluate(capture, cloud, matched, numbers, paths):
    ids = matched[:, 0].astype(int)
    vertices = matched[:, 1].astype(int)
    # Drehung um X zur aufrechten Darstellung. Abstände und Orientierung
    # des rechtshändigen Koordinatensystems bleiben erhalten.
    targets = np.asarray(cloud[vertices], float) * [1., -1., -1.]
    checks = [1, 3, 5, 7]
    refs = [dict(group=0, label=f"{i + 1}", index=int(ids[n]), target=targets[n].tolist(), check=i in checks)
            for i, n in enumerate(numbers)]
    distances = []
    for label, a, b in [("H", 3, 5), ("V", 1, 7)]:
        u, v = numbers[a], numbers[b]
        distances.append(dict(group=0, label=label, indices=[int(ids[u]), int(ids[v])],
                              measured=float(np.linalg.norm(targets[u] - targets[v]))))
    settings = dict(**capture, refs=refs, action="fit", paths=list(map(str, paths)),
                    distances=distances, limit=.03, resolution=.03)
    result = space["register"](settings)
    reg, = result["registration"]
    print("Einpassung", result["passed"], "5 Passpunkte max mm", round(reg["fitMax"] * 1e3, 1),
          "4 Kontrollpunkte max mm", round(reg["checkMax"] * 1e3, 1),
          "RMS mm", round(reg["checkSummary"]["rmsM"] * 1e3, 1))
    print("Strecken derselben Kontrollen (Länge in m, Differenz in mm)",
          [(v["label"], round(v["lengthM"], 3), round(v["deltaM"] * 1e3, 1)) for v in reg["distances"]])
    print("Flächenvorschläge", len(result["items"]),
          "davon lückenhaft", sum(bool(i["quality"].get("sparse")) for i in result["items"]))
    for n, e in zip(numbers, reg["errors"]):
        print(e["label"], "Kontrolle" if e["check"] else "Einpassung", "Quelle", ids[n],
              "Netzknoten", vertices[n], "Abweichung in mm", round(e["residual"] * 1000, 2))

    # Weder dieselbe Bildspur noch denselben Laserknoten erneut mitzählen.
    xyz = space["read_cloud"](capture["groups"][0]["key"])
    difference = space["transform"](xyz[ids], np.array(reg["matrix"])) - targets
    keep = ~np.isin(ids, ids[numbers]) & ~np.isin(vertices, vertices[numbers])
    mm = np.linalg.norm(difference[keep], axis=1) * 1e3
    if not len(mm):
        raise ValueError("Keine weiteren Vergleichspunkte.")
    print("Weitere Paare", len(mm), "p50, p95 und Maximum in mm", np.round(np.percentile(mm, [50, 95, 100]), 1))
    print("Innerhalb 30 mm", int((mm <= 30).sum()), f"({100 * np.mean(mm <= 30):.2f} %)")
    changed = [dict(ref) for ref in refs]
    change = checks[0]
    changed[change]["target"] = (np.array(refs[change]["target"]) + [0., 0., .15]).tolist()
    rejected = space["register"](dict(settings, refs=changed))
    if rejected["passed"] or rejected["items"]:
        raise ValueError("Kontrolle mit 150 mm Versatz nicht gesperrt.")
    np.testing.assert_array_equal(rejected["registration"][0]["matrix"], reg["matrix"])
    print("Kontrolle mit 150 mm Versatz gesperrt. Einpassung unverändert.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path, help="Lokale EPFL-Originalarchive für Herz-Jesu-P8")
    folder = parser.parse_args().ordner
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        space["cache"] = lambda: work
        paths = photos(folder, work)
        capture = space["ingest"](dict(paths=list(map(str, paths)), unit="m", sameLens=True))
        cloud = measured(folder)
        matched, numbers = comparisons(capture, cloud, reference(folder))
        evaluate(capture, cloud, matched, numbers, paths)


if __name__ == "__main__":
    main()
