# Aufmaß kontrollieren und an PLAN übergeben

## Vom Modell zum Messwert

1. Wähle in der Zeichnung ein Bauteil und öffne das **Messbuch**. Du kannst im Messbuch auch selbst nach Bauteil, Geschoss oder offenem Maß suchen. Bei einer Wand lassen sich Wandmaße, Dicke, Vorderkante und einzelne Öffnungen getrennt bearbeiten.
2. Trage die Messung in Metern ein. Komma und Punkt sind möglich. Eine leere Brüstung ist unbekannt. Eine gemessene bodentiefe Öffnung hat eine Brüstung von 0 m. Beides bleibt unterscheidbar.
3. Gib Messart, Beleg und Kontrollbeleg an. Verwende für die Kontrolle eine unabhängige Beobachtung. Erfasse Unsicherheiten und Prüfgrenze in Millimetern. Bei unterschiedlichen Messverfahren kannst du einzelne Maße mit einem eigenen Beleg versehen. Eine unvollständige Messreihe lässt sich als Zwischenstand sichern.
4. Mit **Setzen** wählst du die Werte aus, die auch die Zeichnung ändern sollen. Ohne Haken bleibt die Geometrie unverändert. **Vorschau prüfen** zeigt den Vergleich und weist auf mitbetroffene Maße hin. Übernimm erst nach dem Vergleich. Eine Änderung am Gebäudeteilversatz verschiebt auch die zugehörigen Bauteile.
5. Speichere das Aufmaß mit **Strg+S**. Die Messreihen bleiben in der Datei erhalten. Unter **Prüfergebnis und frühere Messungen** kannst du eine frühere Reihe erneut als Eingabe laden. Nach Änderungen des Bezugs die Lage vor Ort prüfen. Eine veraltete Vorschau lässt sich nicht übernehmen.

**Prüfbericht** schreibt die Maßangaben, Abweichungen, Messreihen und Quellen in eine JSON-Datei. Der Bericht enthält die eingetragenen Belege. Prüfe deren Inhalt vor einer Weitergabe.

## Ein Bildmaß mit dem Aufmaß vergleichen

Wähle die Wand oder Öffnung. Öffne unter **Original** einen Grundriss oder eine einzelne Fassadenebene. Über **Passpunkte** ordnest du mindestens vier verteilte Punkte zu. Setze weitere Punkte als Kontrolle. Der Bildbezug verwendet dafür die Koordinaten des gewählten Geschosses oder die Station und Höhe der Fassadenebene. Bei einer Bildfolge zählt auch der Zeitpunkt im Video.

1. Wähle **Bildmaß** und das Merkmal. Im Messbuch führt **Im Original nachmessen** direkt zu den geeigneten Ebenen. Für eine Brüstung benötigst du die Fassade und die sichtbare Höhe des fertigen Bodens. Eine Wanddicke lässt sich nur im Grundriss ablesen.
2. Klicke zwei Punkte auf dem Original an. Über **Punkt 1** oder **Punkt 2** kannst du jeweils einen davon neu setzen. SURVEY rechnet beide Bildpunkte in die eingepasste Ebene um. Es zeigt die Strecke in Maßrichtung und den Querversatz getrennt. Der Bereich der Passpunkte ist ihre konvexe Hülle. Darüber hinaus kennzeichnet SURVEY die Extrapolation. Die Entzerrung gilt nur innerhalb der jeweiligen Ebene. Vorsprünge oder tiefer liegende Rahmen erfordern eine eigene Aufnahme.
3. **Im Messbuch vergleichen** merkt die Ablesung mit Prüfsumme, Bildpunkten, Lagebezug und Abweichungen vor. **Als Annahme laden** ist für leere Messfelder innerhalb des Passpunktbereichs verfügbar. Das Ergebnis ist eine Planangabe oder Bildannahme. Eine bestehende Messung bleibt erhalten.
4. Übersteigt der Unterschied zu Modell, Messung oder Kontrolle die zugehörige Prüfgrenze, bleibt die Bestandsänderung für das betroffene Objekt gesperrt. Prüfe die Befunde und erfasse nötigenfalls neue Maße. Einen ungeeigneten Bildbeleg kannst du mit Begründung zurückstellen und später wieder berücksichtigen. Nach einer Änderung des Bildbezugs oder der Wandlage muss die Zuordnung erneut geprüft werden. Bildbelege allein ergeben keine kontrollierte Messung.

**Strg+S** sichert auch die Vergleiche. Der Bericht hält die Ablesungen, die verbleibenden Unterschiede und die Gründe für zurückgestellte Belege fest. Die Rohbilder bleiben außerhalb des Berichts.

## Prüfstrecke zwischen zwei Modellpunkten

Mit **Prüfstrecke …** wählst du zwei Bauteile und je einen Modellpunkt. Bei einer Wand stehen Achsenden, Wandköpfe und bei bekannter Dicke die Vorderkante zur Verfügung. Du kannst auch Ecken von Öffnungen, Geschossen, Teilgeschossen, Platten, Dächern und Dachaussparungen verwenden. Bei einer Treppe gibt es die Punkte der Lauflinie. Zwischenpunkte ohne bekannte Höhe erlauben nur die Prüfung im Grundriss. Darstellungsdetails sind gesondert bezeichnet.

