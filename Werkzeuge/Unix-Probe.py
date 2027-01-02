"""Prüft die entpackte Anwendung ausschließlich mit dem synthetischen Atelierhaus."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import platform
import struct
import subprocess
import tempfile


def oeffnungen(waende):
    return sorted((o["art"], round(o["breite"], 6), round(o["bruestung"], 6), round(o["hoehe"], 6))
                  for wand in waende for o in wand["oeffnungen"])


def zeichnung(plan, modell):
    haus = plan["cad_ng"]["house"]
    assert len(haus["levels"]) == len(modell["ebenen"])
    for i, ebene in enumerate(haus["levels"]):
        waende = [wand for wand in modell["waende"] if wand["ebene"] == i]
        teile = plan["items"] if i == haus["active"] else ebene["plan"]["items"]
        ziele = {teil["id"] for teil in teile if teil["kind"] == "wall"}
        assert len(ziele) == len(waende)
        masse = []
        for teil in teile:
            typ = {"window": "Fenster", "door": "Tür"}.get(teil["kind"])
            if typ:
                assert teil["host"] in ziele
                a, b = teil["a"], teil["b"]
                breite = math.hypot(a["x"] - b["x"], a["y"] - b["y"])
                masse.append((typ, round(breite, 6), round(teil["sill"], 6), round(teil["height"], 6)))
        assert sorted(masse) == oeffnungen(waende)


def pruefen(ordner, erg):
    ordner = ordner.resolve()
    erg = erg.resolve()
    erg.mkdir(exist_ok=True, parents=True)
    linux = platform.system() == "Linux"
    exe = ordner / ("kionov-survey" if linux else "KIONOV.survey.app/Contents/MacOS/kionov-survey")
    quelle = ordner / "Beispiele/Atelierhaus.survey.json"
    assert (ordner / "Mobil/Aufmass.html").read_bytes() == (Path(__file__).resolve().parents[1] / "Mobil/Aufmass.html").read_bytes()
    original = hashlib.sha256(quelle.read_bytes()).digest()
    with tempfile.TemporaryDirectory(prefix="SURVEY Rundgang ") as temp:
        ort = Path(temp)

        def start(*args, fenster=False):
            cmd = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24"] if fenster and linux else []
            return subprocess.check_output([*cmd, exe, *args], cwd=ort, timeout=130, encoding="utf-8")

        modell = json.loads(quelle.read_text(encoding="utf-8-sig"))["entwurf"]["modell"]
        check = json.loads(start(quelle, "--3d", "--check"))
        assert check["waende"] == len(modell["waende"]) > 0
        assert check["oeffnungen"] == sum(len(w["oeffnungen"]) for w in modell["waende"]) > 0
        assert check["geschosse"] == len(modell["ebenen"])
        assert check["viewer"]
        (erg / "Atelierhaus.json").write_text(json.dumps(check, ensure_ascii=False, indent=2), encoding="utf-8")
        print(check["waende"], "Wände,", check["oeffnungen"], "Öffnungen,", check["geschosse"], "Geschosse")
        for auftrag, name in (("--glb", "Modell.glb"), ("--bericht", "Messbericht.json"),
                              ("--plan-entwurf", "Zeichnung.PLAN.json")):
            ziel = ort / name
            start(auftrag, quelle, ziel)
            data = ziel.read_bytes()
            if auftrag == "--glb":
                assert struct.unpack_from("<4sII", data) == (b"glTF", 2, len(data))
            elif auftrag == "--bericht":
                bericht = json.loads(data)
                assert bericht["format"] == "kionov.survey/pruefbericht-1"
                assert bericht["freigabe"] is False
                assert oeffnungen(bericht["bauteile"]) == oeffnungen(modell["waende"])
            else:
                zeichnung(json.loads(data), modell)
            print(name, len(data), "Bytes")
        # Echte eframe-Fenster des gepackten Programms. Der macOS-Runner
        # hat keinen garantierten Metal-Adapter und kann Retina verwenden.
        from PIL import Image
        breite, hoehe = (1440, 900) if linux else (960, 660)
        modellansicht = ["--3d"] if linux else ["--cpu", "--3d"]
        for name, args in (("Modell", modellansicht), ("Schnitt", ["--sprache", "it", "--cpu", "--schnitt", "--objekt", "F120"]),
                           ("Arbeitsplatz", ["--sprache", "en", "--cpu", "--drei-ansichten", "--tabelle", "--objekt", "F120"])):
            pfad = erg / f"{name}.png"
            start(quelle, *args, "--size", f"{breite}x{hoehe}", "--capture", pfad, fenster=True)
            with Image.open(pfad) as im:
                assert im.size in [(f*breite, f*hoehe) for f in (1, 2)], im.size
                assert len(im.convert("RGB").resize((160, 100)).getcolors(16000)) > 64
                print(name, im.width, "×", im.height)
        assert hashlib.sha256(quelle.read_bytes()).digest() == original


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    parser.add_argument("ergebnisse", type=Path)
    a = parser.parse_args()
    pruefen(a.ordner, a.ergebnisse)
