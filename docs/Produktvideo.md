# Produktvideos für KIONOV

Ein Produktvideo führt durch einen kurzen, echten Arbeitsablauf. Es zeigt, was eine Person im ausgelieferten Programm tun kann. Für SURVEY dient das frei gezeichnete Atelierhaus als Beispiel.

Im [Film zur Version 0.1.0](https://github.com/KION-OV/survey/releases/download/v0.1.0/survey.mp4) wählt die Person das Fenster F120 im ersten Obergeschoss. Sie zieht die Brüstung im Schnitt von 84 auf 106 cm hoch. Die Oberkante bleibt auf 230 cm über dem Fußboden. Danach ist die Öffnung im Grundriss, im gemeinsamen 3D-Modell und in der Fachansicht zu sehen.

## Bild und Ablauf

- Nimm die vollständige Arbeitsfläche der Anwendung mit Kopfzeile, Navigation und Statusleiste auf. Lass den Mauszeiger sichtbar und gib einem Klick Zeit, seine Wirkung zu zeigen.
- Beginne mit einem verständlichen Projektstand. Zeige eine Bewegung im Modell, eine Auswahl und das fachliche Ergebnis. Halte den Schluss ruhig.
- Verwende den Gestaltungsstandard der Anwendung. Verzichte auf zusätzliche Werbetafeln, nachgebaute Oberflächen, erfundene Antworten und nachträglich eingezeichnete Ergebnisse.
- Nutze für öffentliche Aufnahmen ein ausdrücklich freigegebenes Beispiel. Prüfe Dateinamen, Login, Dialoge, Verlauf und eingeblendete Belege. Ein Bild aus einer echten Aufnahme oder eine Projektadresse braucht eine eigene Freigabe zur Veröffentlichung.
- Richte die Länge nach dem Ablauf aus. Für die Homepage sind 15 bis 20 Sekunden vorgesehen. Als Referenzen dienen die Produktvideos von KIONOV.plan und KIONOV.buildingphysics.

## Lieferung für die Homepage

Deutsch, 1440 × 900 Pixel, 24 Bilder pro Sekunde, MP4 mit H.264, yuv420p und vorangestellten Abspieldaten. Die Aufnahme hat keine Tonspur. Als Titelbild dient ein ruhiges, aussagekräftiges Einzelbild in derselben Größe im WebP-Format. Die Dateien heißen `survey.mp4` und `survey.webp`.

Die Produktseite soll die im Video sichtbare Aufgabe beschreiben. Gib dem Homepage-Task zusätzlich Version, Freigabe des Beispiels, Laufzeit, Dateinamen, Größen, SHA-256, Release-Link und Startschritte. Prüfe nach dem Hochladen die Medien und die Download-Datei noch einmal über ihre öffentlichen Adressen.

## Reproduzieren

Die Aufnahmefunktion ist nur bei aktiviertem Cargo-Merkmal `produktfilm` verfügbar. Der [Aufnahmecode](../src/app/produktfilm.rs) spielt die [Mausbewegungen](../Werkzeuge/Filmfolge.json) als Eingaben in den echten SURVEY-Arbeitsbereich ein. Die Anwendung liefert die Bilder direkt aus dem Fenster an FFmpeg. Es wird kein Bildschirm außerhalb der Oberfläche aufgezeichnet. Reale Daten sind für die Aufnahme entbehrlich. Der Download enthält den normalen Build ohne diese Funktion.

Starte in einer neuen PowerShell mit vorhandener Rust-Werkzeugkette und FFmpeg. Die Fenstergröße wird in logischen Pixeln angegeben. FFmpeg skaliert den nativen hochauflösenden Bildpuffer auf das Ausgabeformat. Verwende neue Dateinamen.

~~~powershell
cargo build --locked --release --features produktfilm
$ziel = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$env:SURVEY_FFMPEG = (Get-Command ffmpeg.exe).Source
$env:SURVEY_FILM_ABLAUF = (Resolve-Path Werkzeuge/Filmfolge.json).Path
& (Join-Path $ziel 'release/kionov-survey.exe') --atelierhaus --3d --blatt --size 1440x900 --capture survey.mp4 | Out-Host
ffmpeg -n -i survey.mp4 -frames:v 1 -c:v libwebp -quality 95 survey.webp
ffprobe -v error -show_streams -show_format survey.mp4
~~~
