"""Gemeinsame 3D-Prüfung mit den vier gespeicherten synthetischen PLAN-Ständen.

Keine Suche nach Projekten oder installierten Programmen. Die Prüfungen laufen
nur auf isolierten Kopien der ausdrücklich übergebenen Testdateien.
"""
import argparse
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile


def grundlage(quelle: Path):
    packet = json.loads((quelle / "survey.candidates.json").read_bytes())
    request = packet["request"]
    wall, = packet["result"]["payload"]["items"]
    mobil = wall.get("witness") == "Synthetische Messung A" and (quelle / "Messbericht.txt").is_file()
    if mobil:
        hole, = wall["holes"]
        assert wall["target"] == "item/1" and hole["target"] == "item/2" and hole["id"] == "F"
        assert hole["rect"] == [1, .9, 1, 1]
        text = (quelle / "Messbericht.txt").read_text("utf-8")
        assert "900 ± 1 mm" in text and "902 ± 1 mm" in text
    elif (request["operationId"] != "plan-00000000000000000000000000000001"
          or wall["witness"] != "Synthetische Nachaufnahme"):
        raise ValueError("Nur für den synthetischen PLAN-Prüffall Nachaufnahme.")
    objekte = []
    vollstaendig = []
    for i, sub in enumerate([None, "", "Aenderung", "Ruecknahme"], 1):
        p = quelle / f"Stand-{i}.kplan"
        if not p.is_file() or p.stat().st_size > 1024 * 1024:
            raise ValueError("Synthetischer PLAN-Stand fehlt oder ist zu groß.")
        if sub is not None:
            beleg = json.loads((quelle / sub / "survey.receipt.json").read_bytes())
            assert all(beleg[k] == request[k] for k in ("projectId", "revisionId", "operationId", "snapshotHash"))
            assert {o["token"]: o["state"] for o in beleg["objects"]} == {
                "item/1": "undone" if i == 4 else "applied",
                "item/2": ["applied", "changed", "undone"][i - 2],
            }
        db = sqlite3.connect(p.as_uri() + "?mode=ro&immutable=1", uri=True)
        try:
            raw = db.execute("SELECT * FROM objects ORDER BY token").fetchall()
            vollstaendig.append(raw)
            rows = {k: json.loads(v)["item"] for k, *_, v in raw}
        finally:
            db.close()
        assert set(rows) == {"item/1", "item/2", "item/3"}
        assert rows["item/2"]["host"] == rows["item/3"]["host"] == rows["item/1"]["id"]
        objekte.append(rows)
    vor, nach, veraendert, ruecknahme = objekte
    assert vor == ruecknahme and vollstaendig[0] == vollstaendig[3]
    andere_hoehe = .94 if mobil else 1.0
    assert nach["item/2"]["sill"] == 0.9 and veraendert["item/2"]["sill"] == andere_hoehe
    assert {**nach, "item/2": {**nach["item/2"], "sill": andere_hoehe}} == veraendert
    if mobil:
        assert vor["item/2"]["sill"] == 1.0
        assert {**vor, "item/2": {**vor["item/2"], "sill": .9}} == nach
    # Im älteren PLAN-Prüffall wird auch der Träger verlegt. Deshalb die Station
    # der zweiten Öffnung entlang der Wand vergleichen, nicht deren Welt-Y.
    def nachbar(obj):
        wall, o = obj["item/1"], obj["item/3"]
        def rel(e):
            return tuple(o[e][k] - wall["a"][k] for k in ("x", "y"))
        return {**o, "a": rel("a"), "b": rel("b")}
    assert all(nachbar(obj) == nachbar(vor) for obj in objekte)
    return [quelle / f"Stand-{i}.kplan" for i in range(1, 5)]


def sichtpruefung(bilder):
    from PIL import Image, ImageChops
    for name in ("PLAN", "SURVEY"):
        views = []
        for i in range(1, 5):
            with Image.open(bilder / f"{name}-{i}.png") as im:
                views.append(im.convert("RGB"))
        w, h = views[0].size
        assert all(im.size == (w, h) for im in views)
        # 1280 × 720 logische Pixel, mit beliebiger durchgehender DPI-Skalierung.
        # Die Versionsangabe liegt außerhalb des verglichenen Modellbereichs.
        left, right = (0.03, 0.97) if name == "PLAN" else (0.23, 0.71)
        box = (int(left*w), int(0.27*h), int(right*w), int(0.89*h))
        view = [im.crop(box) for im in views]
        assert ImageChops.difference(view[0], view[3]).getbbox() is None
        delta = ImageChops.difference(view[1], view[2]).getbbox()
        assert delta and delta[2] < view[1].width / 2 and delta[3] - delta[1] > 4
        print(name, w, h, "Änderung nur am linken Fenster, Modellbereich nach Rücknahme pixelgleich")


def pruefen(a):
    quelle = a.fall.resolve()
    files = grundlage(quelle)
    programme = [a.plan.resolve(), a.survey.resolve()]
    if programme[0].samefile(programme[1]):
        raise ValueError("Zwei unterschiedliche Anwendungen auswählen.")
    bilder = a.bilder.resolve() if a.bilder else None
    if bilder:
        bilder.mkdir(exist_ok=False, parents=True)
    hashes = []
    with tempfile.TemporaryDirectory(prefix="3D Vergleich ") as tmp:
        ort = Path(tmp)
        for nr, orig in enumerate(files, 1):
            p = ort / orig.name
            data = orig.read_bytes()
            p.write_bytes(data)
            erg = []
            for name, exe in zip(["PLAN", "SURVEY"], programme):
                env = os.environ.copy()
                for var in ["APPDATA", "LOCALAPPDATA", "HOME", "USERPROFILE", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
                            "XDG_CACHE_HOME", "TEMP", "TMP", "TMPDIR"]:
                    path = ort / name / var
                    path.mkdir(parents=True, exist_ok=True)
                    env[var] = str(path)

                def run(*opts):
                    return subprocess.check_output([exe, p, "--plan-3d", *opts], cwd=ort, env=env, timeout=160)

                check = json.loads(run("--check"))
                assert check["schema"] == "kionov.ansicht3d/1" and check["objekte"] == 3 and check["dreiecke"] > 0
                erg.append(check)
                if bilder:
                    bild = bilder / f"{name}-{nr}.png"
                    run("--cpu", "--size", "1280x720", "--capture", bild)
                    assert bild.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
                assert p.read_bytes() == data and orig.read_bytes() == data
            assert erg[0] == erg[1], erg
            hashes.append(erg[0]["sha256"])
            print(nr, erg[0]["version"], erg[0]["dreiecke"], hashes[-1], flush=True)
    # Der 3D-Prüfwert umfasst auch die Revision. Nach der Rücknahme ist
    # dieselbe Objektgeometrie (oben einzeln geprüft) in einer neuen Revision.
    assert len(set(hashes)) == 4
    if bilder:
        sichtpruefung(bilder)
    print("Gleiche Geometrie in beiden Anwendungen. Die Rücknahme stellt den ersten Stand wieder her.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for p in ["plan", "survey", "fall"]:
        parser.add_argument(p, type=Path)
    parser.add_argument("--bilder", type=Path)
    pruefen(parser.parse_args())
