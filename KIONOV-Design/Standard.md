# KIONOV · Design und Menüführung für Apps

**Verbindlich · Version 1.2 · 21. Dezember 2026** (Sprachregel für den KI-Agenten in Abschnitt 8)
Gilt für KIONOV.core, KIONOV.plan, KIONOV.site, KIONOV.buildingphysics, weitere Fach-Apps, Verwaltung, Erweiterungen und künftige Anwendungen. Gilt im Browser, als lokale App und im Fenster von Grat. Für die Produktentwicklung im Projekt AI OS ist diese Entscheidung in AGENTS.md verankert.


**Die Leitfrage im Entwurf lautet „Woran arbeite ich gerade, was weiß ich darüber und was kann ich als Nächstes tun?“** In CORE ist das zum Beispiel ein Projekt mit offenen Angeboten, in der Bauphysik ein Fenster mit ungeklärtem Aufbau. Wer wechselt, findet die wesentlichen Handgriffe wieder an derselben Stelle.

Die externe Sammlung der Designstudien ist hier durch die [modulspezifischen Ansichten](../docs/Design.md) ersetzt. Die Regeln gelten im jeweiligen Nutzungskontext.

## 1 · Aufbau jedes App-Fensters

| Position | Verbindliches Verhalten |
|---|---|
| Oben | Weiße Leiste mit Menüschalter, KIONOV-Wortbildmarke und leicht gesetztem Produktzusatz, Suche, dann Kontext und globale Aktionen. Platz für Sprache, Büro oder Konto nur bei tatsächlicher Funktion. Dateiaktionen in lokalen Apps rechts. |
| Links | Dunkle, gruppierte Bereichsnavigation. Im großen Fenster aufgeklappt starten, auf Symbole verkleinerbar. Der Schalter bleibt oben links. Genau ein aktueller Bereich mit hellem Rand, Fläche, hervorgehobenem Symbol und programmatischer Markierung. |
| Mitte | Das Arbeitsobjekt erhält den größten Platz. Kontextzeile, eindeutiger Titel und genau ein Umschalter pro Ansichtsebene. Darunter Liste, Plan, Dokument, Modell, Messreihe oder Diagramm. Filter bleiben beim Ergebnis. |
| Rechts | Bei einer Auswahl erscheinen Name, identifizierende Daten, Quelle, Eigenschaften, offene Punkte und die fachlich wichtigste Folgeaktion. Kontextleiste wechselt mit der Auswahl. Ohne sinnvolle Details nutzt der Inhalt die Breite. |
| Unten | Schmale Statuszeile für Projekt, Revision, Speicher- oder Verbindungszustand und Datenherkunft. Vorschau, Berechnung, Entwurf und Freigabe sprachlich auseinanderhalten. Fehler an der betroffenen Stelle erklären. |

Eine hervorgehobene Aktion pro Aufgabe reicht. Eine Ausgabe im Kopf öffnet das Dokument, die Aktion am Objekt setzt die Arbeit fort. Identische Befehle im selben Blickfeld zusammenführen. Ein Dialog beantwortet eine kurze Frage. Bearbeitungen mit Listenbezug erscheinen am Objekt. Umfangreiche Aufgaben bekommen einen eigenen Arbeitsbereich.

**Grat** behält als Betriebssystem Variante B mit einer oberen Systemleiste von 48 px und freier Fläche für parallele Fenster. Die linke Navigation gehört jeweils zur App. Eine App zeichnet keine zweite Systemleiste. Marketingseiten und Dokumente nutzen die Marke mit einer zum Medium passenden Struktur.

## 2 · Ziele, Ansichten und Aktionen

