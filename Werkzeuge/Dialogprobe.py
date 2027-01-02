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
        ("Verifica il terzo radiatore.", "Heizkörper", "radiator"),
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
    for text, value in [
        ("Die zweite Öffnung um einhundertfünf Zentimeter verschieben.", 105),
        ("Move the second opening by one hundred and five centimetres.", 105),
        ("Sposta la seconda apertura di centocinque centimetri.", 105),
        ("Die zweite Öffnung um acht Zentimeter verschieben.", 8),
        ("Move the second opening by twenty-five centimetres.", 25),
        ("Sposta la seconda apertura di ventitré centimetri.", 23),
        ("Sposta la seconda apertura di uno virgola zero cinque centimetri.", 1.05),
        ("Move the second opening by one point zero five centimetres.", 1.05),
    ]:
        v = probe(text, "Maßänderung", field="Links", unit="cm", mode="add")
        assert v["tool"] == "correct" and v["args"]["ordinal"] == 2, (text, v)
        assert abs(v["args"]["value"] - value / 100) < 1e-10, (text, v)
    for text in ["2 oder 3 cm", "one or two cm", "tre oppure quattro cm",
                 "1/2 cm", "2–3 cm", "25 +/- 2 cm", "1.2.3 cm", "1 000 cm",
                 "minus 5 cm", "-5 cm", "twelve hundred and five cm", "3 ft 2 in"]:
        v = probe(text, "Maßänderung", field="Links", unit="cm", mode="subtract")
        assert v["tool"] == "ask", (text, v)
    assert dialog["quantity"](["40 cm", "Nein, doch 41."], "cm") is None
    assert probe("Erst die Brüstung prüfen.", "Prüfen")["args"]["ordinal"]==0
    for frage,nummer,ok in [
        ("Die Brüstung um 2 cm versetzen.",2,False),
        ("Prüfe die Brüstung.",1,False),
        ("Check the 2nd window.",1,False),
        ("Check the 2nd window.",2,True),
        ("Check window number two.",2,True),
        ("Controlla la finestra 3.",3,True),
        ("Prüfe Fenster 3 und 4",3,False),
        ("Prüfe Fenster 3 und 4.",4,False),
        ("Zweite Öffnung um 3 cm versetzen.",2,True),
    ]:
        antwort=dialog["assistant"](dict(prompt=frage,state={},history=[],antworten=[
            dict(Handlung="Prüfen",Objekt="Fenster",Nummer=nummer)]))
        assert (antwort["tool"]=="inspect")==ok,(frage,antwort)
    for aktion in ["Rekonstruieren","Aufnahmehilfe","Prüfen"]:
        antwort=dialog["assistant"](dict(prompt="Zeige mir die offenen Punkte im [Geschoss].",
            state=dict(storey=True),history=[],antworten=[
                dict(Handlung=aktion,Objekt="Geschoss",Nummer=0)]))
        assert antwort["tool"]=="storey" and antwort["args"]["target"]=="level"
    for text in ["Rekonstruiere das gesamte [Geschoss] und zeige mir alle Stellen, an denen ich nachmessen muss.",
                 "Ricostruisci i locali del [Geschoss].", "Show all missing checks across the [Geschoss]."]:
        v = probe(text, "Geschossauswertung", "Geschoss")
        assert v["tool"] == "storey" and v["args"]["target"] == "level"
    offener = probe("Die Brüstung am linken Fenster ist verdeckt.", "Nachmessauftrag", Standpunkt="Ohne", Wortlaut="")
    assert offener["tool"] == "request" and "viewpoint" not in offener["args"]
    for text, pos, wortlaut, wunsch in [
        ("Die Brüstung bei F120 ist verdeckt. Fotografiere es von links.", "Links", "von links", "left"),
        ("Take another photo from the right.", "Rechts", "from the right", "right"),
        ("Riprendi la finestra da entrambi i lati.", "Beide", "da entrambi i lati", "both"),
    ]:
        antwort = probe(text, "Nachmessauftrag", Standpunkt=pos, Wortlaut=wortlaut)
        assert antwort["args"] == dict(ordinal=0, target="window", viewpoint=wunsch)
    # Auch ein vom Modell geliefertes wörtliches Zitat kann ein Fenster
    # statt eines Standpunkts benennen.
    for frage,pos in [
        ("Bitte das linke Fenster vor Ort nachmessen, die Brüstung ist verdeckt.", "Links"),
        ("Check the right-hand window on site.", "Rechts"),
        ("Riprendi la finestra di sinistra.", "Links"),
    ]:
        v=probe(frage,"Nachmessauftrag",Standpunkt=pos,Wortlaut=frage)
        assert v["tool"]=="request" and "viewpoint" not in v["args"]
    frage="Bitte das linke Fenster von rechts fotografieren."
    assert probe(frage,"Nachmessauftrag",Standpunkt="Rechts",Wortlaut=frage)["args"]["viewpoint"]=="right"
    assert probe(frage,"Nachmessauftrag",Standpunkt="Links",Wortlaut=frage)["tool"]=="ask"
    assert probe("Setz das kurz mal dahin.","Auswählen","Auswahl")["tool"]=="ask"
    for pos in ("Links", "Unklar"):
        assert probe("Verdeckt. Bitte eine neue Aufnahme.", "Nachmessauftrag",
                     Standpunkt=pos, Wortlaut="von links")["tool"] == "ask"
    assert probe("Die neue Messung ist da.", "Brüstungsnachmessung")["tool"] == "sill"
    assert probe("Verwende die erste Dachschräge.", "Schrägfläche", "Dach")["tool"] == "incline"
    print("Dialogprobe · Ziel, Einheit, Rückfrage, Nachmessauftrag und Dach geprüft")


if __name__ == "__main__":
    main()
