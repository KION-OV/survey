"""Prüft die entpackte Anwendung ausschließlich mit dem synthetischen Atelierhaus."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import struct
import subprocess
import tempfile


def pruefen(ordner, erg):
    ordner = ordner.resolve()
    erg = erg.resolve()
    erg.mkdir(exist_ok=True, parents=True)
    linux = platform.system() == "Linux"
    exe = ordner / ("kionov-survey" if linux else "KIONOV.survey.app/Contents/MacOS/kionov-survey")
    quelle = ordner / "Beispiele/Atelierhaus.survey.json"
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
            else:
                assert isinstance(json.loads(data), dict)
            print(name, len(data), "Bytes")
        if linux:
            # Echte eframe-Fenster unter X11, jeweils auf dem gepackten Build.
            from PIL import Image
            for name, args in (("Modell", ["--3d"]), ("Schnitt", ["--cpu", "--schnitt", "--objekt", "F120"])):
                pfad = erg / f"{name}.png"
                start(quelle, *args, "--size", "1440x900", "--capture", pfad, fenster=True)
                with Image.open(pfad) as im:
                    assert im.size == (1440, 900), im.size
                    assert len(im.convert("RGB").resize((160, 100)).getcolors(16000)) > 64
                print(name, "1440 × 900")
        assert hashlib.sha256(quelle.read_bytes()).digest() == original


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    parser.add_argument("ergebnisse", type=Path)
    a = parser.parse_args()
    pruefen(a.ordner, a.ergebnisse)
