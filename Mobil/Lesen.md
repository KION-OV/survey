# Aufmaß mit dem Telefon oder Tablet

[Aufmaß öffnen](Aufmass.html) · [Herkunft](Herkunft.md) · [Dateiformat](Format.md)

## Für den ersten Rundgang

1. **Projekt anlegen** und einen Namen eingeben. Die Außenansichten sind der erste Aufnahmeort. Mit dem Plus neben dem Namen legst du weitere Orte an. Lege für Innenräume zuerst das Geschoss an und ordne ihm die Räume zu. Ein Übergang verbindet zwei unterschiedliche Orte.
2. **Nord, Ost, Süd, West, Oben oder Unten** bezeichnet die zu belegende Seite am Ort. Bei einer Fassade ist damit die Gebäudeseite gemeint. Das Schema stellt keinen maßhaltigen Grundriss dar. Die Zahl gibt an, an wie vielen Seiten mindestens eine Datei liegt.
3. Über **Kamera** fotografieren oder einen Clip ohne Ton aufzeichnen. Die optionale Bewegungsaufzeichnung erfasst die im Browser verfügbaren Sensorwerte mit Zeitstempeln. **Systemkamera** und **Dateien** bleiben bei gesperrtem Livebild verfügbar, soweit der Browser die Dateiauswahl unterstützt. Die Systemkamera kann Standort und Ton aufnehmen.
4. Eine Aufnahme mit wenig sichtbarer Kontur kontrollieren und bei Bedarf aus einer zweiten Position aufnehmen. Bei Unterbrechungen den gespeicherten Abschnitt über **Wiederherstellen** als Beleg sichern und abspielen. Die letzten Bilder können fehlen. Ein defekter Clip kann unlesbar sein. Laufende Videos vor dem Wechsel der App beenden.
5. **Maß erfassen** verbindet zwei benannte Punkte, Länge und Messunsicherheit in Millimetern mit einem Beleg. Für die spätere Prüfung eine unabhängige Strecke wählen. Eine Strecke darf nie gleichzeitig Maßstab und Kontrollmaß sein. Jedes kritische Fertigungsmaß muss vor Ort geprüft werden.
6. Unter **Belege** Einträge suchen und korrigieren. Ist eine Aufnahme einem Maß zugeordnet, ist ihr Ortswechsel gesperrt. Löse den Bezug am Maß zuerst. Der Ort einer noch unverknüpften Aufnahme lässt sich direkt ändern.
7. Unter **Übergabe** eine verschlüsselte Kopie mit einer langen, nur für diese Datei verwendeten Passphrase erstellen. Im gewählten Ordner kontrollieren, dass die Datei vorliegt. Vor dem Löschen von Daten die Sicherung testweise öffnen. Bei gleicher Projektkennung entsteht beim Wiederherstellen eine eigene Kopie.

## Offene Stellen prüfen

**Bildfolge prüfen** wertet die Fotos des Ortes und bis zu 60 Zeitpunkte je lesbarem Clip lokal aus. Die Eckzeichen zeigen einen offenen Anschluss (?) oder ähnliche Kanten in den beiden Blickrichtungen (~). Das Verfahren vergleicht kontrastreiche Bildausschnitte. Bei Bewegung, Drehung oder wiederholten Mustern kann es sich irren. Den Anschluss aus versetzten Positionen über die Ecke hinweg fotografieren. Die Orientierungssensoren ersetzen keine Einpassung.

Bis zu 20 Änderungen lassen sich während der Sitzung unter Aufnahme zurücknehmen und wiederholen. Jede Rücknahme erzeugt einen neuen gespeicherten Stand. Beim erneuten Öffnen bleibt der letzte Stand erhalten. Änderungen von einem anderen Fenster erfordern erneutes Öffnen.

In SURVEY unter **Aufnahmen → Mobiles Aufmaß** die Datei prüfen. Ein lokales Depot wählen und den passenden Ort als Messlauf vorbereiten. Der Browser speichert das Projekt unabhängig vom Desktop. Nach einer Nachmessung erneut eine verschlüsselte Kopie übertragen.

