# Geometrie im Entwurf bearbeiten

Wähle im eigenen Aufmaß **Auswahl** und klicke das Bauteil an. Ziehe einen Griff für die Vorschau. Die Linie zeigt den Weg vom Ausgangspunkt zur neuen Lage. Loslassen übernimmt eine gültige Änderung. **Esc** verwirft den Schritt. Bei einem Konflikt bleibt der ursprüngliche Stand erhalten.

Ein Klick auf den Griff oder **Maße …** öffnet die genaue Eingabe. Trage beide Koordinaten einer Ecke gemeinsam ein. Bei metrischen Entwürfen funktionieren zum Beispiel `0,875`, `87,5 cm` und `875 mm`. Bei relativer Geometrie bleiben die Werte relativ. Bestätige mit **Übernehmen** oder der Eingabetaste.

| Ansicht | Eingriff und Folgen |
|---|---|
| Grundriss | Ziehe A oder B. Alle dort endenden Wandachsen desselben Geschosses und Gebäudeteils bewegen sich gemeinsam. Jede Öffnung behält Breite und Abstand zum festen Ende. Der Plattenumriss bleibt unabhängig. **Alt** setzt den Fang vorübergehend aus, **Umschalt** hält eine Koordinate fest. |
| Schnitt | Wähle die Öffnung. Ziehe eine Laibung, die Brüstung oder den Sturz. Die gegenüberliegende Kante bleibt stehen. Höhen zählen ab dem eigenen Wandfuß. Am Zwischenpodest gilt die Achsrichtung der jeweiligen Trägerwand. Über **Maße …** kannst du die Öffnung bei gleicher Breite verschieben und fehlende Maße ergänzen. |
| 3D und Höhen | Die Griffe am aktiven Geschoss ändern die Fußbodenkote oder die lichte Höhe. Eigene Wandhöhen bleiben erhalten. Die Traufe verschiebt bei gleicher Neigung auch den First. Der First ändert die Neigung bei fester Traufe und Spannweite. Dachkoten enthalten den Höhenversatz des Gebäudeteils. |

Bei verdeckten oder dicht beieinanderliegenden Griffen drehe die Ansicht, zoome oder wähle das Maß im Menü. Für die Unterkante einer Öffnung ohne Höhenbeleg gibt es keinen angenommenen Wert. Die Ansicht von PLAN, Prüf- und Vergleichsansichten sowie fremde Vorschauen bleiben geschützt.

**Strg+Z** nimmt den gesamten Schritt zurück, **Strg+Y** stellt ihn wieder her. Speichere den Entwurf mit **Strg+S**. Beim Projektwechsel oder Schließen kannst du direkt im Dialog speichern. Offene Eingaben im Messbuch führen zuerst zur Vorschau. Wenn du die Dateiauswahl abbrichst oder die Datei inzwischen geändert wurde, bleibt der aktuelle Entwurf geöffnet. Unter **Eigenschaften → Projekt** bleiben die Änderungen als Hinweise nachvollziehbar. Bestehende Belege bleiben erhalten. Geänderte Geometrie ist vor der Übergabe erneut zu prüfen.

## Direkt im Grundriss zeichnen

Bewege den Zeiger über die Zeichenfläche des eigenen metrischen Aufmaßes. Die Maße an der Maus sind Entwurfswerte. Messung und unabhängige Kontrolle trägst du im [Messbuch](Messbuch.md) ein.

- **W** aktiviert das Wandwerkzeug. Klicke den Anfang an, zeige die Richtung und tippe die Länge in m, cm oder mm. Mit **Tab** wechselst du zwischen Länge, Winkel und Höhe. **Umschalt+Tab** wechselt zurück. **Eingabe** setzt den nächsten Punkt. Eine ausdrücklich eingetragene Höhe gilt auch für die folgenden Wände im selben Zug.
- Mit `3;2` gibst du X und Y ab dem letzten Punkt an. `=3;2` bezeichnet die absolute Position. `3,5<90` zeichnet ab dem Startpunkt eine 3,50 m lange Wand in positiver Y-Richtung. Im Blatt wächst X nach rechts und Y nach unten.
- Für **F** oder **T** zeigst du auf die Wand und tippst die Breite. **Tab** wechselt zur Mitte ab Wandanfang A. Lässt du dieses Feld leer, bestimmt die Zeigerposition die Mitte. Prüfe die Vorschau und bestätige mit **Eingabe**. Alternativ klickst du beide Laibungen wie bisher einzeln an. Bei der Eingabe über Breite und Mitte bleiben Anschlag, Höhe und Brüstung offen.
- **Entf** leert das aktive Feld. **Esc** verwirft die Eingabe, ein weiteres **Esc** beendet das Werkzeug. Bevor du speicherst oder das Projekt wechselst, bestätige oder verwerfe das getippte Maß. In den Eigenschaften von Wand, Öffnung und Geschoss kannst du ebenfalls m, cm oder mm verwenden.

Mit **V** wählst du ein Bauteil. Klicke eine Maßzahl im Grundriss an. Die äußeren Zahlen versetzen die Öffnung bei gleicher Breite, jeweils vom angegebenen Ende A oder B aus. Die mittlere Zahl ändert die Breite bei fester erster Laibung. Prüfe, welche Kante sich in der Vorschau bewegt. Auch die Länge und Höhe der Wand lassen sich im Schnitt über die Maßzahlen öffnen.

## Wandkopf und Anschlüsse

Unter **Eigenschaften → Bearbeiten → Wandkopf** kannst du eine Wand an die Dachflächen ihres Gebäudeteils anschließen. Bei einer allgemeinen Dachbindung im obersten Geschoss erklärt der Dialog vor dem Lösen einer einzelnen Bindung, wie er die übrigen Zuordnungen erhält. Eine an ein Dach gebundene Wand lässt sich nicht als rechteckige Korrektur an ein vorhandenes PLAN-Gebäude zurückgeben. Die vorhandene Profilwand kannst du im Messlauf vergleichen.

Das Messbuch, die direkte Eingabe und die Griffe prüfen beim Ändern der Geometrie auch zusammenhängende Wandecken, T-Anschlüsse, Höhen und Kollisionen zwischen Sturz und Dach. Bei verbundenen Ecken verschiebst du den gemeinsamen Punkt im Grundriss. Fehlende Maße bleiben auch dann offen, wenn für die Ansicht eine Hilfsgeometrie angezeigt wird.
