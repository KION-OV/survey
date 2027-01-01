# SURVEY und PLAN im Vergleich · 1. Januar 2027

**Stand** · SURVEY `feature/aufmass-plan-20261230` von `40ed21b1e3b46b039563eadd8f5223e38acc1555` bis `774869dfdc21e3b072eeed99b795fcaa6309f740`. Als Vorlage dienten der Projektstart und der Modellarbeitsplatz von PLAN auf `main` bei `1e330c315ef1432430c072f62be0f63cdf7271c9`. PLAN wurde nur gelesen.

**Bedienung** · [Projektstart und Ansichten](Design.md#modellarbeitsplatz) folgen PLAN. Baum, Suche, Grundriss, Wandansicht, 3D, Eigenschaften, Tabelle und Messbuch zeigen dieselbe Auswahl. [Maße am Zeiger und anklickbare Maßzahlen](Geometrie.md#direkt-im-grundriss-zeichnen) ändern den Entwurf. Die unabhängige Prüfung und die Übergabe bleiben eigene Schritte. Der Schnitt zeigt in SURVEY die gewählte Wand von A nach B.

**Handrechnung** · Im synthetischen Atelierhaus liegt F120 in W12. Der Abstand ab B beträgt 14,00 − 1,24 − 1,52 = 11,24 m. Beim Wenden tauschen die Abstände. Die Öffnungsfläche beträgt 1,52 × 1,46 = 2,2192 m². Tabelle und Eigenschaften zeigen 2,219 m². Die Brüstung liegt bei 0,84 m. Alle 334 Einzelmaße bleiben ohne unabhängigen Beleg.

**Geprüft unter Windows x64** · `cargo fmt --all -- --check`, `cargo build --locked` und `cargo test --locked` bestanden. Build und Tests liefen offline mit einem Job, ohne Debugdaten und inkrementelle Ausgabe, die Anwendung ohne Optimierung. Im abschließenden Gesamtlauf bestanden 114 Tests, 0 schlugen fehl. Drei optionale Tests zu Rechenwerkzeugen, Kamerapositionen und Modellanschluss waren deaktiviert. Synthetische Bedienprüfungen umfassten Suche, Auswahl, Tab, Esc, Kollision, Speichern und Wiederöffnen, Projektwechsel, Rücknahme und Wiederholen.

**Sichtprobe** · Die Windows-Anwendung lief mit eigenem Prüfprofil bei 1440 × 900, 1280 × 720 und 720 × 620 logischen Punkten mit 125 % Skalierung. Alle fünf [Galeriebilder](Design.html) des neuen Arbeitsplatzes stimmen mit dem Schlussbuild überein. Tabelle und Detail öffneten sich als native Zweitfenster. `--check` bestätigte 111 Objekte im PLAN-Beispiel sowie 16 Wände und 40 Öffnungen im Atelierhaus.

**Grenzen** · Geprüft wurde der Rahmen mit `--grat`. Offen bleiben der Start aus Grat, das Verschieben zwischen physischen Monitoren, Linux und macOS. Die Prüfung umfasst keine reale Bauaufnahme und keinen gemeinsamen Lauf mit einer geöffneten PLAN-Anwendung.
