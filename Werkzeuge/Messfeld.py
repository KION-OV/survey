"""Synthetische Messprobe für Fotos, Videobilder, Laserscan und ihren gemeinsamen Bezug.
Alle Originale und Zwischendaten entstehen in einem temporären Verzeichnis.
Die Prüfung ist keine Genauigkeitsaussage für Aufnahmegeräte oder reale Gebäude.
"""

from pathlib import Path
import argparse
import math
import tempfile
import time
import numpy as np
import cv2 as cv
import av

source = Path(__file__).resolve().parents[1] / "src"
space = {"__name__": "probe", "SFM": (source / "sfm.py").read_text("utf8")}
for src in ("pilot.py", "spatial.py", "bildkanten.py", "scan.py"):
    exec(compile((source / src).read_text("utf8"), str(source / src), "exec"), space)
cv.setNumThreads(1)
W, H = 1000, 760
f = 1160
K = np.array([[f, 0, W / 2 - 0.5], [0, f, H / 2 - 0.5], [0, 0, 1.0]], float)
rng = np.random.default_rng(10849)


def pose(n):
    x = 1.48 * np.sin((n / 16 - 0.5) * math.pi)
    y = 0.32 * np.sin(0.66 * n)
    z = 1.50 + 0.34 * np.cos(0.48 * n)
    t = np.arctan2(-x, 5.75 - y)
    e = math.atan2(1.48 - z, 4.8 - y)
    c = np.array([x, y, z])
    st, ct = np.sin(t), np.cos(t)
    se, ce = np.sin(e), np.cos(e)
    R = np.array([[ct, -st, 0], [st * se, ct * se, -ce], [st * ce, ct * ce, se]])
    return c, R


# Five planes and a textureless patch. The scan omits this patch.
# No model dimensions are passed to SURVEY.
faces = [
    np.array(p, dtype=float)
    for p in [
        [[-2.2, 5, 3], [2.2, 5, 3], [2.2, 5, 0], [-2.2, 5, 0]],
        [[-2.2, 0.1, 3], [-2.2, 5, 3], [-2.2, 5, 0], [-2.2, 0.1, 0]],
        [[2.2, 5, 3], [2.2, 0.1, 3], [2.2, 0.1, 0], [2.2, 5, 0]],
        [[-2.2, 5, 0], [2.2, 5, 0], [2.2, 0.1, 0], [-2.2, 0.1, 0]],
        [[-2.2, 0.1, 3], [2.2, 0.1, 3], [2.2, 5, 3], [-2.2, 5, 3]],
    ]
]