- **Bereiche links** sind dauerhafte Ziele, etwa Projekte, Angebote, Zeiten oder Akustik. Kurze, vertraute Substantive verwenden. Gruppentitel dienen der Orientierung. In einer Fach-App kommt zuerst das Projekt, dann die Facharbeit und anschließend die Auswertung. Bereiche sind direkt und in beliebiger Reihenfolge erreichbar.
- **Ansichten am Inhalt** zeigen dasselbe Objekt auf andere Weise. Ein gemeinsamer Schalter für Liste, Raster und Zeitplan ersetzt konkurrierende Schalter. In der Bauphysik gibt es Modell, Grundriss und Zonen. Variante A/B bezeichnet dagegen den Planstand.
- **Aktionen am Objekt** beginnen mit einem Verb und benennen das Ziel, etwa „Angebot öffnen“ oder „Varianten vergleichen“. Ein Assistent darf bei einer konkreten Aufgabe Schritte zeigen. Eine Nummernfolge als Hauptmenü entfällt.
- **Quellen** erscheinen an der betreffenden Information. Ein Messarchiv gehört zur Untersuchung. Laden und Speichern, Export sowie Abbrechen sind Befehle. Eine laufende Berechnung bleibt beim Navigieren auffindbar. Abbruch, Datenverlust und Überschreiben erfordern eine eindeutige Rückmeldung.
- **Vorrang bei wenig Platz** haben aktuelles Objekt, Hauptwert, Status und nächste Handlung. Seltenes bleibt über beschriftete Menüs erreichbar. Die Reihenfolge und der Wortlaut gemeinsamer Ziele bleiben innerhalb einer Sprache stabil.

## 3 · Suche, Rückweg und Rechte

1. **Strg+K** oder **⌘K** fokussiert die Suche. Über die sichtbare Lupe ist dieselbe Funktion erreichbar. Die Suche zeigt erlaubte Projekte, Objekte und Ziele mit Kontext. Leere Trefferlisten erklären, wie man weiterkommt. Pfeiltasten und Eingabe erlauben die Auswahl. Esc schließt die oberste vorübergehende Ansicht und gibt den Fokus zurück.
2. **Auswahl bleibt erhalten.** Beim Wechsel von einer Liste in ein Objekt und zurück bleiben Suchtext, Filter, Ansicht, Sortierung, Auswahl und Scrollposition erhalten. Beim Sprachwechsel bleiben Projekt, Revision und Entwurf erhalten. Bedienung, Fehlermeldungen, Einheiten und Ausgabe werden für die gewählte Sprache geprüft. Eigennamen und technische IDs bleiben stabil.
3. **App-Wechsel benennt das Ziel.** „In buildingphysics öffnen“ zeigt Projekt und Planstand. Bei Übergabe nur erforderliche Referenzen verwenden, etwa Büro, Projekt-ID, Revision, Objekt-ID, Sprache und Rücksprungziel. Beim Öffnen Rechte und Revision erneut prüfen. Bei Konflikten die Auswahl erklären und eine Rückkehr anbieten. Keine stillen Kopien oder Überschreibungen. Lokale Dateien bleiben lokal, bis eine Übertragung bewusst ausgelöst wird.
4. **Rollen und Routen bleiben wirksam.** Jeder Bereich hat eine stabile ID, Gruppe, übersetzte Bezeichnung, Symbol, Ziel, erforderliche Berechtigung und bei Bedarf frühere Routen als Alias. Menü, Suche, Tastenkürzel, Direktlink und tatsächliche Aktion müssen dieselbe Berechtigung respektieren. Serverseitige oder lokale Zugriffsprüfung bleibt erforderlich. Die Navigation merkt sich die Darstellungspräferenz pro Person und Gerät.
5. **Status ist überprüfbar.** Vor einer wichtigen Änderung sind Quelle, betroffener Datensatz und Auswirkung sichtbar. Erfolg erst bei bestätigtem Abschluss anzeigen. Ein Beispiel, Archivwert oder Prüfvorschlag erhält daraus keine Freigabe.

## 4 · Visuelle Regeln

Die Markengrundlagen liefern Logo und Gestaltung. Die CSS-Werte und JSON-Werte enthalten die gemeinsamen Farben, Maße und Schriften. [App.css](App.css) ergänzt den Rahmen. Bei Fragen der App-Navigation hat diese Entscheidung Vorrang vor früheren Einzelstudien. In nativen Oberflächen dieselben Rollen und Maße mit den Mitteln des Zielsystems umsetzen.

