# Aufmaß in 3D prüfen

Öffne **Datei → Atelierhaus · Aufmaßbeispiel** oder dein eigenes Aufmaß und wähle **3D**. Die Ansicht zeigt die gezeichneten Bauteile oder die aktuelle Vorschau. Die Kennzeichnung „Beispieldaten“ gehört zum frei gezeichneten Atelierhaus.

![Atelierhaus mit derselben Auswahl in drei Ansichten](Modellarbeitsplatz.png)

## Vom Gesamtmodell zur Öffnung

1. Drehe mit der linken Maustaste, verschiebe mit der rechten oder mittleren und zoome am Mauszeiger mit dem Rad. **Einpassen** bringt das Modell zurück ins Fenster.
2. Wähle **Gesamtmodell → Nur aktives Geschoss** für einen einzelnen Grundriss in 3D. **Ebenen** blendet etwa Dach, Treppen oder Ausbaudetails aus. Unter **Ansicht** kannst du den Blick ausrichten und die Auswahl fokussieren.
3. Klicke auf eine Wand, eine Tür oder ein Fenster. Auch Platten, Treppen, Teilgeschosse, Dächer, Dachfenster und sichtbare Ausbaudetails lassen sich über die 3D-Ansicht und den Projektbaum auswählen. **Eigenschaften** zeigt die Angaben zu diesem Bauteil. Wechsle zu **Schnitt**, um Brüstung, Höhe und Anschluss zu bearbeiten. Die Auswahl bleibt dabei erhalten.
4. Über **Schnitt** in der Werkzeugzeile innerhalb des 3D-Bilds legst du einen räumlichen Schnitt entlang einer Achse. Die Registerkarte **Schnitt** darüber öffnet die bemaßte Ansicht der gewählten Wand.
5. Mit **Messen** wählst du zwei sichtbare Modellpunkte. **Esc** beendet die Messung. Beim Ändern der Geometrie werden frühere Messstrecken und Treffer verworfen. Die 3D-Messung dient zur Orientierung. Für die Abnahme sind [unabhängige Kontrollmaße](Messbuch.md) erforderlich.

## Ein Bauteil in mehreren Ansichten

Mit **Drei Ansichten** siehst du Grundriss, Wandansicht und 3D gleichzeitig. Klicke im 3D-Modell auf eine sichtbare Öffnung oder wähle sie links im Baum. In der Wandansicht verläuft die Achse von A nach B. Der Grundriss zeigt dieselben Abstände in der tatsächlichen Blickrichtung. Klicke in der kleinen Wandansicht unter **Detail** oder in den Eigenschaften auf eine Nachbaröffnung, um sie direkt auszuwählen.

Im Grundriss kannst du auch Raumbezeichnungen, Treppenstufen und die freien Ränder von Platten wählen. In 3D lassen sich die Glasflächen der Dachfenster einzeln wählen. Bei einer offenen Aussparung sind die Kanten der Bezug. Für ein verdecktes Bauteil nutze den Baum oder die Suche mit **Strg+K**.

## Woher kommen die Maße?

**Gesamtmodell → Baukörper ohne Ausbau** zeigt die Öffnungen als freie Ausschnitte mit wählbaren Kanten. Fensterrahmen und dekorative Details in der vollständigen Darstellung sind keine gemessenen Laibungen. Die Ansicht verwendet vorhandene Wanddicken. Fehlt die Dicke, erscheint nur die Fläche auf der Wandachse. Ohne Fußhöhe oder Abschluss bleibt eine Wand ausgeblendet. Eine Öffnung mit unbekannter Brüstung oder unbekannter Höhe kann noch nicht ausgeschnitten werden. Prüfe die **Hinweise** und die Eigenschaften der Wand im Grundriss.

Nach der Einpassung zeigt das [räumliche Aufmaß](Aufmass.md) die registrierten Punkte und die erkannten Messflächen. Orange kennzeichnet ungeprüfte Öffnungen. Unter **Fachansicht · Messlinien** bleibt die Projektion mit den Messpunkten verfügbar. Frühere Revisionen gehören bis zur neuen Einpassung nicht in den aktuellen 3D-Stand.

Ein [relatives Modell](Atelier.md) bleibt in der Fachansicht. Die metrische 3D-Messung setzt einen Maßstab voraus. Die [PLAN-Ansicht](Plan3D.md) verwendet die getrennt geprüfte Modellquelle.

## Fachansichten

Wähle **3D**. Unter **Darstellung** oder in schmalen Fenstern unter **Fachansichten → Ansicht** wechselst du zur **Fachansicht** mit Bearbeitungsgriffen, Prüfkamera und Zugriff auf PNG und GLB. Hier findest du auch die Fensterbefunde und die Sonnenstudie. Ein Klick auf **3D** führt zum gemeinsamen Modell zurück. Der Bildabgleich, die Registrierung, der Höhenvergleich und das Messbuch folgen weiter ihren eigenen Koordinaten und Belegen.

![Fenster F120 mit Bearbeitungsgriffen im ersten Obergeschoss](Atelierhaus-Fachansicht.webp)

- [Aufnahmen und Modellkanten vergleichen](Atelier.md#bildabgleich)
- [Höhenversatz zusammenhängender Gebäudeteile prüfen](Atelier.md#höhen-versetzter-gebäudeteile)
- [3D-Paket mit Umgebung erstellen](Atelier.md#gemeinsames-3d-paket)
- [Geprüfte Rückgabe an ein bestehendes PLAN-Projekt](Aufmass.md#vom-plan-stand-zum-messlauf)

## Technischer Bezug

Der [Adapter für Aufmaße](../src/atelier/raum/gemeinsam.rs) verwendet das Körpernetz aus SURVEY. Für die gebäudenahen Koordinaten zieht er vor der Netzbildung einen lokalen Ursprung in doppelter Genauigkeit ab. Die Umrechnung nach Z oben spiegelt die CAD-Y-Achse einmal. Für die [Messflächen](../src/spatial/messbild.rs) werden Vorderkante oder Unterseite, Ausrichtung, Öffnungen und belegte Dicke unmittelbar aus dem Messlauf gelesen. Die eigene Darstellung behält Fachkennungen. Ein Klick erzeugt keine neue PLAN-Zuordnung.

Der [Fensterzustand](../src/modellblick.rs) prüft Projekt, Modell, Arbeitsstand und einen SHA-256-Prüfwert der an die Darstellung übergebenen Fachparameter. Die geprüfte [3D-Bibliothek](../module/ansicht3d/README.md) liegt im Quellbaum. Die Darstellung unterstützt WGPU und eine mit `--cpu` wählbare Softwareberechnung.

```powershell
.\KIONOV.survey.exe --atelierhaus --3d
.\KIONOV.survey.exe --atelierhaus --3d --check
.\KIONOV.survey.exe --atelierhaus --fach-3d
.\KIONOV.survey.exe --beispiel --plan-3d
```
