# Aufmaß mit dem Telefon oder Tablet

[Aufmaß öffnen](Aufmass.html) · [Herkunft](Herkunft.md) · [Dateiformat](Format.md)

## Für den ersten Rundgang

1. **Projekt anlegen** und einen Namen eingeben. Die Außenansichten sind der erste Aufnahmeort. Mit dem Plus neben dem Namen legst du weitere Orte an. Lege für Innenräume zuerst das Geschoss an und ordne ihm die Räume zu. Ein Übergang verbindet zwei unterschiedliche Orte.
2. **Nord, Ost, Süd, West, Oben oder Unten** bezeichnet die zu belegende Seite am Ort. Bei einer Fassade ist damit die Gebäudeseite gemeint. Das Schema stellt keinen maßhaltigen Grundriss dar. Die Zahl gibt an, an wie vielen Seiten mindestens eine Datei liegt.
3. Über **Kamera** fotografieren oder einen Clip ohne Ton aufzeichnen. Die optionale Bewegungsaufzeichnung erfasst die im Browser verfügbaren Sensorwerte mit Zeitstempeln. **Systemkamera** und **Dateien** bleiben bei gesperrtem Livebild verfügbar, soweit der Browser die Dateiauswahl unterstützt. Die Systemkamera kann Standort und Ton aufnehmen.
4. Eine Aufnahme mit wenig sichtbarer Kontur kontrollieren und bei Bedarf aus einer zweiten Position aufnehmen. Bei Unterbrechungen den gespeicherten Abschnitt über **Wiederherstellen** als Beleg sichern und abspielen. Die letzten Bilder können fehlen. Ein defekter Clip kann unlesbar sein. Laufende Videos vor dem Wechsel der App beenden.
5. **Maß erfassen** verbindet zwei benannte Punkte, Länge und Messunsicherheit in Millimetern mit einem Beleg. Für die spätere Prüfung eine unabhängige Strecke wählen. Eine Strecke darf nie gleichzeitig Maßstab und Kontrollmaß sein. Jedes kritische Fertigungsmaß muss vor Ort geprüft werden.
6. Unter **Belege** Einträge suchen und korrigieren. Ist eine Aufnahme einem Maß zugeordnet, ist ihr Ortswechsel gesperrt. Löse den Bezug am Maß zuerst. Der Ort einer noch unverknüpften Aufnahme lässt sich direkt ändern.
7. Unter **Übergabe** eine verschlüsselte Kopie mit einer langen, nur für diese Datei verwendeten Passphrase erstellen. **Gespeicherte Datei prüfen** wählen und die heruntergeladene Datei öffnen. Der Assistent vergleicht alle verschlüsselten Bytes mit dem letzten Export. Bei direkter Dateiablage liest er die Datei nach dem Speichern selbst zurück, sofern der Browser das erlaubt. Auch nach einem Neustart bleibt der Vergleich im gleichen Browser möglich. Vor dem Löschen von Daten die Sicherung zusätzlich testweise öffnen. Bei gleicher Projektkennung entsteht beim Wiederherstellen eine eigene Kopie.

Übertrage die geprüfte `.kaufnahme` per Kabel oder als lokale Datei. Unterstützt das Gerät dieses Format, öffnet **Verschlüsselte Kopie teilen** nach dem Abgleich die Systemauswahl. Wähle dort selbst das Ziel und kontrolliere die Datei am Zielgerät. Eine Bestätigung des Abgleichs bezieht sich nur auf die lokale Kopie. Die Passphrase getrennt aufbewahren. Nach einer Änderung des Projekts eine neue Sicherung erstellen.

## Offene Stellen prüfen

**Bildfolge prüfen** wertet die Fotos des Ortes und bis zu 60 Zeitpunkte je lesbarem Clip lokal aus. Die Eckzeichen zeigen einen offenen Anschluss (?) oder ähnliche Kanten in den beiden Blickrichtungen (~). Das Verfahren vergleicht kontrastreiche Bildausschnitte. Bei Bewegung, Drehung oder wiederholten Mustern kann es sich irren. Den Anschluss aus versetzten Positionen über die Ecke hinweg fotografieren. Die Orientierungssensoren ersetzen keine Einpassung.

Bis zu 20 Änderungen lassen sich während der Sitzung unter Aufnahme zurücknehmen und wiederholen. Jede Rücknahme erzeugt einen neuen gespeicherten Stand. Beim erneuten Öffnen bleibt der letzte Stand erhalten. Änderungen von einem anderen Fenster erfordern erneutes Öffnen.

In SURVEY unter **Aufnahmen → Mobiles Aufmaß** die Datei prüfen. Ein lokales Depot wählen und den passenden Ort als Messlauf vorbereiten. Der Browser speichert das Projekt unabhängig vom Desktop. Nach einer Nachmessung erneut eine verschlüsselte Kopie übertragen.