def tex(i):
    tex = np.full((720, 1080), 118, np.float32)
    for r, amp in [(2, 26), (5, 30), (19, 16), (55, 12)]:
        tex += (
            cv.resize(
                rng.standard_normal((720 // r, 1080 // r)).astype(np.float32),
                (1080, 720),
                interpolation=cv.INTER_CUBIC,
            )
            * amp
        )
    for _ in range(600):
        uv = tuple(rng.integers(10, [1070, 710]).tolist())
        cv.circle(tex, uv, rng.integers(2, 11), float(rng.integers(30, 220)), rng.choice([-1, 1, 2]))
    if i == 0:
        a, b = int((-0.7 + 2.2) / 4.4 * 1080), int((0.45 + 2.2) / 4.4 * 1080)
        tex[168:509, a:b] = 238
    return np.clip(tex, 3, 252).astype(np.uint8)


textures = [tex(i) for i in range(len(faces))]


def render(n):
    c, R = pose(n)
    out = np.full((H, W), 99, np.uint8)
    for i, pl in enumerate(faces):
        # Ray/plane homography remains valid for the parts of a plane crossing camera Z=0.
        plane = K @ R @ np.column_stack(((pl[1] - pl[0]) / 1079, (pl[3] - pl[0]) / 719, pl[0] - c))
        m = cv.warpPerspective(np.ones_like(textures[i]), plane, (W, H), flags=cv.INTER_NEAREST) > 0
        out[m] = cv.warpPerspective(
            textures[i], plane, (W, H), flags=cv.INTER_LINEAR, borderMode=cv.BORDER_REFLECT
        )[m]
    return out


def truth(n, u, v):
    """Intersect the synthetic camera ray with the known planes, without using the reconstruction fit."""
    c, R = pose(n)
    ray = R.T @ np.array([(u - W * 0.5) / f, (v - H * 0.5) / f, 1])
    dist = []
    for j, l in [(0, 2.2), (0, -2.2), (1, 5), (2, 3), (2, 0)]:
        if abs(ray[j]) > 1e-8:
            d = (l - c[j]) / ray[j]
            if d > 0:
                dist.append(d)
    return c + ray * min(dist)


def controls(idx, group, files, cloud):
    """Six constraints and five independent holdouts, using distinct track IDs."""
    if group["metric"]:
        data = list(enumerate(cloud))
    else:
        _, views = space["capture_metadata"](files)
        order = {}
        for k, cam in group["cameras"].items():
            meta = views[cam["view"]][1]
            n = round(meta["seconds"] * 2) * 2 + 1 if "seconds" in meta else int(Path(meta["file"]).stem)
            order[int(k)] = n
        obs = {}
        flat = space["read_cloud"](group["tracks"]).ravel()
        for row, view, u, v in flat[: len(flat) // 4 * 4].reshape(-1, 4):
            obs.setdefault(int(row), []).append(truth(order[int(view)], u, v))
        data = [
            (n, np.mean(pos, axis=0))
            for n, pos in obs.items()
            if len(pos) >= 3 and np.ptp(pos, axis=0).max() < 0.013
        ]
    pt = np.array([v for _, v in data])
    refs = []
    targets = [
        (-1.85, 5, 0.28),
        (-1.92, 5, 2.7),
        (1.85, 5, 2.61),
        (1.85, 5, 0.2),
        (-2.2, 3.8, 1.1),
        (2.2, 4.12, 1.6),
        (-1.36, 5, 1.63),
        (1.35, 5, 1.55),
        (0.8, 5, 0.46),
        (-0.78, 5, 2.68),
        (0.42, 4.37, 0.0),
    ]
    keys = set()
    for k, target in enumerate(targets):
        j = np.linalg.norm(pt - target, axis=1).argmin()
        point, x = data[j]
        if point in keys:
            raise ValueError("Kein eigener Kontrollpunkt verfügbar")
        keys.add(point)
        refs.append(
            dict(group=idx, index=int(point), label="G%d-%d" % (idx, k), target=x.tolist(), check=k >= 6)
        )
    return refs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--lauf",
        action="append",
        choices=["Scan", "Fotos", "Video", "Gemischt"],
        help="Nur diesen Weg prüfen. Ohne Auswahl laufen alle vier.",
    )
    parser.add_argument(
        "--mit-protokoll", action="store_true",
        help="Die bekannte Kamera des künstlichen Messfeldes für alle Bilder fest vorgeben.",
    )
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Die Messprobe benötigt aktive Prüfbedingungen.")
    with tempfile.TemporaryDirectory(prefix="survey-synthetic-") as work:
        folder = Path(work)
        depot = folder / "cache"
        depot.mkdir()
        space["cache"] = lambda: depot
        u, z = np.meshgrid(np.linspace(-2.2, 2.2, 111), np.linspace(0, 3, 76))
        ok = ~((u > -0.7) & (u < 0.45) & (z > 0.88) & (z < 2.30))
        wall = np.column_stack([u[ok], np.zeros(ok.sum()) + 5, z[ok]])
        v, h = np.meshgrid(np.linspace(3, 5, 51), np.linspace(0, 3, 76))
        side = np.column_stack([v.ravel() * 0 + 2.2, v.ravel(), h.ravel()])
        cloud = np.vstack([wall, side, side + [-4.4, 0, 0]])
        laser = folder / "scans.xyz"
        np.savetxt(laser, cloud, fmt="%.5f")
        photos = []
        clip = folder / "gang.mp4"
        with av.open(str(clip), mode="w") as video:
            stream = video.add_stream("mpeg4", rate=2)
            stream.width, stream.height = W, H
            stream.bit_rate = 2500000
            stream.pix_fmt = "yuv420p"
            for n in range(17):
                image = render(n)
                if n % 2 == 0:
                    path = folder / f"{n}.jpg"
                    path.write_bytes(cv.imencode(".jpg", image, [cv.IMWRITE_JPEG_QUALITY, 97])[1].tobytes())
                    photos.append(path)
                else:
                    video.mux(stream.encode(av.VideoFrame.from_ndarray(image, format="gray")))
            video.mux(stream.encode())
        for name, paths in [
            ("Scan", [laser]),
            ("Fotos", photos),
            ("Video", [clip]),
            ("Gemischt", photos[::2] + [clip, laser]),
        ]:
            if args.lauf and name not in args.lauf:
                continue
            t = time.time()
            print("BEGINN", name, flush=True)
            process = dict(paths=list(map(str, paths)), unit="m")
            if args.mit_protokoll and name != "Scan":
                process.update(
                    sameLens=True,
                    knownCamera=dict(
                        source="Synthetische Messfeldkamera",
                        imagePx=[W, H], sensorMm=[W / 100, H / 100],
                        focalMm=float(K[0, 0]) / 100, principalMm=[W / 200, H / 200],
                        correctionMm=[0.0, 0.0],
                    ),
                )
            cap = space["ingest"](process)
            for group in cap["groups"]:
                if not group["metric"]:
                    assert group.get("knownCamera") == process.get("knownCamera")
            assert len(cap["groups"]) == (2 if name == "Gemischt" else 1)
            assert sum(g["metric"] for g in cap["groups"]) == int(name in ("Scan", "Gemischt"))
            refs = []
            print(
                "Gruppen",
                len(cap["groups"]),
                "ausgelassen",
                [
                    (f["file"], o["reason"])
                    for f in cap["files"]
                    for o in f.get("observations", [])
                    if o.get("reason")
                ],
                flush=True,
            )
            for i, g in enumerate(cap["groups"]):
                refs += controls(i, g, cap["files"], cloud)
                print(
                    "Quelle",
                    i,
                    "metric",
                    g["metric"],
                    "size",
                    g["size"],
                    "cameras",
                    len(g.get("cameras", {})),
                    flush=True,
                )
            job = dict(groups=cap["groups"], files=cap["files"], refs=refs, limit=0.03, resolution=0.03)
            data = space["register"](job)
            assert data["passed"] and len(data["registration"]) == len(job["groups"])
            assert all(
                g["checkSummary"]["count"] >= 5 and g["checkMax"] < job["limit"]
                for g in data["registration"]
            )
            print(
                "Größte Kontrollabweichung je Verband in mm",
                [round(r["checkMax"] * 1000, 3) for r in data["registration"]],
            )
            walls = [e for e in data["items"] if e["kind"] == "Wand"]
            if name in ("Scan", "Gemischt"):
                assert np.allclose(sorted(g["geom"][4] for g in walls), [2.0, 2.0, 4.4], atol=0.01)
            contours = [
                (elem, u, e)
                for elem in walls
                for u in elem.get("quality", {}).get("unresolved", [])
                for e in u.get("imageContours", [])
            ]
            if name != "Scan":
                wall, record, contour = contours[0]
                assert len(contours) == 1 and not wall["holes"] and "infill" in record["issues"]
                x, z, w, h = contour["rect"]
                assert max(abs(z + wall["geom"][2] - 0.88), abs(w - 1.15), abs(h - 1.42)) < job["limit"]
                group = job["groups"][contour["group"]]
                assert contour["key"] == group["key"]
                cases = 0
                seen = set()
                for n, side in enumerate(contour["sides"]):
                    for v in side["views"]:
                        cam = next(c for c in group["cameras"].values() if c["view"] == v["view"])
                        f = next(f for f in job["files"] if f["sha"] == cam["sha"])
                        i = next(i for i, obs in enumerate(f["observations"]) if obs["view"] == v["view"])
                        edge = dict(
                            view=v["view"],
                            sha=cam["sha"],
                            side=n,
                            pts=v.get("pts"),
                            key=group["key"],
                            segments=[cam["imageEdges"][k] for k in v["lines"]],
                        )
                        param = dict(file=f, frame=i, paths=list(map(str, paths)), edge=edge)
                        result = space["frame_evidence"](param)
                        assert (
                            result["key"] == group["key"]
                            and result["pts"] == f["observations"][i].get("pts")
                            and result["side"] == n
                        )
                        if n not in seen:
                            assert (
                                cv.imdecode(
                                    np.frombuffer(bytes.fromhex(result["image"]), dtype=np.uint8),
                                    cv.IMREAD_COLOR,
                                )
                                is not None
                            )
                            seen.add(n)
                        cases += 1
                assert len(seen) == 4
                print(
                    name,
                    "Breite, Höhe, Unterkante in mm",
                    round(w * 1000, 1),
                    round(h * 1000, 1),
                    round((z + wall["geom"][2]) * 1000, 1),
                    cases,
                    "Originale zu 4 Kanten geprüft",
                )
            else:
                print(name, "Wandbreiten und Kontrollpunkte bestätigt")
            bad = [dict(r) for r in job["refs"]]
            e = next(r for r in bad if r["check"])
            e["target"] = [e["target"][0] + 0.15, *e["target"][1:]]
            negative = space["register"](dict(job, refs=bad))
            assert not negative["passed"] and not negative["items"]
            print("Kontrollpunkt um 150 mm verschoben · Ausgabe gesperrt · Laufzeit", round(time.time() - t, 1), "s")


if __name__ == "__main__":
    main()
