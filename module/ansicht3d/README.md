# KIONOV Ansicht 3D

`kionov-ansicht3d` 0.2.6 ist eine eigenständige Rust-Bibliothek für orthografische 3D-Ansichten. Du kannst direkt ein RGB-Bild berechnen oder einen interaktiven Viewer in egui einbetten. Beide Wege funktionieren ohne PLAN- oder STRUCT-Checkout. Der Kern liest keine Projektdateien und fordert keine Rechte an. Das Fachprogramm liefert die sichtbare Geometrie, prüft die Quelle und entscheidet, welche Aktion ein Treffer öffnen darf.

Die Kamera, die Rasterung, das WGPU-Grundgerüst und der Shader gehen auf **KIONOV.plan**, Stand `e37726a`, `Plan-Rust/src/raum.rs` und `Plan-Rust/src/raum/` zurück. Die Fassung aus **KIONOV.struct**, `module/ansicht3d`, ergänzt freie Flächen, Profile, Linien, Punkte, die Trefferprüfung und `kionov.ansicht3d/1`. Die [AGPL-3.0-Lizenz](LICENSE) und die Herkunftsangaben der Quelldateien gehören zur Übernahme. Die synthetische [Fassadenszene](tests/Pruefszene.json) stammt aus der gemeinsamen Koordination vom 21.12.2026.

## Einbau

