# Lokale Aufnahmeprojekte · Dateiformat 1

Das Format ist eine Arbeitsdatei für den Austausch zwischen der mobilen Erfassung und dem Rust-Desktop. Belege, Ortsnamen und Messwerte sind verschlüsselt. Die Länge und der nachfolgende 48-Byte-Kopf sind lesbar. Die Anwendung leitet keinen Schlüssel aus den Kontodaten ab.

## Header

| Offset | Länge in Byte | Inhalt |
|---:|---:|---|
| 0 | 8 | ASCII KIONCAM1 |
| 8 | 4 | Formatversion 1 |
| 12 | 4 | PBKDF2-Runden 600.000 |
| 16 | 4 | Blockgröße 1.048.576 |
| 20 | 16 | Zufälliges Salz |
| 36 | 8 | Zufälliger Präfix der Nonce |
| 44 | 4 | Länge des verschlüsselten Manifests einschließlich Tag |

Alle Kopfzahlen sind vorzeichenlose 32-Bit-Werte in Little Endian. Salz und Präfix werden bei jeder Ausgabe aus dem Zufallszahlengenerator der Plattform neu erzeugt. Die Passphrase besteht aus mindestens zwölf Zeichen, höchstens 1024 UTF-8-Bytes und wird unverändert ohne Trimmen oder Normalisieren als UTF-8 verwendet. Die Schlüsselableitung ist PBKDF2-HMAC-SHA-256 auf 32 Byte.

Jeder Datensatz ist mit AES-256-GCM und einem 16-Byte-Tag authentifiziert. Die Nonce besteht aus dem Präfix und der 32-Bit-Datensatznummer in Big Endian. Die zusätzlichen authentifizierten Daten bestehen aus dem vollständigen Header und derselben Datensatznummer in Big Endian. Datensatz 0 enthält das UTF-8-Manifest als JSON. Ab Datensatz 1 folgen die Medien in Manifestreihenfolge. Pro Medium beginnt eine neue Blockfolge. Der Zähler läuft ohne Zurücksetzen über die gesamte Datei. Auch der letzte Block jedes Mediums hat einen eigenen Tag. Die Klartextlängen ergeben sich aus dem Manifest. Zusätzliche oder fehlende Bytes sind ein Fehler.

## Lokale Übernahme

Vor der ersten Modelländerung prüft die Anwendung Version und feste Parameter, entschlüsselt das Manifest und prüft Typen, IDs, Referenzen, Dateigrößen und Obergrenzen. Ein falsches Kennwort und ein ungültiges Tag lassen kein Teilprojekt entstehen. Das Original bleibt unverändert. Die Person sieht vor der Zuordnung die Orte, Messungen und Medienanzahl. Während der Übernahme werden Blöcke geprüft und ein SHA-256-Prüfwert über die Klartextbytes der jeweiligen Datei gebildet. Bei identischem Inhalt genügt eine Kopie im Depot. Dateinamen aus dem Manifest sind Anzeigetexte. Sie bestimmen keinen Speicherpfad.

Zum Vergleich mit der gespeicherten Datei hinterlegt der Browser lokal die Projektkennung, Revision, Änderungszeit, Dateilänge und einen Prüfwert über die vollständige **verschlüsselte** Datei samt Kopf. Der Prüfwert ist SHA-256 über die aneinandergereihten binären SHA-256-Werte aufeinanderfolgender 1-MiB-Blöcke. Der letzte Block darf kürzer sein. Der Zeitstempel des Abgleichs entsteht erst nach dem erneuten Lesen der Datei. Weder der lokale Vermerk noch eine Passphrase oder ein Datei-Handle sind Teil des Austauschformats. Jeder Export erzeugt eine eigene Datei. Vorhandene manuelle Bestätigungen gelten nicht als maschineller Abgleich.

Die Verschlüsselung schützt die Übertragungsdatei. Beim Import legt das Desktopprogramm die bewusst übernommenen Medien im lokalen Projektdepot ab. Aufnahmegerät und Desktop benötigen deshalb den üblichen Schutz durch das eigene Betriebssystem und einen geeigneten Speicherort. Ein erfolgreiches Entschlüsseln belegt Integrität unter dem verwendeten Schlüssel, keine vermessungstechnische Richtigkeit und keine Identität des Absenders.

## Nachmessauftrag und Rückweg

Die separate Datei `survey.retake.json` verwendet UTF-8 und `schemaVersion` gleich `kionov.survey-retake/1`. Weitere Felder sind `projectId`, `areaId`, `sourceRevision`, `taskId`, `objectId` und `property` gleich `sill` für die Brüstung. Projekt, Ort und Auftragskennung haben jeweils 32 kleine Hexadezimalzeichen. Die aktive Projektrevision muss beim ersten Öffnen genau der angegebenen positiven Ganzzahl entsprechen. Die Datei enthält weder Sollmaße noch Befehle. Die Zuordnung zum Objekt und dessen geometrischem Bezug berechnet SURVEY beim Eingang erneut.

