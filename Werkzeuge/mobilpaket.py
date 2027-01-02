"""Lokale Offline-Datei mit Lizenztexten und zugehörigem Quellstand bündeln."""
import argparse
from hashlib import sha256
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]


def mobil(version, stand):
    if not re.fullmatch(r"[a-f0-9]{40}", stand):
        raise ValueError("Für das Paket fehlt der Quellstand.")
    html = (ROOT / "Mobil/Aufmass.html").read_bytes()
    if b"{{CODE}}" in html or b"sha256-" not in html:
        raise ValueError("Mobil/Aufmass.html zuerst mit node Mobil/Bauen.cjs erstellen.")
    return {
        "Aufmass.html": html,
        "Start-Mobil.txt": (ROOT / "docs/Start-Mobil.txt").read_text(encoding="utf-8").encode("utf-8-sig"),
        "Lizenz/AGPL-3.0.txt": (ROOT / "LICENSE").read_bytes(),
        "Lizenz/Inter.txt": (ROOT / "assets/Inter-Lizenz.txt").read_bytes(),
        "Lizenz/Lucide.txt": (ROOT / "assets/Lucide-Lizenz.txt").read_bytes(),
        "Lizenz/Mobil.txt": (
            f"KIONOV.survey {version} · Mobiles Aufmaß\n"
            f"https://github.com/KION-OV/survey/tree/{stand}/Mobil\n"
            f"https://github.com/KION-OV/survey/archive/{stand}.zip\n\n"
            "Copyright © 2026–2027 Dietmar Siegele und Mitwirkende. GNU AGPL Version 3.\n"
            "Übernommen aus KIONOV.plan und für KIONOV.survey angepasst.\n"
            "Herkunft und Änderungen sind in Mobil/Herkunft.md dokumentiert.\n"
        ).encode("utf-8-sig"),
    }


def paket(ordner):
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"], cwd=ROOT):
        raise SystemExit("Das Paket braucht einen unveränderten Quellstand.")
    version = re.search(r'^version = "([^"]+)"$', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    ordner.mkdir(exist_ok=True, parents=True)
    stand = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    dateien = mobil(version, stand)
    ziel = ordner / f"KIONOV.survey-{version}-Mobil.zip"
    with ZipFile(ziel, "x", compression=ZIP_DEFLATED, compresslevel=9) as archiv:
        for name, daten in dateien.items():
            archiv.writestr(name, daten)
    with ZipFile(ziel) as archiv:
        if archiv.testzip() or any(archiv.read(n) != b for n, b in dateien.items()):
            raise ValueError("Die Offline-Dateien stimmen nicht mit dem Quellstand überein.")
    print(ziel.name, ziel.stat().st_size, sha256(ziel.read_bytes()).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    paket(parser.parse_args().ordner)
