# KI in KIONOV.survey einrichten

Beim ersten interaktiven Start wählst du, wie du arbeiten willst. **Datei → KI einrichten …** öffnet die Auswahl später erneut. Du findest sie auch im Agentenfeld und über **Strg+K**. Mit **Später** oder **Esc** kannst du den ersten Start ohne Auswahl abschließen. Beim nächsten Start fragt SURVEY wieder. Wenn du dauerhaft manuell arbeiten möchtest, wähle **Ohne KI → Ohne KI weiter**.

![Der Einrichtungsdialog mit erkannter ChatGPT-Anmeldung](Einrichtung.png)

## ChatGPT

1. Wähle **ChatGPT**. SURVEY prüft die Anmeldung der lokal installierten Codex CLI. Bei einer gültigen ChatGPT-Sitzung genügt **ChatGPT verwenden**.
2. Fehlt die Anmeldung, öffne **Mit ChatGPT anmelden …** und schließe die Anmeldung im Browser ab. SURVEY prüft das Ergebnis und zeigt den Kontostatus an. Die App speichert weder dein Passwort noch die Anmeldedaten von ChatGPT.
3. Im Agentenfeld kannst du für GPT-6.3 **High**, **Very High** oder **Max** einstellen. Diese Stufe gilt bis zum Ende des Auftrags. Andere KIONOV-Anwendungen können eigene Einstellungen verwenden.

Falls die CLI fehlt, muss sie auf diesem Rechner verfügbar gemacht werden. Unter Windows sucht SURVEY im üblichen npm-Verzeichnis und im Suchpfad. `SURVEY_CODEX_EXE` kann direkt auf die native Programmdatei zeigen. Eine Anmeldung in einem anderen Browser oder in einer anderen Anwendung garantiert keine gültige Sitzung der CLI. Ob dein Konto das Modell und die direkte Videoverarbeitung unterstützt, zeigt erst der jeweilige Auftrag.

## Dieser Rechner oder Modellserver

