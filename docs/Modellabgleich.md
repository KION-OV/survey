# Zwei Aufmaße abgleichen

Öffne den bearbeitbaren Entwurf und wähle **Datei → Mit anderem Aufmaß vergleichen**. Rechts bleibt das zweite Modell schreibgeschützt. Bei gemeinsamem Bildmaterial zuerst zum **Modellvergleich** wechseln. **Modelle abgleichen** funktioniert auch ohne Karte. Der bisherige Bildvergleich und die horizontale Suche über die Karte bleiben eigene Ansichten.

## Lage und Höhe prüfen

1. Wähle die beiden Geschosse. Trage die lokalen Z-Koten derselben Höhenmarke mit Beleg ein. Eine Geschosskote kannst du bewusst einsetzen, wenn sie zu dieser Marke gehört. Gib die Prüfgrenze in Millimetern und den Suchradius in Metern an.
2. Benenne mindestens drei im Grundriss verteilte Passpunkte. Gib zu jedem Punkt XYZ links und rechts sowie den Beleg an. **Ecke …** kann Koordinaten aus der Geschosskontur oder vom Fuß einer Wandachse einsetzen. Fehlende Werte bleiben leer.
3. Erfasse mindestens eine **Kontrolle** mit eigenem Punkt und Beleg. Für relative Koordinaten brauchst du außerdem die gemessene räumliche Strecke zwischen zwei Passpunkten. Metrische Modelle behalten den Faktor 1.
4. Wähle **Zuordnung prüfen**. SURVEY dreht die rechte Seite in der Horizontalen und verschiebt sie zum linken Bezug. Z bleibt aufrecht. Die Höhendifferenz folgt aus der Höhenmarke. Kontrollpunkte gehen weder in die Einpassung noch in den Maßstab ein. Jeder einzelne räumliche Restfehler muss innerhalb der Grenze liegen.

Unter **Abweichungen** siehst du die Restfehler, die überlagerten Grundrisse und die Zuordnung der Öffnungen. Bei zwei metrischen Modellen kannst du nach bestandener Punktprüfung unter **Zu den Modellen** auch die 3D- und Höhenansichten **Nach Punkten ausrichten**. Das verändert keine Modellkoordinaten. Mit **Bezug im Entwurf ablegen …** kannst du auch eine überschrittene Prüfgrenze für die Nacharbeit dokumentieren.

## Ein Fenstermaß übernehmen

Wähle ein eindeutiges Paar. Beide Mitten müssen im Suchradius jeweils genau einen Treffer haben. Die Wandachsen dürfen um höchstens 15° abweichen und entgegengesetzt gezeichnet sein. Die Tabelle zeigt rechts minus links. Fehlende Angaben bleiben offen. Für die Korrektur müssen auch die Wandfüße und die Mitte oder eine entsprechende Laibung innerhalb der Prüfgrenze liegen.

Wähle **Breite**, **Höhe** oder **Brüstung**. Bei einer Breitenänderung bleibt der Abstand ab Wandanfang erhalten. Die Brüstung ergibt sich aus der eingepassten Unterkante über dem linken Wandfuß. Gib die Fundstelle im unabhängigen zweiten Modell an, bestätige die Zuordnung und prüfe die Vorschau. **Links übernehmen** ändert genau dieses Maß im metrischen Entwurf und speichert den Bezug mit. Der Vorschlag bleibt am Fenster zur örtlichen Prüfung gekennzeichnet. Er erzeugt keine Messung im Messbuch.

Gleiche Projektkennungen, gemeinsame Originale, unklare Zuordnungen, Fixierungen, geschützte Aufmaße und Kollisionen sperren die entsprechende Übernahme. SURVEY erkennt gemeinsame Dateien anhand vorhandener Prüfsummen. Bei manuellen Belegen musst du die Unabhängigkeit selbst prüfen.

## Speichern und zurücknehmen

**Strg+S** sichert den Entwurf mit Punkten, Quellbelegen, Revisionen und Entscheidungen. Eine Revision ist hier der SHA-256-Prüfwert des Modellinhalts ohne die Vergleichshistorie. Nach Änderungen die Zuordnung neu prüfen. Historische Einträge bleiben lesbar.

**Strg+Z** nimmt den letzten Arbeitsschritt zurück. Nach dem Wiederöffnen kannst du unter **Modelle abgleichen → Verlauf → Dieses Maß zurücknehmen …** eine einzelne Korrektur auswählen. Die Vorschau schützt spätere Bearbeitungen desselben Maßes, Änderungen am Wandbezug und neue Kollisionen. Unabhängige Änderungen bleiben erhalten.