| Einsatz | Festlegung |
|---|---|
| Marke | Originalzeichen und Wortmarke im Verhältnis 4,5 zu 1, Freiraum mindestens ein Viertel der Zeichenhöhe. Ab 120 px Wortbildmarke, darunter das vorbereitete App-Zeichen. Produktzusatz in Montserrat mit leichterem Gewicht. |
| Schrift | Inter für Bedienung und Tabellen, Montserrat Semibold für Titel. Seitentitel 28–32 px, Abschnittstitel 18–22 px, Tabellen 14 px, Hilfetext 12–13 px. Zahlen mit gleicher Ziffernbreite, Beträge rechtsbündig und mit Einheit. |
| Farben | Titel und Hauptaktion #112033, Navigation #101B2C, Arbeitsfläche #F7F8FA, Inhalte weiß, Text #111827, Zusatztext #526278, Linie #D7DFE8. Petrol #00788C für interaktive Texte, Cyan #00B2CC für das Zeichen und Akzente. |
| Zustände | Auswahl im Menü #223850 mit 3 px Rand #43D5E6. Fokus 2 px #007F96 auf hellen Flächen und #43D5E6 auf Navy. Erfolg #087953, Warntext #914707, Fehler #B42318. Text oder Symbol ergänzen jede farbliche Aussage. Diagramme direkt beschriften, Einheit und Datenbasis angeben. |
| Maße | Kopf 60 px, Navigation 224 oder 72 px, Kontext rechts typischerweise 340–440 px, Status etwa 34 px. Desktop-Bedienelemente 36 px, Standardzeile 44 px. Bei knapper Höhe Zeilen mit Mausbedienung verdichten oder Menü scrollen. Touch-Ziele mindestens 44 × 44 px. |
| Abstände | Raster mit 4, 8, 12, 16, 24, 32, 48, 64 px. Radien für Bedienfelder 9 px, Flächen 14 px, Dialoge 18 px. Dezente Linien. Große Arbeitsflächen durchgängig lassen. |
| Bewegung | Zustandswechsel 140 ms, einblendende Flächen 220 ms. Bei reduzierter Bewegung Übergänge ausschalten. Inhalte und Fokus bleiben erreichbar. |

Gemeinsame Symbole aus dem lokalen Satz mit ihren Lizenzhinweisen nutzen. Dasselbe Ziel verwendet dasselbe Zeichen. Symbole in eingeklappter Navigation erhalten einen zugänglichen Namen und eine sichtbare Bezeichnung bei Fokus und Mauszeiger. Links im Fließtext unterstreichen. Normalen Text mit mindestens 4,5 zu 1 Kontrast anlegen. Tastaturfokus bleibt sichtbar und von Auswahl unterscheidbar.

**Kleine Fenster** reduzieren zuerst die Navigation auf Symbole. Bei Bedarf öffnet ein beschriftetes Menü über dem Inhalt. Details erscheinen unter dem Inhalt oder als erreichbare Detailansicht mit Rückweg. Der Hauptinhalt bleibt ohne horizontales Scrollen der gesamten Seite bedienbar. Tabellen und Zeichnungen dürfen lokal scrollen und zoomen.

## 5 · Anwendung auf bestehende Produkte

| Produkt | Einstieg und Wechsel | Kontext und nächste Handlung |
|---|---|---|
| KIONOV.core | Rollenabhängige Bereiche des Büros und bestehende direkte Ziele. Projekte als Liste, Raster oder Zeitplan. | Projekt, Kunde, Status und offene Entscheidung. Zum Angebot, zu den Zeiten oder in eine erlaubte Fach-App. |
| KIONOV.plan | Plan und Revision, Geschoss, Bauteil. Werkzeug und Darstellungsart bleiben am Plan. | Maße, Bauteil-ID und Stand. Auswahl gezielt übergeben. |
| KIONOV.site | Projekt und Ort, dann Vorgänge oder Dokumentation. Auf der Baustelle zuerst die wesentlichen Angaben. | Zugeordnetes Bauteil, Zustand, Foto und zuständige Person. Nächsten Schritt erfassen. |
| KIONOV.buildingphysics | Gebäude und Bauteile, Fachbereiche, Auswertung. Modell mit Auswahl als Einstieg. | Maße, Annahmen, Datenherkunft und Ergebnis. Varianten vergleichen oder Prüfplan vorbereiten. |
| Weitere Apps | Eigene Fachbegriffe nach derselben Logik. Bestehende Aufgaben erhalten. | Dasselbe Muster für Auswahl, Änderung, Prüfung und Rückweg. |