## Kamera und Nachmessungen

Über die Sprachschaltfläche wechseln Sie zwischen Deutsch, Italienisch und Englisch. Die Karte kennzeichnet fehlende Richtungen mit einem Strich, offene Ecken mit einem Fragezeichen. Ein Ausrufezeichen fordert einen zweiten Blickwinkel an. Eine Tilde zeigt eine Ähnlichkeit im Bildvergleich. Auch ein ähnlicher Hintergrund kann diesen Hinweis auslösen. In der laufenden Kamera gibt es Hinweise zu Bildschärfe und Bewegung. Lassen Sie bei einem Wechsel der Blickrichtung einen Teil der vorigen Wand im Bild. Prüfen Sie danach die gespeicherte Bildfolge. Ein Bildhinweis bestätigt weder Kameraposition noch Maße.

Für eine verdeckte Brüstung wählen Sie in SURVEY am Desktop das Fenster und speichern den Nachmessauftrag. Kopieren Sie nur die kleine Datei `survey.retake.json` zum Gerät. Öffnen Sie in der bisherigen Aufnahme „Nachmessauftrag öffnen“, prüfen Sie Fenster, Ort und Stand und bestätigen Sie die Zuordnung. Messen Sie ab Fertigfußboden bis zur Unterkante der Öffnung. Wiederholen Sie die Messung unabhängig. Tragen Sie für beide Messungen die Unsicherheit und jeweils einen eigenen Beleg ein. Die App zeigt die Differenz. Sie können einen Auftrag einklappen und wieder öffnen. Die verschlüsselte Kopie enthält beide Beobachtungen. Die Auftragsanzeige liegt lokal im Browser. Bewahren Sie den ursprünglichen Auftrag auf. In einem anderen Projekt oder bei einem inzwischen geänderten Aufnahmeauftrag zuerst am Desktop die Zuordnung prüfen.

## Betrieb und Grenzen

Die App läuft lokal aus einer eigenständigen Datei. Nur die Datei [Aufmass.html](Aufmass.html) ist für den Einstieg nötig. Die App hat keinen Server, keinen Kontozwang und keinen Upload. Aufnahmen und Belege liegen **unverschlüsselt im lokalen Browserspeicher**. Die Übertragungsdatei mit der Endung `.kaufnahme` ist verschlüsselt. Bewahre das Kennwort separat auf. Das SURVEY-Projektdepot enthält nach der Übernahme die lesbaren Originale. Es gehört mit der Projektdatei in einen geschützten lokalen Ordner.

Öffne die Datei wieder über denselben Pfad, im selben Browser und Profil. Eine Dateivorschau, ein privates Fenster oder ein Browser ohne Zugriff auf IndexedDB und WebCrypto kann die Erfassung verhindern. Die Verfügbarkeit von Kamera, Sensoren, Dateiauswahl und Wiedergabe hängt vom Gerät ab. Soweit ein lokaler Browser die direkte Dateiausgabe erlaubt, kann die App die Sicherung blockweise dorthin schreiben. Die normale Browserausgabe ist je Sicherung auf 512 MiB begrenzt. Die Größe des Browserspeichers kann geringer sein.

Auf einem echten Android-Gerät und iPhone steht die Prüfung noch aus. Die Tests am PC verwenden simulierte Kameras und selbst erzeugte Daten. Die App erfasst Belege. Eine automatische metrische Rekonstruktion aus einer Aufnahme ist damit noch nicht nachgewiesen.

## Entwicklung

Im Projektordner `node Mobil/Bauen.cjs` zum Neuerstellen und `node Mobil/Pruefen.cjs` zur lokalen Prüfung ausführen. Für Edge zusätzlich `--edge` verwenden. Der Browserlauf erzeugt ausschließlich Testdaten in einem separaten Profil. Die eigentliche Aufmaßdatei benötigt keine Entwicklungswerkzeuge.
