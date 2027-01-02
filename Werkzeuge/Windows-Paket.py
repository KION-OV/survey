"""Packt den geprüften Windows-Build. Verwendet nur explizit genannte Dateien."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import shutil
import tempfile
import msi
import zipfile

from lizenzen import hinweise
from mobilpaket import mobil

ROOT = Path(__file__).resolve().parents[1]


def aufruf(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8").strip()


def paket(ordner, exe, installer=False, signed=False):
    host = next(line[6:] for line in aufruf("rustc", "-vV").splitlines() if line.startswith("host: "))
    if host not in ("x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"):
        raise ValueError(f"Windows x64 erforderlich, erhalten: {host}")
    if aufruf("git", "status", "--porcelain", "--untracked-files=no"):
        raise ValueError("Das Paket braucht einen unveränderten Quellstand.")
    meta = json.loads(aufruf("cargo", "metadata", "--locked", "--format-version", "1",
                             "--filter-platform", host))
    rust = Path(aufruf("rustc", "--print", "sysroot")) / "share/doc/rust"
    version = next(p["version"] for p in meta["packages"] if p["id"] == meta["resolve"]["root"])
    exe = exe or Path(meta["target_directory"]) / "release/kionov-survey.exe"
    stand = aufruf("git", "rev-parse", "HEAD")
    ordner = ordner.resolve()
    ordner.mkdir(parents=True, exist_ok=True)
    if any(ordner.iterdir()):
        raise ValueError("Für das Windows-Paket ein leeres Ziel wählen.")
    with tempfile.TemporaryDirectory() as ort:
        staging = Path(ort)
        # Nur die Kopie in unserem Paketordner signieren, nie das Build-Ergebnis.
        programm = staging / msi.EXE
        shutil.copyfile(exe, programm)
        if signed:
            msi.sign(programm)
        fertig(staging, ordner, programm, installer, signed, version, stand, meta, rust)


def fertig(staging, ordner, exe, installer, signed, version, stand, meta, rust):
    dateien = {
        "KIONOV.survey.exe": exe.read_bytes(),
        **{f"Mobil/{name}": daten for name, daten in mobil(version, stand).items()},
        "Start.txt": (ROOT / "docs/Start-Windows.txt").read_text(encoding="utf-8").encode("utf-8-sig"),
        "Beispiele/Atelierhaus.survey.json": (ROOT / "beispiele/Atelierhaus.survey.json").read_bytes(),
        "Lizenz/AGPL-3.0.txt": (ROOT / "LICENSE").read_bytes(),
        "Lizenz/Drittanbieter.txt": hinweise(meta["packages"], rust),
        "Lizenz/Rust-Standardbibliothek.html": (rust / "COPYRIGHT-library.html").read_bytes(),
    }
    for name in ("Inter", "Montserrat", "Lucide"):
        dateien[f"Lizenz/{name}.txt"] = (ROOT / f"assets/{name}-Lizenz.txt").read_bytes()
    dateien["Lizenz/Quelltext.txt"] = (
        f"KIONOV.survey {version} · https://github.com/KION-OV/survey/tree/{stand}\n"
        f"https://github.com/KION-OV/survey/archive/{stand}.zip\n\n"
        "Enthält angepassten Code aus KIONOV.plan sowie KIONOV.ansicht3d.\n"
        "Copyright © 2026–2027 Dietmar Siegele und Mitwirkende. GNU AGPL Version 3.\n"
        "Details zu den übernommenen und angepassten Teilen in docs/Entwicklung.md.\n"
    ).encode("utf-8-sig")
    for name, daten in dateien.items():
        if not daten or any(str(Path.home()).lower().encode(codec) in daten.lower()
                            for codec in ("utf-8", "utf-16le")):
            raise ValueError(f"{name} · leere Datei oder persönlicher Buildpfad")
    name = f"KIONOV.survey-{version}-Windows-x64"
    ziel = staging / (name + ".zip")
    with zipfile.ZipFile(ziel, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archiv:
        for pfad, daten in dateien.items():
            archiv.writestr(pfad, daten)
    with zipfile.ZipFile(ziel) as archiv:
        if archiv.testzip() or set(archiv.namelist()) != dateien.keys():
            raise ValueError("Das Windows-Paket ist unvollständig.")
    ausgaben = {ziel.name: ziel}
    if installer:
        ausgaben[name + ".msi"] = msi.build(staging, dateien, version, signed)
    for name, datei in ausgaben.items():
        with datei.open("rb") as quelle, (ordner / name).open("xb") as ziel:
            shutil.copyfileobj(quelle, ziel)
        print(name, datei.stat().st_size, hashlib.sha256(datei.read_bytes()).hexdigest())
    print("Signatur geprüft" if signed else "Prüfpaket ohne Herausgebersignatur")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--msi", action="store_true", help="Zusätzlich Benutzerinstallation mit WiX 3 bauen")
    parser.add_argument("--sign", action="store_true", help="EXE und gegebenenfalls MSI mit SignTool signieren und prüfen")
    a = parser.parse_args()
    paket(a.ordner, a.exe, a.msi, a.sign)