Hier verbindest du einen laufenden Dienst mit einer OpenAI-kompatiblen Chat-Completions-API. SURVEY lädt kein Modell herunter und startet keinen Inferenzdienst. Der Adapter nutzt Python 3 mit der Standardbibliothek. Falls nötig, setze `SURVEY_PYTHON` auf das Python-Programm. Für das Auslesen von Medien und die Bildkontrolle gelten die [zusätzlichen Anforderungen](Atelier.md#chatgpt-und-internet).

1. Wähle **Dieser Rechner** für einen Dienst auf demselben Gerät oder **Modellserver** für einen anderen Rechner.
2. Trage die **Adresse** ein. Für einen lokalen Dienst kann sie etwa `http://127.0.0.1:11434/v1` lauten, für ein eigenes Gateway beispielsweise `https://modell.example.org/team/v1`. Maßgeblich ist die Adresse deines Dienstes. Ohne Pfad ergänzt SURVEY `/v1`. Ein vorhandenes Präfix bleibt erhalten. Der vollständige Pfad mit `/chat/completions` ist ebenfalls möglich.
3. Wähle **Ohne Schlüssel**, **Für diese Sitzung** oder **Umgebungsvariable**. Bei der zweiten Option gibst du den Schlüssel verdeckt ein. Nach einem Neustart musst du ihn erneut eingeben. Bei der dritten Option liest SURVEY ausschließlich `SURVEY_AI_API_KEY` aus der Umgebung des Prozesses. Gib den Schlüssel ohne das Wort Bearer ein. Eine geänderte Adresse setzt den Zugang im Dialog zurück.
4. Über **Modelle laden** fragt SURVEY die Liste mit `GET /models` ab. Wähle die gewünschte Kennung aus der Liste oder gib sie genauso ein, wie sie der Server erwartet. Nicht jeder Server bietet die Liste an. Die Variablen `SURVEY_AI_PORT` und `SURVEY_AI_MODEL` können den lokalen Dialog vorbelegen.
5. Aktiviere nur unterstützte Eingaben. Für ein reines Sprachmodell schaltest du **Bilder** aus. Unter **Antwortformat und Länge** kannst du für Aufmaß und Begehung ein JSON-Schema mitgeben und das Ausgabelimit anpassen. Mit 0 gilt für Modellvorschläge die Servervorgabe.
6. **Verbindung prüfen** sendet eine kurze JSON-Aufgabe ohne Projektbezug. Die Antwort prüft nur den Textweg. Ohne verfügbaren Server kannst du die Prüfung auslassen und direkt **Verbindung speichern** wählen.

Öffentliche Server benötigen HTTPS. Für HTTP im eigenen Netz ist eine ausdrückliche Bestätigung nötig. Dabei werden Projektangaben unverschlüsselt übertragen. Nur auf diesem Rechner kann HTTP zusammen mit einem API-Schlüssel verwendet werden. Keine Zugangsdaten, URL-Parameter oder Fragmente in die Adresse schreiben. Der Adapter lehnt Umleitungen ab.

## Was dein Modell können muss

| Aufgabe | Voraussetzung |
| --- | --- |
| Rückfragen, Auswahl und Änderungen am Aufmaß | Text und eine strukturierte JSON-Antwort |
| Grundriss, Foto, Bildfolge, Überlagerung und 3D-Kontrolle | Bildeingabe als eingebettete JPEG- oder PNG-Daten über `image_url` |
| Ton eines gewählten Videoabschnitts | Zusätzlich `input_audio` für WAV und die ausdrückliche Auswahl der Tonspur |
| Weitere Ausschnitte während einer Begehung | Bildmodell mit Funktionsaufrufen und aktivierter Option **Videoleser** |
| Vollständiges Originalvideo mit Ton | ChatGPT mit Zugriff auf das Videowerkzeug |

Der Videoleser gestattet nur begrenzte Ausschnitte aus dem gewählten Zeitbereich. Ein Modell kann damit weder einen anderen Dateipfad noch ein Programm öffnen. Bei kleinen Kontextfenstern helfen einzelne Ansichten, eine kürzere Aufnahme oder wenige gezielt ausgewählte Bilder. Ein erreichbares Modell kann trotzdem für die Geometrieaufgabe ungeeignet sein.

## Daten und Kontrolle

Die Verbindung gilt für das Modellfenster, den Aufmaßdialog und die Dateischnittstelle `--agent`. Unter Windows liegt die persönliche Einstellung in `%LOCALAPPDATA%\KIONOV\survey\ki.json`. SURVEY merkt sich für **Dieser Rechner** und **Modellserver** getrennt die zuletzt gespeicherte Adresse, Modellkennung und Eingabearten. So kannst du zwischen ihnen und ChatGPT wechseln. Die Datei enthält keinen Schlüssel. Einen Sitzungsschlüssel gibst du nach einem Wechsel erneut ein. Unter **Ohne KI** kannst du beide gespeicherten Verbindungen vergessen. Das meldet dich bei ChatGPT nicht ab. Aufträge, Projekte und Antworten dürfen den Empfänger nicht wählen. Bei einer fehlerhaften Einstellung bleibt der KI-Zugriff gesperrt, bis du die Verbindung korrigierst.

**Senden** übermittelt Auftrag, Gesprächs- und Modellkontext sowie die ausgewählten Belege an das angezeigte Ziel. Beim Aufmaßdialog werden Frage, Gesprächsbezug und reduzierte Angaben zur Auswahl gesendet. Prüfe bei einem Dienst auf dem eigenen Rechner auch, ob dieser seinerseits Anfragen weiterleitet. Die Einstellung **Kartendienste** steuert öffentliche Geodienste gesondert. Sie ist bei eigenen Modellen zunächst ausgeschaltet. Über ChatGPT kann die Option **Internet** außerdem Websuche erlauben.

Während eines Auftrags bleibt die Verbindung fest. Ein Ausfall wechselt nie zu einem anderen Anbieter. Beim Wechsel werden der flüchtige Gesprächsverlauf und ein alter Korrekturbezug verworfen. Ein bestehender Entwurf und seine Prüfbelege bleiben erhalten. Prüfe vor dem erneuten Senden die Anhänge. Eine laufende Anfrage kannst du abbrechen. Bereits übertragene Daten können nicht zurückgeholt werden.

Die Antwort durchläuft dieselben Prüfungen für Modellstruktur, Belegnummern und geschützte Bauteile wie andere Vorschläge. Du entscheidest über die Übernahme. Änderungen sind rücknehmbar. Eine PLAN-Rückgabe oder Freigabe erfordert einen eigenen Schritt.
