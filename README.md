# KIONOV.survey

[PLAN-Modell in 3D öffnen, schneiden und messen](docs/Plan3D.md)

**Agentengesteuertes Scan-to-BIM** · Entwicklungsstand 0.1.0

Öffne eine leere Zeichnung oder einen schreibgeschützten PLAN-Stand. Mit [dem KI-Agenten und dem Modellfenster](docs/Atelier.md) lassen sich fotografierte Grundrisse, Fotos und Videos zu bearbeitbaren Modellvorschlägen ausarbeiten. Das [räumliche Aufmaß](docs/Aufmass.md) registriert Kameras und Laserscans, prüft Kontrollmaße und bereitet eine objektbezogene PLAN-Rückgabe vor.

[KI einrichten](docs/KI.md) · [Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und KI-Agent](docs/Anbindung.md)

## Vom ersten Aufmaß bis zur Bestandsänderung

1. Öffne **Datei → Rechenwerkzeuge** und [prüfe die lokale Einrichtung](docs/Werkzeuge.md). Ein neuer Download erfordert deine Zustimmung.
2. Beginne mit einem eigenen Aufmaß. Prüfe [Aufnahmen und Laserscans gemeinsam](docs/Fusion.md) oder [gleiche zwei vorhandene Aufmaße ab](docs/Modellabgleich.md). Der [KI-Agent](docs/Agentenpruefung.md) zeigt Änderungen vor der Übernahme.
3. [Korrigiere Bauteile im Modell](docs/Geometrie.md). Erfasse im [Messbuch](docs/Messbuch.md) die Messung, die unabhängige Kontrolle und die jeweilige Unsicherheit. [Vergleiche Bildmaße](docs/Messbuch.md#ein-bildmaß-mit-dem-aufmaß-vergleichen) mit den Befunden aus dem Messlauf.
4. Wähle unter **Übergabe** ein neues Projekt oder eine [Änderung im vorhandenen PLAN-Stand](docs/Planrueckgabe.md). Die Quelldatei bleibt schreibgeschützt.

Unter **Fenster prüfen** siehst du die Bildbefunde direkt an den Öffnungen. [Verdeckte Wandabschnitte](docs/Atelier.md#verdeckte-wandabschnitte) lassen sich mit Blickrichtung für die Nachaufnahme markieren. Mit der **Bildlupe** kann der Agent Ausschnitte der ausgewählten Originale gezielt nachprüfen. Im Bildvergleich öffnest du dieselben Ausschnitte am Original. In den Eigenschaften kannst du [Fenster und Balkontüren mit unterschiedlichen Brüstungen](docs/Atelier.md#brüstungen-und-teilfelder) bearbeiten. Die [Balkontiefe](docs/Atelier.md#ausladung-der-balkone) lässt sich zusammen mit dem zugehörigen Geländer korrigieren. Die [Schattenstudie](docs/Atelier.md#sonne-und-schatten) verbindet das Aufmaß mit Gelände, Nachbarn und dem Berghorizont. Sie zeigt für jede beurteilbare Öffnung, welcher Anteil im Modell direkte Sonne erhält. Mit einem Prüfstrahl kannst du im Modell bis zum Hindernis zurückverfolgen, woher der Schatten kommt. Die Gegenprobe ohne angenommene Wanddicken zeigt, wie die Darstellungstiefe bei fehlendem Wandmaß die besonnte Fläche beeinflusst.

## Starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung mit OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/survey.git
cd survey
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. SURVEY startet mit einem neuen, leeren Aufmaß. Zum Zeichnen und Prüfen gespeicherter Modelle genügen die Anwendung und die Projektdatei. Das synthetische Beispiel ist über **Datei** oder `--beispiel` erreichbar.

## KI einrichten

Wähle beim ersten Start **ChatGPT**, **Dieser Rechner**, **Modellserver** oder **Ohne KI**. Unter **Datei → KI einrichten …** kannst du das später ändern. SURVEY erkennt die ChatGPT-Anmeldung der Codex CLI. Bei Bedarf startest du die Anmeldung im Browser aus dem Dialog. Für einen eigenen OpenAI-kompatiblen Dienst kannst du Adresse und Modellkennung auch offline speichern. Die Einstellungen für Rechner und Server bleiben beim Wechsel getrennt erhalten. Die [Anleitung zur Verbindung](docs/KI.md) erklärt die Zugänge, die optionale Textprobe und die Anforderungen für Bilder und Ton.

## Ausprobieren

1. Ziehe Pläne, Fotos oder ein Video auf die Zeichenfläche oder wähle sie unter **Agent** aus. Unter **Lage** kannst du eine Adresse eingeben und öffentliche Karten und Höhen für Südtirol abrufen.
2. Beschreibe im Agentenfeld dein Ziel. Vor dem Senden siehst du die Anhänge und die gewählte Verbindung. Für ChatGPT kannst du **High**, **Very High** oder **Max** einstellen. Unter [Begehung mit Bild und Ton](docs/Atelier.md#begehung-mit-bild-und-ton) wählst du je nach Modell Einzelbilder, lokale Ausschnitte oder ein vollständiges Video. **Stiegenhäuser prüfen** ordnet Hinweise aus Aufnahmen, Planfotos und Sprache den Eingängen und Podesten zu. Senden übermittelt Modellkontext, Gespräch und gewählte Medien an den ausgewählten Dienst.
3. Vergleiche den Vorschlag in Grundriss, Schnitt und 3D mit den Belegen. Unter **Höhen** siehst du die Fußbodenlinien im Aufriss. [Versetzte Gebäudeteile](docs/Atelier.md#höhen-versetzter-gebäudeteile) kannst du an einen Anteil der Geschosshöhe binden und ihre Richtung am Dach prüfen. Im [Vergleich](docs/Atelier.md#höhen-zweier-aufmaße-vergleichen) lassen sich zwei Aufrisse an derselben Wohnebene ausrichten.

   Bei Bedarf kannst du [weitere Umrisse anbauen](docs/Atelier.md#angrenzende-flügel-und-gemeinsame-kanten), [Wandanschlüsse im Schnitt prüfen](docs/Atelier.md#wandanschlüsse-über-geschossgrenzen) und eine [doppelt erfasste Öffnung zurückstellen](docs/Atelier.md#dasselbe-motiv-an-zwei-wänden). Eine [Tür am Zwischenpodest](docs/Atelier.md#tür-am-zwischenpodest) kann sich über zwei Wände erstrecken. Im Schnitt siehst du die gesamte Öffnung. In den Eigenschaften lässt sich die Schwelle mit dem Gelände vergleichen. Du kannst dem Agenten auch einen Folgeauftrag geben. Übernimm den Vorschlag erst nach der Prüfung.

4. Speichere das eigene Aufmaß als `.survey.json`. Unter **Datei** kannst du zwei getrennte Projekte vergleichen oder einen Prüfbericht schreiben. Unter **3D → Darstellung** stehen Parallelprojektion, Perspektive, PNG und GLB zur Verfügung. Mit öffentlichem Höhenraster kannst du Modell, Gelände und Oberfläche getrennt ansehen.

5. Unter **Agent → Bildabgleich vorbereiten** kannst du [Aufnahmen und Modellkanten vergleichen](docs/Atelier.md#bildabgleich). Der KI-Agent prüft das Modell in den Originalen. Du siehst für jede Kamera die Passpunkte und die Abweichung an getrennten Kontrollpunkten. Zwei Durchgänge mit denselben Aufnahmen kannst du unter **Datei → Mit anderem Aufmaß vergleichen** nebeneinander prüfen.
6. Im Menü **PLAN-Entwurf** kannst du ein [gemeinsames 3D-Paket mit Umgebung](docs/Atelier.md#gemeinsames-3d-paket) speichern. Darin bleiben versetzte Geschosse, Wandprofile, Öffnungen, Platten und Dachflächen bearbeitbar. Öffne das mitgelieferte **Bauteilverzeichnis** im Browser, um den Grundriss und den PLAN-Schlüssel zu einer Öffnung zu finden. Die klassische Zeichnung und die maßgeprüfte Rückgabe an ein bestehendes PLAN-Projekt bleiben eigene Wege.

**Eigene Aufnahmen**

Für die Registrierung und das Aufmaß unter **Aufnahmen** das räumliche Aufmaß wählen. Die [lokalen Werkzeuge](docs/Aufmass.md) verarbeiten JPEG, MP4, E57, PCD, LAS und XYZ. Für eine frontal zugeschnittene Wand gibt es zusätzlich die [Einzelansicht](docs/Wandpilot.md). Beispielmaße sind synthetisch.

Die Messwerkzeuge arbeiten auch ohne KI. Für Gespräche im Aufmaß und in der Zeichnung gilt dieselbe [Verbindung](docs/KI.md). Die Schnellprüfung nutzt lokale Regeln. Es gibt keine automatische PLAN-Freigabe oder Veröffentlichung.

## Mit einem PLAN-Projekt arbeiten

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Bezugspunkte für die Aufnahme“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** sichert den Entwurf. Beim Fortschreiben überprüft SURVEY die bisherige Datei und legt den vorigen Stand unter `SURVEY-Verlauf` ab. „Kopie speichern unter“ verlangt einen neuen Dateinamen. Eigene Zeichnungen öffnen direkt. Für einen gebundenen Fachentwurf zuerst denselben PLAN-Stand laden. Für eine andere Revision desselben Projekts im leeren räumlichen Aufmaß „Frühere PLAN-Revision neu zuordnen“ wählen. Vor der Rückgabe die Quellen neu einpassen und die Objektbezüge prüfen.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. **Strg+J** öffnet oder schließt den Agenten.

Beispieldaten und reale Projekte bleiben getrennt. Der Import erschließt die gespeicherten Zeichenobjekte. Er liefert noch keine vollständige semantische Übergabe zwischen den Programmen.

## Entwickeln und prüfen

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
cargo run --locked -- --check
cargo run --locked -- --check "Projekt.kplan"
cargo run --locked -- --capture Sichtprobe.png --size 1440x900
cargo run --locked -- --grat
```

`--check` gibt lokal eine JSON-Zusammenfassung aus. Bei echten Projekten kann sie Projektangaben enthalten. Für Screenshots einen freien Dateinamen wählen. `--grat` zeigt den App-Rahmen ohne zweite Wortmarke. Eine Integration in die Systemleiste wird dadurch nicht simuliert.

Mit `--messbuch`, `--uebergabe` oder `--messlauf` öffnest du den jeweiligen Bereich. `--werkzeuge-pruefen` führt eine lokale Funktionsprüfung ohne Neuinstallation durch. `--rechenwerkzeuge` öffnet den Einrichtungsdialog.

Für die integrierten Python-Tests `SURVEY_PYTHON` und `SURVEY_SFM_PYTHON` wie in der [Einrichtung](docs/Aufmass.md) setzen. Die synthetischen Fälle zum Quellenabgleich laufen unter Windows mit `& $env:SURVEY_PYTHON -I src/fusion_test.py`. Das Auftragsregister ist für die PLAN-Rückgabe erforderlich. Ohne Auftrag bleiben lokale Aufmaße und IFC-Ausgaben möglich.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 3 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Internes KIONOV-Projekt. [Hinweise zum übernommenen PLAN-Code](docs/Entwicklung.md#herkunft). Die mitgelieferten Schriften und Symbole behalten ihre jeweiligen [Lizenzhinweise](assets/).