Die Beispiele für plan und site sind Zielbilder. Der lokale Wechselversuch zeigt einen Ausschnitt von CORE mit Beispieldaten. Die reale Anwendung behält ihren Umfang, ihre Berechtigungen und ihre eigenständige Web-Nutzung.

**Erste Umsetzung in CORE.** Im vorliegenden lokalen Stand zunächst die Menüdefinition in `tmp/CORE/main/src/utils/uiNavigation.js` mit `tmp/CORE/main/public/index.html`, den tatsächlichen Routen und Rollen abgleichen. Auch QMS, Forschungs- und Industriearbeitsbereiche erfassen. Bestehende Designs aus `public/css/design-beta.css` auf die gemeinsamen Werte abbilden. Zuerst Projekte samt Filter und Rückkehr umstellen. Dann Angebote, Zeiten und die weiteren Bereiche gruppenweise prüfen. Alte Links, F1-Hilfe und Tastenkürzel erhalten. Der sichtbare Ausschnitt mit drei Bereichen ist kein Verzeichnis aller CORE-Funktionen.

## 6 · Abnahme bei neuen und geänderten Oberflächen

- [ ] Bei 1440 × 900 und 1280 × 720 sind Titel, Bereich, Auswahl, Status und nächste Handlung erkennbar. Menü ein- und ausklappen. Einen schmalen Arbeitsbereich mit 720 px und das kleinste unterstützte Gerät zusätzlich prüfen.
- [ ] Nur ein Menüeintrag ist aktuell. Ansicht und Aktion sind unterscheidbar. Suche, leere Trefferliste, Tastatur, Esc, sichtbarer Fokus, Hilfe und reduzierte Bewegung funktionieren.
- [ ] Projekt filtern, Objekt öffnen, Fachansicht wechseln und zurückkehren. Auswahl und vorheriger Listenstand stimmen. Bei mehreren Rollen auch verweigerte Ziele und frühere Direktlinks prüfen.
- [ ] Alle unterstützten Sprachen mit langen Bezeichnungen, Zahlen, Einheit und Ausdruck prüfen. Speichern, Wiederöffnen, Abbruch, Fehlerfälle und ungesicherte Änderungen für den jeweiligen Einsatz prüfen.
- [ ] Bei lokalen Apps den echten Einstieg offline in Windows und Linux einschließlich Grat-Fenster prüfen. Für Web-Apps die unterstützten Browser und kleinen Ansichten prüfen. Prototyp, Implementierung und tatsächlich getestete Umgebung getrennt ausweisen.

`node KIONOV-Design/Pruefen.cjs` prüft mit vorhandenem Playwright die vier lokalen Referenzeinstiege. Weitere lokale HTML-Einstiege können als Argumente übergeben werden. Dieser Test prüft den gemeinsamen Desktop-Rahmen. Fachprüfung, Rechteprüfung und Tests auf weiteren Systemen bleiben eigene Arbeitsschritte.

- [ ] Den KI-Agenten in allen angebotenen Sprachen prüfen. Einen alten Auftrag öffnen und einen neuen Bericht erstellen. Oberfläche, Hilfe, Anweisungen, Antwort und Bericht verwenden die Rolle oder die Tätigkeit aus Abschnitt 8. Wechsle das Modell, sofern die App eine Auswahl anbietet. Die Rolle bleibt gleich. Die Modellauswahl zeigt die richtige Kennung. Der ursprüngliche Auftrag bleibt unverändert.

