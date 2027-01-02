# KIONOV.survey

**Vom Aufmaß zum bearbeitbaren Bestandsmodell** · [Version 0.3.0](https://github.com/KION-OV/survey/releases/tag/v0.3.0)

[Pakete herunterladen](https://github.com/KION-OV/survey/releases/tag/v0.3.0) · [SHA-256-Prüfsummen](https://github.com/KION-OV/survey/releases/download/v0.3.0/SHA256SUMS.txt) · [Windows x64](docs/Start-Windows.txt) · [Ubuntu 24.04 x86-64](docs/Start-Linux.txt) · [macOS-Vorschau für Apple Silicon](docs/Start-macOS.txt) · [Mobiles Aufmaß](Mobil/Lesen.md)

[Projekt und Film auf Deutsch](https://kionov.com/survey/) · [Italiano](https://kionov.com/it/survey/) · [English](https://kionov.com/en/survey/) · [English introduction](.github/README.md)

Desktop und mobiles Aufmaß sind in drei Sprachen verfügbar. Am Rechner wählst du unter **Datei → Sprache** oder mit `--sprache de`, `--sprache it` und `--sprache en` Deutsch, Italienisch oder Englisch. Bezeichnungen aus deinem Projekt und die Kennungen der Belege bleiben erhalten.

Entpacke das Mobil-ZIP und öffne **Aufmass.html** im Browser. Im Desktop-Paket liegt die Datei im Unterordner **Mobil**. Nimm einen Raum mit dem Telefon auf und sichere die Belege als verschlüsselte `.kaufnahme`. Du kannst die Datei in SURVEY am Rechner als [mobiles Aufmaß](docs/Bestandsaufnahme.md) öffnen. [Übernahme und Importbeleg in PLAN](docs/Planrueckgabe.md) sind eigene Schritte. Für den Importbeleg brauchst du eine [kompatible PLAN-Fassung](https://github.com/KION-OV/KIONOV.plan/commit/ffb6326c78a1ed29768228820cd298f5431a3085). PLAN 0.9.9 unterstützt diesen Beleg noch nicht.

Öffne eine leere Zeichnung oder einen schreibgeschützten PLAN-Stand. Mit [dem KI-Agenten und dem Modellfenster](docs/Atelier.md) lassen sich fotografierte Grundrisse, Fotos und Videos zu bearbeitbaren Modellvorschlägen ausarbeiten. Das [räumliche Aufmaß](docs/Aufmass.md) registriert Kameras und Laserscans, prüft Kontrollmaße und bereitet eine objektbezogene PLAN-Rückgabe vor.

[KI einrichten](docs/KI.md) · [Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und KI-Agent](docs/Anbindung.md)

Am [Modellarbeitsplatz](#im-modell-arbeiten) folgen Grundriss, Wandansicht, 3D und Modellwerte derselben Auswahl.

![Fenster F120 in Grundriss, Wandansicht, 3D und Modellwerten](docs/Modellarbeitsplatz.png)

## In zwei Minuten ein Fenster prüfen

1. Installiere unter Windows das MSI für dein Benutzerkonto oder entpacke das ZIP vollständig und starte **KIONOV.survey.exe**. Beide Pakete sind unsigniert. Die [Startanleitung](docs/Start-Windows.txt) liegt bei.
2. Wähle **Ohne KI → Ohne KI weiter** oder richte deine bevorzugte Verbindung ein. Für das Beispiel genügen das Programm und die enthaltenen Daten.
3. Öffne **Datei → Atelierhaus · Aufmaßbeispiel**. Drehe das Modell mit der linken Maustaste und wähle ein Fenster. Unter **Schnitt** siehst du die Öffnung in ihrer Wand. Ändere die Brüstung in den **Eigenschaften**. Mit **Strg+Z** nimmst du die Änderung zurück.
4. Unter **3D → Ebenen** kannst du Bauteile ausblenden. **Messen** zeigt die Entfernung zweier Modellpunkte. Eine unabhängige Maßkontrolle erfasst du im Messbuch.

Das Atelierhaus ist synthetisch. Für ein reales Projekt nutze **Datei → Neues Aufmaß** oder öffne eine vorhandene PLAN-Datei mit **Strg+O**. [3D im Aufmaß](docs/Ansicht3D.md) und [3D in PLAN](docs/Plan3D.md) nutzen die gemeinsame Ansicht von KIONOV.

## Vom ersten Aufmaß bis zur Bestandsänderung

1. Öffne **Datei → Rechenwerkzeuge** und [prüfe die lokale Einrichtung](docs/Werkzeuge.md). Ein neuer Download erfordert deine Zustimmung.
2. Beginne mit einem eigenen Aufmaß. Prüfe [Aufnahmen und Laserscans gemeinsam](docs/Fusion.md) oder [gleiche zwei vorhandene Aufmaße ab](docs/Modellabgleich.md). Der [KI-Agent](docs/Agentenpruefung.md) zeigt Änderungen vor der Übernahme.
3. [Korrigiere Bauteile im Modell](docs/Geometrie.md). Erfasse im [Messbuch](docs/Messbuch.md) die Messung, die unabhängige Kontrolle und die jeweilige Unsicherheit. [Vergleiche Bildmaße](docs/Messbuch.md#ein-bildmaß-mit-dem-aufmaß-vergleichen) mit den Befunden aus dem Messlauf.
4. Wähle unter **Übergabe** ein neues Projekt oder eine [Änderung im vorhandenen PLAN-Stand](docs/Planrueckgabe.md). Die Quelldatei bleibt schreibgeschützt.

Wenn eine Brüstung verdeckt ist, öffne die Eigenschaften des vorhandenen PLAN-Fensters und wähle **Brüstung vor Ort nachmessen**. Der [Nachmessauftrag](docs/Bestandsaufnahme.md#verdeckte-fensterbrüstung) führt dich am Telefon zum ausgewählten Raum und Fenster. Nach dem Rückweg kannst du beide Messungen am selben Fenster vergleichen. Für [Decken, Dächer, Treppen, sichtbare Anlagen und Fassaden](docs/Bestandsaufnahme.md#weitere-bauteile) gibt es getrennte Entwürfe mit Maßkontrolle und IFC4-Ausgabe.

Unter **Fachansichten → Fenster prüfen** siehst du die Bildbefunde direkt an den Öffnungen. [Verdeckte Wandabschnitte](docs/Atelier.md#verdeckte-wandabschnitte) lassen sich mit Blickrichtung für die Nachaufnahme markieren. Mit der **Bildlupe** kann der Agent Ausschnitte der ausgewählten Originale gezielt nachprüfen. Im Bildvergleich öffnest du dieselben Ausschnitte am Original. In den Eigenschaften kannst du [Fenster und Balkontüren mit unterschiedlichen Brüstungen](docs/Atelier.md#brüstungen-und-teilfelder) bearbeiten. Die [Balkontiefe](docs/Atelier.md#ausladung-der-balkone) lässt sich zusammen mit dem zugehörigen Geländer korrigieren. Die [Schattenstudie](docs/Atelier.md#sonne-und-schatten) verbindet das Aufmaß mit Gelände, Nachbarn und dem Berghorizont. Sie zeigt für jede beurteilbare Öffnung, welcher Anteil im Modell direkte Sonne erhält. Mit einem Prüfstrahl kannst du im Modell bis zum Hindernis zurückverfolgen, woher der Schatten kommt. Die Gegenprobe ohne angenommene Wanddicken zeigt, wie die Darstellungstiefe bei fehlendem Wandmaß die besonnte Fläche beeinflusst.

## Linux und macOS

Die [Linux-Anleitung](docs/Start-Linux.txt) beschreibt das DEB-Paket für Ubuntu 24.04 x86-64 und das portable Archiv. SURVEY verwendet den Dateidialog des Desktops über das XDG-Portal. Für einen eigenen Messlauf die [Rechenwerkzeuge](docs/Werkzeuge.md) gesondert einrichten. Eine neue PLAN-Zeichnung kann auch auf einem Rechner ohne installierte PLAN-Anwendung gespeichert werden.

Die [technische macOS-Vorschau](docs/Start-macOS.txt) ist für Apple Silicon vorgesehen. Die App hat noch keine Developer-ID-Signatur oder Notarisierung. Die [Desktop-Prüfung](.github/workflows/desktop.yml) erstellt die Pakete für alle drei Systeme und die Offline-Aufnahme.

## Aus dem Quelltext starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung für WGPU oder OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/survey.git
cd survey
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. SURVEY öffnet den Projektstart für ein neues, leeres Aufmaß. Zum Zeichnen und Prüfen gespeicherter Modelle genügen die Anwendung und die Projektdatei. Die beiden Beispiele findest du unter **Datei**. Mit **--atelierhaus --3d** öffnest du das eigene Aufmaß, mit **--beispiel --plan-3d** das PLAN-Beispiel.

## Im Modell arbeiten

Nach der Einrichtung öffnet sich **Projekt starten**. Hier kannst du zeichnen, Aufnahmen auswählen, ein mobiles Projekt übernehmen oder eines der beiden synthetischen Beispiele öffnen. Mit **Esc** kommst du zum Modell. **Datei → Projekt starten** bringt die Auswahl zurück.

Öffne das Atelierhaus und suche mit **Strg+K** nach **F120**. Mit **Eingabe** wählst du das Fenster im ersten Obergeschoss. Links siehst du die zugehörige Wand W12 im Projektbaum. Rechts stehen die Maße und ihr Prüfstand. **Teilen** stellt den Grundriss neben die Wandansicht. Mit **Drei Ansichten** kommt das gemeinsame 3D-Modell hinzu. Ziehe die Trennlinien, um die Ausschnitte anzupassen.

[Projektstart](docs/Projektstart.png) · [Detail bei 1280 × 720](docs/Detailansicht.png) · [Tabelle bei 720 × 620](docs/Modellwerte-schmal.png) · [Messbuch](docs/Messbuch-F120.png)

- [Direkt im Grundriss zeichnen](docs/Geometrie.md#direkt-im-grundriss-zeichnen) geht mit **W** für die Wand, **F** für das Fenster und **T** für die Tür. Tippe ein Maß am Zeiger und wechsle mit **Tab** zum nächsten Feld. Mit **V** wählst du das Bauteil aus und kannst eine Maßzahl anklicken.
- **Tabelle** oder **Strg+Alt+T** öffnet die Modellwerte. Filtere nach Bauteil, Geschoss oder offenen Prüfungen. Die Spalte **A [m²]** zeigt die Öffnungsfläche aus Breite und Höhe. Über den Filter kannst du bei wenig Platz alle Spalten einblenden. Die Pfeiltasten wechseln nach einem Klick in der Tabelle die Auswahl. Mit **Eingabe** oder Doppelklick erreichst du das Messbuch für ein messbares Bauteil im eigenen Aufmaß. **Stand merken** vergleicht die angezeigten Werte innerhalb der Sitzung.
- **Detail** oder **Strg+Alt+D** zeigt Maße der Auswahl und bei einer Wand die Lage der Öffnungen. A und B bezeichnen die Richtung der Wand. Die Ansicht von A nach B kann deshalb gegenüber dem Grundriss gedreht sein. Unbekannte Höhen bleiben offen.
- Ein Klick auf eine Zahl im **Prüfstand** führt zu einem passenden Einzelmaß. Der Prüfstand zählt auch Lage und Dicke der Wände. Im [Messbuch](docs/Messbuch.md) erfasst du Hauptmessung und unabhängige Kontrolle. Für Änderungen in PLAN ist zusätzlich eine eigene, geprüfte [Rückgabe](docs/Planrueckgabe.md) erforderlich.
- **Bereiche** öffnet die Arbeitsbereiche und die Einstellungen für die Fenster. **Strg+Alt+1** bis **Strg+Alt+4** stehen für Modell, Aufnahmen, Messbuch und Übergabe. Auf kleinen Bildschirmen erreichst du hier auch den Projektbaum. **Alt+←** springt im Modell zur vorherigen Auswahl.
- Mit **Zweitfenster** löst du Detail oder Tabelle vom Modell. **Strg+Eingabe** dockt das jeweilige Fenster wieder an. **Bereiche → Anordnung merken** speichert die Aufteilung auf diesem Rechner. Die Einstellung enthält keine Projektdaten. Während einer Sichtprobe bleiben die persönlichen Einstellungen unberührt.

Du kannst die verschlüsselte `.kaufnahme` auf das Fenster ziehen oder mit `kionov-survey Ort.kaufnahme` direkt zur Vorschau wechseln. Mit `kionov-survey Projekt.kplan Ort.kaufnahme` öffnest du die Aufnahme im Bezug zum gespeicherten Modell. Gib die Passphrase ein, prüfe die Vorschau und wähle für die Übernahme ein lokales Depot. Fotos und Videos auf der Zeichenfläche werden als Anhänge für den Agenten vorbereitet. Für die geometrische Auswertung ziehst du die Dateien in **Aufnahmen**.

## KI einrichten

Wähle beim ersten Start **ChatGPT**, **Dieser Rechner**, **Modellserver** oder **Ohne KI**. Unter **Datei → KI einrichten …** kannst du das später ändern. SURVEY erkennt die ChatGPT-Anmeldung der Codex CLI. Bei Bedarf startest du die Anmeldung im Browser aus dem Dialog. Für einen eigenen OpenAI-kompatiblen Dienst kannst du Adresse und Modellkennung auch offline speichern. Die Einstellungen für Rechner und Server bleiben beim Wechsel getrennt erhalten. Die [Anleitung zur Verbindung](docs/KI.md) erklärt die Zugänge, die optionale Textprobe und die Anforderungen für Bilder und Ton.

## Ausprobieren

1. Ziehe Pläne, Fotos oder ein Video auf die Zeichenfläche oder wähle sie unter **Agent** aus. Unter **Fachansichten → Lage** kannst du eine Adresse eingeben und öffentliche Karten und Höhen für Südtirol abrufen.
2. Beschreibe im Agentenfeld dein Ziel. Vor dem Senden siehst du die Anhänge und die gewählte Verbindung. Für ChatGPT kannst du **High**, **Very High** oder **Max** einstellen. Unter [Begehung mit Bild und Ton](docs/Atelier.md#begehung-mit-bild-und-ton) wählst du je nach Modell Einzelbilder, lokale Ausschnitte oder ein vollständiges Video. **Stiegenhäuser prüfen** ordnet Hinweise aus Aufnahmen, Planfotos und Sprache den Eingängen und Podesten zu. Senden übermittelt Modellkontext, Gespräch und gewählte Medien an den ausgewählten Dienst.
3. Vergleiche den Vorschlag in Grundriss, Schnitt und 3D mit den Belegen. Unter **Fachansichten → Höhen** siehst du die Fußbodenlinien im Aufriss. [Versetzte Gebäudeteile](docs/Atelier.md#höhen-versetzter-gebäudeteile) kannst du an einen Anteil der Geschosshöhe binden und ihre Richtung am Dach prüfen. Im [Vergleich](docs/Atelier.md#höhen-zweier-aufmaße-vergleichen) lassen sich zwei Aufrisse an derselben Wohnebene ausrichten.

   Bei Bedarf kannst du [weitere Umrisse anbauen](docs/Atelier.md#angrenzende-flügel-und-gemeinsame-kanten), [Wandanschlüsse im Schnitt prüfen](docs/Atelier.md#wandanschlüsse-über-geschossgrenzen) und eine [doppelt erfasste Öffnung zurückstellen](docs/Atelier.md#dasselbe-motiv-an-zwei-wänden). Eine [Tür am Zwischenpodest](docs/Atelier.md#tür-am-zwischenpodest) kann sich über zwei Wände erstrecken. Im Schnitt siehst du die gesamte Öffnung. In den Eigenschaften lässt sich die Schwelle mit dem Gelände vergleichen. Du kannst dem Agenten auch einen Folgeauftrag geben. Übernimm den Vorschlag erst nach der Prüfung.

4. Speichere das eigene Aufmaß als `.survey.json`. Unter **Datei** kannst du zwei getrennte Projekte vergleichen oder einen Prüfbericht schreiben. Wähle **3D → Darstellung → Fachansicht** für Bearbeitungsgriffe, Parallelprojektion, Perspektive, PNG und GLB. Mit öffentlichem Höhenraster kannst du Modell, Gelände und Oberfläche getrennt ansehen.

5. Unter **Agent → Bildabgleich vorbereiten** kannst du [Aufnahmen und Modellkanten vergleichen](docs/Atelier.md#bildabgleich). Der KI-Agent prüft das Modell in den Originalen. Du siehst für jede Kamera die Passpunkte und die Abweichung an getrennten Kontrollpunkten. Zwei Durchgänge mit denselben Aufnahmen kannst du unter **Datei → Mit anderem Aufmaß vergleichen** nebeneinander prüfen.
6. Im Menü **PLAN-Entwurf** kannst du ein [gemeinsames 3D-Paket mit Umgebung](docs/Atelier.md#gemeinsames-3d-paket) speichern. Darin bleiben versetzte Geschosse, Wandprofile, Öffnungen, Platten und Dachflächen bearbeitbar. Öffne das mitgelieferte **Bauteilverzeichnis** im Browser, um den Grundriss und den PLAN-Schlüssel zu einer Öffnung zu finden. Die klassische Zeichnung und die maßgeprüfte Rückgabe an ein bestehendes PLAN-Projekt bleiben eigene Wege.

**Eigene Aufnahmen**

Für die Registrierung und das Aufmaß unter **Aufnahmen** das räumliche Aufmaß wählen. Die [lokalen Werkzeuge](docs/Aufmass.md) verarbeiten JPEG, PNG, HEIC/HEIF, MP4, MOV, WebM, E57, PCD, LAS, LAZ, PLY und XYZ. Für eine frontal zugeschnittene Wand gibt es zusätzlich die [Einzelansicht](docs/Wandpilot.md). Beispielmaße sind synthetisch.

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

Für die [abgebildete Ansicht](docs/Modellarbeitsplatz.png) verwende `--atelierhaus --objekt F120 --drei-ansichten --tabelle --size 1440x900`. `--detail` öffnet die Wandansicht mit Messwerten, `--tabelle-frei` und `--detail-frei` öffnen die Zweitfenster.

Mit `--messbuch`, `--uebergabe` oder `--messlauf` öffnest du den jeweiligen Bereich. `--werkzeuge-pruefen` führt eine lokale Funktionsprüfung ohne Neuinstallation durch. `--rechenwerkzeuge` öffnet den Einrichtungsdialog.

Für die integrierten Python-Tests `SURVEY_PYTHON` und `SURVEY_SFM_PYTHON` wie in der [Einrichtung](docs/Aufmass.md) setzen. Die synthetischen Fälle zum Quellenabgleich laufen unter Windows mit `& $env:SURVEY_PYTHON -I src/fusion_test.py`. Das Auftragsregister ist für die PLAN-Rückgabe erforderlich. Ohne Auftrag bleiben lokale Aufmaße und IFC-Ausgaben möglich.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 3 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

## Lizenz

Für den Programmcode gilt die [GNU AGPL Version 3](LICENSE). [Herkunft von PLAN-Code und 3D-Bibliothek](docs/Entwicklung.md#herkunft). Die eingebetteten Schriften und Symbole behalten ihre [Lizenzhinweise](assets/). Stelle in öffentlichen Issues nur anonymisierte Beispiele bereit.
