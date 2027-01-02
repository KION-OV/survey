# Entwicklung von KIONOV.survey

Der eigenständige Einstieg liegt im Wurzelverzeichnis. Änderungen am Vorgängerprojekt sind für den Build nicht erforderlich.

## Herkunft

Aus [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan), historischer Stand `bf3fb6e9d36e84566173108fdfd9dc15e7b3aee5`, wurden die nativen Marken- und Navigationselemente, die Grundlage der SQLite-Leseschicht, eingebettete Schriften und Symbole sowie der optionale Zig-Adapter übernommen und angepasst. Die Arbeitsfläche, die Fachlogik, der Entwurfsspeicher und die anwendungsspezifischen Tests liegen in diesem Repository. Maßgeblich für neue Oberflächen ist [KIONOV Apps 1.1](../KIONOV-Design/Standard.md).

Die Raumermittlung in [konturen.rs](../src/atelier/konturen.rs) und [konturen/index.rs](../src/atelier/konturen/index.rs) basiert auf dem Raumkern von KIONOV.plan (`Plan-Rust/src/raeume.rs`, historischer Stand `12652f9c549eb67dea509a9561359e9116a51f41`). Die lokale Anpassung vom 20. Dezember 2026 nutzt die Achsen der tatsächlich übergebenen SURVEY-Wände und gleicht Beschriftungen je Ebene ab. Copyright © 2026 Dietmar Siegele und die Mitwirkenden von KIONOV.plan. Für die übernommenen Programmteile gilt die [GNU Affero General Public License Version 3](PLAN-Lizenz.txt) (AGPL-3.0-only).

Die [gemeinsame 3D-Ansicht 0.2.6](../module/ansicht3d/README.md) liegt mit ihrer Lizenz, ihren Prüfwerten und dem [Versionsnachweis](../module/ansicht3d.json) im Repository. Der Build benötigt keinen benachbarten Checkout. Die Adapter für [eigene Aufmaße](../src/atelier/raum/gemeinsam.rs), [Messflächen](../src/spatial/messbild.rs) und [PLAN](../src/ansicht.rs) teilen die Darstellung. Die Fachansichten behalten ihre eigenen Kamera- und Messfunktionen.

