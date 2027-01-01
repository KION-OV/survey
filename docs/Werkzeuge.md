# Rechenwerkzeuge einrichten

Öffne **Rechenwerkzeuge** im Einrichtungsdialog. Der erste Schritt ist eine lokale Prüfung. Du brauchst weder einen KI-Agenten noch ein geöffnetes Projekt. Klappe einen Befund auf, um den Programmpfad, die erkannten und benötigten Versionen und die Funktion der Pakete zu sehen. **Bericht kopieren** übernimmt auch die lokalen Werkzeugpfade in die Zwischenablage.

| Einsatz | Python unter `%LOCALAPPDATA%\KionovSurvey` |
|---|---|
| Registrierte Fotos einschließlich HEIC und HEIF, Videos, Kamerapassung, Höhenraster, E57, PCD, LAS, LAZ, PLY, XYZ, IFC4 und Übergabeschema | `tools312\Scripts\python.exe` · CPython 3.12 mit 64 Bit und [festgelegten Paketen](../requirements.txt) |
| Räumliche Registrierung mit CPU | `venv\Scripts\python.exe` · CPython 3.11 mit 64 Bit, pycolmap 4.2.1 und NumPy 2.4.6 |

Die Prüfung verwendet Import- und Funktionsproben im Speicher, zum Beispiel JPEG, Kameraoperationen, Punktabgleich und eine IFC4-Rückleseprobe. Ob sich eine bestimmte Aufnahme dekodieren und einpassen lässt, bleibt bis zum Messlauf offen. **Abspielen** braucht separat ffplay im Suchpfad.

## Programmordner und Python-Pfade

Unter Windows ist der Basisordner `%LOCALAPPDATA%\KionovSurvey`. Linux verwendet `$XDG_DATA_HOME/KionovSurvey`, üblicherweise `~/.local/share/KionovSurvey`. Auf macOS ist es `~/Library/Application Support/KionovSurvey`. In den beiden Unix-Umgebungen heißen die Programme `tools312/bin/python` und `venv/bin/python`. Die Werkzeuge brauchen ein eigenes, lokales Benutzerverzeichnis.

## Einrichten und reparieren

1. Beende laufende Messaufträge und schließe weitere SURVEY-Fenster. Wähle **Einrichtung vorbereiten** oder **Reparatur vorbereiten**. Prüfe die Zielordner und die Paketlisten.
2. SURVEY verwendet ein vorhandenes lokales uv. Fehlt es, kann Windows x64 mit den Systemprogrammen curl und tar nach Bestätigung das [Paket uv 0.12.17 von PyPI](https://pypi.org/project/uv/0.12.17/#files) laden. SURVEY prüft die SHA-256-Werte von Paket und Programm. Alternativ kann ein vorhandenes 64-Bit-Python mit venv und ensurepip uv in einer eigenen Hilfsumgebung installieren. Du kannst auch ein vertrauenswürdiges lokales Programm wählen, unter Windows `uv.exe` und unter Linux und macOS `uv`. Unter Ubuntu braucht die Einrichtung per System-Python das Paket `python3-venv`.
3. **Download erlauben und einrichten** erlaubt den Bezug fehlender Python-Laufzeiten und fertiger Pakete über GitHub und PyPI. **Offline einrichten** nutzt ein vorhandenes uv, lokale Laufzeiten und den uv-Cache. Fehlende Dateien stoppen den Vorgang. Eine Online-Einrichtung braucht eine eigene Bestätigung.
4. SURVEY prüft beide neuen Umgebungen vor dem Ordnerwechsel und anschließend über die tatsächlichen Laufzeitpfade. Mit **Abbrechen** oder **Esc** forderst du den Abbruch an. War der Wechsel bereits im Gang, warte auf die Meldung zur Rücknahme. Bei einer Dateisperre die genannten Ordner erhalten und die laufenden Programme schließen.

**Letzte Einrichtung zurücknehmen** legt die neuen Ordner beiseite und holt die zuvor vorhandenen zurück. Die Sicherung liegt unter `KionovSurvey\Werkzeuge-…\vorher`. Nach einer Ersteinrichtung können wieder beide Werkzeuge fehlen. Der uv-Cache, verwaltete Python-Laufzeiten und beiseitegelegte Ordner bleiben erhalten.

Eigene Laufzeitpfade über `SURVEY_PYTHON` und `SURVEY_SFM_PYTHON` haben Vorrang. Verwende dafür absolute lokale Programmpfade. Ohne zweite Vorgabe sucht das Aufmaß neben dem Ordner der ersten Umgebung nach `venv\Scripts\python.exe` unter Windows und `venv/bin/python` unter Linux und macOS. Abweichende Vorgaben sperren den automatischen Wechsel. Für die Standardeinrichtung SURVEY ohne die eigenen Vorgaben neu starten.

Über **Datei → Rechenwerkzeuge** oder `--rechenwerkzeuge` öffnest du den Dialog direkt. Mit `--werkzeuge-pruefen` erhältst du den Bericht auf der Kommandozeile. Ein Fehler führt zu einem von null verschiedenen Rückgabewert. Die Prüfung startet weder eine Installation noch ein Modell.
