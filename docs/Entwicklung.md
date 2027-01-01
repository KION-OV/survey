# Entwicklung von KIONOV.survey

Der eigenständige Einstieg liegt im Wurzelverzeichnis. Änderungen am Vorgängerprojekt sind für den Build nicht erforderlich.

## Herkunft

Aus [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan), historischer Stand `bf3fb6e9d36e84566173108fdfd9dc15e7b3aee5`, wurden die nativen Marken- und Navigationselemente, die Grundlage der SQLite-Leseschicht, eingebettete Schriften und Symbole sowie der optionale Zig-Adapter übernommen und angepasst. Die Arbeitsfläche, die Fachlogik, der Entwurfsspeicher und die anwendungsspezifischen Tests liegen in diesem Repository. Maßgeblich für neue Oberflächen ist [KIONOV Apps 1.1](../KIONOV-Design/Standard.md).

Die Raumermittlung in [konturen.rs](../src/atelier/konturen.rs) und [konturen/index.rs](../src/atelier/konturen/index.rs) basiert auf dem Raumkern von KIONOV.plan (`Plan-Rust/src/raeume.rs`, historischer Stand `12652f9c549eb67dea509a9561359e9116a51f41`). Die lokale Anpassung vom 20. Dezember 2026 nutzt die Achsen der tatsächlich übergebenen SURVEY-Wände und gleicht Beschriftungen je Ebene ab. Copyright © 2026 Dietmar Siegele und die Mitwirkenden von KIONOV.plan. Für die übernommenen Programmteile gilt die [GNU Affero General Public License Version 3](PLAN-Lizenz.txt) (AGPL-3.0-only).

Die [gemeinsame 3D-Ansicht 0.2.1](../module/ansicht3d/README.md) liegt mit ihrer Lizenz, ihren Prüfwerten und dem [Versionsnachweis](../module/ansicht3d.json) im Repository. Der Build benötigt keinen benachbarten Checkout. Die Adapter für [eigene Aufmaße](../src/atelier/raum/gemeinsam.rs), [Messflächen](../src/spatial/messbild.rs) und [PLAN](../src/ansicht.rs) teilen die Darstellung. Die Fachansichten behalten ihre eigenen Kamera- und Messfunktionen.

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

## Windows-Paket erstellen

