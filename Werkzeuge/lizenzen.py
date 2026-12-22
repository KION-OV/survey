"""Lizenztexte der tatsächlich aufgelösten Desktop-Abhängigkeiten."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]

# Einige macOS-Crates nennen MIT im Manifest, enthalten jedoch keinen
# eigenen Text. Nur die geprüften Versionen ergänzen. Neue Stände bleiben
# prüfpflichtig, auch wenn sie denselben Paketnamen tragen.
SHELDON = "Steven-Sheldon-MIT.txt"
OBJC = (SHELDON, "objc2-MIT.txt", "objc2-Hinweise.txt")
MIT_TEXTE = {
    ("block", "0.1.6"): (SHELDON,),
    ("dispatch", "0.2.0"): (SHELDON,),
    ("malloc_buf", "0.0.6"): ("malloc_buf-MIT.txt",),
    ("objc-sys", "0.3.5"): (SHELDON,),
    ("objc2", "0.5.3"): (SHELDON,),
    ("block2", "0.5.1"): (SHELDON,),
    **{(f"objc2-{teil}", "0.2.2"): (SHELDON,) for teil in (
        "core-data", "core-image", "quartz-core", "foundation", "metal", "app-kit"
    )},
    ("objc2", "0.6.5"): OBJC,
    ("block2", "0.6.2"): OBJC,
    ("objc2-encode", "4.1.0"): OBJC,
    ("objc2-foundation", "0.3.2"): OBJC,
}


def hinweise(pakete, rust, system="Windows"):
    text = [
        f"KIONOV.survey · Komponenten der {system}-Ausgabe und ihrer Werkzeuge",
        "Versionen aus Cargo.lock. Die Lizenzangaben stammen aus den jeweiligen Paketen.",
        "Die eingebettete SQLite-Bibliothek ist unter https://sqlite.org/copyright.html beschrieben.",
        "Die optionalen lokalen Rechenwerkzeuge werden gesondert installiert.",
        "",
    ]
    texte = {}

    def verweis(name, inhalt):
        inhalt = inhalt.strip()
        if inhalt not in texte:
            texte[inhalt] = len(texte) + 1
        text.append(f"  {name} [{texte[inhalt]}]")

    for p in sorted(pakete, key=lambda a: (a["name"], a["version"])):
        if not p["source"]:
            continue
        name, version, lizenz = p["name"], p["version"], p.get("license") or "Siehe Lizenzdatei"
        quelle = Path(p["manifest_path"]).parent
        text.extend([f"{name} {version} · {lizenz}", f"https://crates.io/crates/{name}/{version}"])
        dateien = [f for f in quelle.iterdir() if f.is_file() and
                   re.match(r"^(unlicense|licen[cs]e|notice|copyright|copying)", f.name, re.I)]
        if name == "epaint_default_fonts":
            dateien.extend((quelle / "fonts").glob("*.txt"))
        for f in sorted(dateien):
            verweis(f.relative_to(quelle).as_posix(), f.read_text(encoding="utf-8-sig"))
        if not dateien or name == "epaint_default_fonts":
            if "Apache-2.0" in lizenz:
                verweis("Apache-2.0", (rust / "licenses/Apache-2.0.txt").read_text(encoding="utf-8"))
            elif lizenz == "BSL-1.0":
                verweis("BSL-1.0", (ROOT / "Werkzeuge/Boost-1.0.txt").read_text(encoding="utf-8"))
            elif lizenz == "CC0-1.0":
                verweis("CC0-1.0", (ROOT / "Werkzeuge/CC0-1.0.txt").read_text(encoding="utf-8"))
            elif system == "macOS" and lizenz == "MIT" and (name, version) in MIT_TEXTE:
                for datei in MIT_TEXTE[name, version]:
                    quelle = ROOT / "Werkzeuge/Lizenzen" / datei
                    verweis(datei, quelle.read_text(encoding="utf-8"))
            else:
                raise ValueError(f"{name} {version} · Lizenztext prüfen")
        text.append("")
    for inhalt, n in texte.items():
        text.extend([f"----- [{n}] -----", inhalt, ""])
    return "\n".join(text).encode("utf-8-sig")