Der [Modellarbeitsplatz](Design.md#modellarbeitsplatz) orientiert sich am Projektstart, der Bauteilauswahl und der Fensteranordnung von [PLAN](https://github.com/KION-OV/KIONOV.plan/tree/1e330c315ef1432430c072f62be0f63cdf7271c9/Plan-Rust/src/rahmen). SURVEY nutzt dafür sein eigenes Modell, Messbuch und die mitgelieferte 3D-Ansicht. Die gespeicherte Anordnung liegt neben den lokalen Menüeinstellungen. Sie enthält weder Bauteilkennungen noch Projektpfade. Die Vergleichswerte einer Tabelle gelten für die laufende Sitzung im jeweiligen Projekt.

## Code lesen

| Datei | Aufgabe |
|---|---|
| [main.rs](../src/main.rs) | Programmstart, Kommandozeile, lokale Sichtprobe |
| [app.rs](../src/app.rs) | Arbeitsbereich, Suche, KI-Agent, Tastatur, Verlauf und Wechsel des Modells |
| [app/rahmen.rs](../src/app/rahmen.rs) | Projektstart, Bereichswechsel, Kopfzeile, Tastatur und lokale Anordnung |
| [navigation.rs](../src/app/arbeitsplatz/navigation.rs) und [bestand.rs](../src/app/arbeitsplatz/bestand.rs) | Projektbaum und Zuordnung der Auswahl zu Modell und Messbuch |
| [ansichten.rs](../src/app/arbeitsplatz/ansichten.rs), [tafel.rs](../src/app/arbeitsplatz/tafel.rs) und [zweitfenster.rs](../src/app/arbeitsplatz/zweitfenster.rs) | Arbeit mit Grundriss, Wandansicht, 3D, Detail und Modellwerten |
| [direkt.rs](../src/atelier/zeichnung/direkt.rs) und [masskette.rs](../src/atelier/zeichnung/masskette.rs) | Eingabe am Zeiger, richtungsabhängige Abstände und Klick auf eine Maßzahl |
| [pruefstand.rs](../src/app/arbeitsplatz/pruefstand.rs) und [bedienung.rs](../src/app/bedienung.rs) | Prüfstand aus dem Messbuch und Bedienprüfungen mit synthetischen Modellen |
| [app/arbeitsplatz.rs](../src/app/arbeitsplatz.rs) | Zeichenwerkzeuge, Menü, Kartenansicht, Bauteilauswahl, synchroner Modellvergleich |
| [app/agent.rs](../src/app/agent.rs) und [atelier/agentenlauf.rs](../src/atelier/agentenlauf.rs) | ChatGPT-Login, Aufträge, Abbruch, Modellansichten, Werkzeugprüfung und Übernahme |
| [atelier/mod.rs](../src/atelier/mod.rs) und [atelier/zeichnung.rs](../src/atelier/zeichnung.rs) | Eigenständige Aufmaße, Bearbeitung und Plausibilitätskontrolle |
| [atelier/raum.rs](../src/atelier/raum.rs) | Gemeinsames Dreiecksmodell für Tiefenprüfung, Auswahl, Vorschau, Dachvergleich und 3D-Ausgabe |
| [atelier/geo.py](../src/atelier/geo.py) und [atelier/lage.rs](../src/atelier/lage.rs) | Adressen, Gebäudeumrisse, Höhenraster, lokale Kartenkoordinaten |
| [atelier/planexport.rs](../src/atelier/planexport.rs) und [atelier/bericht.rs](../src/atelier/bericht.rs) | Neue PLAN-Zeichnung und begleitende Nachweise |
| [design.rs](../src/design.rs) und [anzeige.rs](../src/anzeige.rs) | Schriften, Menü, Symbole, Farben, Kennzahlen und Zeichenflächen |
| [profil.rs](../src/profil.rs) | Identität und Einstiegstexte von KIONOV.survey |
| [fach.rs](../src/fach.rs) | Fachzustand, Eingabeprüfung, lokaler Vorschlag und Arbeitsfläche |
| [auswertung.rs](../src/auswertung.rs) | Bezugspunkte für die Aufnahme |
| [kplan.rs](../src/kplan.rs) und [plan.rs](../src/plan.rs) | SQLite-Leser, Inhaltsprüfung, Typzuordnung und Ebenen |
| [ansicht.rs](../src/ansicht.rs) | Grundriss, Objektliste, Filter, Zoom und Auswahl |
| [entwurf.rs](../src/entwurf.rs) | Eigenes JSON-Format mit Versions- und Projektbindung |

## Windows

Mit vollständigem Rust- und C-Werkzeugsatz funktionieren die Cargo-Befehle aus der [Startanleitung](../README.md). Alternativ reicht in PowerShell `./Bauen.ps1 test`, anschließend `./Bauen.ps1 start`. Der Schalter `-Offline` setzt einen vorbereiteten Cargo-Cache voraus.

Ein vorhandener Satz Windows-GNU-Werkzeuge kann über `-Werkzeuge` oder die Prozessvariable `KIONOV_RUST_TOOLS` angegeben werden. Dazu gehören die Toolchain `stable-x86_64-pc-windows-gnu`, die Binutils in `ucrt64/bin`, Zig in `zig/ziglang/zig.exe` und die Adapter `kplan-cc.exe` und `kplan-ar.exe` im Werkzeugverzeichnis. Beide Adapter verwenden den Quelltext [zig.rs](../Werkzeuge/zig.rs). Das Skript setzt die benötigten Prozessvariablen für einen Aufruf und stellt sie anschließend zurück. Dieser Weg ist optional.

### Programmsymbol

Die [ICO-Datei](../assets/KIONOV.survey.ico) und die [PNG-Datei](../assets/KIONOV.survey.png) stammen aus dem gemeinsamen KIONOV-Symbolsatz. Bei einer Aktualisierung beide Dateien für SURVEY übernehmen. Der [Build](../build.rs) bettet die Bildgrößen und ihre Gruppe direkt in die Windows-EXE ein. Er braucht dafür weder einen zusätzlichen Ressourcencompiler noch einen benachbarten Checkout.

[programmsymbol.rs](../src/programmsymbol.rs) setzt über [WM_SETICON](https://learn.microsoft.com/windows/win32/winmsg/wm-seticon) das große und kleine Fenstersymbol passend zur Skalierung des Monitors, auf dem die Anwendung startet. Unter Windows erhält eframe ein leeres `IconData`. So bleiben die vorbereiteten Größen auch nach dem ersten Zeichnen erhalten. Auf anderen Plattformen verwendet eframe die PNG-Datei.

Windows-Verknüpfungen verwenden die Programmdatei mit Symbolindex 0. Beim Start über den Explorer öffnet sich kein zusätzliches Konsolenfenster. Die Kommandozeile verwendet die [vorhandene Konsole](https://learn.microsoft.com/windows/console/attachconsole) oder umgeleitete Ausgaben.

Der Windows-Test `windows_liest_alle_eingebetteten_symbolgroessen` gleicht die eingebetteten Bilddaten mit der ICO-Datei ab und lädt jede Größe über Windows. Beim Prüfen des Programms zusätzlich das Symbol an der EXE, in der Titelleiste und in der Taskleiste vergleichen. Bei 125 % Skalierung liefert `WM_GETICON` nach dem ersten Zeichnen die Vorlagen mit 20 und 40 Pixeln. Der Aufruf `--capture` blendet Rahmen und Taskleiste aus.

## KI-Verbindung

[Einrichtungsdialog](../src/app/einrichtung.rs), [Verbindung und Benutzereinstellungen](../src/ki/mod.rs), [Auftragssteuerung](../src/atelier/agentenlauf/client.rs) und [HTTP-Adapter](../src/ki/modellserver.py) sind von den Projektdateien getrennt. Das [Aufmaßgespräch](../src/ki/dialog.py) ordnet Antworten den bekannten Werkzeugen zu. Für jeden Auftrag gilt ein fester, vor dem Absenden ausgewählter Zugang. Die Anmeldedaten sind in keinem Entwurfsformat enthalten.

Die Prüfung `cargo test --locked modellanschluss_ohne_modell -- --ignored` nutzt ein synthetisches Bild und festgelegte HTTP-Antworten über einen zufälligen Loopback-Port. Sie prüft Modellliste, Textprobe, Aufmaßdialog, Modelländerung, Sperren und Begehung. Dafür muss Python mit Pillow installiert sein. Weder ein Modell noch eine ChatGPT-Sitzung sind erforderlich. Der Test belegt keine Erkennungsqualität und keine Kompatibilität mit einem bestimmten Server.

Mit `python -B Werkzeuge/Dialogprobe.py` werden die örtlichen Prüfungen in drei Sprachen mit vorgegebenen Antworten getestet. Zusätzlich wurden 13 synthetische Anliegen mit Qwen3.5-9B Q4_K_M und llama.cpp b13171 lokal ausgewertet. Das Modell erhielt die Meldungen und das JSON-Schema des Aufmaßdialogs über die Kommandozeile. Bei der Wiederholung mit diesen Antworten unterschieden die Prüfungen unter anderem das linke Fenster vom Blick von links, verlangten bei unklarem Ziel eine Rückfrage und beschränkten die allgemeine Rekonstruktion auf das benannte Geschoss. Die Auswahl der Räume und das Messbuch wurden in SURVEY gesondert geprüft. Daraus folgt keine allgemeine Trefferquote.

Die [anschließende Prüfung](https://github.com/KION-OV/survey/commit/337dcf559ea20eb73a285d5e4378fb81135abdcd) nutzte dasselbe Modell über den lokalen HTTP-Adapter. Der Rust-Test `spatial::dialog::tests::gespraech` hat die Aufnahmeposition für das zweite Fenster der Hofseite zugeordnet. Drei weitere synthetische Eingaben liefen über `dialog.py` und `modellserver.py`. Nach der örtlichen Auflösung der Kennungen entstanden der Nachmessauftrag von links, die auf das benannte Geschoss begrenzte Auswertung und eine Rückfrage bei fehlendem Ziel. Keine Änderung wurde freigegeben.

## Windows-Paket erstellen

1. Stelle eine Windows-x64-Toolchain mit Rust-Standardbibliothek und Python 3 bereit. Prüfe den gesperrten Stand wie in der [Startanleitung](../README.md#entwickeln-und-prüfen).
2. Für den verteilten Build gelten die Standardfunktionen. Mit PowerShell lassen sich persönliche Pfade aus den Rust-Diagnosen entfernen. Das Aufnahmeprogramm für den Film wird separat gebaut.
3. [Windows-Paket.py](../Werkzeuge/Windows-Paket.py) nimmt das Programm, das frei gezeichnete Atelierhaus, die Offline-Aufnahme, Startanleitungen und Lizenzhinweise auf. Die Hinweise beruhen auf den lokalen Cargo-Paketen für Windows und der Rust-Standardbibliothek. Die allgemeinen Lizenztexte für BSL-1.0 und CC0-1.0 liegen in Werkzeuge. Vor der Weitergabe das entpackte Programm separat öffnen.

~~~powershell
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$HOME=KIONOV","--remap-path-prefix=$HOME\.cargo=cargo","--remap-path-prefix=$PWD=survey") -join [char]31
cargo build --locked --release
python Werkzeuge/Windows-Paket.py dist/Desktop --msi
python Werkzeuge/mobilpaket.py dist/Mobil
~~~

Für das MSI ist WiX 3 mit der UI-Erweiterung erforderlich. Ohne `--msi` entsteht das portable ZIP. Das Skript verwendet einen vorhandenen gemeinsamen Cargo-Ordner, wenn CARGO_TARGET_DIR gesetzt ist. Die Ausgabe für Windows x64 wird mit dem Versionsstand aus Cargo.toml benannt. Für die Filmaufnahme gibt es eine [eigene Anleitung](Produktvideo.md).

## Lokale Tests

Die Tests legen eine kleine synthetische SQLite-Datei für den Import an und prüfen auch Fehlerfälle. Dazu kommen die fachliche Rechen- oder Eingabeprobe, die Gruppierung nach Geschoss, der Entwurfswechsel, die Suche sowie die Navigation mit mehreren Fensterbreiten. Ein Entwurf wird nach dem Schreiben neu eingelesen. Eine fremde Revision darf ihn nicht übernehmen.

Zum Prüfen im Fenster das Menü wechseln, eine leere Suche testen, eine Kennung wählen, eine Notiz ändern und einen Projektwechsel abbrechen. Die Änderung muss erhalten bleiben. Entwurf als neue Datei speichern, erneut öffnen und das Originalprojekt auf identischen Inhalt prüfen. Die Statuszeile unterscheidet Beispiel und schreibgeschützte Quelle.

Die Sichtprobe in diesem Repository stammt aus der nativen Windows-Anwendung. Die Layouttests arbeiten zusätzlich mit virtuellen Eingaben. Ein Cross-Check für Linux ersetzt keinen Start auf dem Zielgerät. Die UI-Proben umfassen DE, IT und EN. Eine vollständige Abnahme auf Touchgeräten und mit Screenreader steht aus.

### Reproduzierbares Messfeld

`python -B Werkzeuge/Messfeld.py` mit dem [Geometriewerkzeug](Werkzeuge.md) ausführen. Für COLMAP kann `SURVEY_SFM_PYTHON` auf die zweite Python-Umgebung zeigen. Ohne Auswahl läuft die Probe mit Scan, Fotos, Video und allen drei Quellen zusammen. `--lauf Scan` beschränkt sie auf die Punktwolke. Die Routine erzeugt alle Medien und Punktwolken im temporären Verzeichnis. Sie übergibt den Rechenwerkzeugen keine Wand- oder Öffnungsmaße.

Die synthetische Vorderwand misst 4,40 m × 3,00 m. Zwei Rücksprünge von je 2,00 m begrenzen die Scanfläche. In den Bildern ist der Bereich zwischen x = −0,70 und 0,45 m von z = 0,88 bis 2,30 m ohne Struktur. Die Kontrollrechnung ergibt eine Breite von 0,45 − (−0,70) = 1,15 m und eine Höhe von 2,30 − 0,88 = 1,42 m. Die Bildkontur bleibt bei widersprüchlicher Tiefe ein Hinweis. Zu jeder markierten Linie müssen Original und Bildzeit wiedergefunden werden.

Sechs Punktpaare pro Verband dienen der Einpassung. Die fünf zur Kontrolle zurückgehaltenen Punkte werden aus der Testgeometrie und den bekannten Kameraposen berechnet. Die Probe erfordert die Kontrolle innerhalb von 30 mm und wiederholt den Lauf mit einem um 150 mm verschobenen Kontrollpunkt. Dann muss die Ausgabe gesperrt bleiben. Diese Grenzen gelten für die synthetische Probe. Eine Freigabe am Gebäude braucht vor Ort erhobene unabhängige Maße.

Beim synthetischen Lauf vom 02.01.2027 mit [SURVEY main](https://github.com/KION-OV/survey/commit/bbd12e7477327f52609d7314faee4c4b7144d519) unter Windows betrugen die größten Kontrollabweichungen 0,0 mm im idealen Scan, 5,9 mm mit neun Fotos, 14,5 mm mit acht Videobildern und 4,3 mm im kombinierten Bildverband. Die gemeinsame Kontur maß 1.149,1 × 1.421,4 mm mit einer Unterkante bei 879,9 mm. Die Öffnung blieb wegen widersprüchlicher Belege offen. Alle vier Gegenproben sperrten die Ausgabe. Die Bildzuordnung kann je nach Rechner leicht abweichen.

Mit `--lauf Fotos --mit-protokoll` werden die Kamerawerte aus der synthetischen Projektion fest vorgegeben. Im selben Messfeld ergaben sich bei neun Bildern 5,7 mm als größte Kontrollabweichung. Die Kontur maß 1.148,1 × 1.421,2 mm mit einer Unterkante bei 879,7 mm. Die verschobene Kontrolle sperrte die Ausgabe wieder.

Die erste externe Gegenprobe verwendete vier Fotos der Westseite des [Zürcher Rathauses aus dem ISPRS-Datensatz](https://www.isprs.org/resources/datasets/sample-datasets/zurich/default.aspx). Die Referenzpunkte wurden geodätisch bestimmt, die Genauigkeit der Koordinaten liegt laut Datensatzbeschreibung in der Größenordnung von fünf Zentimetern. Für diese Gegenprobe blieben 102, 112, 113 und 122 von der Einpassung ausgeschlossen. Die fünf übrigen Punkte dieser Seite bildeten den Bezug. 35 Bildmarken in PIC001, PIC002, PIC015 und PIC016 wurden anhand der Fenster ausgewählt und höchstens um zwei Pixel lokal verfeinert. Die verdeckte Beobachtung von 102 in PIC002 blieb leer. Bei Einzelkalibrierung betrug das Kontrollmaximum 258 mm, bei gemeinsamer Kalibrierung 267 mm und mit festen Kalibrierwerten aus der Datensatzbeschreibung 209 mm. Bei der letzten Auswertung lagen die vier Kontrollen im quadratischen Mittel um 172 mm daneben. 860 gespeicherte Originalpixel wurden gegen die korrigierten Bildstrahlen geprüft. Die Korrektur erreichte am Rand 42,39 px, der größte verbliebene Rückprojektionsfehler 2,87 px. In allen Fällen blieben die Grenzwerte von 30, 50 und 100 mm überschritten. Der Lauf lieferte keine freigegebenen Flächen. Diese Werte betreffen die Markierung und die Rekonstruktion gemeinsam. Bilder und Messdaten sind im Repository nicht enthalten.

Der gesonderte [Fensterfall](Planrueckgabe.md#prüfung-mit-gespeicherten-ständen-aus-plan) mit [PLAN main](https://github.com/KION-OV/KIONOV.plan/commit/ffb6326c78a1ed29768228820cd298f5431a3085) verwendete dessen Import- und Speicherbefehle in einer isolierten Testkopie. Aus WebKit kam die Erstaufnahme, aus Edge die Nachmessung. Für `item/2` wurden 900 mm übernommen und mit 902 mm kontrolliert. PLAN meldete die Übernahme, die spätere Änderung, das fehlende Fenster und die Rücknahme getrennt. Die 3D-Pakete beider Anwendungen stimmten für alle vier Vergleichsstände überein. Das prüft den Dateiaustausch und die Modellbefehle. Die vollständige Handbedienung auf echten Mobilgeräten mit einem vermessenen Gebäude steht aus.

### Fotos im Vergleich zur Laservermessung

[Herz-Jesu-P8 der EPFL](https://documents.epfl.ch/groups/c/cv/cvlab-unit/www/data/multiview/denseMVS.html) liefert acht entzerrte Fotos, Kameradaten und ein [Lasermodell für die Auswertung](https://documents.epfl.ch/groups/c/cv/cvlab-unit/www/data/multiview/modelHerzJesu.html). Das Verfahren der Datenerhebung beschreiben C. Strecha, W. von Hansen, L. Van Gool, P. Fua und U. Thoennessen in [On Benchmarking Camera Calibration and Multi-View Stereo for High Resolution Imagery](https://documents.epfl.ch/groups/c/cv/cvlab-unit/www/data/multiview/cvpr2008.pdf), CVPR 2008.

Für den lokalen Vergleich `herzjesu_dense_images.tar.gz`, `herzjesu_dense_cameras.tar.gz` und `herzjesu.ply.bz2` zusammen in einen Ordner legen. Mit `python -B Werkzeuge/Fotovergleich.py ORDNER` die Originalarchive prüfen und auswerten. Das Werkzeug speichert keine Aufnahmen im Repository.

SURVEY rekonstruiert zuerst nur die acht Fotos mit gemeinsamem Objektiv. Für den Vergleich projiziert das Werkzeug die Netzknoten mit der publizierten Kamera von Bild 0003. Es verwendet Bildspuren aus mindestens drei Ansichten. Im Feld von 3 × 3 Pixeln müssen mindestens drei Pixel eine Referenztiefe liefern, die Spanne darf höchstens 30 mm betragen. Pro Pixel zählt der vorderste Knoten. Der nächste Bildtreffer muss innerhalb von 1,5 px liegen. Auf einem Raster bei 18, 50 und 82 Prozent von Bildbreite und Bildhöhe dienen die vier Ecken und die Mitte zum Einpassen. Die vier Seitenmitten bleiben der Kontrolle vorbehalten. Die zwei Kontrollstrecken verbinden dieselben Kontrollpunkte.

Im ersten Windows-Lauf vom 02.01.2027 entstanden 7.089 Modellpunkte. Bei 30 mm Grenze betrug die größte Abweichung der vier Kontrollen 20,4 mm, das quadratische Mittel 15,2 mm. Ein Versatz um 150 mm sperrte die Auswertung bei identischer Einpassung. Von 3.947 weiteren Zuordnungen lagen 3.196 innerhalb der Grenze. Der Median betrug 19,1 mm, das 95. Perzentil 55,2 mm, die größte Abweichung 3,33 m. Ein zweiter Lauf aus denselben Archiven ergab 7.028 Punkte, 20,1 mm als größte Kontrollabweichung und 15,1 mm als quadratisches Mittel. Diesmal lagen 3.204 von 3.947 weiteren Zuordnungen innerhalb der Grenze. Die Bildrekonstruktion und die Zuordnung zum jeweils nächsten Punkt des Rasters können von Lauf zu Lauf variieren.

In beiden Läufen sperrte die absichtlich verschobene Kontrolle die Ausgabe. Alle neun Flächenvorschläge des jeweiligen Ausgangslaufs blieben als lückenhaft gekennzeichnet. Die Bildzuordnung kann an Tiefensprüngen falsch sein. Die Werte beschreiben dieses eigene Verfahren mit der veröffentlichten Referenzkamera. Sie sind weder eine unabhängige Abnahme des Gebäudes noch das Ergebnis des offiziellen Vergleichs dichter Dreiecksnetze.

### Scanflächen im Vergleich zum Referenzmodell

[ISPRS Indoor Modelling, Fälle 5 und 4](https://isprs.org/resources/datasets/benchmarks/IndoorModeling/dataset.aspx) enthält getrennte Punktwolken und IFC-Dateien. Die Stationsvorschau untersucht bei 25 mm Ebenentoleranz jeweils 350.000 Originalzeilen. Erst danach liest `Werkzeuge/Scanvergleich.py` das IFC im selben räumlichen Bezug ein. Beispiel für die Ausführung mit den lokalen Dateien und IfcOpenShell

```text
python -B Werkzeuge/Scanvergleich.py CaseStudy5_UoM.zip CaseStudy5_UoM_IFC.ifc --toleranz-mm 25
python -B Werkzeuge/Scanvergleich.py CaseStudy4_UVigo.zip CaseStudy4_UVigo_IFC.ifc --toleranz-mm 25
```

Der Vergleich bildet für jeden geraden IFC-Wandkörper das kleinste umschließende Rechteck im Grundriss. Er zählt Abschnitte mit maximal 3° Richtungsabweichung, höchstens 100 mm Abstand zur näheren Wandseite in der Mitte des Abschnitts und einer Überdeckung von mindestens der halben IFC-Wandhöhe. Als Mindestlänge gilt der kleinere Wert aus 0,60 m und der halben Wandlänge. Überlappungen zählen entlang einer Wand nur einmal.

| Fall | Originalpunkte | Senkrechte Flächen mit Treffer | IFC-Wände mindestens zur Hälfte abgedeckt | Abgedeckte Wandlänge | Sichtlücken |
| --- | ---: | ---: | ---: | ---: | ---: |
| Melbourne | 13.951.021 | 48 von 95 | 35 von 53 | 124,09 von 177,26 m (70,0 %) | 34 |
| Vigo | 9.529.657 | 23 von 74 | 21 von 41 | 115,09 von 146,22 m (78,7 %) | 19 |

Das ist ein eigener geometrischer Vergleich für die Vorschau. Die Werte hängen unter anderem von der Möblierung und den modellierten Wandabschnitten ab. Alle Sichtlücken blieben offen. Für die Freigabe fehlen eine Einpassung und unabhängige Kontrollmaße. Die Originaldaten bleiben außerhalb des Repositorys.

### Bedienoberfläche und Sprachen

Mit `--sprache de`, `--sprache it` oder `--sprache en` startet ein einzelner Prozess in der gewünschten Sprache. Die Einstellung im Menü **Datei** gilt auch beim nächsten Start. Im [Sprachkatalog](../module/sprache/Katalog.tsv) steht pro Zeile zuerst der deutsche Wortlaut, dann folgen Italienisch und Englisch. Die Spalten sind durch Tabulatoren getrennt. Formatangaben müssen gleich bleiben. `sprache::satz!` übersetzt bei der Ausgabe, `sprache::meldung` behandelt die Anzeige bekannter lokaler Prüfmeldungen. Messwerte, Projekttexte und Belegkennungen bleiben in den gespeicherten Daten unverändert. Messbericht, Schnittstellenprotokolle, lokale Werkzeugdiagnosen und Antworten externer Dienste können in der Quellsprache vorliegen.

## Grenzen des aktuellen Stands

Die erste Sichtung unter Aufnahmen zählt Dateiendungen. Das [räumliche Aufmaß](Aufmass.md) trennt Bildrekonstruktion, Einpassung und Bauteilbearbeitung. src/spatial.rs verwaltet den Arbeitsstand, src/spatial.py verarbeitet Messdaten, src/sfm.py führt COLMAP aus. Die [Einzelansicht](Wandpilot.md) bleibt für ebene Wandzuschnitte verfügbar. Die [neue Zeichnung](Atelier.md) startet leer. Die KI-Auswertung wird nur durch einen ausdrücklichen Auftrag ausgelöst. Modellbilder und öffentliche Raster ersetzen keine örtliche Maßkontrolle.

Das Programm verwendet keine Telemetrie und benötigt für die lokalen Beispiele keinen Netzzugriff. Aus Quellstand und Nutzertexten können vertrauliche Daten in einem selbst gespeicherten Entwurf entstehen. Nur synthetische Testfälle in dieses Repository aufnehmen. Das betrifft auch Bildschirmfotos und Ausgaben der Kommandozeile.

## Desktop-Pakete

Der GitHub-Workflow `desktop.yml` nutzt getrennte Windows-, Linux- und macOS-Rechner. Für Windows erstellt er zusätzlich das eigenständige Mobilpaket und vergleicht beide ausgelieferten HTML-Dateien mit dem Stand im Repository. Für einen eigenen Build im sauberen Git-Checkout mit der jeweiligen nativen Rust-Toolchain und der Komponente `rust-docs` wie folgt vorgehen. Die Linux-Ausgabe braucht zusätzlich `dpkg-deb`, die macOS-Ausgabe die Apple-Kommandozeilenwerkzeuge.

```sh
cargo build --locked --release
python3 Werkzeuge/Unix-Paket.py dist/Desktop
```

Das Ziel muss leer sein. Die Pakete enthalten das synthetische Atelierhaus, die Einstiegshilfe und den Quellverweis auf den exakten Commit. SHA256SUMS erfasst die Archive und Installationspakete. Auf macOS erstellt das Skript eine ZIP-Datei und ein PKG, auf Ubuntu ein tar.gz-Archiv und ein DEB. Die Prüfung startet die entpackte Anwendung, prüft das Modell gegen das enthaltene Beispiel und erzeugt GLB, Messbericht und PLAN-Zeichnung in einem temporären Ordner. Der Bericht und die PLAN-Zeichnung werden mit den Öffnungsmaßen aus dem Beispiel verglichen. Die Prüfung kontrolliert bei der Zeichnung auch die Geschosse und Wandbezüge. Unter Linux wird die Oberfläche über Xvfb geöffnet, auf dem Mac im CPU-Modus. Für die eigenen Versuche das Archiv entpacken und `Werkzeuge/Unix-Probe.py` mit dem entpackten Programmordner und einem leeren Ausgabeordner starten. Die Probe benötigt Pillow und eine grafische Sitzung, unter Linux zusätzlich Xvfb, xauth und Mesa. Für die Fachtests mit synthetischen Aufnahmen `SURVEY_PYTHON` auf das eingerichtete Python 3.12 setzen. Die zweite Umgebung wird daneben gesucht.

Der Workflow nutzt nur das Repository und synthetische Daten. Er erstellt weder einen Release noch eine Freigabe und lädt keine Projekte hoch.

### Prüfung der Installationspakete und optionale Signatur

Der Desktop-Workflow baut Prüfpakete ohne Herausgebersignatur. Er installiert und entfernt das MSI auf einem temporären Windows-Rechner und vergleicht die Dateien mit dem ZIP. Auf macOS entpackt er das PKG und vergleicht die App mit der aus dem ZIP. Der Ubuntu-Lauf prüft das DEB und die portable Fassung. Die Browserprüfung nutzt in Edge eine simulierte Kamera. WebKit prüft den Dateieingang ohne Kamera. Beide vergleichen eine verschlüsselte Kopie nach dem Neustart und weisen eine absichtlich veränderte Datei ab. Der Teilen-Dialog und die direkte Dateiablage sind im Test nachgebildet. Der Desktop liest die jeweiligen Dateien unter Windows und macOS ein.

Die Paketwerkzeuge erwarten zum Signieren zusätzlich `--sign` und einen dafür eingerichteten Rechner. Ohne passenden Schlüssel oder bei fehlgeschlagener Prüfung bricht dieser Aufruf ab. Schlüssel und Zugangsdaten bleiben außerhalb des Quellstands.

- Windows benötigt [SignTool](https://learn.microsoft.com/windows/win32/seccrypto/signtool), `SURVEY_WINDOWS_SIGNER` mit dem Fingerabdruck des Herausgeberzertifikats im persönlichen Zertifikatspeicher und `SURVEY_WINDOWS_TIMESTAMP` mit der HTTPS-Adresse des Zeitstempeldienstes. Das Werkzeug signiert die Programmkopie sowie bei `--msi` auch das MSI. Die Binärdatei im Build-Ordner bleibt unverändert.
- Unter macOS stehen `SURVEY_MAC_APP` und `SURVEY_MAC_INSTALLER` für die vollständigen Developer-ID-Namen desselben Teams und `SURVEY_MAC_NOTARY_PROFILE` für ein hinterlegtes Schlüsselbundprofil. Der Aufruf mit `--sign` sendet die App und das PKG zur [Notarisierung an Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). Danach wird die Bestätigung angeheftet und geprüft.
- Unter Linux wählt `SURVEY_GPG_FINGERPRINT` den genauen Signierschlüssel für die abgetrennte Signatur von SHA256SUMS. Das Programm prüft die Signatur gegen denselben Fingerabdruck.

### Lizenzbeilagen unter macOS

Einige über Cargo bezogene Archive verweisen nur im Manifest auf MIT. [Die Zuordnung](../Werkzeuge/lizenzen.py) ist auf die geprüften Namen und Versionen beschränkt. Der Paketbau bezieht die zusätzlichen Texte aus [Werkzeuge/Lizenzen](../Werkzeuge/Lizenzen). Er lädt dafür keine Dateien aus dem Netz nach.

- Steven Sheldon gibt für [block 0.1.6](https://github.com/SSheldon/rust-block/blob/47178790cfc9d4a8b092051d8b413b78bd31254a/Cargo.toml) und [dispatch 0.2.0](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/Cargo.toml) MIT an. Der beigefügte [MIT-Text mit seiner Urheberangabe](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt) stammt aus dem Quellstand der älteren objc2-Bibliotheken.
- Für [malloc_buf](https://github.com/SSheldon/malloc_buf/blob/d9a3e539642bd90e07df458d226b19cdfa606863/LICENSE) liegt der eigene Lizenztext bei.
- Für die jüngeren MIT-Versionen der objc2-Familie enthält das Paket zusätzlich die [Hinweise des Projekts](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) aus dem verwendeten Stand und den [MIT-Text mit Urheberangabe von Mads Marquart](https://github.com/madsmtm/objc2/blob/ee9a7ada2131f5944b8750428e265c15632f2a19/LICENSE-MIT.txt).
