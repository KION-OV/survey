# Vom Aufnahmeordner zur bearbeitbaren Zeichnung

SURVEY startet mit einem eigenen Aufmaß. Eine **Studie** ist ein bearbeitbarer Vorschlag. Das [räumliche Aufmaß](Aufmass.md) bleibt der Weg für registrierte Messläufe, unabhängige Kontrollen, IFC und die Rückgabe zu einem bestehenden PLAN-Auftrag.

## Erste Zeichnung

1. Öffne **Datei → Neues Aufmaß**. Unter **Eigenschaften** kannst du Projekt, Adresse, Geschosse und Höhen selbst eintragen. Im Grundriss wählst du mit V ein Bauteil. W setzt Wände, T Türen, F Fenster und M misst Strecken. Pos1 passt das Modell ein. Die rechte Maustaste am Bauteil übernimmt den Bezug für Astra.
2. Ziehe JPEG, PNG oder Videos auf die Zeichenfläche oder wähle unter **Agent** die Anhänge. Bei einem Video kannst du Anfang, Ende und Bildzahl bestimmen. Die Anwendung sucht über den gewählten Zeitraum scharfe Einzelbilder. Sie sendet keine Tonspur. Pro Auftrag sind insgesamt bis zu 48 Quellbilder möglich. Halte unabhängige Varianten in eigenen Aufmaßen.
3. Beschreibe dein Ziel. Beispielsweise „Zeichne die Ebenen der Grundrisse übereinander. Prüfe die Treppe anhand des Schnitts und markiere fehlende Maße.“ Unter **Bezug** siehst du die Auswahl. **Alles** bezieht den Auftrag auf das gesamte Modell. Erst **Senden** startet die Auswertung.
4. Mit **3D prüfen** erhält Astra bei einem vorhandenen Modell zusätzlich drei aus der Zeichnung berechnete Ansichten. Bei versetzten Gebäudeteilen kommen zwei frontale Ansichten ohne Geländeschnitt hinzu. Bei weiteren Außenumrissen erhält Astra auch beide Seitenansichten. Bei registrierten Originalen zeichnet SURVEY die Modellkanten auf bis zu sechs Kontrollkopien der im Auftrag enthaltenen Bilder. Tür- und Fensterkanten sind pink, Wände türkis und Treppenläufe violett. Orange zeigt die Abweichung von Kontrollpunkten. Die Originale bleiben unverändert. Eine einzelne Projektion belegt nur die gewählte Ebene. Bei der ersten Rekonstruktion aus Anhängen kann nach dem ersten Vorschlag eine zweite Prüfung folgen. Die Voransicht bleibt vom gespeicherten Stand getrennt. Du kannst abbrechen, einzelne Änderungen aufsuchen, einen Folgeauftrag stellen, den Entwurf übernehmen oder verwerfen.
5. Mit **Strg+S** als `.survey.json` speichern. Beim nächsten Speichern prüft SURVEY die vorhandene Datei. Bei einer zwischenzeitlichen Änderung bleibt nur das Speichern als Kopie möglich. Vorherige Stände liegen neben dem Projekt unter `SURVEY-Verlauf`. Strg+Z und Strg+Y bearbeiten den lokalen Verlauf der Sitzung.
6. Zum Weiterarbeiten das Aufmaß mit **Strg+O** öffnen. **3D-Prüfung vorbereiten** sucht die früheren Originale anhand ihrer Prüfsummen und füllt den Auftrag vor. Du kannst die Auswahl ändern. Für ein neues Projekt beginnt ein eigenes Gespräch.

### Quellen wiederfinden

Für eine weitere Sichtung desselben Videos wähle **Ergänzende Videobilder suchen**. SURVEY prüft den Dateiinhalt vor und nach der Auswahl. Die bereits verwendeten Zeiten dienen als Ausschlussliste. Das Programm bevorzugt scharfe Bilder in den Lücken und behält die bisherigen Bildnummern bei. In einem kurzen oder weitgehend ausgewerteten Abschnitt können weniger Bilder übrig bleiben. Die Kontrolle findet pro Auftrag mit den tatsächlich angehängten Bildern statt.

Mit **Originale wieder anhängen** und **Bildnummern** kannst du bestimmte Belege einer früheren Prüfung noch einmal verwenden. Gib beispielsweise `3, 5–9` ein. Die Nummern entsprechen den Bildern unter **Original** und können aus unterschiedlichen Sichtungen desselben Films stammen. SURVEY prüft den Dateiinhalt und ruft die gespeicherten Zeitpunkte ab. Sind sie nicht mehr lesbar, bleibt die Prüfung offen. In diesem Modus entfallen die Suche nach neuen Zeitpunkten und die Eingrenzung nach Sekunden. Leere das Feld, um wieder eine neue Auswahl zu treffen.

Das Aufmaß enthält Dateinamen, SHA-256-Prüfsummen und bei Videos Zeitpunkte. Die Originaldateien bleiben separat. Für einen transportablen Stand neben der Projektdatei den Unterordner `Belege` mit unveränderten Dateinamen und Inhalten anlegen. Über **Original** lässt sich auch ein anderer Ordner wählen.

Für ein fotografiertes Blatt mindestens vier gut verteilte Passpunkte setzen. Die Entzerrung bezieht sich auf die eine Ebene des Blattes oder der Fassade. Weitere, gesondert markierte Kontrollpunkte dienen ausschließlich der Kontrolle. Die Abweichung im Bildvergleich bewertet die Übereinstimmung mit der Darstellung. Für die Abnahme sind unabhängige Feldmaße nötig. Bei starker Perspektive, Verdeckung oder nicht planaren Flächen andere Ansichten ergänzen.

## ChatGPT und Internet

Der Agent rechts verwendet die installierte Codex CLI mit **ChatGPT-Anmeldung** und `gpt-6.3-astra` mit `high`. Im Modellmenü kannst du den Login prüfen und die Anmeldung starten. Erforderlich sind die CLI, ein für das Modell freigeschaltetes Konto und eine Verbindung zu OpenAI. Die App sucht die native Codex-Datei im üblichen npm-Verzeichnis unter Windows und im Suchpfad. `SURVEY_CODEX_EXE` kann direkt auf die ausführbare Datei zeigen. Keine Zugangsdaten in Aufträge oder Entwürfe schreiben.

**Senden** übermittelt den Auftrag, Modell, Gesprächskontext, ausgewählte Originalbilder bzw. Videoframes und gegebenenfalls Renderings über das eigene Konto an OpenAI. Prüfe deine Berechtigung vor dem Senden. Das Abschalten von **Internet** deaktiviert Websuche und neue Kartenabfragen. Der ChatGPT-Aufruf selbst benötigt weiterhin das Netz. Rein manuelles Zeichnen, die Anzeige bereits gespeicherter Karten und die Dateiprüfung funktionieren offline. Die lokale Modellanbindung in **Aufnahmen** bleibt separat.

Für Video und die Höhenraster braucht SURVEY eine lokale Python-Umgebung mit NumPy, OpenCV und Pillow. Setze bei Bedarf `SURVEY_PYTHON` auf deren Python-Programm. Die [Einrichtung für Punktwolken](Aufmass.md) nennt die zusätzlichen Bibliotheken für das räumliche Aufmaß.