**Änderungspraxis.** Für neue und überarbeitete Ansichten gilt diese Fassung. Bestehende Abweichungen werden bei der jeweiligen Umstellung erfasst. Eine fachlich nötige Ausnahme mit Grund, Geltungsbereich und Prüffall dokumentieren. Eine neue allgemeine Regel hier versionieren und mit Referenz und Test aktualisieren. Ein einzelnes Mock-up ändert die gemeinsame Entscheidung nicht.

## 7 · Ergänzung 1.1 · KIONOV-Apps im Fenster von Grat

Beschlossen am 15. Dezember 2026 mit dem Grat-Zielbild „Eine Fläche statt Fenster“ (Grat/docs/OBERFLAECHE.md). Gilt nur, wenn eine KIONOV-App oder ein Grat-Programm in Grat läuft. Im Browser und unter Windows bleibt Abschnitt 1 unverändert.

- **Kein eigener Markenkopf.** Die Marke steht einmal in der Systemleiste von Grat. Innerhalb eines Grat-Fensters entfallen Wortbildmarke, App-Zeichen und Signaturen wie „KIONOV.grat“. Die obere Leiste der App beginnt mit Menüschalter und Produktname bzw. Titel. Suche, Kontext und Aktionen bleiben an ihrer Stelle. Startbild und Sichtschutz zeigen die Marke weiterhin.
- **Blatt statt Fenster.** Grat zeichnet keine Rahmen und keinen Fokusring. Fenster haben 14 px Radius, liegen mit 20 px Abstand und tragen Fokus als hellen Schein im Schatten. Apps zeichnen deshalb keine eigene Außenlinie und keinen eigenen Schatten.
- **Rückgängig statt Rückfrage.** Umkehrbare Schritte des Agenten in offenen Dokumenten laufen in der Standardstufe „Mit Kontrolle“ ohne Rückfrage, sichtbar in der Agentenschicht und mit „Rückgängig“ als Sicherung. Rückfragen bleiben für Schritte, die sich nicht zurücknehmen lassen: Senden, Löschen, Bezahlen, Freigeben, Überschreiben außerhalb des Verlaufs. Abschnitt 3.5 gilt weiter.
- **Tafel als Start.** Die Tafel ersetzt in Grat die Startseite. Eine App kann Inhalte als Karte mit Titel, Quelle und Zeitstand anbieten (Format `grat_sdk::tafel`). Quelle und Aktualität bleiben an jeder Karte sichtbar.
- **Abnahme.** Zusätzlich zu Abschnitt 6 prüfen: kein doppelter Markenkopf im Grat-Fenster, sichtbarer Tastaturfokus ohne Rahmen, Rückgängig nach einem Agentenschritt.

## 8 · Sprache für den KI-Agenten

Seit dem 21. Dezember 2026 gilt für alle KIONOV-Anwendungen und alle Sprachen dieselbe Regel. **Der KI-Agent hat keinen Eigennamen.** Ein Modellwechsel ändert seine Rollenbezeichnung nicht.

- **Oberfläche und Hilfe.** Verwende „KI-Agent“ oder kurz „Agent“. Wo die Handlung im Vordergrund steht, benenne sie direkt, etwa „Änderungen zeigen“ oder „Vorschlag prüfen“. Das gilt auch für zugängliche Beschriftungen, Standardtexte und Übersetzungen. Auf Englisch heißt die Rolle „AI agent“, auf Italienisch „Agente IA“.
- **Anweisungen und Antworten.** Beschreibe dem Modell seine Aufgabe und den aktuellen Arbeitsbereich. Der Agent kann in der Ich-Form antworten, etwa „Ich habe drei betroffene Fenster gefunden.“ Er stellt sich ohne Eigennamen vor und unterschreibt nicht mit der Modellbezeichnung.
- **Neue Dokumente und Berichte.** Benenne die Tätigkeit, etwa „Vorschlag zur Bewehrung“. Wenn die Herkunft wichtig ist, schreibe „Vom KI-Agenten vorgeschlagen“. Trenne Vorschlag, Berechnung und menschliche Freigabe.
- **Modell und Bestand.** Ein Modellname gehört zur Modellauswahl, Konfiguration oder technischen Diagnose. Bewahre vollständige Modellkennungen, Schnittstellen und Speicherformate. Lass bestehende Aufträge, Originaldaten und historische Nachweise unverändert. Verwende für neu erzeugte Texte und Beschriftungen auch nach dem Laden älterer Daten die aktuelle Rollenbezeichnung.

