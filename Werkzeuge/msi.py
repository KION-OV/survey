"""Per-user MSI for the audited SURVEY file list. No custom actions or services."""
from __future__ import annotations

import hashlib
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
from urllib.parse import urlparse
import uuid
from xml.etree import ElementTree as ET

UPGRADE = uuid.UUID("88d33456-e961-4ec1-9c2f-25de49e4dd46")
NAME = "KIONOV.survey"
NS = "http://schemas.microsoft.com/wix/2006/wi"
EXE = NAME + ".exe"


def sign(path: Path) -> None:
    """Explicit signing only. Uses a certificate already in the current user's store."""
    signer = os.environ.get("SURVEY_WINDOWS_SIGNER", "").strip().upper()
    tsa = os.environ.get("SURVEY_WINDOWS_TIMESTAMP", "")
    if not re.fullmatch(r"[A-F0-9]{40}", signer):
        raise ValueError("SURVEY_WINDOWS_SIGNER · Fingerabdruck des Herausgeberzertifikats angeben.")
    url = urlparse(tsa)
    if url.scheme != "https" or not url.hostname or url.username or url.password or url.query:
        raise ValueError("SURVEY_WINDOWS_TIMESTAMP · HTTPS-Adresse des Zeitstempeldienstes angeben.")
    tool = shutil.which("signtool.exe")
    if not tool:
        raise ValueError("SignTool aus dem Windows SDK fehlt.")
    subprocess.run([tool, "sign", "/fd", "SHA256", "/sha1", signer, "/tr", tsa, "/td", "SHA256", path],
                   check=True)
    subprocess.run([tool, "verify", "/pa", "/all", "/tw", path], check=True)
    # Der Zeitstempel und die tatsächlich verwendete Identität müssen passen.
    verify = (
        "$ErrorActionPreference='Stop';"
        "$s=Get-AuthenticodeSignature -LiteralPath $env:SURVEY_VERIFY_FILE;"
        "if ($s.Status -ne 'Valid' -or !$s.TimeStamperCertificate -or "
        "$s.SignerCertificate.Thumbprint -ne $env:SURVEY_WINDOWS_SIGNER){exit 1}"
    )
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", verify], check=True,
                   env={**os.environ, "SURVEY_VERIFY_FILE": str(path.resolve()), "SURVEY_WINDOWS_SIGNER": signer})


def guid(name: str) -> str:
    return str(uuid.uuid5(UPGRADE, name)).upper()


def code(prefix, name):
    return prefix + hashlib.sha256(name.encode("utf-8")).hexdigest()[:24]


def wix(source: Path, version: str, names) -> ET.ElementTree:
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or EXE not in names:
        raise ValueError("MSI-Version oder Programm fehlt.")
    root = ET.Element("Wix", xmlns=NS)
    add = ET.SubElement
    product = add(root, "Product", Id=guid(f"product/{version}"), Name=NAME, Manufacturer="KIONOV",
                  Version=version, Language="1033", UpgradeCode=str(UPGRADE).upper())
    add(product, "Package", InstallerVersion="500", Compressed="yes", InstallScope="perUser",
        InstallPrivileges="limited", Description="KIONOV.survey for Windows x64")
    add(product, "MajorUpgrade", Schedule="afterInstallInitialize",
        DowngradeErrorMessage="A newer version of KIONOV.survey is already installed.")
    add(product, "MediaTemplate", EmbedCab="yes")
    add(product, "Property", Id="ARPURLINFOABOUT", Value="https://github.com/KION-OV/survey")
    add(product, "Icon", Id="Survey.exe", SourceFile=str(source / EXE))
    add(product, "Property", Id="ARPPRODUCTICON", Value="Survey.exe")
    add(product, "UIRef", Id="WixUI_Minimal")
    add(product, "WixVariable", Id="WixUILicenseRtf", Value=str(source.parent / "license.rtf"))
    feature = add(product, "Feature", Id="Survey", Title=NAME, Level="1", Absent="disallow")
    root_dir = add(product, "Directory", Id="TARGETDIR", Name="SourceDir")
    local = add(root_dir, "Directory", Id="LocalAppDataFolder")
    target = add(local, "Directory", Id="APPLICATIONFOLDER", Name=NAME)
    menu = add(root_dir, "Directory", Id="ProgramMenuFolder")
    dirs = {PurePosixPath(): target}
    entries = set()

    def component(folder, label):
        uid = code("c", label)
        item = add(folder, "Component", Id=uid, Guid=guid(label), Win64="yes")
        add(item, "RegistryValue", Root="HKCU", Key=r"Software\KIONOV\Survey\Installation",
            Name=uid, Type="integer", Value="1", KeyPath="yes")
        add(feature, "ComponentRef", Id=uid)
        return item

    for name in sorted(names):
        path = PurePosixPath(name)
        if (not path.parts or path.is_absolute() or path.as_posix() != name or ".." in path.parts
                or "\\" in name or ":" in name or name.casefold() in entries):
            raise ValueError("Mehrdeutiger Dateiname im MSI.")
        entries.add(name.casefold())
        for part in reversed(path.parents):
            if part not in dirs:
                dirs[part] = add(dirs[part.parent], "Directory", Id=code("d", part.as_posix()), Name=part.name)
        obj = component(dirs[path.parent], "file/" + name)
        file_id = "SurveyExe" if name == EXE else code("f", name)
        add(obj, "File", Id=file_id, Source=str(source / path), Name=path.name)
    # Nur leere Installationsordner entfernen. Nutzerdaten halten wir getrennt.
    for folder in dirs.values():
        uid = folder.attrib["Id"]
        obj = component(folder, "directory/" + uid)
        add(obj, "RemoveFolder", Id=code("r", uid), On="uninstall")
    shortcut = component(menu, "menu")
    add(shortcut, "Shortcut", Id="SurveyStart", Name=NAME, Target="[#SurveyExe]",
        Icon="Survey.exe", WorkingDirectory="APPLICATIONFOLDER", Advertise="no")
    return ET.ElementTree(root)


def rtf(data):
    out = [r"{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\f0\fs18 "]
    for ch in data.decode("utf-8-sig"):
        if ch in "\\{}":
            out.append("\\" + ch)
        elif ch == "\n":
            out.append("\\par\n")
        elif ord(ch) > 127:
            out.append(f"\\u{ord(ch) if ord(ch)<32768 else ord(ch)-65536}?")
        elif ch != "\r":
            out.append(ch)
    return "".join(out) + "}"


def build(work: Path, files: dict[str, bytes], version: str, signed: bool) -> Path:
    base = work / "files"
    tree = wix(base, version, files)
    for name, data in files.items():
        path = base / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as f:
            f.write(data)
    (work / "license.rtf").write_text(rtf(files["Lizenz/AGPL-3.0.txt"]), encoding="ascii")
    tree.write(work / "Survey.wxs", encoding="utf-8", xml_declaration=True)

    def invoke(tool, *args):
        program = shutil.which(tool + ".exe")
        if not program and "WIX" in os.environ:
            program = Path(os.environ["WIX"]) / "bin" / (tool + ".exe")
        if not program or not Path(program).is_file():
            raise ValueError("WiX 3 fehlt. Für ein portables ZIP --msi weglassen.")
        subprocess.run([program, "-nologo", *args], cwd=work, check=True)

    invoke("candle", "-arch", "x64", "Survey.wxs")
    invoke("light", "-ext", "WixUIExtension", "-cultures:en-us", "-out", "Survey.msi", "Survey.wixobj")
    result = work / "Survey.msi"
    if signed:
        sign(result)
    return result
