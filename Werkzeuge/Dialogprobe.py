"""Synthetische Modellantworten gegen die lokale Aufmaßprüfung testen."""
from pathlib import Path
import runpy

dialog = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src/ki/dialog.py"))


def probe(frage, aktion, objekt="Fenster", **korrektur):
    ergebnis = dict(Handlung=aktion, Objekt=objekt, Nummer=0)
    return dialog["assistant"](dict(prompt=frage, state={}, history=[], antworten=[ergebnis, korrektur]))


def main():
    for frage, objekt, ziel in [
        ("Die dritte Leitung ist sichtbar. Wie ist sie belegt?", "Leitung", "pipe"),
        ("Check the third roof.", "Dach", "roof"),
        ("Cosa manca sulla terza facciata?", "Fassade", "facade"),
    ]:
        v = probe(frage, "Bauteilprüfung", objekt)
        assert v["args"] == dict(ordinal=3, target=ziel)
    for frage in [
        "Schieb das zweite Fenster um zwei Zentimeter nach rechts.",
        "Move the second window two centimetres to the right.",
        "Sposta la seconda finestra di due centimetri verso destra.",
    ]:
        v = probe(frage, "Maßänderung", field="Links", unit="cm", mode="add")
        assert v["args"]["ordinal"] == 2 and v["args"]["value"] == .02
    for frage in [
        "Beim ersten und zweiten Fenster um zwei cm verschieben.",
        "Um zwei oder vielleicht drei? Noch keine Maße.",
        "Sposta la prima finestra di 10 cm oppure 12 cm.",
        "Move this window by 34 mm.",
    ]:
        v = probe(frage, "Maßänderung", field="Links", unit="cm", mode="add")
        assert v["tool"] == "ask", (frage, v)
    assert probe("Die Brüstung ist verdeckt.", "Nachmessauftrag")["tool"] == "request"
    assert probe("Die neue Messung ist da.", "Brüstungsnachmessung")["tool"] == "sill"
    assert probe("Verwende die erste Dachschräge.", "Schrägfläche", "Dach")["tool"] == "incline"
    print("Dialogprobe · Ziel, Einheit, Rückfrage, Nachmessauftrag und Dach geprüft")


if __name__ == "__main__":
    main()