## Adresse, Umriss und Dach

- Wähle **Lage**. Gib Straße, vollständige Hausnummer und Gemeinde ein. Auch „Gemeinde, Straße Hausnummer“ ist möglich. **Adresse übernehmen** speichert sie im Arbeitsstand. **Karten und Höhen → Karten abrufen · ohne ChatGPT** fragt ausschließlich öffentliche Geodienste ab. Vor der Übernahme ist der neue Stand eine Vorschau.
- Die direkte amtliche Abfrage deckt Südtirol ab. Sie gleicht die [Hausnummern](https://data.civis.bz.it/de/dataset/numeri-civici) ab, lädt über die [Geodienste des Landes](https://natur-raum.provinz.bz.it/de/geodienste-nutzen) Gebäudeumrisse, Gelände und [Oberflächenraster](https://data.civis.bz.it/it/dataset/modello-digitale-della-superficie-dsm-05m). Der Adressdienst erhält Gemeinde, Hausnummer und Straßensuche. Raster- und Kartendienste erhalten den relevanten Ortsausschnitt. Zur unabhängigen Ansicht dienen Daten von [© OpenStreetMap-Mitwirkenden](https://www.openstreetmap.org/copyright) über Overpass oder [OpenFreeMap](https://openfreemap.org/) und [© OpenMapTiles](https://www.openmaptiles.org/). Kachelobjekte können vereinfacht sein. Außerhalb der amtlichen Abdeckung bleibt die Adresse nutzbar. Die Websuche hängt von der Sitzung und den öffentlich auffindbaren Quellen ab.
- Prüfe den Gebäudeumriss ausdrücklich. Die Hausnummer kann vor dem Eingang liegen. In der Karte ist X nach Osten und Y nach Süden positiv. Der Ursprung liegt am Hausnummernpunkt. Meterprojekte behalten Faktor 1. Bei relativen Modellen betrifft der Faktor nur die Anzeige. Die Karte gibt keinen metrischen Export frei.
- **Teil einpassen** verschiebt und dreht die gewählten Ecken aller Ebenen gemeinsam. Nutze tatsächlich identifizierbare Eckpaare und markiere zusätzliche Kontrollpaare separat. Nur Passpaare bestimmen die starre Transformation. Anschlusswände an der Auswahlgrenze können ihre Länge ändern. Vor der Übernahme prüft SURVEY die Geometrie und die geschützten Bezüge.
- **Oberflächenhöhen** zeigt die Differenz zwischen Oberfläche und Gelände. **Dachvergleich** benötigt getrennte Gelände- und Oberflächenwerte und ein zugeordnetes metrisches Modell. Bei älteren Ständen zuerst die Karten aktualisieren. Im Gebäudeinneren wird im Abstand von drei Metern der Median aus mindestens fünf gültigen Zellen eines 3 × 3-Felds mit der obersten modellierten Dachfläche verglichen. Berücksichtigt werden native Dachflächen sowie sichtbare, als Dach markierte Platten und Flächen. Ohne belegte Höhenkote wird für den reinen Formvergleich der Median von Oberfläche minus Modell abgezogen. Die absolute Höhe bleibt offen. Ein positiver Restwert bedeutet, dass das Raster höher liegt. Bewuchs, Schornsteine, nicht deckungsgleiche Grundrisse und verschiedene Aufnahmedaten beeinflussen das Ergebnis.
- In **Dachvergleich → Neigung der einzelnen Dachflächen** passt SURVEY pro Fläche eine Ebene an die zugehörigen Originalzellen an. Ein räumlich verteiltes Fünftel bleibt als Kontrolle aus der Anpassung heraus. Es braucht mindestens 24 verteilte Anpassungszellen und sechs Kontrollzellen. Die robuste Gewichtung dämpft einzelne Ausreißer. Die Steigungen in Prozent, der örtliche Höhenversatz und die Abweichungen zur Ebene helfen, mögliche Fehler bei First und Traufe zu unterscheiden. Die Kontrollen stammen aus demselben Raster. Sie ersetzen keine zweite unabhängige Vermessung.
- **Gelände in 3D** verbindet das Modell für die Anzeige mit dem digitalen Geländemodell und den amtlichen Umrissen. Bei fehlender Höhenkote wird der Dachmedian nur als Sichtbezug verwendet. **Oberfläche in 3D** zeigt das digitale Oberflächenmodell ohne gezeichnete Bauteile. Grün bis Blau zeigt die Höhe über Grund, einschließlich Bewuchs. Zwischen den Ansichten kann man bei gleicher Blickrichtung wechseln. Die Höhen unter der Maus beziehen sich auf die Zellmitten des angezeigten Dreiecks. Das Relief verwendet im Abstand von etwa einem Meter ausgewählte Zellen. Zwischen den Zellen dargestellte Dreiecke können an abrupten Kanten steil verlaufen. Bei fehlenden Werten bleiben Lücken. Die Ansicht überträgt keine Höhendaten in GLB oder PLAN. Das [0,5-m-Raster aus Solar Tirol](https://natur-raum.provinz.bz.it/de/solar-tirol) beruht auf der Befliegung vom November 2013. Das Abrufdatum ist getrennt angegeben.
- Für einen absoluten Bezug unter **Höhenbezug des Modells** die Kote eines bekannten Punkts in beiden Systemen und den Beleg eingeben. Nur die Differenz dieser beiden Koten geht in den Vergleich ein. Die Modellgeometrie bleibt unverändert. Ein Agentenwerkzeug darf diesen Bezug nicht setzen.

## Höhen versetzter Gebäudeteile

Im **Aufriss** unter **Höhen** siehst du die Oberkanten der Fußböden in der Zeichnung. Ziehen dreht das Haus um die senkrechte Achse. Über **Blickrichtung** kannst du eine Front wählen oder die Ansicht an der ausgewählten Wand ausrichten. Ein Doppelklick zeigt Fußpunkt und bei einer Öffnung Unterkante und Sturz. Der Aufriss zeigt auch den im Gelände verdeckten Sockel. Die Beschriftung verwendet den Höhenursprung des Modells. Unter **Blickrichtung** kannst du einzelne Flügel freistellen und aus vier Richtungen betrachten. In den Projekteigenschaften lässt sich der Hauptteil benennen.

1. Öffne **Höhen → Höhenversatz** oder die **Eigenschaften** des Projekts. Wähle **Gebäudeteil versetzen**. Gib dem Bereich einen eindeutigen Namen und beschreibe den Beleg für die Richtung.
2. Wähle zwei bekannte Fußbodenhöhen, zuerst die untere, dann die obere. **−½** oder **+½** bindet den Teil an den halben Abstand dieser Ebenen. Ändert sich eine Bezugshöhe, rechnet SURVEY neu. Für gemessene Höhendifferenzen kannst du die Bindung abschalten und die Differenz direkt eingeben. Ein halber Geschossabstand aus einem geschätzten Raster bleibt eine Annahme.
3. Wähle je Ebene die ganze Platte oder zwei Ecken ihres Umrisses. Die Teilfläche folgt der Reihenfolge der Ecken von der ersten bis zur zweiten Ecke, gegebenenfalls über die Ecke 0. Für einen abgewinkelten Rückweg kannst du weitere Punkte eingeben. Die beiden Ringe müssen geschlossen und überschneidungsfrei sein. Die Wandachsen innerhalb des gewählten Teils kannst du automatisch bestimmen lassen oder einzeln auswählen. Öffnungen bleiben an ihrer Wand.
4. Ordne zugehörige Dachflächen, Balkone, Treppen, Geländer und weitere Details zu. Bei wiederholten Details kannst du einzelne Exemplare wählen. Eine native Treppe in dieser Gruppe setzt voraus, dass Antritt und Austritt zum selben Teil gehören. Weise nur vollständig mitbewegte, lokal registrierte Fassaden dem Teil zu. Die Pass- und Kontrollpunkte bleiben unverändert in ihrem örtlichen Bezug. Vom gemeinsamen Datum eingemessene Punkte bleiben außerhalb der Gruppe.
5. **Vorschau prüfen** zeigt den neuen Aufriss. Übernimm die Höhe oder brich ab. Die Komponenten behalten ihre Ausgangskoordinaten. Mit **Versatz bearbeiten** kannst du die Zuordnung ändern oder lösen. Strg+Z nimmt die Übernahme als Ganzes zurück.

Bei vorhandenen Dachflächen und einem geeigneten Raster vergleicht **Richtung am Dach prüfen** drei Fälle. SURVEY berechnet die Abweichung ohne Versatz, im gewählten Zustand und mit umgekehrten Vorzeichen. Sind mehrere Bereiche versetzt, dreht die Gegenprobe alle Richtungen gemeinsam um. Ohne vermessenen Höhenbezug verwendet jede Variante ihren eigenen Medianabzug. Ein kleinerer quadratischer Mittelwert der Restabweichungen (RMS) beschreibt die Dachform. Als Beleg für die tatsächlichen Fußbodenhöhen brauchst du Sicht- oder Messbezüge an den Übergängen. Berücksichtige das Aufnahmedatum des Rasters.

Unter **Lage** ist der gewählte Adresspunkt rot. Bei einem aktuellen Abruf zeichnet SURVEY zusätzlich weitere amtliche Punkte derselben Straße und Stammnummer mit eigenen Zusätzen im Umkreis von 75 m. Ein Buchstabe in der Hausnummer legt keine Trennlinie im Gebäude fest.

## Angrenzende Flügel und gemeinsame Kanten

Häufig liegt ein baulich verbundener Flügel in einem weiteren amtlichen Umriss. Der Adressdienst liefert mögliche Zuordnungen. Entscheide anhand der Aufnahmen, ob der Flügel dazugehört. Beim erneuten Abruf prüft SURVEY die bisherigen Umrisse. Hat sich ein Bezug geändert, muss die Lage neu geprüft werden.

1. Ordne in **Lage** zuerst das Hauptgebäude zu. Öffne unter **Höhenversatz** den Punkt **Weiteren Umriss anbauen**. Wähle die Nummer aus der Karte und die zugehörigen Ebenen. Gib dem Flügel einen Namen und den Wänden ein eigenes Kürzel.
2. Prüfe den unabhängigen Plattenring, die Wandachsen und die Lage der Ecken. Unter **Plattenkontur und Wandachsen** kannst du Koordinaten korrigieren und eine Kante teilen. Für die Orientierung lassen sich die Ecken des Bestands einblenden. Bei gleicher Höhenlage trägst du als direkten Versatz 0 ein.
3. Wo bereits eine Wand existiert, wähle die gemeinsame Kante aus. SURVEY prüft die ganze Kantenlänge einschließlich Teilstücken. Die Platten dürfen sich berühren. Überschneidungen innerhalb einer Ebene, doppelte Wände und unvollständig belegte Fugen verhindern die Übernahme. Prüfe am Anschluss auch die freien Randflächen oberhalb und unterhalb der gemeinsamen Wand.
4. Übernimm die Vorschau und bearbeite Öffnungen, Dach und Anschlüsse in den Bauteileigenschaften oder mit Astra. Ein neu angelegter Flügel hat zunächst die Wandhöhe der jeweiligen Ebene. Unbekannte Wanddicken bleiben offen. Nach der Übernahme sind Platten und Wandachsen getrennt editierbar. Der Umriss bleibt bei einem nachträglichen Versatz von 0 erhalten.

Der **Dachvergleich** unterscheidet den Hauptumriss und die angeschlossenen Umrisse. Bei einem neuen Abruf werden auch für Gebäude mit weiteren zugehörigen Adresspunkten nach Verfügbarkeit Rasterstellen im selben Bezug gespeichert. Jede Rasterstelle zählt höchstens einmal. Unter **Richtung am Dach prüfen** findest du zusätzlich zum Gesamtvergleich die Gegenprobe für jeden Flügel. Der gemeinsame Bezug bleibt bei allen Varianten konstant. Er stammt aus einem von Hand eingetragenen Höhenbezug oder aus mindestens drei unveränderten Dachpunkten des Hauptteils. Überdeckte Stellen, an denen bei der Gegenprobe ein anderer Dachteil oben liegt, bleiben bei der Einzelprüfung außen vor. Weniger als drei passende Stellen auf einem Flügel erlauben keine Einzelwertung.

### Wandanschlüsse über Geschossgrenzen

Bei versetzten Teilen prüft SURVEY die tatsächlichen Fußpunkte und die eingegebenen Wandhöhen auch über Geschossgrenzen. Unter **Eigenschaften → Wandanschlüsse** erscheinen Überdeckungen auf derselben Achse. **Im Schnitt prüfen** zeigt den ursprünglichen Bereich und die mögliche Korrektur nebeneinander. Die gestrichelte Höhe ist die Eingabehöhe vor einer Verlängerung ans Dach. Die Prüfung umfasst Wände mit bekannten Fußpunkten und Höhen. Sie erkennt weder parallel versetzte Wandoberflächen noch Kollisionen, die sich erst aus einem geneigten Dach ergeben.

Decken sich beide Achsen über die ganze Länge, auch in umgekehrter Richtung, und sind beide Wände frei von Öffnungen, kannst du die untere Wand am Fuß der oberen enden lassen. Hinterlege einen Beleg oder kennzeichne die Annahme. **Kopf an oberen Fuß binden** berechnet den Abschluss neu, sobald sich die Bezugshöhen ändern. Eine optische Dachverlängerung der unteren Wand ruht während der Bindung. **Bindung lösen** stellt die ursprüngliche Höhe und die Dachzuordnung wieder her. Fixierte Wände bleiben geschützt. Bei nur teilweise gemeinsamen Kanten oder Öffnungen die betreffende Geometrie im Aufmaß klären.

Beide Kennungen bleiben im Modell. Prüfbericht und GLB unterscheiden Eingabehöhe und wirksame Höhe. Im Prüfbericht bezieht sich `wandanschluesse[].ueberdeckung` auf die ursprünglichen Nennhöhen. Ein gesetzter `beleg` kennzeichnet die aktive Bindung. Im getrennten PLAN-Entwurf gilt die Höhe am aktuellen Fußpunkt. Die dynamische Bindung bleibt in SURVEY. Eine offene Überlagerung sperrt die Ausgabe der betroffenen Teile.

## Öffnungen einem anderen Geschoss zuordnen

Wähle die Öffnung und öffne **Geschoss oder Zwischenpodest**. Bei gleicher Wandachse im selben Gebäudeteil kann die Öffnung mit ihrer Kennung die Ebene wechseln. Auch eine gegenläufige Achse ist möglich. Abstand und Anschlag werden umgerechnet. Gib die Brüstung oder Schwelle ab der neuen Fußbodenhöhe ein, prüfe die wirksame Unterkante und dokumentiere die Begründung.

Wenn ein Feld doppelt eingezeichnet wurde, kannst du den falschen Ansatz mit der tatsächlich vorhandenen Öffnung zusammenfassen. Die Felder müssen horizontal überlappen und denselben Typ haben. Die tatsächliche Zuordnung ist an den Aufnahmen zu prüfen. Das Ziel bleibt geometrisch erhalten. Die bisherige Kennung, Maße, Quelle und Höhenlage des verworfenen Ansatzes bleiben im Projekt und im Bericht unter **oeffnungszuordnungen** erhalten. Die Kennung kann nicht erneut vergeben werden. Fixierte Wände bleiben geschützt. Astra kann mehrere belegte Zuordnungen und zugehörige Detailkorrekturen gemeinsam vorschlagen. Bei einer Kollision bleibt der Ausgangsstand erhalten. Astra kann außerdem an einer bereits erfassten Wand neu belegte Öffnungen ergänzen. Für jeden Vorschlag werden die freie Kennung, die Lage auf der Wand, der Bildbeleg, die Fixierung und vorhandene Ausschnitte geprüft.

### Dasselbe Motiv an zwei Wänden

Wird ein Eingang in zwei Ansichten an verschiedenen Wänden vermutet, prüfe zuerst die Lage an der Ecke, die Höhenfolge und die Sicht auf beide Seiten. Öffne bei der weniger wahrscheinlichen Variante **Eigenschaften → Doppelerfassung zurückstellen**. Wähle die gleichartige Öffnung, die im Entwurf aktiv bleiben soll. Benenne den Bildbeleg, die verbleibende Unsicherheit und bei Bedarf die zugehörigen Darstellungsdetails. Astra kann einen solchen Vorschlag auch für mehrere zusammengehörige Felder mit einer gemeinsamen Begründung vorbereiten.

Die zurückgestellten Öffnungen bleiben Teil des Projekts. Ihre Kennungen bleiben reserviert. Die Zeichnung, die Bauteilzählung, der Vergleich und die Ausgabe enthalten nur die aktiven Varianten. Unter **Eigenschaften → Projekt → Zurückgestellte Öffnungen** kannst du die Alternative mit ihren Details auch nach dem Wiederöffnen zurückholen. Die übrigen Änderungen bleiben dabei erhalten. Vor der Übernahme prüft SURVEY, dass beide Ansätze mitsamt ihren Wandbezügen erhalten werden können. Eine Rückstellung ist keine örtliche Feststellung, dass eine Öffnung fehlt.

### Tür am Zwischenpodest

1. Wähle die Tür unter **Eigenschaften → Geschoss oder Zwischenpodest**. Als Ziel wählst du die Wand, in der die Schwelle liegt. Ist sie bereits richtig, nutze **Anschluss nach oben** an derselben Wand.
2. Unter **Weiter in** wählst du die Wand unmittelbar darüber. Beide Laibungen müssen auch auf dieser Wandachse liegen. Unterschiedliche Wandlängen und eine gegenläufige Achse sind zulässig. Die Wände müssen zum selben Gebäudeteil gehören.
3. Gib die Schwelle ab Fußpunkt der unteren Wand, die gesamte lichte Höhe und den Beleg ein. **Zuordnung prüfen** kontrolliert Sturz und Schwelle gegen die beiden Geschosshöhen, bestehende Ausschnitte und die Fixierungen. Danach kannst du den Vorschlag übernehmen oder ändern. Zum Lösen wähle **Innerhalb der Wand** und trage passende Maße ein.

In der oberen Wand verweist ein Pfeil auf die Öffnung darunter. Die Tür behält ihre Kennung und wird einmal gezählt. Im Aufriss, im 3D-Modell und im GLB bleibt das Feld über den Geschossrand hinweg frei. Der Plattenrand wird nur innerhalb der Laibung für die Darstellung ausgespart. Das ersetzt keine Konstruktion des Deckenausschnitts. Der Prüfbericht nennt die obere Wand unter `weiterIn`. Die neue PLAN-Zeichnung bleibt bei solchen Elementen gesperrt, weil sie nur eine Trägerwand je Öffnung darstellen kann.

Wähle die Tür und dann **Schnitt**. Im Schnitt siehst du beide Wandabschnitte, die Schwelle mit ihrer Höhe relativ zum oberen Fußboden und die Höhe des Sturzes. Bei vertauschter Achsrichtung der oberen Wand erscheinen die Öffnungen in der Stationierung der unteren Wand. `--schnitt --objekt T1` öffnet die Ansicht direkt mit der gewählten Kennung. Mit `--objekt` gelangst du auch in Grundriss, 3D und Höhen zur gewählten Wand oder Öffnung.

### Gelände am Zugang

Bei einer Tür, einem Tor oder einem offenen Durchgang zeigt **Schwelle und Gelände** die Stichproben im Abstand von 1 bis 5 m ab Öffnungsmitte senkrecht zur Wand. Die positive Seite folgt der gedrehten Achsrichtung [−dy, dx]. Jede Seite endet an der ersten Probe im Kartenumriss eines Gebäudes. SURVEY verwendet dieselben Dreiecke wie in der Geländeansicht. Fehlende Rasterecken bleiben offen. Positive Differenzen bedeuten, dass die Schwelle höher liegt als die Geländestelle.

Mit Höhenbezug gilt deine gemeinsame Kote. Ohne Festpunkt liefert die Dachform höchstens eine vorläufige Zuordnung. Fehlt auch die, erscheinen nur Geländehöhen im Bezug des Rasters. Das historische Gelände zeigt weder verlässlich die heutigen Stufen noch die Oberkante des Pflasters. Für die Abnahme sind Antritt, Podest und Bezugsgeschoss gemeinsam zu nivellieren. Unter `gelaendeAnOeffnungen` enthält der Bericht die abgefragten Punkte und den verwendeten Abzug. Astra erhält zur räumlichen Kontrolle nur die erdnahen Profile mit vorläufigem oder festem Bezug.

## Höhen zweier Aufmaße vergleichen

Öffne zwei Projekte im Vergleich und wähle **Höhen**. Mit **Gegenseite** wechselst du zu den rückwärtigen Anschlüssen. Bei gemeinsamer Kartenlage und gleichem Maßstab bleiben die Blickrichtungen gekoppelt. Die Höhen beziehen sich auf den jeweiligen lokalen Nullpunkt. In **Öffnungen** siehst du die Differenz der Unterkanten und der Stürze bezogen auf die jeweilige unversetzte Ebene des gewählten Geschosspaars. Beide Differenzen enthalten den Versatz des Gebäudeteils. Die horizontale Zuordnung bleibt unabhängig von der Höhe. Fehlende Höhen bleiben offen.

Unter **Bezugshöhe** richtest du die Ansichten entweder am jeweiligen Modellnullpunkt oder an zwei gewählten Ebenen aus. Beruhen alle Höhenversätze eines Projekts auf demselben Geschosspaar und tragen die unteren Bezugsebenen in beiden Projekten denselben Namen, legt SURVEY diese Ebenen beim Start übereinander. Prüfe, ob sie baulich übereinstimmen. Die Ausrichtung gilt nur für die Darstellung. Die Höhenangaben, der Öffnungsvergleich und beide Modelle bleiben unverändert.

Für den direkten Start mit zwei Aufmaßen verwende `--hoehen --gegen Weitere.survey.json`. Im einzelnen Aufriss startet `--hoehen --teil "Name des Gebäudeteils" --azimut 90` die Ansicht aus der gewählten Richtung.

## Öffnungstypen und Prüfung

Wähle die Öffnung unter **Eigenschaften** als Fenster, Tür, Tor oder noch offene Zuordnung. Der sichtbare Ausbau kann davon abweichen. Astra kann einen Typ mit Bildbezug korrigieren, wenn die bisherige Art stimmt, kein Anschlag verloren geht und keine Fixierung oder manuelle PLAN-Zuordnung betroffen ist. Der alte Beleg bleibt am Element. Der Vergleich zweier Projekte weist bei unterschiedlichen Typen gesondert aus, ob beide dieselbe Darstellung haben. Im GLB sind Fachtyp, Zugehörigkeit zur Wand, Höhen und der fehlende Dickenwert bei einer rein visuellen Wand hinterlegt.

**In PLAN vereinfacht als Tür zeichnen** ist eine ausdrückliche Auswahl pro Tor. Sie betrifft nur die neue Zeichnung mit symbolischem Anschlag. In SURVEY bleibt das Tor erhalten. Ohne die Auswahl bleibt die Übergabe dieses Teils offen.

## Brüstungen und Teilfelder

Mit **Fenster prüfen** vergleichst du verglaste Öffnungen in 3D. Die Anzeige blendet vorgelagerte Details aus und unterscheidet den jüngsten Sichtbefund, Annahmen, offene Felder und eingetragene Aufmaße. Die Farben gelten nur in der Prüfansicht. Filtere über die Legende oder suche nach Geschoss, Kennung oder Bildnummer. Wähle eine Zeile, um die zugehörige Wand von außen zu sehen, soweit die Geschosskontur die Richtung eindeutig vorgibt. **Wandschnitt** zeigt die örtliche Unterkante und die Lage in der Wand.

Wähle die Öffnung im Grundriss oder in 3D und gehe zu **Eigenschaften → Brüstung und Teilung**. In der Wandansicht siehst du die Öffnung von A nach B. Wenn du eine breite Balkontür in einen Fensterausschnitt und einen Austritt aufteilst, bleiben die Außenlaibungen und die Oberkante zunächst stehen.

1. Mit **+ Feld** halbierst du das letzte Feld in der Vorschau. Gib dann die tatsächlich ermittelte Breite des ersten Felds an. Das letzte Feld übernimmt den Rest. **Spiegeln** tauscht die Reihenfolge.
2. Wähle je Teilfeld Fenster oder verglaste Tür, die Unterkante über dem örtlichen Wandfuß und die Zahl der Scheiben. Eine eigene lichte Höhe ersetzt den gemeinsamen Sturz für dieses Feld. Prüfe bei versetzten Flügeln den in der Wandansicht gezeigten Fußpunkt.
3. Ergänze deine Herleitung oder den Messbeleg. Bei einem Bildbefund kannst du die Bildnummern angeben. Mit **Übernehmen** entstehen getrennte, weiter bearbeitbare Öffnungen. Unter einem Fenster bleibt ein echtes Stück Wand erhalten. Bei einem eingegebenen Türanschlag, einer Fortsetzung ins nächste Geschoss oder einer Fixierung ist die Teilung gesperrt.
4. Über die Kennung kannst du in den Eigenschaften die Teilfelder wechseln und die zugehörigen Originale öffnen. **Öffnungsänderung zurücknehmen** stellt die frühere Öffnung samt Darstellung auch nach dem Wiederöffnen wieder her. Spätere Änderungen, neue Überschneidungen oder eine andere Wandachse können eine Rücknahme verhindern. Diese gezielte Rücknahme betrifft die Öffnung und ihre Darstellungsgruppe. Für gleichzeitig geänderte Rollläden und andere selbstständige Details nutze in derselben Sitzung die Rücknahme des gesamten Arbeitsschritts.

Astra kann die Öffnung mit `umbau.fenster` prüfen oder aufteilen. Bei zugeordneten Fassaden erhält sie für die Kontrolle auch entzerrte Ausschnitte mit und ohne die vorhandene Kontur. Eine Vergrößerung verbessert die Lesbarkeit. Sie liefert keine neuen Messpunkte. Die Entzerrung gilt nur in der Ebene des Bildbezugs. Ein zurückgesetztes Fenster und das Geländer davor können auf verschiedenen Ebenen liegen.

Mit **Bildlupe** wählt Astra in einem zusätzlichen Durchgang bis zu 16 Bildausschnitte. SURVEY prüft die Belegnummern und Grenzen, vergrößert die Bereiche und stellt daneben den Helligkeitskontrast von der ersten bis zur 99. Perzentile dar. Die Ausschnitte stammen ausschließlich aus den für diese Anfrage ausgewählten Originalen. Die zugehörigen Bildnummern, Pixelbereiche, Zielfragen und der Auswahlvorgang stehen bei den Überlagerungen im Prüfbericht. Bei langen Bearbeitungen begrenzt SURVEY ältere allgemeine Notizen im Modellkontext. Die Projektdatei behält alle Einträge.

**Original zur Auswahl ansehen** führt bevorzugt zu den Bildnummern des letzten Einzelbefunds oder einer angeforderten Nachaufnahme. Die Leiste am Original listet die Belege des gewählten Objekts auf. Für ein Bild mit hinterlegten Ausschnitten öffnet **Bildlupe** die Zielfragen nach Lauf und Ausschnitt. Wähle eine Zeile, um den damaligen Bereich im Original zu vergrößern. **Einpassen** zeigt wieder das vollständige Bild. Die Ansicht ändert weder Messpunkte noch Geometrie.

**Sichtbar** bezieht sich auf die erkannte Form. Aus Bildern abgeleitete Maßwerte sind Schätzungen. Bei **Annahme** gehört die Herleitung zum Vorschlag. Bei **offen** bleiben die bisherigen Modellmaße unverändert. **Aufmaß** erfordert einen manuellen Eintrag. Der Prüfbericht enthält für jeden Schritt den Ausgangsstand, die neuen Felder und die Belege. Ein später bearbeitetes Feld bleibt von seinem früheren Befund unterscheidbar. PLAN erhält im Zeichnungsentwurf je Feld eine getrennte Öffnung, wenn die übrigen Bedingungen für die Zeichnung erfüllt sind.

### Verdeckte Wandabschnitte

Bei einer verdeckten Balkonrückwand kann sogar die Zahl der Öffnungen unbekannt sein. In **Fenster prüfen** markiert SURVEY die betroffene Wand weinrot. Der Prüfauftrag legt weder eine Tür noch ein Fenster an. Geänderte Wände sind rot. Die Liste **Wände zur Nachaufnahme** enthält auch fehlende Wandbezüge. Wähle eine Wand in der Liste oder direkt im Modell. Die Eigenschaften zeigen den Bildbefund, die Originale und den für die Klärung benötigten Blick.

Wähle für eine eigene Markierung eine Wand und **Nachaufnahme vormerken**. Beschreibe die Verdeckung und die erforderliche Blickrichtung. Optional kannst du bekannte Bildnummern angeben. Astra kann dafür `umbau.sichtluecken` mit den zugehörigen Originalen vorschlagen. Über **Prüfung mit Astra vorbereiten** wird der Auftrag im Eingabefeld ergänzt. Hänge die passenden Aufnahmen an und prüfe die Auswahl vor dem Senden.

Nach der Modellkorrektur kannst du einen **Vermerk zur Nachaufnahme** mit Beleg eintragen, den Auftrag offen halten oder als geklärt kennzeichnen. Das bleibt eine Entscheidung der bearbeitenden Person. Frühere Vermerke bleiben nach dem Speichern und Wiederöffnen erhalten. Bei einer Änderung von Achse, Geschossbezug, Körpermaßen oder Öffnungsgeometrie verlangt die Zuordnung eine neue Prüfung. Prüfbericht und Schattenbericht führen die Wand gesondert. Ein Bereich ohne modelliertes Fenster wird in der Studie weder als Fensterfläche noch als vollständig verschattetes Fenster gezählt.

### Ausladung der Balkone

Wähle die Anschlusswand und öffne **Balkontiefe**. SURVEY zeigt die bisherige Ausladung bis zur Vorderkante, die beteiligten Wände, die Platten und die erkannten Darstellungsdetails. Ein gemeinsamer Vorschlag betrifft die gesamte angezeigte Reihe.

- Gib die neue Tiefe ab Wandachse ein. Bei **Ab Außenfläche gemessen** ergänze den belegten Abstand zwischen Wandachse und fertiger Außenfläche. Die sichtbare Wandtiefe ist kein Messwert.
- Vergleiche die beiden Tiefen, prüfe die Bauteilliste und trage die Herkunft des Maßes ein. **Balkonreihe anpassen** verschiebt die Vorderkante senkrecht zur Achse. Die Rückkante, Höhen, Breiten und Abstände der vorderen Geländerachsen zum Plattenrand bleiben erhalten. Bei durchgehenden seitlichen Details verschieben sich Zwischenpunkte anteilig.
- Das Werkzeug benötigt rechteckige Platten am Wandfuß, eine eindeutige Außenseite und eine gemeinsame Anschlussachse. Es unterstützt übereinanderliegende Platten und senkrecht wiederholte Details. Es prüft die Lage passender Geländer und seitlicher Elemente innerhalb der Plattenkontur. Benachbarte Aufbauten, Befestigungen, Abstände und mögliche Kollisionen weiterhin am Modell prüfen. Bei abweichenden Konturen oder einzelnen abweichenden Balkonen bleibt die getrennte Eingabe von Kontur und Darstellungsdetails möglich.
- Über **Letzte Tiefenkorrektur zurücknehmen** kannst du den früheren Stand auch nach dem Speichern und Wiederöffnen wiederherstellen. Geänderte Teile und Fixierungen sind geschützt. Astra kann die Korrektur mit `umbau.ausladung` als Bildannahme vorschlagen. Der Prüfbericht enthält den Änderungsverlauf mit früheren Konturen. Der Schattenbericht enthält die zugrunde liegenden Ansätze.

## Sonne und Schatten

Öffne **Sonne und Schatten** in der linken Spalte, in **3D → Darstellung** oder über die Suche. Wähle Datum und Ortszeit. **Im Projekt merken** übernimmt die Einstellungen in das Aufmaß. Speichere es anschließend. Ohne eigene Wahl startet die Ansicht mit einer Vergleichszeit zur Wintersonnenwende. Das ist ein Rechenfall und keine Angabe zum Aufnahmezeitpunkt.

- Die Kartenlage liefert Hausnummer, Ausrichtung und Höhenbezug. Über **Standort und Nordrichtung** kannst du ein metrisches Modell auch ohne Kartendaten untersuchen. Gib Breite und Länge in Grad, geographisch Nord im Uhrzeigersinn ab Blatt-oben und einen Beleg an. Ein leerer UTC-Versatz verwendet MEZ oder MESZ gemäß der seit 1996 üblichen [EU-Zeitumstellung](https://eur-lex.europa.eu/legal-content/DE/TXT/?uri=CELEX%3A32000L0084). Im März entfällt die übersprungene Stunde. Im Oktober kannst du zwischen der ersten und zweiten Stunde wählen. Ein eingegebener UTC-Versatz in Minuten gilt fest für die Studie.
- **Gelände und Nachbarn** nutzt die öffentlichen Gebäudeumrisse und das gespeicherte Raster des Landes Südtirol. Die eigene Hauskontur und die zugeordneten weiteren Flügel werden aus den Schattenkörpern ausgenommen. Ein gesetzter Höhenbezug hat Vorrang. Andernfalls gilt der vorläufige Median des Dachvergleichs. Bei unklarem Höhenbezug bleibt die Umgebung offen. Bei älteren Projektständen mit kleinem Ausschnitt unter **Lage** neu abrufen und die Zuordnung prüfen.
- Der Abruf versucht einen etwa 320 m breiten Ausschnitt, beim feineren Raster etwa 260 m. Bei beschränkter Verfügbarkeit reduziert er den Bereich. Außerhalb des Hausmodells verwendet SURVEY die amtlichen Ringe samt Innenhöfen. Pro Nachbar ermittelt es lokale Mediane des Oberflächenrasters mit Randabzug und interpoliert die Höhe zwischen benachbarten Stützpunkten. Bei knappem Datenumfang ist ersatzweise eine ausdrücklich gekennzeichnete Medianhöhe möglich. Fehlende, unplausible oder zu spärliche Höhen bleiben offen. Unter **Nachbargebäude** kannst du einen Körper mit Beleg ausschließen oder eine eigene horizontale Dachkote im lokalen Modell angeben.
- **Umfeld einpassen** zeigt den ganzen verfügbaren Ausschnitt. **Haus im Fokus** vergrößert die eigene Fassade.
- **Sonnenschutz wie im Modell** vergleicht den modellierten Aufnahmezustand mit eingezogenem Schutz. Bei ausgeschalteter Option fehlen nur die ausdrücklich als beweglich gekennzeichneten Teile in der Sonnenstudie und ihrer 3D-Ausgabe. Feste Kästen, Balkonplatten und unklare Abschirmungen bleiben erhalten. Wähle ein 3D-Detail, aktiviere **Beweglicher Sonnenschutz** und hinterlege Art und Beleg. Die Zuordnung gilt für dieses Detail einschließlich aller Kopien. Astra kann über `umbau.sonnenschutz` eine Zuordnung mit Bildnummern vorschlagen. In der normalen Modellansicht bleiben die Teile unabhängig von der Schattenstudie sichtbar.
- **Nachbarn nur als Schatten zeigen** blendet die Umgebungskörper im Bild aus. Die Wirkung bleibt bestehen. Für die Gegenprobe ohne fremde Schatten deaktiviere **Gelände und Nachbarn**. **Weitere Oberflächen im Nahbereich** berücksichtigt zusätzlich zusammenhängende Erhebungen ab einem Meter über Gelände außerhalb der Umrisse. Ein solches Rasterfeld kann zum Beispiel Bewuchs enthalten. Bestand, Durchlässigkeit und heutige Ausdehnung sind ungeprüft.
- Bei aktivem Internet fragt SURVEY für eine zugeordnete Südtiroler Hausnummer das [PVGIS-Geländeprofil der Europäischen Kommission](https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis/using-pvgis-5/pvgis-5-tools/horizon-profile_en) mit Längen- und Breitengrad ab. Der Berghorizont wird zwischen den verfügbaren Richtungen interpoliert. Er gilt für alle Geschosse gemeinsam. Das rund 90 m auflösende Geländemodell beschreibt keine nahen Einzelgebäude. Ein fehlendes Profil erscheint als Hinweis.

Die Ansicht verwendet die geometrische Sonnenmitte nach der [Näherung der NOAA](https://www.gml.noaa.gov/grad/solcalc/solareqns.PDF). Bei einer zugeordneten UTM-Karte berücksichtigt sie die Meridiankonvergenz und die Drehung des Gebäudes. Beim Drehen der Ansicht bleibt der Sonnenstand fest.

Im Eigenschaftenfeld findest du die Ergebnisse für die einzelnen Öffnungen. Die Prozentangabe beschreibt den direkt besonnten Anteil der Bruttoöffnung im Modell bei klarem Himmel. SURVEY prüft 12 × 12 Strahlen ab Wandachse unabhängig von der Bildauflösung. Rahmen und Pfosten der untersuchten Öffnung sind dabei ausgenommen. Bei uneindeutiger Außenseite oder fehlenden Höhen bleibt die Auswertung offen. Eine Abdeckung durch eigene Geometrie zählt zuerst. Benachbarte Gebäude, Gelände und weitere Oberflächen zählen mit ihrem zusätzlichen Beitrag. Der Bericht nennt die berücksichtigte Stellung und die beweglichen Teile mit Beleg.

### Vom Fenster zum Hindernis

1. Wähle eine Öffnung direkt im Modell oder in der Liste **Öffnungen**. Das Etikett markiert die Auswahl. **Verdeckt** bedeutet, dass die Öffnung aus dem aktuellen Blickwinkel nicht zu sehen ist. Mit **Fenster im Detail** vergrößerst du den Bereich. Bei eindeutiger Außenseite richtet sich der Blick zur Fassade.
2. Unter **Was wirft den Schatten?** siehst du die Zahl der betroffenen Prüfpunkte pro Hindernis. Klicke einen Eintrag an, um den Weg eines zugehörigen Prüfstrahls im Modell zu sehen. **Prüfstrahl** zeigt bevorzugt den größten zusätzlichen Beitrag aus dem Umfeld, sonst die stärkste Eigenverschattung. **Strahl aus** führt ins Gesamtmodell zurück.
3. Der Strahl beginnt an einem verschatteten Prüfpunkt möglichst nahe der Öffnungsmitte. Der Endpunkt entspricht dem ersten Treffer der gewerteten Gruppe in Sonnenrichtung. Abstände und Punkte sind Modellwerte. Eigenverschattung hat Vorrang, auch wenn am selben Strahl ein Nachbar liegen würde. Zur Kontrolle sind Öffnung und Endpunkt über dem 3D-Bild markiert. Verdeckungen im Blickfeld lassen sich durch Drehen prüfen. Die Markierungen sind Ansichtshilfen und ändern das exportierte Modell nicht.

Der **Tagesbericht** enthält die Maske für den gewählten Zeitpunkt sowie Stichproben zu jeder vollen Stunde. Für jede Ursache zum gewählten Zeitpunkt dokumentiert er auch Anzahl, Zeile und Spalte des Prüfstrahls ab 1, Anfang, Ende und Länge im lokalen Modell. Nacht, Rückseite und Horizont bleiben getrennt von den Objektverschattungen. Die Werte sind keine aufsummierten Sonnenstunden. Prüfe vor einer energetischen Verwendung unter anderem Wanddicken, Laibungstiefen, Höhen, Datenalter und bewegliche Verschattungen. Die Studie liefert keinen Strahlungs- oder Energienachweis. Die Umgebung bleibt im GLB separat benannt und gelangt nicht in den PLAN-Entwurf.

## Prüfung und Ausgabe

Unter **Datei → Mit anderem Aufmaß vergleichen** öffnest du den zweiten Stand daneben. Bei gleicher amtlicher Hausnummer, gleichem Gebäude und metrischer Geometrie lassen sich Blickrichtung und Abbildungsmaßstab gemeinsam führen. Die Höhen bleiben auf die jeweiligen Modellnullpunkte bezogen. Wähle in beiden Ansichten je eine Wand oder Öffnung für den horizontalen Abstand der Mittelpunkte. Die Zuordnung erfolgt von Hand.

**Öffnungen** vergleicht zwei ausgewählte Geschosse in der gemeinsamen Karte. Bestimme den horizontalen Suchradius von 0,02 bis 5 m. Ein mögliches Paar liegt nur vor, wenn beide Mittelpunkte gegenseitig genau einen Kandidaten im Radius haben und die Wandrichtungen höchstens 15° voneinander abweichen. Gegenläufige Achsen sind zulässig. Die Liste zeigt zuerst große Abweichungen sowie den Breitenunterschied rechts minus links. Per Klick lassen sich die Bauteile in beiden Modellen markieren. Mehrdeutige Treffer und fehlende Gegenstücke werden getrennt geführt. Der Export enthält die ausgewählten Geschosse, Kennungen, Suchparameter und offenen Stellen. Gleichartige Ausrichtung und Nähe beweisen weder die Identität einer Öffnung noch die Genauigkeit des Modells. Die Projekte bleiben getrennt. Bei geschossübergreifenden Öffnungen zeigt der Vergleich zusätzlich den Abstand der Schwelle zur nächsten unversetzten Hauptebene. Das macht unterschiedliche Sockelhöhen sichtbar. Prüfe, ob die verglichenen Hauptebenen einander entsprechen.

Unter **3D → Darstellung** wechselt **Perspektive** zur räumlichen Ansicht. Der Bildwinkel ist von 15° bis 72° einstellbar. **Parallel** erhält den Abbildungsmaßstab unabhängig von der Tiefe. In der Kartendarstellung und im synchronisierten Modellvergleich bleibt die Parallelprojektion aktiv. Die gewählte Perspektive lässt sich auch als PNG sichern. Sie ändert keine Maße oder Kamerabezüge.

In der Raumprüfung wird die PLAN-Kontur dem zugeordneten Flächenaufdruck gegenübergestellt. Bei Achskonturen wird dafür die Vereinigung der Wandstreifen innerhalb der Kontur abgezogen. Überlagerungen zählen nur einmal. Türschwellen bleiben Bestandteil des Wandstreifens. Offene Teilzonen, Treppen und fehlende Dicken verhindern einen eindeutigen Vergleich. Die Kontrollfläche ersetzt keine normgerechte Flächenermittlung und ändert keine PLAN-Raumschlüssel.

**Prüfbericht speichern** dokumentiert unter anderem Wand- und Öffnungsmaße, Objektbezüge, offene Eingaben, Pass- und Kontrollpunkte, Kartenquellen, Restabweichungen, Annahmen und die Agentenläufe. Der Bericht kann personenbezogene Daten und Gesprächsinhalte enthalten. Unter **3D → Darstellung** kannst du die Modellansicht als PNG oder eine metrische Darstellung als GLB speichern. Die Darstellung enthält auch farbliche Annahmen und Ausbaudetails. Eine Wand mit unbekannter Dicke bleibt im Fachmodell ohne Dickenwert.

Bei versetzten Gebäudeteilen bietet **PLAN-Entwurf** getrennte Zeichnungen mit gemeinsamem XY-Ursprung und eigenen Fußbodenhöhen an. Das vermeidet einen gemeinsamen Wandfuß für unterschiedlich hohe Bereiche. Die Teilung ergänzt keine Innenwände. Nicht eindeutig zugeordnete Beschriftungen, weitere ungebundene Teilgeschosse, fehlende Wanddicken und unvollständige Höhenketten verhindern eine vereinfachte Übergabe. Das vollständige Modell mit dem veränderbaren Versatz bleibt in SURVEY.

**PLAN-Entwurf** zeigt vor dem Speichern die verwendbaren Bauteile oder den ersten offenen Prüfschritt. **Zeichnung speichern** erzeugt eine neue PLAN-Zeichnung in JSON. **Speichern und in PLAN öffnen** startet zusätzlich die gewählte Windows-Anwendung. Beim ersten Aufruf KIONOV.plan.exe auswählen oder vorher SURVEY_PLAN_EXE auf das installierte Programm setzen. Prüfe die Zeichnung in PLAN und speichere sie dort als neues Projekt. Kompatible Wände, Öffnungen mit Wandbezug, Ebenen, Platten, Treppen, Raumtexte, Teilgeschosse und freie Baukörper werden übersetzt. Für eine solche Zeichnung müssen die dafür benötigten Maße und Zuordnungen vorliegen. Eine technische Importprüfung allein belegt keine Maßhaltigkeit. Die Detaildarstellung, Bildbezüge, Annahmen, Adressdaten und der vollständige Prüfverlauf bleiben im SURVEY-Projekt. Die Rückgabe an ein bestehendes Projekt folgt dem [PLAN-Vertrag](Anbindung.md) mit Auftrag, Messkontrolle und Revisionsschutz.

## Kommandozeile

Die Befehle verwenden dieselben Rechen- und Prüfmodule wie das Fenster. Für neu erzeugte Dateien freie Namen wählen. Ein Auftrag für `--astra` enthält `frage`, `dateien` als Liste, optional `adresse`, `internet`, `selbstpruefung`, `bildlupe`, `neu_abrufen`, `einzelbilder`, `von` und `bis`. Im Dateiauftrag muss der Internetzugriff ausdrücklich aktiviert sein. Die Zeiten sind Sekunden. Ein reiner Kartenauftrag benötigt nur Adresse und Internetfreigabe.

```text
kionov-survey --ort Kartenauftrag.json Standort.json
kionov-survey Haus.survey.json --perspektive
kionov-survey --perspektivbild Haus.survey.json Perspektive.png
kionov-survey Links.survey.json --gegen Rechts.survey.json --oeffnungsbericht Vergleich.json --paare 0/0,1/1 --radius 1.0
kionov-survey Haus.survey.json --gelaende --blatt
kionov-survey Haus.survey.json --oberflaeche --blatt
kionov-survey --astra Auftrag.json Vorschlag.json
kionov-survey --entwurf Vorschlag.json Haus.survey.json
kionov-survey --astra Prüfung.json Änderung.json Haus.survey.json
kionov-survey Haus.survey.json --3d
kionov-survey Haus.survey.json --hoehen --blatt
kionov-survey Haus.survey.json --original 1 --unterlage --ebene 0
kionov-survey Haus.survey.json --lage --osm
kionov-survey Haus.survey.json --dachvergleich --blatt
kionov-survey Haus.survey.json --gegen Variante.survey.json
kionov-survey --check Haus.survey.json
kionov-survey --bericht Haus.survey.json Nachweise.json
kionov-survey --bild Haus.survey.json Bild.png
kionov-survey --glb Haus.survey.json Modell.glb
kionov-survey Haus.survey.json --fensterbefunde
kionov-survey Haus.survey.json --fensterbefunde --objekt Fensterkennung --auswahl-detail
kionov-survey Haus.survey.json --schatten --objekt Fensterkennung --pruefstrahl
kionov-survey Haus.survey.json --schatten --zeit 2026-03-21T11:00 --umfeld-einpassen
kionov-survey Haus.survey.json --zeit 2026-06-21T15:00 --aufnahmezustand --schattenbericht JuniDetail.json
kionov-survey Haus.survey.json --zeit 2026-06-21T15:00 --sonnenschutz-offen --schattenbericht JuniOffen.json
kionov-survey Haus.survey.json --zeit 2026-06-21T15:00 --schattenbericht Juni.json --tagesgang
kionov-survey Haus.survey.json --zeit 2026-12-21T10:00 --schattenmodell Umgebung.glb
kionov-survey Haus.survey.json --zeit 2026-12-21T10:00 --schattenmodell Morgens.png --freistellen
kionov-survey --plan-entwurf Haus.survey.json Zeichnung.json
```

Der Befehl `--astra` schreibt einen Vorschlag oder einen Fehlerbefund. Eine reine Auskunft enthält kein neues Modell. Der getrennte Schritt `--entwurf` prüft die gewählte Fassung beim Speichern und Wiederlesen. Die Nummerierung der Geschosse beginnt bei 0, die der Bildbelege bei 1.

Mit `"zwischenbilder": true` im Folgeauftrag und derselben Videodatei wählt SURVEY zusätzliche Zeitpunkte. Die Ursprungsdatei wird an der Prüfsumme erkannt. Das ursprüngliche Aufmaß muss beim Aufruf als drittes Argument nach Auftrag und Vorschlag angegeben sein.


Mit `"belegnummern": [2, 6, 9]` enthält der Folgeauftrag genau die genannten Originalaufnahmen aus dem bestehenden Aufmaß. Die passenden Originaldateien in `dateien` mitgeben. Pro Lauf sind bis zu 48 verschiedene Belege möglich. SURVEY prüft die Nummern und Zeitstempel, ohne neue Einträge ins Bildverzeichnis zu schreiben. Die Auswahl ist im Prüfbericht unter `astra[].bilder` nachvollziehbar.