Wähle die Länge im Grundriss, die räumliche Strecke oder eine Differenz in X, Y oder Z. Bei den drei Differenzen zählt **B minus A** mit Vorzeichen. Tausche A und B, wenn du in Gegenrichtung gemessen hast. Die Zeichnung zeigt dazu die Projektion oder den Schnitt. Ein fehlender Höhenbezug verhindert die räumliche Prüfung.

**Mit eigener Messung vergleichen** öffnet die Eingabe für den gemessenen Abstand und die unabhängige Kontrolle. Nach der Übernahme findest du die Reihe im Filter **Prüfstrecken**. Der Bericht hält die damaligen Koordinaten und den aktuellen Bezug getrennt fest. Eine Verschiebung der Endpunkte erfordert auch bei gleichbleibendem Abstand eine erneute Prüfung. Die Strecke selbst verschiebt kein Bauteil.

Deckenaufbauten, die Abschlussplatte, Teilgeschosse und Dachaussparungen besitzen eigene Maßgruppen. Die Abstände einer Dachaussparung zählen im Grundriss ab der ersten Dachecke. Die schräge Kante lässt sich als Raumstrecke zwischen zwei Ecken prüfen. Bei einer gebundenen Wand beziehen sich die Kopfpunkte auf die Dachunterkante. Fehlende Dachstärken oder widersprüchliche Dachflächen lassen die Höhe offen.

## Wie SURVEY prüft

Für ein kontrolliertes Maß müssen Modellwert, Messung und Kontrolle im selben Bezug vorliegen. Drei Abstände müssen die festgelegte Grenze einhalten.

| Vergleich | Zum absoluten Abstand addiert SURVEY |
| --- | --- |
| Modell und Messung | Unsicherheit der Messung |
| Modell und Kontrolle | Unsicherheit der Kontrolle |
| Messung und Kontrolle | beide Unsicherheiten |

Das ist eine konservative Intervallprüfung. Eine Überschreitung durch die Abstände selbst ist ein Widerspruch. Wenn erst die Unsicherheiten die Grenze überschreiten, ist eine genauere Messung erforderlich. Ohne Grenzwert oder Unsicherheit bleibt die Prüfung offen. Planangaben, Bildinterpretationen und Rechenergebnisse allein gelten als Annahme. Getrennte Belegkennungen sind erforderlich. Die tatsächliche Unabhängigkeit der Messungen prüft die aufnehmende Person.

## Messlauf und Zeichnung verbinden

Unter **Übergabe → Messlauf ins Aufmaß übernehmen** ordnest du eine gemessene Wand oder Platte dem Geschoss und bei Bedarf dem Gebäudeteil zu. Prüfe bei Wänden die Achsrichtung und jede Öffnung. Vorhandene Öffnungen ohne Zuordnung bleiben erhalten. Bei fehlender Dicke kann die Vorderkante als solche sichtbar bleiben. Eine Wandachse für PLAN lässt sich daraus noch nicht bestimmen.

Nach erneuter Aufnahme prüfst du in der Vorschau, was sich geändert hat. Übernommene Objekte lassen sich einzeln zurücknehmen. Spätere Änderungen, Fixierungen oder Konflikte stoppen eine unsichere Rücknahme. Unter **Werte aus dem Messlauf laden** kannst du vorhandene Messbelege im Messbuch weiterbearbeiten. Ergänze fehlende Kontrollen aus unabhängigen Beobachtungen.

## Änderung in einem bestehenden PLAN-Projekt

Speichere die Zeichnung. Wähle **Übergabe → Bestehendes Gebäude ändern** und öffne die aktuelle `.kplan`. Verknüpfe den persönlichen Auftrag. Für jede Zielwand brauchst du kontrollierte Länge, Höhe, Dicke und die räumlichen Endpunkte der Vorderkante. Die Station einer Öffnung zählt in Achsrichtung ab dem ersten Endpunkt. Station, Brüstung, Breite und Höhe brauchen je einen Nachweis.

Belege den gemeinsamen Koordinatenbezug oder [verwende Passpunkte und einen unabhängigen Kontrollpunkt](Modellabgleich.md). Bei der Rückgabe bleibt der Maßstab 1. Die Kontrolle umfasst auch räumliche Abweichungen und die tatsächliche PLAN-Geschosshöhe. Prüfe die Zielwand und die ausgewählten Fenster oder Türen im Messlauf. [So prüfst und speicherst du den PLAN-Entwurf](Planrueckgabe.md). Eine geänderte Zeichnung erfordert erneute Zuordnung. Profilwände und geschossübergreifende Öffnungen dürfen nicht durch eine vereinfachte Wand ersetzt werden.

Für **Neues Projekt in PLAN** steht ein separater Entwurf zur Verfügung. Seine offenen Angaben bleiben im Bericht sichtbar. Eine neue Projektdatei erteilt keine Freigabe zur Änderung des Bestands.