## Kamera und Nachmessungen

Solange die Kamera- oder Sensorfreigabe aussteht, kannst du **Abbrechen** wählen. Nach 45 Sekunden endet das Warten in der Anwendung automatisch. Eine später eintreffende Kamerafreigabe startet keine Aufnahme. Der Browser kann weiterhin seinen eigenen Dialog zeigen. Schließe ihn und nutze bei Bedarf den Dateieingang.

Über die Sprachschaltfläche wechselst du zwischen Deutsch, Italienisch und Englisch. Die Karte kennzeichnet fehlende Richtungen mit einem Strich, offene Ecken mit einem Fragezeichen. Ein Ausrufezeichen fordert einen zweiten Blickwinkel an. Eine Tilde zeigt eine Ähnlichkeit im Bildvergleich. Auch ein ähnlicher Hintergrund kann diesen Hinweis auslösen. In der laufenden Kamera gibt es Hinweise zu Bildschärfe und Bewegung. Lass bei einem Wechsel der Blickrichtung einen Teil der vorigen Wand im Bild. Prüfe danach die gespeicherte Bildfolge. Kameraposition und Maße sind dabei noch offen.

Für eine verdeckte Brüstung gehst du so vor.

1. Öffne in SURVEY die aktuelle mobile Aufnahme und wähle den Ort. Wähle das Fenster im gespeicherten PLAN-Modell, im räumlichen Aufmaß oder im Messbuch deiner Zeichnung. Speichere unter **Brüstung vor Ort nachmessen** oder **Brüstung nachmessen** den Auftrag. Übertrage die kleine Datei `survey.retake.json` vertraulich zum Gerät. Hebe sie auf.
2. Wähle im unveränderten Aufnahmeprojekt **Nachmessauftrag oder Liste öffnen**. Vergleiche Fensterkennung, Ort, Stand und den kurzen Auftragscode mit SURVEY. Bei einer eindeutigen Fensterreihe zeigt das Schema die Position ab Wandanfang A und ab Wandende B. Die Reihenfolge folgt dem Modell. Vergleiche die Wandrichtung vor Ort. Bei unklarer Zuordnung kläre zuerst das Ziel am Rechner.
3. Wenn der Auftrag einen Standpunkt nennt, gilt er aus deiner Sicht vor dem Fenster. Bei **Von links** nach links versetzen und die Brüstung zusammen mit dem Fertigfußboden fotografieren. Die Anzeige im Livebild bleibt eine Orientierungshilfe. Miss ab Fertigfußboden bis zur Unterkante der Öffnung. Wiederhole die Messung unabhängig. Trage für beide Messungen die Unsicherheit und jeweils einen eigenen Beleg ein. Du kannst einen Auftrag einklappen und wieder öffnen. Die Auftragsanzeige liegt lokal im Browser.
4. Übertrage die neue verschlüsselte `.kaufnahme` zurück. Die Differenz auf dem Telefon hilft dir, Abweichungen sofort nachzugehen. In SURVEY prüfst du beide Beobachtungen, die Toleranz und die [Zuordnung zum Fenster](../docs/Bestandsaufnahme.md#verdeckte-fensterbrüstung).

## Eine Nachmessliste mitnehmen

Wähle **Nachmessauftrag oder Liste öffnen** und öffne `survey.fieldlist.json` aus SURVEY. Prüfe Geschoss, Aufnahmestand und Ortsliste. Mit **Liste öffnen** speicherst du die Hinweise getrennt von deinen Messdaten. Tippe auf einen Ort, um dorthin zu wechseln. Bei einem Hinweis zu einer fehlenden Seite oder Ecke führt dich die Richtungstaste direkt zur Aufnahme. Weitere Hinweise erreichst du seitenweise. Die Liste verwendet die eingestellte Sprache des Assistenten, Kennungen und deine Dateinamen bleiben unverändert.

Nach neuen Aufnahmen erinnert dich die Liste an den früheren Stand. Ob der Nachweis reicht, prüfst du in SURVEY am Rechner. Über **Liste schließen** entfernst du nur diese Hinweise vom Gerät. Die Liste gehört nicht zur verschlüsselten Sicherung. Ein gezielter Auftrag für ein einzelnes Fenster kann gleichzeitig geöffnet bleiben.

## Betrieb und Grenzen

Die App läuft lokal aus einer eigenständigen Datei. Nur die Datei [Aufmass.html](Aufmass.html) ist für den Einstieg nötig. Die App hat keinen Server, keinen Kontozwang und keinen Upload. Aufnahmen und Belege liegen **unverschlüsselt im lokalen Browserspeicher**. Die Übertragungsdatei mit der Endung `.kaufnahme` ist verschlüsselt. Bewahre das Kennwort separat auf. Das SURVEY-Projektdepot enthält nach der Übernahme die lesbaren Originale. Es gehört mit der Projektdatei in einen geschützten lokalen Ordner.

Öffne die Datei wieder über denselben Pfad, im selben Browser und Profil. Eine Dateivorschau, ein privates Fenster oder ein Browser ohne Zugriff auf IndexedDB und WebCrypto kann die Erfassung verhindern. Die Verfügbarkeit von Kamera, Sensoren, Dateiauswahl und Wiedergabe hängt vom Gerät ab. Soweit ein lokaler Browser die direkte Dateiausgabe erlaubt, kann die App die Sicherung blockweise dorthin schreiben. Die normale Browserausgabe ist je Sicherung auf 512 MiB begrenzt. Die Größe des Browserspeichers kann geringer sein.

Auf einem echten Android-Gerät und iPhone steht die Prüfung noch aus. Die Tests am PC verwenden simulierte Kameras und selbst erzeugte Daten. Die App erfasst Belege. Eine automatische metrische Rekonstruktion aus einer Aufnahme ist damit noch nicht nachgewiesen.

## Belege vor Ort prüfen

Bei einem offenen Fensterauftrag steht das Ziel direkt im Sucher. Die Markierung in der Mitte weist auf zu dunkle oder zu helle Bildbereiche hin. Wenn die Bildränder nahezu unverändert bleiben und Strukturen im Zentrum verschwinden, erscheint ein Hinweis auf eine mögliche Verdeckung. Das kann auch an Licht oder Fokus liegen. Nimm die Kante aus einer versetzten Position auf. Eine einzelne Ansicht kann keine freie Sicht belegen. Für den Bildanschluss bleibst du so nah am vorherigen Standpunkt, dass deutliche gemeinsame Kanten erhalten bleiben.

Die Aufnahmehilfe prüft kleine Graustufenbilder lokal im Arbeitsspeicher. Wenn der Browser die Originale in IndexedDB nur als Binärblöcke annimmt, legt die Anwendung die Dateien blockweise ab. Der Projektstand ändert sich erst nach der Prüfung aller Blöcke und der aktuellen Revision. Das Sicherungsformat bleibt gleich. Sichere das Projekt regelmäßig als verschlüsselte Datei. Bei einem privaten Browserfenster kann der lokale Speicher beim Schließen verloren gehen.

## Entwicklung

Im Projektordner erzeugt `node Mobil/Bauen.cjs` die Offline-Datei. Für die Browserprüfung installierst du einmalig die Testabhängigkeiten mit `npm ci --prefix Mobil --ignore-scripts`. Mit lokalem Edge unter Windows genügt dann `node Mobil/Pruefen.cjs --edge`. Für Chromium kannst du in `Mobil` mit `npx playwright install chromium` den Testbrowser einrichten und aus dem Projektordner `node Mobil/Pruefen.cjs` starten. `SURVEY_TESTDIR` legt das Ausgabeziel fest. Der Browserlauf verwendet ein eigenes Profil, synthetische Daten und eine simulierte Kamera. Die eigentliche Aufmaßdatei benötigt keine Entwicklungswerkzeuge.

Für die WebKit-Probe in `Mobil` mit `npx playwright install webkit` den Testbrowser einrichten und aus dem Projektordner `node Mobil/Pruefen.cjs --webkit --ohne-kamera` ausführen. Die Probe sperrt HTTP und HTTPS. Sie öffnet die lokale Datei, bearbeitet Aufträge, prüft die Sicherung über mehrere Blöcke und einen Versionskonflikt. Ein Lauf mit der Browser-Engine ersetzt keine Prüfung auf dem Telefon.

Im manuellen GitHub-Prüflauf umfasst die Auswahl **mobil** zwei weitere Proben. Ein Android-Emulator und ein iOS-Simulator öffnen die unveränderte HTML-Datei jeweils in einer eigenen temporären WebView. Die [Bedienprobe](../Werkzeuge/Mobilprobe/Bedienung.js) legt auf dem jeweiligen System ein synthetisches Projekt an, liest ein selbst erzeugtes Bild ein, erfasst ein Maß und prüft Rücknahme und Wiederholen. Nach dem Beenden und erneuten Starten der Test-App vergleicht sie die gespeicherte Revision, verschlüsselt eine Kopie und öffnet sie wieder. Dateiauswahl und Download werden im Test ersetzt. Die Probe belegt weder das Öffnen über die Dateiverwaltung des Telefons noch Kamera, Sensoren oder das Verhalten von Safari und Chrome auf echter Hardware. Die temporären Apps sind keine Installationspakete für Benutzer.
