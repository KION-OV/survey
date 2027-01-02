"""Installationsprobe ausschließlich auf einem frischen GitHub-Runner."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def installation(folder: Path, portable: Path) -> None:
    if (sys.platform != "win32" or os.environ.get("GITHUB_ACTIONS") != "true"
            or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted"):
        raise ValueError("Nur in einem temporären, von GitHub bereitgestellten Windows-Runner ausführen.")
    temp = Path(os.environ["RUNNER_TEMP"]).resolve()
    if not portable.resolve().is_relative_to(temp):
        raise ValueError("ZIP-Vergleich muss im temporären Verzeichnis des Runners liegen.")
    msi, = folder.resolve().glob("*.msi")
    installed = Path(os.environ["LOCALAPPDATA"]) / "KIONOV.survey"
    shortcut = Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/KIONOV.survey.lnk"
    if installed.exists() or shortcut.exists():
        raise ValueError("Es gibt bereits eine Installation.")

    def msiexec(operation: str) -> None:
        log = temp / ("Survey-" + operation + ".log")
        result = subprocess.run(["msiexec.exe", "/" + operation, msi, "/qn", "/norestart", "/l*v", log],
                                cwd=temp, timeout=160, creationflags=subprocess.CREATE_NO_WINDOW)
        if result.returncode:
            if log.is_file():
                for line in log.read_text(encoding="windows-1252", errors="replace").splitlines():
                    if "Error " in line or "Return value 3" in line:
                        print(line[:200])
            result.check_returncode()

    def files(path: Path):
        return {p.relative_to(path): hashlib.sha256(p.read_bytes()).digest()
                for p in path.rglob("*") if p.is_file()}

    msiexec("i")
    try:
        assert files(installed) == files(portable) and shortcut.is_file()
        with tempfile.TemporaryDirectory(dir=temp) as work:
            for lang in ["de", "it", "en"]:
                check = subprocess.check_output([installed / "KIONOV.survey.exe", "--sprache", lang,
                                                 installed / "Beispiele/Atelierhaus.survey.json", "--3d", "--check"],
                                                cwd=work, timeout=120)
                model = json.loads(check)
                assert model["viewer"] and model["waende"] == 16 and model["oeffnungen"] == 40
    finally:
        msiexec("x")
    assert not installed.exists() and not shortcut.exists()
    print("MSI installiert, alle Nutzdateien verglichen, drei Sprachen geöffnet und deinstalliert.")


if __name__ == "__main__":
    installation(Path(sys.argv[1]), Path(sys.argv[2]))