1. Stelle eine Windows-x64-Toolchain mit Rust-Standardbibliothek und Python 3 bereit. Prüfe den gesperrten Stand wie in der [Startanleitung](../README.md#entwickeln-und-prüfen).
2. Für den verteilten Build gelten die Standardfunktionen. Mit PowerShell lassen sich persönliche Pfade aus den Rust-Diagnosen entfernen. Das Aufnahmeprogramm für den Film wird separat gebaut.
3. [Windows-Paket.py](../Werkzeuge/Windows-Paket.py) nimmt das Programm, das frei gezeichnete Atelierhaus, die Offline-Aufnahme, Startanleitungen und Lizenzhinweise auf. Die Hinweise beruhen auf den lokalen Cargo-Paketen für Windows und der Rust-Standardbibliothek. Die allgemeinen Lizenztexte für BSL-1.0 und CC0-1.0 liegen in Werkzeuge. Vor der Weitergabe das entpackte Programm separat öffnen.

~~~powershell
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$HOME=KIONOV","--remap-path-prefix=$HOME\.cargo=cargo","--remap-path-prefix=$PWD=survey") -join [char]31
cargo build --locked --release
python Werkzeuge/Windows-Paket.py dist
python Werkzeuge/mobilpaket.py dist
~~~

Das Skript verwendet einen vorhandenen gemeinsamen Cargo-Ordner, wenn CARGO_TARGET_DIR gesetzt ist. Die Ausgabe für Windows x64 wird mit dem Versionsstand aus Cargo.toml benannt. Für die Filmaufnahme gibt es eine [eigene Anleitung](Produktvideo.md).

## Lokale Tests

Die Tests legen eine kleine synthetische SQLite-Datei für den Import an und prüfen auch Fehlerfälle. Dazu kommen die fachliche Rechen- oder Eingabeprobe, die Gruppierung nach Geschoss, der Entwurfswechsel, die Suche sowie die Navigation mit mehreren Fensterbreiten. Ein Entwurf wird nach dem Schreiben neu eingelesen. Eine fremde Revision darf ihn nicht übernehmen.

Zum Prüfen im Fenster das Menü wechseln, eine leere Suche testen, eine Kennung wählen, eine Notiz ändern und einen Projektwechsel abbrechen. Die Änderung muss erhalten bleiben. Entwurf als neue Datei speichern, erneut öffnen und das Originalprojekt auf identischen Inhalt prüfen. Die Statuszeile unterscheidet Beispiel und schreibgeschützte Quelle.

Die Sichtprobe in diesem Repository stammt aus der nativen Windows-Anwendung. Die Layouttests arbeiten zusätzlich mit virtuellen Eingaben. Ein Cross-Check für Linux ersetzt keinen Start auf dem Zielgerät. Eine vollständige Abnahme in Grat, auf Touchgeräten, mit Screenreader und in weiteren Sprachen steht aus.

## Grenzen des aktuellen Stands

Die erste Sichtung unter Aufnahmen zählt Dateiendungen. Das [räumliche Aufmaß](Aufmass.md) trennt Bildrekonstruktion, Einpassung und Bauteilbearbeitung. src/spatial.rs verwaltet den Arbeitsstand, src/spatial.py verarbeitet Messdaten, src/sfm.py führt COLMAP aus. Die [Einzelansicht](Wandpilot.md) bleibt für ebene Wandzuschnitte verfügbar. Die [neue Zeichnung](Atelier.md) startet leer. Die KI-Auswertung wird nur durch einen ausdrücklichen Auftrag ausgelöst. Modellbilder und öffentliche Raster ersetzen keine örtliche Maßkontrolle.

Das Programm verwendet keine Telemetrie und benötigt für die lokalen Beispiele keinen Netzzugriff. Aus Quellstand und Nutzertexten können vertrauliche Daten in einem selbst gespeicherten Entwurf entstehen. Nur synthetische Testfälle in dieses Repository aufnehmen. Das betrifft auch Bildschirmfotos und Ausgaben der Kommandozeile.

## Desktop-Pakete

Der GitHub-Workflow `desktop.yml` nutzt getrennte Windows-, Linux- und macOS-Rechner. Für Windows erstellt er zusätzlich das eigenständige Mobilpaket und vergleicht beide ausgelieferten HTML-Dateien mit dem Stand im Repository. Für einen eigenen Build im sauberen Git-Checkout mit der jeweiligen nativen Rust-Toolchain und der Komponente `rust-docs` wie folgt vorgehen. Die Linux-Ausgabe braucht zusätzlich `dpkg-deb`, die macOS-Ausgabe die Apple-Kommandozeilenwerkzeuge.

```sh
cargo build --locked --release
python3 Werkzeuge/Unix-Paket.py dist/Desktop
```

Das Ziel muss leer sein. Die Pakete enthalten das synthetische Atelierhaus, die Einstiegshilfe und den Quellverweis auf den exakten Commit. Das erzeugte SHA256SUMS bezieht sich auf die Archive. Die Prüfung startet die entpackte Anwendung, prüft das Modell gegen das enthaltene Beispiel und erzeugt GLB, Messbericht und PLAN-Zeichnung in einem temporären Ordner. Der Bericht und die PLAN-Zeichnung werden mit den Öffnungsmaßen aus dem Beispiel verglichen. Die Prüfung kontrolliert bei der Zeichnung auch die Geschosse und Wandbezüge. Unter Linux wird die Oberfläche über Xvfb geöffnet, auf dem Mac im CPU-Modus. Für die eigenen Versuche das Archiv entpacken und `Werkzeuge/Unix-Probe.py` mit dem entpackten Programmordner und einem leeren Ausgabeordner starten. Die Probe benötigt Pillow und eine grafische Sitzung, unter Linux zusätzlich Xvfb, xauth und Mesa. Für die Fachtests mit synthetischen Aufnahmen `SURVEY_PYTHON` auf das eingerichtete Python 3.12 setzen. Die zweite Umgebung wird daneben gesucht.

Der Workflow nutzt nur das Repository und synthetische Daten. Er erstellt weder einen Release noch eine Freigabe und lädt keine Projekte hoch.

### Lizenzbeilagen unter macOS

Einige über Cargo bezogene Archive verweisen nur im Manifest auf MIT. [Die Zuordnung](../Werkzeuge/lizenzen.py) ist auf die geprüften Namen und Versionen beschränkt. Der Paketbau bezieht die zusätzlichen Texte aus [Werkzeuge/Lizenzen](../Werkzeuge/Lizenzen). Er lädt dafür keine Dateien aus dem Netz nach.

- Steven Sheldon gibt für [block 0.1.6](https://github.com/SSheldon/rust-block/blob/47178790cfc9d4a8b092051d8b413b78bd31254a/Cargo.toml) und [dispatch 0.2.0](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/Cargo.toml) MIT an. Der beigefügte [MIT-Text mit seiner Urheberangabe](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt) stammt aus dem Quellstand der älteren objc2-Bibliotheken.
- Für [malloc_buf](https://github.com/SSheldon/malloc_buf/blob/d9a3e539642bd90e07df458d226b19cdfa606863/LICENSE) liegt der eigene Lizenztext bei.
- Für die jüngeren MIT-Versionen der objc2-Familie enthält das Paket zusätzlich die [Hinweise des Projekts](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) aus dem verwendeten Stand und den [MIT-Text mit Urheberangabe von Mads Marquart](https://github.com/madsmtm/objc2/blob/ee9a7ada2131f5944b8750428e265c15632f2a19/LICENSE-MIT.txt).