Das eigenständige Beispiel [Messplatz](https://github.com/KION-OV/ansicht3d/tree/main/Messplatz) zeigt die feste Git-Bindung an 0.2.1. Der Schaukasten verwendet die lokale Version 0.2.6 und zeigt zusätzlich das gerenderte Bild.

### Direkt aus Git

Für eine bestehende Anwendung ist dies der vollständige Eintrag für den bisherigen öffentlichen Stand 0.2.1 auf [GitHub](https://github.com/KION-OV/ansicht3d). Die bisherigen Schnittstellen und das Austauschformat bleiben in 0.2.6 erhalten.

```toml
[dependencies]
ansicht3d = { package = "kionov-ansicht3d", git = "https://github.com/KION-OV/ansicht3d", rev = "4c57991fc8890b500623164158bff3f43ffac40d", version = "=0.2.1", default-features = false }
egui = { version = "=0.31.1", default-features = false }
```

Für **0.2.6** in einem sauberen Checkout des gewünschten Commits `python -B Werkzeuge/uebernehmen.py --cargo` ausführen. Die Ausgabe ist die direkt einsetzbare Abhängigkeit mit vollständiger Commit-ID und exakter Version. Sie setzt voraus, dass dieser Commit im öffentlichen Repository verfügbar ist. Das Werkzeug prüft lokal den Paketinhalt und ändert keinen Client. Bei diesem Alias lautet der Import `use ansicht3d::Blick;`. Ohne Alias heißt die Crate `kionov_ansicht3d`.

Nach der Änderung in der Anwendung einmal `cargo fetch` mit Netzzugang ausführen, die erzeugte `Cargo.lock` prüfen und im Anwendungsprojekt mitführen. Danach baut `cargo build --locked --offline` aus dem lokalen Cargo-Bestand. Ein frischer Rechner benötigt vorab auch die externen Crates und bei Git-Bezug den Git-Stand im Cargo-Cache.

### Lokal und offline

Für die versionierte Übernahme ins Anwendungsprojekt gilt folgender Eintrag. Nur die benötigten Features zuschalten. Der Standardumfang genügt für CPU-Ausgabe und egui.

```toml
[dependencies]
ansicht3d = { package = "kionov-ansicht3d", path = "module/ansicht3d", version = "=0.2.6" }
```

| Merkmal | Einsatz |
| --- | --- |
| Standard | egui 0.31.1 mit CPU-Rasterung, geometrischer Auswahl, Ebenen, Schnitten und Messung |
| `plan` | `plan::Grundlage` und `plan::Fenster` für geprüfte KPLAN-2-Abbilder, dazu konkave Platten und horizontale Zonengrenzen |
| `gpu` | WGPU für Anwendungen mit eigenem eframe-Start. 32-Bit-Tiefe und `ansicht3d::gpu::gpu_init(cc)` im Fensterkonstruktor verwenden |
| `nativ` | Desktopstart über `ansicht3d::nativ::starten` mit WGPU und CPU/Glow. Bei WGPU-Initialisierungsfehlern vor dem Programmstart steht derselbe einmalige Konstruktor für Glow bereit |

Nutze pro gleichzeitig sichtbarer Zeichenfläche einen eigenen `Viewer`. Das Fachmodell und die Kamera bleiben zwischen Bildern erhalten. Mit `KIONOV_3D_DIAGNOSE=1` meldet der native Start den verwendeten Grafikadapter oder den CPU-Modus in der lokalen Fehlerausgabe.

### Erste Bilder und Bedienung

Aus dem vollständigen Repository mit aktuellem stabilem Rust und bereits geladenen Abhängigkeiten ausführen. Für die PNG-Datei einen freien Dateinamen wählen.

```sh
cargo run --locked --offline --example dreieck
cargo run --locked --offline --example projektion
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml -- --pruefen Schaukasten/formen.png
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --features fenster -- --fenster
```

Das erste Beispiel wählt das Zentrum eines Dreiecks aus. Das zweite projiziert einen Weltpunkt und prüft die Rückrechnung. Die Anwendung **Schaukasten** hat ein eigenes Manifest, eine eigene Sperrdatei und einen eigenen Workspace. Sie gehört nur zum zentralen Repository. Die installierte Bibliothek enthält beide Cargo-Beispiele.

Der Prüflauf zeichnet Würfel, Zylinder und Pyramide auf einem Sockel. Er prüft für jedes Objekt die Zahl sichtbarer Pixel, klickt über egui auf zwei Deckflächen, misst 3,0000 m und prüft Schnitt, Ebenenwechsel und veraltete Treffer. Bei Erfolg schreibt er eine PNG-Datei mit 960 × 640 Pixeln. Er benötigt weder Bildschirm noch Grafiktreiber. Für das Fenster wählt `--fenster` bevorzugt WGPU. `--glow` erzwingt CPU-Rasterung mit OpenGL-Fenster.

Im Fenster mit links drehen, mit rechts, mittlerer Taste oder Umschalt und Ziehen verschieben. Das Mausrad zoomt um den Zeiger. Doppelklick passt die Szene bei gleicher Richtung ein. Für die Messprobe **XY** und **Messen** wählen und die Mittelpunkte von Würfel und Zylinder anklicken. Die beiden Deckflächen liegen bei Z = 1,5 m. Ein Schnitt entlang Z bei −0,1 m zeigt auf der kleineren Seite nur noch den Sockel. **Gegenseite** kehrt die Auswahl des Halbraums um. Unter **Schnitt → Aus** erscheint wieder die ganze Geometrie.

### Eine Million einzelne Rundstäbe

Für viele gerade Rundstäbe gibt es ab 0.2.3 das Modul `staebe`. Das ausführbare Beispiel im zentralen Repository erzeugt 25 Geschosse mit je 40.000 Stäben von 16 mm Durchmesser. Die Szene umfasst ausschließlich die Stäbe. Alle Maße und Kennungen sind synthetisch.

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example bewehrung -- --pruefen
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example bewehrung --features fenster -- --fenster
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example bewehrung --features fenster -- --gpu-test
```

Der erste Aufruf kontrolliert jede ID und vergleicht je 200 Zeigerproben mit dem CPU-Bild in Übersicht und Detail. Im Fenster mit der linken Maustaste drehen und mit dem Rad zoomen. **Detail oben** zeigt die oberste Lage im Ausschnitt. Ein Klick wählt den vordersten Stab. Für einen verdeckten Stab die Nummer von 1 bis 1.000.000 eingeben und **Einzeln zeigen** wählen. **Gesamt** hebt die Isolation, den Geschossfilter und den Schnitt auf. Die CPU kann bei der Gesamtansicht deutlich langsamer reagieren.

Der GPU-Test verlangt einen Hardwareadapter. Nach dem Laden und 20 Aufwärmbildern misst er 120 Drehbilder bei vollständiger Instanzzahl. Vor jeder Zeitmarke wartet er auf die vorherige GPU-Einreichung. Das Ergebnis enthält Fenstersystem und Bildsynchronisation. Die tatsächliche Auflösung hängt von der Anzeigeskalierung ab. In einem separaten Bild kodiert der Test jede ID als RGB-Wert und vergleicht 2.000 belegte Pixel mit der geometrischen Auswahl. Der Prüflauf verlangt mindestens 30 FPS und bei dieser Stichprobe mindestens 99,5 % Übereinstimmung. Das sind Prüfkriterien für die synthetische Szene. An Dreieckskanten sind Rundungsunterschiede zwischen Geräten möglich. Optional als letztes Argument einen vorhandenen leeren Ausgabeordner angeben. Der Lauf schreibt fünf PNG-Dateien mit Übersicht, ausgewähltem Stab, Farbänderung, isoliertem Stab und ID-Bild.

#### Einbau in eigene Anwendungen

1. Einen `staebe::Bestand` mit festen Weltgrenzen einschließlich Radiusreserve anlegen. Je Stab zwei Achspunkte in Weltmetern, Radius in Metern, Farbe und eine eindeutige Nummer größer null angeben. Das Fachprogramm verknüpft die Nummer mit dem geprüften Quellstand. Beim Quellenwechsel Bestand, laufenden Import und Viewer gemeinsam austauschen.
2. Benachbarte Stäbe mit ähnlichen Durchmessern in `Block::neu` zusammenstellen. Das Beispiel verwendet 625 Blöcke mit je 1.600 Stäben. Über `Bestand::setzen` nur betroffene Blöcke austauschen. Die Daten eines Blocks werden vor dem Austausch geprüft. Ein Stab darf nicht gleichzeitig zwei Blöcken gehören. `entfernen` löscht einen Block, `sichtbar` behält seine Daten für das Wiedereinblenden.
3. Auf dem Desktop kann `Ladung::starten` einen Iterator auf einem Arbeitsthread auswerten. Ein begrenzter Kanal puffert höchstens zwei fertige Blöcke. Im UI pro Bild `weiter` mit einem Blockbudget aufrufen und bis zum Abschluss weitere Bilder anfordern. Bei einem Fehler bleiben bereits übernommene Blöcke erhalten. Für einen atomaren Modellwechsel zunächst einen getrennten Bestand füllen.
4. Pro Zeichenfläche einen `StabViewer` halten und mit `zeigen` zeichnen. Ein Klick liefert `StabAktion::treffer`. Alternativ mit `Bestand::kamera`, `rendern` und `auswahl` ohne Fenster arbeiten. Die Ausgabe und die Zeigerprobe verwenden Rasterpixel ab links oben. `Bestand::isolieren` übersteuert den Blockfilter bis zum Aufruf mit `None`. Der Schnitt bleibt dabei aktiv.

#### Aufwand und Genauigkeit

Die GPU speichert pro geradem Stab 36 Byte Instanzdaten, bei einer Million rund 34,3 MiB zuzüglich weiterer Puffer und CPU-Daten. Ein Block erhält seinen Puffer beim ersten Zeichnen. Eine Änderung lädt nur den ersetzten Block neu. Die Projektion der achsenparallelen Blockhüllen schließt ganze Bereiche außerhalb von Bild und Schnittebene aus. Sichtbare Blöcke bleiben bis zum Entfernen oder Ersetzen im Speicher, auch wenn sie später aus dem Bild wandern.

Ist der größte Durchmesser eines Blocks kleiner als ein Rasterpixel, zeichnet die Engine in reinen Stabmodellen jede Achse als ein Pixel breites Band. Die Achsenenden werden auf 1/32 Pixel und die Bandkanten auf 1/256 Pixel gerundet. Bei größeren Durchmessern teilen sich die Instanzen einen geschlossenen Zylinder mit zwölf Seiten und 44 Dreiecken. Der Klick prüft das Pixelzentrum der sichtbaren Kandidaten ohne zusätzlichen Fangradius. Bei `schematisch = true` liegt der Treffer auf der Achse. Für einen Oberflächentreffer im Detail heranzoomen. Auch dort bleibt die Oberfläche facettiert.

### Rohbau mit 2,38 Millionen Stäben

Seit 0.2.4 zeichnet `StabViewer` gerade und gebogene Stäbe zusammen mit den Dreiecken der Bauteile. Das Beispiel [Rohbau](https://github.com/KION-OV/ansicht3d/tree/main/Schaukasten/examples/rohbau.rs) ist eine synthetische Lastprobe über 50 Geschosse mit je 100 Feldern. Die Zählung bezieht sich auf einzeln anwählbare Objekte. Auch ein geschlossener Bügel mit vier Bögen zählt nur einmal.

| Objektart | Anzahl | Farbe |
|---|---:|---|
| Deckenstäbe in zwei Lagen und zwei Richtungen | 2.000.000 | Blau und Kupfer |
| Längseisen der Unterzüge | 40.000 | Rot |
| Zulagen | 40.000 | Violett |
| Geschlossene Bügel | 200.000 | Gold |
| U-förmige Randeinfassungen an vier Seiten | 100.000 | Grün |
| Deckenfelder, Unterzüge und Stützen | je 5.000 | Grautöne |
| Wände | 1.000 | Grau |

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau -- --pruefen
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster -- --fenster
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster -- --gpu-test
```

**Gesamt** zeigt den geschlossenen Rohbau. **Vorne freilegen** blendet die vordere Reihe der Deckenfelder und Unterzüge in allen Geschossen aus. **Unterzug** und **Rand** zeigen die Bewehrung des obersten Geschosses im Detail. **Schnitt** öffnet die Ansicht bei Y = 0,32 m. Mit dem Zahlenfeld die Ebene verschieben und mit **Gegenseite** den Halbraum wechseln. **Nur Stahl** zeigt die komplette Bewehrung. Auf ein Objekt klicken oder seine Nummer eingeben und **Einzeln** wählen. **Gesamt** setzt die Filter zurück. Beim Laden sind die Ansichtswechsel gesperrt.

Der CPU-Test löst sämtliche 2.396.000 IDs auf und vergleicht in sechs Ansichten je 32 Zeigerproben mit dem Raster. Der Hardwaretest misst die Rotation in **Gesamt** und **Nur Stahl** mit jeweils 20 Aufwärmbildern und 120 Zeitintervallen. Er kontrolliert die eingereichte Objektzahl in jedem Messbild. Für die Gesamtansicht gilt das Ziel von mindestens 30 FPS. Die Bildrate hängt unter anderem von GPU, Fenstergröße und Bildsynchronisation ab. Optional als letztes Argument einen vorhandenen leeren Ordner für zehn Farbbilder und drei Diagnosebilder angeben.

In den Diagnosebildern von Gesamtansicht, Unterzug und Schnitt gibt die GPU die unteren 24 Bits der ID als RGB aus. Der Test vergleicht alle auf mindestens einem Renderweg belegten Pixel mit dem CPU-Bild und prüft je 200 Klicks. Die Grenzwerte sind 99,5 % gleiche Pixelkennungen und mindestens 198 übereinstimmende Klicks je Ansicht. Der Hintergrund kann durch Dithering um einen Farbwert abweichen. Alle IDs der Lastprobe haben einen Blauwert unter 160. In der geschlossenen Ansicht darf kein Stahl durch den Beton scheinen.

#### Biegeformen und Bauteile einbinden

- `Block::gebogen` erhält je `Biegestab` eine ID, die Schenkelschnittpunkte, den Stahlradius, einen gemeinsamen Biegeradius der Mittellinie und die Farbe. Alle Längen sind Meter. Für einen geschlossenen ebenen Bügel den Startpunkt wiederholen. Offene Formen dürfen räumlich verlaufen. Bei direkter Umkehr, kollinearen Punkten oder zu kurzen Schenkeln lehnt die Engine den Block ab.
- Die Engine kürzt bei einer Richtungsänderung um den Winkel α beide Schenkel um R × tan(α/2). Sie fügt einen tangentialen Kreisbogen mit höchstens 15° je Abschnitt ein. Benachbarte Abschnitte teilen sich den Querschnitt. Nur freie Enden erhalten Stirnflächen. In der Fernansicht darf der ursprüngliche Polygonzug den Bogen ersetzen, wenn die Abweichung R × (1/cos(α/2) − 1) unter einem halben Pixel bleibt. Die GPU hält dafür je Abschnitt 36 Byte vor, für den detaillierten Mantel weitere 48 Byte je Abschnitt. Beide Stufen können gleichzeitig im Speicher bleiben.
- `Block::bauteile` übernimmt je `Bauteil` eine eindeutige ID und die Dreiecke aus `Objekt::dreiecke`. Die Flächen sind beidseitig sichtbar und deckend. Solange Bauteile eingeblendet sind, gilt für dünne Stäbe der projizierte Durchmesser ohne Mindestbreite. So verdeckt Beton auch im Fernbild die darunterliegenden Stäbe. Sehr dünne Stäbe können zwischen Pixelzentren liegen. Zum Auswählen heranzoomen oder die ID verwenden.
- Alle Objektarten teilen sich Nummernraum, Kamera, Tiefenpuffer, Schnitt und Auswahl. Mit `Bestand::stab`, `biegestab` und `bauteil` die ID auflösen. Bei gleicher Tiefe gewinnt das zuletzt gezeichnete Dreieck. Deckungsgleiche Kontaktflächen möglichst identisch triangulieren, um Rundungsunterschiede zu vermeiden.

Der Schnitt verwirft den ausgeblendeten Halbraum und lässt die Schnittflächen offen. So bleibt die innere Bewehrung sichtbar. Das Beispiel prüft Darstellung und Bedienung. Es enthält keine statische Bemessung, Biegeliste oder automatische Einlesefunktion für Fachdateien. Paketformat und bestehende Clients bleiben unverändert.

### Zehn Millionen Stäbe und räumliche Prüfungen

Das Merkmal `gross` des Schaukastens erzeugt 200 Geschosse mit je 50.000 einzeln adressierbaren Stäben und 320 Betonbauteilen. Die zehn Millionen Stäbe setzen sich aus acht Millionen Deckenstäben, 160.000 Längseisen, 640.000 Zulagen, 800.000 Bügeln und 400.000 U-förmigen Randeinfassungen zusammen. Für den vollständigen Lauf mehrere GiB freien Arbeitsspeicher vorsehen. Ohne `gross` bleibt es bei der Lastprobe mit 50 Geschossen.

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features gross -- --pruefen
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster,gross -- --gpu-test
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster,gross -- --glatt-test
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster,gross -- --fenster
```

#### Bildrate bei vollständig eingeblendeter Bewehrung

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster,gross -- --stahl-test
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features fenster,gross -- --stahl-glatt
```

Beide Läufe drehen die Ansicht **Nur Stahl** mit allen zehn Millionen Stäben ohne Beton. Die Fernansicht enthält 13,2 Millionen Achsensegmente. In jedem Messbild prüft der Schaukasten die logische Objektzahl vor dem Tiefentest. Stäbe hinter anderen Stäben können dasselbe Pixel belegen. Die Anzahl unterscheidbarer Stäbe in einem Einzelbild hängt damit auch von der Auflösung ab.

Nach 20 Aufwärmbildern misst der Test 120 aufeinanderfolgende Bildintervalle einschließlich Fensterbetrieb und Warten auf die GPU. Er meldet Bildrate, Median, 95. Perzentil, langsamstes Bild und die Zahl der Intervalle über 33⅓ ms. Der Test verlangt mindestens 30 FPS und prüft dafür auch das langsamste der 120 Intervalle gegen die Grenze von 33⅓ ms. Ladezeit und erster Pufferaufbau liegen außerhalb der Messung. Die Werte hängen von Hardware, Fenstergröße, Kamerawinkel und Überdeckung ab.

Das letzte Farbbild muss pixelgenau mit der direkten Zeichnung übereinstimmen. Bei einfacher Abtastung prüft `--stahl-test` zusätzlich zwei ID-Bilder aus verschiedenen Blickrichtungen und vergleicht 200 Klicks mit den GPU-Kennungen. `--stahl-glatt` verwendet vier Proben pro Pixel. Dabei können sich Kennfarben mischen, daher prüft dieser Lauf das Farbbild. Ein vorhandener leerer Ordner als letztes Argument nimmt die paarweisen PNG-Dateien auf.

Ab 500.000 Stäben in einer vollständigen, ungeschnittenen Übersicht kann WGPU verdeckte Geometrie vor dem Farbpass aussortieren. Die üblichen Grenzen für Achsbreite und Bogenfehler gelten weiterhin. Die Engine überträgt die Achsen in Seiten von höchstens 64 MiB und bildet Hüllquader für jeweils 16 Abschnitte. In der Stahlansicht zeichnet sie zunächst ausgewählte Achsen in ein separates Tiefenbild. Nahe der Außenflächen wählt sie die Achsen dichter als im Inneren. Bei eingeblendetem Beton bilden die tatsächlich gezeichneten Bauteilflächen das Tiefenbild. Dafür ist keine Bestätigung des Einschlusses durch die Anwendung erforderlich. Sie prüft anschließend **alle** Gruppen gegen dieses Bild. Nur wenn vor der gesamten projizierten Hülle an jedem betroffenen Pixel und jeder Probe bereits Geometrie liegt, entfällt die Gruppe im Farbpass. Andernfalls bleiben sämtliche Abschnitte der Gruppe erhalten. Die ursprüngliche Reihenfolge entscheidet bei gleicher Tiefe. Jede Kamerabewegung erzeugt ein neues Tiefenbild.

`Bestand::direkt_zeichnen(true)` erzwingt die Referenzdarstellung. Bei Nahansichten, durchsichtigen Flächen, Schnitt und unzureichenden Gerätelimits verwendet die Engine ebenfalls die direkte Zeichnung. Die Auswahl auf der CPU behält die ursprünglichen IDs. Für die zusätzliche GPU-Geometrie der großen Stahlansicht etwa 432 MiB zuzüglich Tiefenbild und Arbeitspuffern einplanen. In der gemischten Ansicht kommen rund 50 MiB für die tatsächlichen Radien hinzu.

Messbeispiel für 0.2.6 auf einer Radeon 780M mit Vulkan, 1.200 × 750 Pixeln und je 120 Drehbildern nach dem Aufwärmen. Der Schaukasten lief im Cargo-Profil `dev` mit Optimierungsstufe 3 für Anwendung und Bibliothek.

| Ansicht | FPS im Mittel | 95. Perzentil | Langsamstes Bild |
| --- | ---: | ---: | ---: |
| Stahl, einfache Abtastung | 59,95 | 17,47 ms | 19,49 ms |
| Stahl, vierfache Abtastung | 44,32 | 24,54 ms | 31,94 ms |
| Stahl und 64.000 Betonbauteile ohne bestätigten Einschluss | 39,13 | 28,79 ms | 31,76 ms |

In den beiden Stahltests und der gemeinsamen Ansicht blieb jedes Messbild unter 33⅓ ms. Beim erneuten Wechsel auf Stahl im längeren Gesamttest dauerte eines von 120 Bildern 34,47 ms bei durchschnittlich 59,09 FPS. Die Messung belegt damit keine garantierte Mindestbildrate unter jeder Last. Alle verglichenen GPU-Bilder stimmten pixelgenau mit dem direkten Zeichenweg überein.

#### Feldübergreifende Prüfung

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features gross -- --kollisionen
```

`Bestand::pruefen_felder(&felder, frei)` erwartet eine Liste von ID-Listen und den geforderten lichten Abstand in Metern. Jede beteiligte Stabnummer darf nur einmal vorkommen. Alle zu prüfenden Stäbe müssen geladen sein. Die Sichtfilter spielen keine Rolle. Aus den tatsächlichen Achsenstücken samt Radien berechnet die Engine räumliche Feldgrenzen. Sie sortiert die Felder entlang der größten Modellausdehnung und prüft auch weit überstehende oder geschossübergreifende Stäbe. Für die Feinprüfung liegen höchstens zwei Felder gleichzeitig in zerlegter Form vor. Bei mehreren Treffern desselben Paars zählt der kleinste Abstand. Die Ausgabe ist nach beiden IDs sortiert.

Die Lastprobe prüft 20.000 Felder gemeinsam bei null Metern Mindestabstand. Anschließend verlängert sie in jedem der 200 Geschosse ein Längseisen über eine Feldgrenze hinaus. Die Kontrolle verlangt alle ursprünglichen 1.628.000 Paare und genau die 200 erwarteten zusätzlichen Paare anhand ihrer Stabnummern.

Für eine separate Prüfung der Deckung und der Abstände innerhalb einzelner Felder gibt es einen speichersparenden Lauf.

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example rohbau --features gross -- --felder
```

Der Lauf lädt geschossweise, ordnet jeden Stab genau einem der 20.000 Felder zu und prüft je Feld freie Abstände und die angenommene Deckung von 50 mm. Dabei entfallen die inneren Kontaktflächen zwischen Unterzug und Platte. Die Feldgrenzen zählen in dieser Probe als Außenflächen. Damit sind die Ergebnisse Abstandsprüfungen der isolierten Testfelder. Der Lauf erkennt keine Kollisionen zwischen verschiedenen Feldern.

Der GPU-Test mit `--gpu-test` misst vier Rotationen. Er vergleicht den geschlossenen und den teilweise freigelegten Rohbau jeweils pixelgenau mit der direkten Zeichnung. Bild 0 reicht sämtliche Stäbe und Betonbauteile ein, Bild 5 alle Stäbe ohne Beton. Bild 11 misst den geschlossenen Rohbau mit übersprungener Innenbewehrung bei unverändertem Modellbestand und vergleicht das Bild mit der ersten Rotation. Bild 12 misst das Detail nach dem Entladen der übrigen Geschosse. Die Bildraten dieser vier Fälle sind getrennt zu bewerten. Der Test meldet, ob die erste Rotation 30 FPS erreicht. Die Korrektheitsprüfungen laufen auch auf langsameren Geräten. Der ID-Vergleich verwendet einfache Abtastung. Der getrennte Glättungstest zeichnet einen transparenten Ausschnitt des obersten Geschosses mit vierfacher GPU-Kantenglättung.

#### Bedienung und Einbau

- **Durchsicht** öffnet einen Ausschnitt am vorderen Unterzug. **Block freilegen** schaltet den Betonblock des ausgewählten Bauteils durchscheinend. Ein Klick erreicht dadurch die Bewehrung. `Bestand::durchsicht` mischt pro sichtbarer Fläche 16 % Farbe nach dem deckenden Durchgang, ohne die Kennungen und die Tiefe zu überschreiben. Überlagerte Flächen werden in Blockreihenfolge gemischt. **Gesamt** stellt die deckende Ansicht wieder her.
- **Schnittkasten** bietet sechs Zahlenfelder für die untere und obere Grenze jeder Achse. Die Werte in Metern lassen sich ziehen oder direkt eingeben. `Bestand::schneiden` beschneidet zuerst ganze Blöcke und prüft dann die verbleibenden Fragmente. Eine zusätzliche Schnittebene begrenzt denselben Ausschnitt weiter.
- **Nur dieses laden** behält das angegebene Geschoss. **Alles laden** fordert fehlende Blöcke erneut an. `Ladung::wechsel` übernimmt eine gewünschte Menge von Blocknummern und eine Ladefunktion. Das Entfernen ist synchron, das Nachladen erfolgt im Hintergrund. Vor dem Wechsel den alten Empfänger verwerfen. Ein Modellwechsel erfordert einen neuen Bestand.
- Mit `Bestand::eingeschlossen` kann die Anwendung garantieren, dass die angegebenen Betonblöcke einen Stabblock vollständig einschließen. Nur bei gesicherter Zuordnung verwenden. Die Engine setzt diese Abkürzung bei Schnitt, Isolation, ausgeblendeter, ersetzter oder transparenter Hülle außer Kraft. Die IDs bleiben abrufbar.
- `nativ::geglaettet` aktiviert vierfache Mehrfachabtastung im WGPU-Fenster. `Bestand::rendern_glatt` mittelt vier Farbproben auf der CPU und behält die Kennung der Pixelmitte. `Bestand::raumlicht` ergänzt gerichtetes Licht und hellt entfernte Flächen auf. CPU und GPU können bei der Schattierung und an Kanten leicht abweichen.

#### Geometrische Vorprüfung

**Prüffeld** untersucht im obersten geladenen Geschoss vier benachbarte Felder an der vorderen Ecke gemeinsam auf Kollisionen. Es berücksichtigt dabei auch Bügel und Randeinfassungen. Für die Deckung ordnet es nur die Deckenstäbe und Zulagen des ersten Felds der zugehörigen Platte zu. Es verwendet 50 mm als frei gewählten Testwert. Rot zeigt eine Kollision, Violett zu wenig Deckung. Rot hat Vorrang. Ein Klick liefert weiterhin die ursprüngliche Stabnummer.

`Bestand::pruefen` arbeitet unabhängig von Sichtfiltern auf einer gewählten Gruppe. Nach Sortierung entlang X verwirft der Test getrennte Hüllquader und bestimmt den kleinsten Abstand der verbleibenden Achsensegmente abzüglich ihrer Radien. Für die Deckung berechnet er die Entfernung zum geschlossenen Dreiecksnetz des angegebenen Betonkörpers. Ein Strahltest erkennt außerhalb liegende Achsen. Negative Werte melden eine Durchdringung oder eine außen liegende Achse. Einzelne Ergebnisse lassen sich mit `markieren` hervorheben.

Die Prüfung rechnet mit Kapseln und angenäherten Bogenstücken. Die Enden sind dabei rund. Tangentiale Strahlen, sehr kleine Abstände, offene Hüllen, interne Trennflächen und über mehrere Betonbauteile laufende Stäbe erfordern fachliche Nachprüfung. Für große Projekte benachbarte Stäbe in räumlich kompakten Feldern zusammenfassen. Überlappungen der Geometrie erkennt die Prüfung selbst. Die Deckung bleibt an den jeweiligen Betonkörper gebunden. Die geometrische Vorprüfung ist kein statischer oder normativer Nachweis.

### Gebäudemodelle aus Delft

Das zusätzliche Beispiel verarbeitet die Gebäudehüllen der öffentlichen [3DBAG-Stichprobe aus Delft](https://www.cityjson.org/flatcitybuf/datasets/) als CityJSONSeq mit Detaillierungsgrad 2.2. Die [Eingabedatei](https://raw.githubusercontent.com/cityjson/flatcitybuf/dc7066596c8acd901c785279a96b95d0f860157b/examples/data/delft.city.jsonl) separat als `delft.city.jsonl` speichern. Ihr SHA-256 lautet `2f3d95698bf5871999aac04744fc74a7de0609e88d9e5af6a1dd5fd050635067`. Die Daten sind nicht im Paket enthalten. Der Test verarbeitet die Hüllen ohne Fachattribute oder Bewehrungsdaten.

```sh
cargo run --locked --offline --manifest-path Schaukasten/Cargo.toml --example delft -- delft.city.jsonl delft.png
```

### Vom Weltpunkt zum Treffer

1. Die orthografische Kamera verwendet Radiant. Bei `yaw = pitch = 0` sieht man aus −Y auf XZ. Bei `yaw = 0` und `pitch = π/2` sieht man von oben auf XY. Die Kamera passt die projizierte Hülle mit 15 % Platzreserve ein. Zoom ist ein Faktor, Verschiebung ein Anteil der jeweiligen Bildseite.
2. `Camera::project` liefert X nach rechts und Y nach unten in Rasterpixeln. Die dritte Komponente ist das Skalarprodukt des lokalen Orts mit der Richtung zum Auge in Metern. Größere Werte liegen näher. Die CPU füllt halboffene Zeilenintervalle an Pixelzentren und interpoliert die Tiefe auf jeder Fläche linear. Die ID 0 und die Tiefe −∞ kennzeichnen den leeren Hintergrund. Nummer 1 bezeichnet den ersten Eintrag der sichtbaren Objekttabelle.
3. `Modell::rendern` liefert ein `CpuBild` mit einer Probe je Ausgabepixel. `farben()` enthält RGB8 zeilenweise ab links oben. `pixel([x,y])` fragt den Rasterbesitzer ab. `auswahl([x,y])` prüft die Geometrie am Pixelzentrum. Beide leihen die Kennung vom selben Modell. Für eine Ausgabe den Quellstand vorher prüfen. Die Auflösung ist je Seite auf 4096 begrenzt. Die Rasterpuffer benötigen beim Aufbau rund zwölf Bytes pro Pixel zuzüglich Geometrie und optionalem Trefferindex.
4. Bei egui erwartet `Bild::hit` die lokale Position im Ausgabebild. `treffer::Index::punkt` erwartet dagegen `(zeiger - rechteck.min) * bild.ss as f32`. Der Index verwirft nicht getroffene Hüllquader und interpoliert den Weltpunkt aus den baryzentrischen Gewichten des Dreiecks. Linien und Punkte besitzen einen Fangradius und einen kleinen Tiefenvorsprung. An Kanten kann die Auswahl vom Raster abweichen. Eine transparente Gruppe schreibt keine Tiefe und lässt die Auswahl durch.
5. `Some((0, 2.0, false))` erhält X ≤ 2 m. Die CPU schneidet die Dreieckskanten linear am Vorzeichenwechsel und rastert das verbleibende Polygon. Es entstehen keine Deckflächen am Schnitt. Der dritte Messklick beginnt eine neue Strecke. Gemessen wird zwischen Geometrietreffern, ohne automatischen Fang an Flächenmittelpunkten.

### Grenzen der Adapter

WGPU zeichnet in einen `Depth32Float`-Puffer mit `LessEqual`. Die Kamerazeile bildet die Tiefe über `0,5 − 0,48 × Tiefe / max(Radius, 1 m)` ab. Der Shader verwirft Fragmente außerhalb des Schnitts. Kanten, Linienstärken, Rundung und Transparenz können gegenüber der CPU abweichen. Die GPU liefert keine CPU-Puffer für IDs oder Tiefe. Die geometrische Auswahl läuft in beiden Fällen auf der CPU. Bei eigenem eframe-Start 32 Bit Tiefe und kein Multisampling einstellen. Der native Start kann nur bei einem WGPU-Startfehler vor Aufruf des App-Konstruktors und mit `run_and_return` auf Glow wechseln. Geräteverlust während des Betriebs behandelt die Anwendung.

Das Feature `plan` wertet einen bereits gelesenen Ausschnitt aus. Es bringt weder Dateiverwaltung noch einen vollständigen CAD-Kern mit. Der Standardumfang benötigt weiterhin egui als Rust-Abhängigkeit. Für Text im eigenen Fenster Schriften bereitstellen, etwa über das Feature `default_fonts` von eframe.

### Installierte Versionen prüfen

Eine Anwendung kann auf ihrer geprüften Fassung bleiben, während eine andere bereits aktualisiert wird. Für lokal mitgelieferte Pakete prüft [versionsbindung.py](https://github.com/KION-OV/ansicht3d/blob/main/Werkzeuge/versionsbindung.py) jede Anwendung gegen den vollständigen Commit aus ihrer `module/ansicht3d.json`. Das Werkzeug braucht Python ab 3.11 und den vollständigen Git-Verlauf des öffentlichen Engine-Repositorys. Einmal den Hauptzweig aktualisieren, anschließend ist die Prüfung offline möglich.

```powershell
git fetch origin main
python -B Werkzeuge/versionsbindung.py "C:\Projekte\KIONOV-view" "C:\Projekte\KIONOV.plan\Plan-Rust"
```

Das Werkzeug liest die gespeicherten Dateien aus Git und vergleicht Quelltext, Lizenz, Prüfliste, Cargo-Version und Merkmale. Es lässt die Arbeitsordner unverändert. Für über Git eingebundene Abhängigkeiten wie im Messplatz belegt `cargo tree --locked` die Revision aus der Sperrdatei.

### Eine Version übernehmen

Im zentralen Repository den geprüften Commit auschecken. Python ab 3.11 genügt für das Werkzeug. Als Ziel jeweils den Ordner mit der Cargo.toml der Anwendung angeben. Im PLAN-Repository ist das `Plan-Rust`, in BUILDINGPHYSICS `Buildingphysics-Rust`.

```powershell
python -B Werkzeuge/uebernehmen.py --check
python -B Werkzeuge/uebernehmen.py --installieren ../anwendung
cargo tree --offline --depth 1 --manifest-path ../anwendung/Cargo.toml
python -B Werkzeuge/uebernehmen.py --check ../anwendung
cargo test --locked --offline --manifest-path ../anwendung/Cargo.toml
```

`module/ansicht3d.json` hält Paket, Version, Commit, Pfad, Merkmale und SHA-256 der Prüfliste fest. Das Werkzeug vergleicht alle Dateien und den Cargo-Eintrag, erkennt Zusatzdateien und lehnt veränderte Kopien sowie Verzeichnisverweise ab. Beim Wechsel der Version werden Paket und Versionsbindung gemeinsam ausgetauscht. Weitere Sperrdateien wie `Linux/Cargo.lock` im Fachprojekt aktualisieren. Im Produkt anschließend die Änderungen prüfen und mit seinen Tests sichern.

Eine Änderung der Engine beginnt in der zentralen Fassung. Nach der Bearbeitung `cargo fmt --all` und `python -B Werkzeuge/uebernehmen.py --pruefliste` ausführen. Paket, Prüfliste und Tests im selben Commit speichern. Änderungen vor der Übernahme in die Programme mit der gemeinsamen Szene prüfen.

### PLAN-Datei und Rücksprung

Der Host öffnet seine Datei mit dem vorhandenen Leser und prüft Berechtigung und Revisionskette. `Grundlage::kplan` bekommt den Projektkopf, die freigegebenen Objektzeilen, Revisionsnummer und Prüfwert aus genau diesem Stand. Objektzeilen nach Token sortieren. Die Anzeige liest keine Datenbank und schreibt keine Projektdatei. Pro Modell genügen eine Grundlage und ein eigener Fensterzustand je Anzeige.

`Fenster::zeigen` erhält die unabhängig aufgelösten Werte für Projekt, Modell, angezeigte Revision und Revisionsprüfwert. Weichen sie ab, verwirft es die bisherige Ansicht. Der Host prüft die Berechtigung bei jedem Standwechsel. Gibt eine lokale Einmodelldatei keine Modellkennung an, dient ausschließlich für die Anzeige die Projektkennung. Widersprüchliche Modellkennungen sperren die Ansicht.

Die Rückgabe `Wahl::Objekt` enthält den unveränderten Token und das Geschoss. Vor einem Sprung in die Fachfunktion ordnet der Host den Token seinem aktuellen Bestand zu. Eine zusätzliche Dach- oder Deckenfläche kann ohne eigenen Eintrag in einer 2D-Liste bleiben. Ein leerer Klick löst die Auswahl. Die gemeinsame Ansicht öffnet das ganze Modell oder ein Geschoss. In **Ebenen** werden Bauteilgruppen gefiltert, in **Ansicht** Blickrichtung, Auswahlfokus und Transparenz eingestellt. **Schnitt** wählt Achse, Lage und Richtung. **Messen** erfasst zwei Punkte der sichtbaren Geometrie in Metern.

Das Vergleichsmodell umfasst unter anderem Wände mit Öffnungen, Platten, Dächer, gerade Treppen, Zeichnungslinien und Technikpunkte. Unvollständige Geometrie wird über `Gebaeude::hinweise` kenntlich gemacht. Die CAD-Bearbeitung, Eingabedaten, Berechnungen und die Auflösung fachspezifischer Kennungen bleiben in der Anwendung. Ein übereinstimmender Geometrieprüfwert belegt den gleichen übergebenen Ausschnitt. Über Vollständigkeit des CAD-Projekts oder die fachliche Freigabe entscheidet er nicht.

### Mit Ebenen und Rücksprung zum Bauteil

Erzeuge eine `Ansicht` beim Modellwechsel und bewahre sie im jeweiligen Fenster auf. Der Aufruf `zeigen` zeichnet die vorhandenen Ebenen, die Kamerawerkzeuge und das Modell. Die Rechte prüft das Fachprogramm vor der Anzeige.

```rust
use ansicht3d::{Ansicht, Kennung, Paket, Stand};
use std::collections::BTreeMap;

pub fn laden(paket: Paket, erwartet: &BTreeMap<String, Stand>) -> Result<Ansicht, String> {
    Ansicht::neu(paket, erwartet)
}

pub fn zeichnen(
    ui: &mut egui::Ui,
    ansicht: &mut Ansicht,
    erwartet: &BTreeMap<String, Stand>,
) -> Result<Option<Kennung>, String> {
    let groesse = egui::vec2(ui.available_width(), 420.);
    let aktion = ansicht.zeigen(ui, erwartet, groesse)?;
    if let Some(treffer) = aktion.treffer {
        let objekt = ansicht.aufloesen(&treffer, erwartet)?;
        return Ok(Some(objekt.clone()));
    }
    Ok(None)
}
```

Genau diesen [Code für die Einbindung](https://github.com/KION-OV/ansicht3d/blob/main/Messplatz/src/einbau.rs) verwendet der Messplatz. Er prüft, dass egui das Modell als Textur erhält und dass die alte Ansicht nach einer Änderung der Revision keine Auswahl mehr zulässt.

Beim ersten Öffnen einer schmalen Szene richtet der Viewer die Kamera so aus, dass ein einzelner Träger oder eine Wand nicht nur als Kante erscheint. Die Funktion `Blick::startwinkel` erhält bereits gesetzte Blickwinkel. `Blick::breitseite` richtet die Kamera bei Bedarf senkrecht zur horizontalen Hauptachse aus. Beide berücksichtigen die Y-Konvention der Szene.

Der niedrigere Einstieg `Paket::bauen` und `Viewer` bleibt für eigene Bedienleisten verfügbar. `Ansicht::filtern` blendet die genannten Ebenen aus, `objekte` findet alle sichtbaren Zuordnungen zu einem Quellbezug und `fokus` passt die Kamera auf eine Gruppe ein. Ein Wechsel der Quelle, Ebene oder Projektionslage macht den früheren Bildschirmtreffer ungültig. Bei `Aktion::sicht_geaendert` abgeleitete Bildangaben und alte Sprungziele verwerfen. Ein Klick in demselben Bild kann bereits einen neuen Treffer liefern.

`erwartet` stammt aus den unabhängig überprüften Daten des Fachprogramms. Vergleiche Projekt, Modell, Revision und Prüfwert vor dem Erstellen der Ansicht und erneut beim Rücksprung, nach einer Revision und vor einer Ausgabe. Verwirf eine nicht mehr zugängliche Szene im Host. Die Prüfung kontrolliert Herkunft und Struktur. Sie ersetzt weder die Rechteprüfung noch eine fachliche Prüfung der Geometrie.

## Geometrie und Rückweg

- Weltkoordinaten in Metern als `[f64; 3]`, rechtshändig, Z nach oben, in Draufsicht +Y nach oben. Der Renderweg zieht den Szenenursprung vor der Umwandlung in `f32` ab.
- Für eine PLAN-Zeichnung mit Y nach unten verwende `Herkunft::PlanYAbwaerts` genau einmal. `punkt` spiegelt Y, `dreieck` passt zusätzlich die Reihenfolge der Ecken an und `winkel` den Drehsinn in der XY-Ebene. Bereits aufbereitete Geometrie der Bauphysik verwendet `Herkunft::ZOben`. Bei alten Daten prüft der Leser die Orientierung vor dem Aufbau.
- Ein `Paket` enthält die Stände und zugehörige `Objekt`-Einträge. `layer` und `id` sind zusammen eindeutig. Die `gruppe` verbindet Modellobjekt und Darstellung, etwa Fenster und Variante. Gleichlautende Kennungen aus fremden Projekten im Adapter mit einem eindeutigen Präfix versehen.
- Jedes Objekt erhält mindestens einen `Bezug`. Verwende den unveränderten PLAN-Token oder für ein eigenes Objekt eine stabile Fachkennung. Ein Sturz oder Verbindungsmittel kann mehrere Quellen haben. Bei mehreren Trefferrückbezügen bietet der Host die passenden Objekte zur Auswahl an. Die Raster-ID lebt nur bis zum nächsten Bildaufbau.
- Eine Änderung der sichtbaren Ebenen erzeugt ein neues `Modell` über `bauen`. `Viewer::auf_gruppe` fokussiert die Zuordnung aus einer Liste. `Aktion::treffer` enthält beim Klick die Kennung, die Stände und den Weltpunkt. Bei einem Klick ins Leere ist `geklickt` wahr und `treffer` leer. `mass` enthält ΔX, ΔY, ΔZ und den räumlichen Abstand in Metern.
- Für große Fachmodelle kann der Host die vorhandenen Geometriedaten direkt als `Szene` ausleihen. `Bild`, `treffer::Index` und der GPU-Pass greifen auf dieselbe Geometrie zu. Das Fachprogramm ist in diesem Weg selbst für gültige Indizes, Revisionen, Grenzen und die Orientierung verantwortlich.

## Anschluss an die Bauphysik

PLAN und die native Bauphysik verwenden im abgeglichenen Stand egui 0.31.1. Die Bauphysik kann die Crate im Standardumfang auch ohne eframe verwenden. Die Zuordnung zu den Studienobjekten hält ihr Adapter.

1. Unterscheide einen bereits nach +Y oben ausgerichteten Analyseexport von CAD-Rohdaten. Verwende für die Ausgabe des bestehenden Bauphysiklesers `Herkunft::ZOben`. Die Fensteröffnung bleibt ein Ausschnitt in der Wand. Die Fenstergeometrie liegt auf einer eigenen Ebene.
2. Verknüpfe eine Fensterstudie über zwei Bezüge mit dem eigenen Variantenobjekt und dem ursprünglichen PLAN-Fenster. Fenster und Variante erhalten dieselbe Gruppe. Für ein Dach ohne PLAN-Token genügt der nachgewiesene Fachbezug.
3. Löse beim Sprung in Grundriss oder Studie die Quellen neu gegen die aktuelle Studie auf. Übernimm einen Raumindex erst, wenn die zugehörige stabile Kennung eindeutig zugeordnet ist. Ist das Fenster im Grundriss ausgewählt, ermittle mit `objekte` die passenden Darstellungen und fokussiere die gemeinsame Gruppe. Eine unklare Auswahl bleibt zur Entscheidung offen.
4. Bei einer geänderten Studie die Rechte prüfen und das Paket neu erzeugen. Das Umschalten einer Ebene löst keine thermische Berechnung aus. Die [synthetische Szene](tests/Pruefszene.json) prüft unter anderem die Fenster an unterschiedlichen Positionen, 12 mm Ebenenabstand und einen Sturz mit drei Quellen.

## Prüfung

```powershell
cargo fmt --all --check
cargo fmt --manifest-path Schaukasten/Cargo.toml --check
cargo doc --locked --offline --all-features --no-deps
python -B -m unittest discover -s Werkzeuge
cargo test --locked --offline --no-default-features
cargo test --locked --offline --features plan
cargo test --locked --offline --all-features
```

Für den Programmvergleich eine synthetische, freigegebene KPLAN-Datei und die vollständigen Pfade der gebauten Anwendungen angeben. Bei BUILDINGPHYSICS muss der zum Programm gehörende PlanReader daneben liegen. Der Vergleich prüft alle abgegebenen Geometrie- und Quellenwerte sowie die unveränderte Eingabedatei. Mit `--ohne-hinweise` müssen alle Teilgeometrien ohne Hinweise eingelesen worden sein. Das Ergebnis enthält weder den Projektpfad noch Bauteildaten.

~~~powershell
python -B Werkzeuge/abgleich.py --ohne-hinweise Referenzhaus.kplan .\Programme\kionov-plan.exe .\Programme\kionov-view.exe
~~~

Die synthetische Szene umfasst eine Wand, Öffnungen, einen Sturz, eine Zone und eine um 12 mm versetzte Variante bei großem Weltursprung. Raster und Sehstrahl werden auch bei Schnitt, ausgeblendeten Ebenen und unterschiedlichen Quellständen verglichen. Weitere Tests prüfen das PLAN-Abbild, die Geschosshöhen, echte Öffnungen, die Revisionssperre und den Flächeninhalt ausgesparter Polygone. Der Gerätetest des WGPU-Passes erfolgt im laufenden Fachprogramm.