## 9 · Produktfilme

**Stilreferenz ab 1. Januar 2027** · KIONOV.plan · Schnitt 02 · „Von 0 auf 1:50“ · [Deutsch](https://kionov.com/plan/#plan) · [Italiano](https://kionov.com/it/plan/#plan) · [English](https://kionov.com/en/plan/#plan)

**Zeige den ganzen Arbeitsweg an einer Entscheidung.** Beginne bei der Ausgangslage und führe in schnellen, klaren Schnitten bis zum gespeicherten und wieder geöffneten Ergebnis. Die 50 Sekunden von PLAN geben das Tempo vor. Die Laufzeit richtet sich nach der Aufgabe. Ein kurzer stummer Screencast eignet sich als Teaser.

**Bild und Rhythmus.** Zeige das Ergebnis gleich im ersten Bild. Wechsle im Takt der Instrumentalmusik zwischen Gesamtansicht, Detail und Wirkung. Nutze präzise Kamerafahrten, große Typografie, freistehende Motive und wenige Worte. Halte das Bild bei Zahlen und Entscheidungen kurz an. Gib dem Ergebnis vor dem Abspann mehr Zeit.

1. **Einen Gegenstand verfolgen.** Zeige früh, was die Person erreichen will. Halte dasselbe Bauteil, denselben Vorgang oder dieselbe Position erkennbar. Zeige getrennte Eingangswege einzeln und erkläre beim Zusammenführen, was jede Quelle beiträgt. Benenne Projektwechsel und kennzeichne synthetische Beispiele.
2. **Eine Entscheidung belegen.** Trenne Messung, Annahme, Berechnung und Vorschlag des KI-Agenten. Fehlendes bleibt offen, bis ein Beleg vorliegt. Zeige, was die Person entscheidet und wie sich das Ergebnis dadurch ändert. Für die Rolle gilt Abschnitt 8.
3. **Die echte Anwendung zeigen.** Nimm die vollständige Arbeitsfläche auf. Blende Konten und private Pfade aus. Fahre ruhig durch echte Modellgeometrie und halte das Bild beim Lesen. Verzichte auf Klicktouren, fremde Nebenfunktionen, nachgebaute Oberflächen und erfundene Ergebnisse.
4. **Das Ergebnis wieder öffnen.** Zeige das gespeicherte Ergebnis in Ruhe. Bei einer Übergabe wähle denselben Gegenstand im tatsächlichen Zielprogramm aus. In der PLAN-Referenz bleibt Fenster F50 nach der Verschiebung um 50 cm bei 2,97 m bearbeitbar. Der Vorabzug zeigt es im Maßstab 1:50.
5. **Bild und Ton gestalten.** Verwende Originalzeichen, Montserrat Semibold für Titel und Inter für Texte und Maße. Setze Petrol auf hellen und Cyan auf dunklen Flächen sparsam ein. Nutze freigegebene Instrumentalmusik mit klarem Puls und gut lesbare Untertitel. Die Handlung bleibt ohne Ton verständlich.
6. **Drei Sprachfassungen liefern.** DE, IT und EN haben denselben Schnitt. Jede Sprache erhält Film, eigenes Titelbild, redaktionelle Texte, Untertitel, Schluss, Zieladresse und synchrone WebVTT-Datei. Prüfe jede Fassung auf großem und kleinem Bildschirm. Vermeide doppelte Untertitel im Player.
7. **Nur den gezeigten Schnitt freigeben.** Prüfe zuerst die Rechte an Bild und Ton. Nach Sichtfreigabe gehen ausschließlich die fertigen Medien mit Sprachzuordnung, Schnittstand, Ziel, Laufzeit, Dateigrößen und SHA-256 an KIONOV Homepage. Rohmaterial, Projektdaten und interne Unterlagen bleiben geschützt. Prüfe nach der Veröffentlichung die drei tatsächlichen Sprachseiten.