Bei einem schon zugeordneten PLAN-Fenster ist `objectId` dessen beständige Objektkennung. SURVEY bindet die Auftragskennung an das mobile Projekt, den Ort und den Bezug des PLAN-Fensters einschließlich Modellstand, Trägerwand und Öffnung. Für ein noch nicht zugeordnetes Fenster im räumlichen Aufmaß gilt der lokale Messlauf mit seiner Geometrie. Ein Wechsel des Zielbezugs erfordert einen neuen Abgleich. Der Auftragscode dient dem Wiedererkennen. Prüfe die tatsächliche Identität des Fensters vor Ort.

Bei bekannter, eindeutiger Reihenfolge gibt es zusätzlich `kionov.survey-retake/2`. Das einzige weitere Feld `locator` enthält `wallId`, die Nummer des Fensters ab Wandanfang A in `fromStart` und die Anzahl `count` der Fenster am selben Wandabschnitt. Beide Zahlen sind ganzzahlig, beginnend bei 1. Bei mehr als 64 Fenstern oder überlagerten Stationen entfällt die Folge. Die Anzeige dient ausschließlich zur Orientierung am Modell. Sie liefert keine Messung und bestimmt keine Zuordnung. Beide Formate verwenden dieselbe Auftragskennung. Ohne Standpunkt und ohne Fensterfolge bleibt es bei Version 1.

Ein ausdrücklich mitgegebener Kamerastandpunkt verwendet `kionov.survey-retake/3`. Zu den Feldern aus Version 1 kommt genau ein `viewpoint` mit `left`, `right` oder `both`. Bei eindeutiger Reihenfolge kann zusätzlich derselbe `locator` wie in Version 2 enthalten sein. Der Hinweis gilt aus Sicht der Person vor dem Fenster. Er ändert weder die Station ab A noch die Auftragskennung. Er bestätigt auch keine tatsächlich erreichte Kameraposition. Unbekannte Angaben sind unzulässig. Für ältere Geräte beim Speichern den Standpunkt weglassen und bei Bedarf die Fensterfolge abwählen.

Das bestehende KIONCAM1-Manifest bleibt erhalten. Die Punktkennungen der Messung sind `SURVEY/<taskId>/M/A` und `SURVEY/<taskId>/M/B` mit der Rolle `detail`. Die zweite Beobachtung verwendet `K` anstelle von `M` und die Rolle `control`. Der Namensraum `SURVEY/` ist für solche Aufträge reserviert. Diese Punktpaare sind keine Raumreferenzen. Fehlende, mehrdeutige oder nicht mehr passende Messpaare bleiben offen. Verschiedene Belegkennungen sind eine prüfbare Voraussetzung. Die unabhängige Durchführung muss vor Ort gewährleistet werden.

## Nachmessliste für das Geschoss

`survey.fieldlist.json` ist eine separate UTF-8-Datei mit `schemaVersion` gleich `kionov.survey-fieldlist/1`. `projectId`, `sourceRevision` und `sourceChanged` müssen beim ersten Öffnen genau zum Aufnahmeprojekt passen. `levelId` muss ein Geschoss im selben Projekt bezeichnen. Jedes Element von `areas` enthält eine eindeutige `areaId` unter diesem Geschoss und eine nicht leere Liste `steps`. Verschachtelte Geschosse werden getrennt ausgewertet. Die Datei enthält höchstens 4.096 Schritte und 512 KiB.

Ein Schritt verwendet einen `code` aus dem [dreisprachigen Katalog](Feldliste.json) und optional die Kennung `target` mit höchstens 100 Zeichen. `distance` benennt eine unabhängig vor Ort zu prüfende Kontrollstrecke. Ihre Länge und die berechnete Abweichung bleiben am Desktop. `turn` und `side` nennen die Richtung `side`. Ein Eckhinweis gilt für die genannte Seite und die im Uhrzeigersinn folgende Seite. `blur`, `orientation` und `join` nennen eine `captureId` am selben Ort und gegebenenfalls den Zeitabstand `seconds` ab Videobeginn. Unbekannte Felder und Codes führen zur Ablehnung. Das Telefon liest die Anweisung aus dem mitgelieferten Katalog und den Dateinamen aus der eigenen Aufnahme.

Eine geöffnete Liste wird getrennt nach Projekt und Geschoss auf dem Gerät abgelegt. Eine neue Liste überschreibt sie nicht. Nach einer Änderung wird die bisherige Liste als älter gekennzeichnet. Bei fehlenden Orts- oder Bildbezügen bleibt sie gesperrt. Es werden weder Messwerte noch Freigaben übernommen. Wie bei `survey.retake.json` muss der Absender unabhängig geprüft werden.
