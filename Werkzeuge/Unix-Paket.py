"""Lokale Prüfpakete für Linux x86-64 und macOS auf Apple Silicon."""
import argparse
import os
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
    for name, daten in mobil(version, stand).items():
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
        "Copyright © 2026–2027 Dietmar Siegele und Mitwirkende. GNU AGPL Version 3.\n"
        "Die Herkunft der Module ist in docs/Entwicklung.md beschrieben.\n",
        encoding="utf-8")


def kopie(src, dst, modus=0o644):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dst)
    dst.chmod(modus)


def linux(temp, ausgabe, exe, meta, version, stand, signed):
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


def notarize(path, profile):
    result = json.loads(aufruf("xcrun", "notarytool", "submit", path,
                               "--keychain-profile", profile, "--wait", "--output-format", "json"))
    if result.get("status") != "Accepted":
        raise ValueError(f"Apple-Notarisierung nicht bestätigt · {result.get('id', 'ohne Vorgang')}")


def staple(path):
    aufruf("xcrun", "stapler", "staple", path)
    aufruf("xcrun", "stapler", "validate", path)


def mac(temp, ausgabe, exe, meta, version, stand, signed):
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
    if signed:
        identity = os.environ.get("SURVEY_MAC_APP", "")
        installer = os.environ.get("SURVEY_MAC_INSTALLER", "")
        profile = os.environ.get("SURVEY_MAC_NOTARY_PROFILE", "")
        supplier = re.fullmatch(r"Developer ID Application: .+ [(]([A-Z0-9]{10})[)]", identity)
        if (not supplier or not profile.strip() or profile.startswith("-") or
                not re.fullmatch(r"Developer ID Installer: .+ [(]" + supplier[1] + r"[)]", installer)):
            raise ValueError("Für macOS beide Developer IDs desselben Teams und ein Notarprofil angeben.")
        aufruf("codesign", "--force", "--options", "runtime", "--timestamp", "--sign", identity, app)
        aufruf("codesign", "--verify", "--strict", app)
        upload = temp / "application.zip"
        aufruf("ditto", "-c", "-k", "--keepParent", app, upload)
        notarize(upload, profile)
        staple(app)
        aufruf("spctl", "--assess", "--type", "execute", app)
    else:
        aufruf("codesign", "--force", "--sign", "-", "--timestamp=none", app)
    aufruf("codesign", "--verify", "--strict", app)
    options = temp / "components.plist"
    aufruf("pkgbuild", "--analyze", "--root", basis, options)
    bundles = plistlib.loads(options.read_bytes())
    if not any(Path(row["RootRelativeBundlePath"]) == Path(app.name) for row in bundles):
        raise ValueError("Programm fehlt im macOS-Installationspaket.")
    for bundle in bundles:
        bundle["BundleIsRelocatable"] = False
    options.write_bytes(plistlib.dumps(bundles))
    package = temp / f"{NAME}-{version}-macOS-arm64.pkg"
    cmd = ["pkgbuild", "--root", basis, "--component-plist", options,
           "--install-location", f"/Applications/{NAME}", "--identifier", KENNUNG + ".pkg", "--version", version]
    if signed:
        cmd.extend(["--sign", installer, "--timestamp"])
    aufruf(*cmd, package)
    if signed:
        aufruf("pkgutil", "--check-signature", package)
        notarize(package, profile)
        staple(package)
        aufruf("spctl", "--assess", "--type", "install", package)
    aufruf("ditto", "-c", "-k", "--keepParent", basis,
           ausgabe / f"{NAME}-{version}-macOS-arm64.zip")
    shutil.copyfile(package, ausgabe / package.name)


def sign_linux(sums):
    fingerprint = os.environ.get("SURVEY_GPG_FINGERPRINT", "").strip().upper()
    if not re.fullmatch(r"(?:[A-F0-9]{40}|[A-F0-9]{64})", fingerprint):
        raise ValueError("Vollständigen Fingerabdruck des GPG-Signierschlüssels angeben.")
    signature = sums.with_suffix(".asc")
    aufruf("gpg", "--batch", "--armor", "--detach-sign", "--local-user", fingerprint + "!",
           "--output", signature, sums)
    status = aufruf("gpg", "--batch", "--no-auto-key-retrieve", "--status-fd", "1",
                    "--verify", signature, sums)
    if "[GNUPG:] VALIDSIG " + fingerprint + " " not in status:
        raise ValueError("Falscher Signierschlüssel für die Prüfliste.")


def paket(ausgabe, signed=False):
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
    # Erst vollständig geprüfte Pakete in den Ausgabeordner legen. Bei einer
    # abgelehnten Signatur darf dort keine unsignierte Ausgabe zurückbleiben.
    with tempfile.TemporaryDirectory() as ort:
        temp = Path(ort)
        bereit = temp / "geprueft"
        bereit.mkdir()
        funktion(temp, bereit, exe, meta, version, stand, signed)
        zeilen = []
        for datei in sorted(bereit.iterdir()):
            h = hashlib.sha256(datei.read_bytes()).hexdigest()
            zeilen.append(f"{h}  {datei.name}\n")
        sums = bereit / "SHA256SUMS"
        sums.write_text("".join(zeilen), encoding="utf-8")
        if signed and funktion is linux:
            sign_linux(sums)
        for datei in sorted(bereit.iterdir()):
            with datei.open("rb") as quelle, (ausgabe / datei.name).open("xb") as ziel:
                shutil.copyfileobj(quelle, ziel)
            if (ausgabe / datei.name).read_bytes() != datei.read_bytes():
                raise ValueError(f"{datei.name} · Kopie weicht vom geprüften Paket ab.")
        print("".join(zeilen), end="")
    print("Signatur geprüft" if signed else "Prüfpakete ohne Herausgebersignatur")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ordner", type=Path)
    parser.add_argument("--sign", action="store_true", help=(
        "Linux-Prüfliste signieren oder unter macOS App und PKG signieren und zur Notarisierung an Apple senden"))
    args = parser.parse_args()
    paket(args.ordner, args.sign)
