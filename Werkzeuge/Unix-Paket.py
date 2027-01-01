"""Lokale Prüfpakete für Linux x86-64 und macOS auf Apple Silicon."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tarfile
import tempfile

from lizenzen import hinweise
from mobilpaket import mobil

ROOT = Path(__file__).resolve().parents[1]
NAME = "KIONOV.survey"
PROGRAMM = "kionov-survey"
KENNUNG = "com.kionov.survey"


def aufruf(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8").strip()


def beilagen(ordner, system, meta, version, stand):
    for name, daten in mobil(version).items():
        ziel = ordner / "Mobil" / name
        ziel.parent.mkdir(parents=True, exist_ok=True)
        ziel.write_bytes(daten)
    lizenz = ordner / "Lizenz"
    lizenz.mkdir(parents=True)
    (ordner / "Beispiele").mkdir()
    shutil.copyfile(ROOT / "beispiele/Atelierhaus.survey.json",
                    ordner / "Beispiele/Atelierhaus.survey.json")
    shutil.copyfile(ROOT / f"docs/Start-{system}.txt", ordner / "Start.txt")
    shutil.copyfile(ROOT / "LICENSE", lizenz / "AGPL-3.0.txt")
    for schrift in ("Inter", "Montserrat", "Lucide"):
        shutil.copyfile(ROOT / f"assets/{schrift}-Lizenz.txt", lizenz / f"{schrift}.txt")
    rust = Path(aufruf("rustc", "--print", "sysroot")) / "share/doc/rust"
    (lizenz / "Drittanbieter.txt").write_bytes(hinweise(meta["packages"], rust, system))
    shutil.copyfile(rust / "COPYRIGHT-library.html", lizenz / "Rust-Standardbibliothek.html")
    (lizenz / "Quelltext.txt").write_text(
        f"{NAME} {version} · Prüfstand {stand}\n"
        f"https://github.com/KION-OV/survey/tree/{stand}\n"
        f"https://github.com/KION-OV/survey/archive/{stand}.zip\n\n"
        "Enthält angepassten Code aus KIONOV.plan sowie KIONOV.ansicht3d.\n"
        "Copyright © 2026 Dietmar Siegele und Mitwirkende. GNU AGPL Version 3.\n"
        "Die Herkunft der Module ist in docs/Entwicklung.md beschrieben.\n",
        encoding="utf-8")


def kopie(src, dst, modus=0o644):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dst)
    dst.chmod(modus)


def linux(temp, ausgabe, exe, meta, version, stand):
    name = f"{NAME}-{version}-Linux-x86_64"
    basis = temp / name
    beilagen(basis, "Linux", meta, version, stand)
    kopie(exe, basis / PROGRAMM, 0o755)
    kopie(ROOT / f"assets/{NAME}.png", basis / f"{NAME}.png")
    with tarfile.open(ausgabe / f"{name}.tar.gz", "x:gz") as ziel:
        def neutral(info):
            info.uname = info.gname = "root"
            info.uid = info.gid = 0
            return info
        ziel.add(basis, arcname=NAME, filter=neutral)
    deb = temp / "deb"
    dok = deb / "usr/share/doc" / PROGRAMM
    kopie(exe, deb / "usr/bin" / PROGRAMM, 0o755)
    kopie(basis / f"{NAME}.png", deb / f"usr/share/icons/hicolor/512x512/apps/{KENNUNG}.png")
    kopie(ROOT / f"Werkzeuge/{KENNUNG}.desktop", deb / f"usr/share/applications/{KENNUNG}.desktop")
    kopie(basis / "Start.txt", dok / "Start.txt")
    kopie(basis / "Lizenz/AGPL-3.0.txt", dok / "copyright")
    for teil in ("Beispiele", "Lizenz", "Mobil"):
        shutil.copytree(basis / teil, dok / teil)
    groesse = sum((p.stat().st_size + 1023) // 1024 for p in deb.rglob("*") if p.is_file())
    (deb / "DEBIAN").mkdir()
    email = aufruf("git", "log", "-1", "--format=%ae")
    kontakt = f" <{email}>" if re.fullmatch(r"[a-zA-Z0-9+._-]+@users\.noreply\.github\.com", email) else ""
    (deb / "DEBIAN/control").write_text(
        f"Package: {PROGRAMM}\nVersion: {version}\n"
        "Architecture: amd64\nSection: graphics\nPriority: optional\n"
        f"Maintainer: KIONOV{kontakt}\n"
        "Homepage: https://kionov.com/survey/\n"
        f"Installed-Size: {groesse}\n"
        "Depends: libc6 (>= 2.39), libgcc-s1, libxkbcommon0, libgl1, libegl1, "
        "libx11-6, libxi6, libxcursor1, libxrandr2, libxkbcommon-x11-0, libwayland-client0, "
        "xdg-desktop-portal, xdg-desktop-portal-gtk | xdg-desktop-portal-kde | xdg-desktop-portal-gnome\n"
        "Recommends: mesa-vulkan-drivers | vulkan-icd, python3-venv, libgomp1\n"
        "Suggests: ffmpeg\n"
        "Description: KIONOV.survey - Aufmaß und editierbare Bestandsmodelle\n"
        " Fotos, Pläne, Videos und Punktwolken bearbeiten und Entwürfe an KIONOV.plan übergeben.\n",
        encoding="utf-8")
    aufruf("dpkg-deb", "--root-owner-group", "--build", deb, ausgabe / f"{name}.deb")


def mac(temp, ausgabe, exe, meta, version, stand):
    basis = temp / "Vorschau"
    beilagen(basis, "macOS", meta, version, stand)
    app = basis / f"{NAME}.app"
    inhalt = app / "Contents"
    kopie(exe, inhalt / "MacOS" / PROGRAMM, 0o755)
    (inhalt / "Resources").mkdir()
    icons = temp / "Survey.iconset"
    icons.mkdir()
    for px in (16, 32, 128, 256, 512):
        for n in (1, 2):
            if px * n > 512:
                continue
            ziel = icons / ("icon_%dx%d%s.png" % (px, px, "@2x" if n == 2 else ""))
            aufruf("sips", "-z", str(px*n), str(px*n), ROOT / f"assets/{NAME}.png", "--out", ziel)
    aufruf("iconutil", "-c", "icns", icons, "-o", inhalt / "Resources/Survey.icns")
    plist = dict(CFBundleName=NAME, CFBundleDisplayName=NAME, CFBundleIdentifier=KENNUNG,
                 CFBundleIconFile="Survey.icns", CFBundleExecutable=PROGRAMM,
                 CFBundlePackageType="APPL", CFBundleVersion=version,
                 CFBundleShortVersionString=version, NSHighResolutionCapable=True,
                 NSSupportsAutomaticGraphicsSwitching=True, LSMinimumSystemVersion="13.0")
    (inhalt / "Info.plist").write_bytes(plistlib.dumps(plist))
    # Explizit nur lokale Ad-hoc-Signatur, keine Entwickleridentität.
    aufruf("codesign", "--force", "--sign", "-", "--timestamp=none", app)
    aufruf("codesign", "--verify", "--strict", app)
    aufruf("ditto", "-c", "-k", "--keepParent", basis,
           ausgabe / f"{NAME}-{version}-macOS-arm64.zip")


def paket(ausgabe):
    host = re.search(r"^host: (\S+)$", aufruf("rustc", "-vV"), re.M).group(1)
    funktion = {"x86_64-unknown-linux-gnu": linux, "aarch64-apple-darwin": mac}.get(host)
    if not funktion:
        raise SystemExit(f"Kein Paket für {platform.system()} mit {host}.")
    meta = json.loads(aufruf("cargo", "metadata", "--locked", "--format-version", "1",
                             "--filter-platform", host))
    version = next(p["version"] for p in meta["packages"] if p["id"] == meta["resolve"]["root"])
    exe = Path(meta["target_directory"]) / "release" / PROGRAMM
    stand = aufruf("git", "rev-parse", "HEAD")
    if aufruf("git", "status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Das Paket braucht einen unveränderten Quellstand.")
    ausgabe = ausgabe.resolve()
    ausgabe.mkdir(parents=True, exist_ok=True)
    if any(ausgabe.iterdir()):
        raise SystemExit("Bitte ein leeres Ziel für das Prüfpaket wählen.")
    with tempfile.TemporaryDirectory() as ort:
        funktion(Path(ort), ausgabe, exe, meta, version, stand)
    zeilen = []
    for datei in sorted(ausgabe.iterdir()):
        h = hashlib.sha256(datei.read_bytes()).hexdigest()
        zeilen.append(f"{h}  {datei.name}\n")
        print(datei.name, datei.stat().st_size, h)
    (ausgabe / "SHA256SUMS").write_text("".join(zeilen), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    paket(parser.parse_args().ordner)
