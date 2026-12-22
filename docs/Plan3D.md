# KIONOV.survey · PLAN in 3D

Öffne eine `.kplan`-Datei und wähle unter **PLAN-Modell** die Registerkarte **3D**. Der Klick auf ein Bauteil zeigt das zugehörige Geschoss. Wechsle zu **Grundriss** oder **Objekte**, um die Auswahl dort weiterzuverwenden. Dach- oder Deckenflächen ohne eigenen Listeneintrag bleiben in 3D ausgewählt. Ein Klick ins Leere hebt die Auswahl auf.

Für einen ersten Rundgang kannst du unter **Datei → Campus Lindenhof · PLAN-Beispiel** das enthaltene Modell öffnen und zu **3D** wechseln.

![PLAN-Beispiel mit ausgewählter Wand im Erdgeschoss](Campus-Lindenhof.webp)

Bei verknüpftem Aufmaß führt **PLAN 3D** zum Originalmodell. **3D** im Aufmaß zeigt den aktuellen Entwurf. Das Aufmaß, die Punktwolke und die Registrierung behalten ihren eigenen Raumbezug. Die Messung im PLAN-Modell beschreibt die übernommene Geometrie. Für die Abweichung vom Bestand ist der Vergleich mit den Messdaten maßgeblich.

Zur Vermessung findest du weitere Informationen in der [3D-Ansicht für das Aufmaß](Ansicht3D.md).

## Am Modell arbeiten

- Ziehe mit der linken Maustaste zum Drehen, mit der rechten oder mittleren zum Verschieben. Das Mausrad zoomt am Zeiger. Ein Doppelklick passt das Modell ein.
- Wähle **Gesamtmodell** oder **Nur aktives Geschoss**. Unter **Ebenen** kannst du Bauteilgruppen ausblenden. **Ansicht** steuert die Blickrichtung und den Fokus der Auswahl.
- Wähle unter **Schnitt** Achse, Lage und Richtung. **Messen** ermittelt den Abstand zweier sichtbarer Punkte in Metern.
- Prüfe bei unvollständigen Formen die **Hinweise**. Sonderformen, etwa gewendelte Treppen, und Möbel können den Wechsel zur vollständigen CAD-Ansicht in PLAN erfordern.

## Herkunft und Prüfung

Die Ansicht erhält die bereits gelesenen PLAN-Daten aus `src/plan.rs`. Der Projektleser arbeitet nur lesend. Bei einem abweichenden Projekt, Modell, Versionsstand oder Prüfwert wird die alte Ansicht verworfen. Ein Beispielprojekt ist ausdrücklich als Beispiel gekennzeichnet. Die Kamera und die Messpunkte gehören zum Fenster und werden nicht in die PLAN-Datei geschrieben.

[Gemeinsame Bibliothek](../module/ansicht3d/README.md) und [Versionsnachweis](../module/ansicht3d.json) liegen im Quellbaum. Die Merkmale `nativ` und `plan` stellen den WGPU- und CPU-Weg sowie den PLAN-Adapter bereit. Die Cargo-Sperrdatei bindet die benötigten Abhängigkeiten. Aktualisierungen erfolgen über [KION-OV/ansicht3d](https://github.com/KION-OV/ansicht3d).

~~~powershell
cargo test --locked --offline plan_3d_bauteil
cargo run --locked --offline --bin kionov-survey -- --plan-3d Projekt.kplan
cargo run --locked --offline --bin kionov-survey -- --plan-3d --cpu Projekt.kplan
cargo run --locked --offline --bin kionov-survey -- --plan-3d --check Projekt.kplan
~~~

Die Mausprobe im Beispiel prüft Auswahl, Geschoss, Rückweg und einen geänderten Prüfwert bei drei Fenstergrößen. Der letzte Befehl erzeugt für eine echte PLAN-Datei einen Vergleichswert über die übergebenen Geometrien und Quellen. Für den Vergleich mehrerer Programme ist im gemeinsamen Repository `Werkzeuge/abgleich.py` enthalten. Ein übereinstimmender Wert belegt denselben Anzeigeumfang. Fachliche Nachweise werden dabei nicht berechnet.
