# Die 3D-Ansicht in KIONOV.survey

[Arbeitsplatz](Design.md) · [Fachübergaben](Koordination.md) · [KI einrichten](KI.md)

Die Ansicht zeigt den aktuellen Entwurf oder die Vorschau des KI-Agenten. Im Beispiel ist ein gezeichnetes Atelierhaus geöffnet. Ziehe mit der Maus, um es zu drehen. Mit dem Mausrad zoomst du und mit **Einpassen** holst du das Gesamtmodell zurück ins Bild.

![Atelierhaus in der 3D-Ansicht](Schmal.png)

## Was lässt sich aus der Ansicht ableiten?

- **Bildbeleg prüfen.** Unter [Bildabgleich](Atelier.md#bildabgleich) kannst du die projizierten Modellkanten mit Fotos oder Videobildern vergleichen. Prüfe, welche Kanten tatsächlich sichtbar sind und welche Messwerte noch fehlen.
- **Maßstab und Lage prüfen.** Zu einer Aufnahme gehören Registrierung, Maßstab und Lagebezug. Punkte ohne Maßstab bleiben relativ. Nutze für die [Maßprüfung](Aufmass.md#einpassung-und-abnahme-nachprüfen) unabhängige Kontrollen. Eine plausibel aussehende Darstellung belegt die Maße noch nicht.
- **Nach PLAN übertragen.** Mit dem [3D-Paket](Atelier.md#gemeinsames-3d-paket) kannst du eine Ansicht einschließlich vorhandener Umgebung weitergeben. Die [Rückgabe an ein bestehendes Modell](Aufmass.md#vom-plan-stand-zum-messlauf) setzt einen gültigen Fachauftrag und geprüfte Zuordnungen voraus.

## Technische Einordnung

SURVEY erzeugt die Ansicht derzeit im [eigenen Zeichenmodul](../src/atelier/raum.rs). Die gemeinsame 3D-Ansicht soll die vorhandenen Objektbezüge und Messgrundlagen beibehalten. Die Übernahme der gemeinsamen Bibliothek ist für diesen Stand noch offen. Für den Build genügt das SURVEY-Repository.
