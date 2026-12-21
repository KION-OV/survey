"""Isolierter Transport für die vom Benutzer gewählte Chat-Completions-API.
Nur die über stdin übergebenen Werte verwenden. Keine Proxys, Umleitungen,
Cookies, fremden Werkzeuge oder Adressen aus den Antworten übernehmen.
"""
import base64
import http.client
import json
from pathlib import Path
import re
import ssl
import sys
import uuid
from urllib.parse import urlsplit


class Verbindungsfehler(Exception):
    pass


def bedingung(ok, text):
    if not ok:
        raise Verbindungsfehler(text)


def ziel(z, pfad, daten=None, timeout=300):
    u = urlsplit(z["adresse"])
    bedingung(u.scheme in ("https", "http") and u.hostname and not
              (u.username or u.password or u.fragment or u.query), "Ungültiger Modellendpunkt.")
    kopf = {"Accept": "application/json", "Accept-Encoding": "identity"}
    if z.get("token"):
        kopf["Authorization"] = "Bearer " + z["token"]
    body = None
    if daten is not None:
        kopf["Content-Type"] = "application/json"
        body = json.dumps(daten, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode("utf-8")
        bedingung(len(body) <= 144 * 1024 * 1024, "Anfrage zu groß. Weniger Bilder oder einen kürzeren Zeitraum wählen.")
    verbindung = None
    try:
        # localhost darf auch bei abweichender Namensauflösung das Gerät nicht verlassen.
        host = "127.0.0.1" if u.scheme == "http" and u.hostname == "localhost" else u.hostname
        if u.scheme == "https":
            verbindung = http.client.HTTPSConnection(host, u.port, timeout=timeout, context=ssl.create_default_context())
        else:
            verbindung = http.client.HTTPConnection(host, u.port, timeout=timeout)
        verbindung.request("POST" if body is not None else "GET", u.path + pfad, body, kopf)
        r = verbindung.getresponse()
        if not 200 <= r.status < 300:
            hinweis = {
                400: "Modell, Kontextgröße und unterstützte Eingaben prüfen.",
                401: "API-Schlüssel fehlt oder wurde abgelehnt.",
                403: "Zugriff auf dieses Modell nicht erlaubt.",
                404: "API-Basispfad oder Modellkennung prüfen." if daten else "Keine Modellliste. Kennung direkt eingeben.",
                413: "Anfrage zu groß. Weniger Bilder auswählen.",
                415: "Dieses Medienformat wird nicht unterstützt.",
                422: "Einstellungen für Bild, Audio und Antwortformat prüfen.",
                429: "Kontingent oder Auslastung prüfen und später erneut versuchen.",
                503: "Das Modell ist gerade nicht verfügbar.",
            }.get(r.status, "Weiterleitung gesperrt. Direkte API-Adresse eintragen." if 300 <= r.status < 400 else "Anfrage fehlgeschlagen.")
            raise Verbindungsfehler(f"Modellserver · HTTP {r.status} · {hinweis}")
        raw = r.read(5_000_001)
        bedingung(len(raw) <= 5_000_000, "Serverantwort zu umfangreich.")
        antwort = json.loads(raw)
        bedingung(isinstance(antwort, dict) and "error" not in antwort,
                  "Der Server hat die Anfrage nicht verarbeitet. Modell und Eingabe prüfen.")
        return antwort
    except ssl.SSLError:
        raise Verbindungsfehler("HTTPS-Verbindung oder Serverzertifikat ungültig.") from None
    except TimeoutError:
        raise Verbindungsfehler("Zeitlimit erreicht. Modell und Auslastung prüfen.") from None
    except (ValueError, UnicodeError, RecursionError):
        raise Verbindungsfehler("Keine gültige JSON-Antwort. Die API-Adresse prüfen.") from None
    except (http.client.HTTPException, OSError):
        raise Verbindungsfehler("Modellserver nicht erreichbar. Adresse, Port und Dienst prüfen.") from None
    finally:
        if verbindung:
            verbindung.close()


def modelle(z):
    eintraege = ziel(z, "/models", timeout=12).get("data")
    bedingung(isinstance(eintraege, list), "Modellliste fehlt. Kennung direkt eingeben.")
    ids = {x.get("id").strip() for x in eintraege if isinstance(x, dict) and isinstance(x.get("id"), str)
           and 0 < len(x["id"]) <= 128 and x["id"].isprintable()}
    return sorted(ids)[:512]


def teile(z, inhalt):
    eingabe = []
    for item in inhalt:
        typ = item["type"]
        if typ in ("text", "inputText"):
            eingabe.append({"type": "text", "text": item["text"]})
        elif typ in ("image", "inputImage"):
            url = item.get("url") or item.get("imageUrl", "")
            bedingung(z["bilder"] and url.startswith(("data:image/jpeg;base64,", "data:image/png;base64,")),
                      "Ein Modell mit Bildeingabe auswählen.")
            eingabe.append({"type": "image_url", "image_url": {"url": url}})
        elif typ in ("audio", "inputAudio"):
            url = item.get("url") or item.get("audioUrl", "")
            bedingung(z["ton"] and url.startswith("data:audio/wav;base64,"),
                      "Ton deaktivieren oder ein Modell mit Audioeingabe wählen.")
            eingabe.append({"type": "input_audio", "input_audio": {"data": url.split(",", 1)[1], "format": "wav"}})
        else:
            raise Verbindungsfehler("Nicht unterstützte Eingabe.")
    return eingabe


def chat(z, messages, schema=None, werkzeug=None, modus="auftrag"):
    daten = dict(model=z["modell"], messages=messages, stream=False)
    if schema and z["schema"] and not werkzeug:
        daten["response_format"] = dict(type="json_schema", json_schema=dict(name="Survey", strict=True, schema=schema))
    if werkzeug:
        bedingung(z["werkzeuge"], "Der Videoleser benötigt Funktionsaufrufe.")
        daten["tools"] = [dict(type="function", function=dict(name=werkzeug["name"], description=werkzeug["description"],
                                                             parameters=werkzeug["inputSchema"]))]
    if modus == "test":
        daten["max_tokens"] = 64
    elif modus == "dialog":
        daten["max_tokens"] = min(512, z["limit"] or 512)
    elif z["limit"]:
        daten["max_tokens"] = z["limit"]
    if z["modell"].lower() == "grat" and modus in ("dialog", "test"):
        daten["chat_template_kwargs"] = {"enable_thinking": False}
        daten["max_tokens"] = min(128, daten["max_tokens"])
        daten["temperature"] = 0
    antwort = ziel(z, "/chat/completions", daten, timeout={"test": 45, "dialog": 155}.get(modus, 900))
    choices = antwort.get("choices")
    bedingung(isinstance(choices, list) and len(choices) == 1 and isinstance(choices[0], dict), "Keine eindeutige Chat-Antwort.")
    wahl = choices[0]
    bedingung(wahl.get("finish_reason") not in ("length", "content_filter", "error"),
              "Antwort unvollständig. Anfrage aufteilen oder Ausgabelimit prüfen.")
    msg = wahl.get("message")
    bedingung(isinstance(msg, dict) and msg.get("role", "assistant") == "assistant", "Die Modellantwort ist unvollständig.")
    calls = msg.get("tool_calls") or []
    bedingung(not calls or (werkzeug and isinstance(calls, list)), "Unzulässiger Werkzeugaufruf.")
    text = msg.get("content") or ""
    if isinstance(text, list):
        text = "".join(s.get("text", "") for s in text if isinstance(s, dict) and s.get("type") == "text")
    bedingung(isinstance(text, str), "Die Modellantwort ist kein Text.")
    text = re.sub(r"^\s*<think>.*?</think>\s*", "", text, count=1, flags=re.DOTALL).strip()
    bedingung(text or calls, "Das Modell hat keinen Antworttext geliefert. Ausgabelimit und Modell prüfen.")
    usage = antwort.get("usage")
    nutzung = {}
    if isinstance(usage, dict):
        for k, v in [("prompt_tokens", "input_tokens"), ("completion_tokens", "output_tokens")]:
            if type(usage.get(k)) is int and usage[k] >= 0:
                nutzung[v] = usage[k]
        details = usage.get("completion_tokens_details")
        if isinstance(details, dict) and type(details.get("reasoning_tokens")) is int and details["reasoning_tokens"] >= 0:
            nutzung["reasoning_output_tokens"] = details["reasoning_tokens"]
    return text, calls, nutzung


def als_json(text):
    stripped = re.fullmatch(r"\s*```(?:json)?\s*(.*?)\s*```\s*", text, flags=re.DOTALL)
    try:
        wert = json.loads(stripped.group(1) if stripped else text)
    except ValueError:
        raise Verbindungsfehler("Keine strukturierte Antwort. Ein Modell mit JSON-Ausgabe wählen.") from None
    bedingung(isinstance(wert, dict), "Strukturierte Antwort fehlt.")
    return wert


def begehung(z, regel, inhalt, leser, schema, werkzeug):
    messages = [dict(role="system", content=regel + "\nAntworte nur als JSON nach diesem Schema. "
                     "Kein Markdown.\n" + json.dumps(schema, ensure_ascii=False)),
                dict(role="user", content=teile(z, inhalt))]
    zaehler = None
    for _ in range(13):
        text, calls, nutzung = chat(z, messages, schema, werkzeug)
        if zaehler is None:
            zaehler = nutzung
        else:
            zaehler = {k: v + nutzung[k] for k, v in zaehler.items() if k in nutzung}
        if not calls:
            return dict(lauf=str(uuid.uuid4()), verbrauch=zaehler, ergebnis=als_json(text))
        bedingung(len(calls) <= 12, "Zu viele Werkzeugaufrufe.")
        gelesen, antworten, zusatz = [], [], []
        for call in calls:
            f = call.get("function") or {}
            nr = call.get("id")
            bedingung(call.get("type") == "function" and f.get("name") == "video_ausschnitt"
                      and isinstance(nr, str) and 1 <= len(nr) <= 128 and nr not in [r["id"] for r in gelesen],
                      "Unzulässiger Werkzeugaufruf. Nur der lokale Videoleser ist freigegeben.")
            args = als_json(f["arguments"])
            bedingung(set(args) == set(werkzeug["inputSchema"]["properties"]), "Ausschnittangaben unvollständig.")
            gelesen.append(dict(id=nr, type="function", function=dict(name=f["name"], arguments=json.dumps(args))))
            antworten.append(dict(role="tool", tool_call_id=nr, content="Der angeforderte Ausschnitt liegt in der nächsten Eingabe."))
            zusatz.extend(teile(z, leser.ausschnitt(args)))
        leser.pruefen()
        messages += [dict(role="assistant", content=None, tool_calls=gelesen), *antworten, dict(role="user", content=zusatz)]
    raise Verbindungsfehler("Höchstens zwölf weitere Ausschnitte je Begehung.")


def auftrag(j):
    z = j["ziel"]
    art = j["art"]
    if art == "liste":
        return {"modelle": modelle(z)}
    if art == "test":
        # Keine Projektinformationen, Dateinamen oder Inhalte.
        probe = '{"ok":true}'
        text, _, _ = chat(z, [dict(role="user", content="Gib nur dieses JSON zurück: " + probe)], modus="test")
        bedingung(als_json(text).get("ok") is True, "Modell erreichbar, die JSON-Probe war jedoch nicht eindeutig.")
        return {"ok": True}
    if art == "dialog":
        text, _, _ = chat(z, j["messages"], j["schema"], modus="dialog")
        return {"antwort": als_json(text)}
    bedingung(art == "auftrag", "Unbekannter Auftrag.")
    inhalt = [dict(type="text", text=j["prompt"])]
    anzahl = 0
    for bild in j["bilder"]:
        p = Path(bild)
        anzahl += p.stat().st_size
        bedingung(anzahl <= 100 * 1024 * 1024, "Bilder zu groß. Auswahl verkleinern.")
        data = p.read_bytes()
        mime = "image/png" if data.startswith(b"\x89PNG") else "image/jpeg"
        bedingung(data.startswith((b"\x89PNG", b"\xff\xd8\xff")), "Kein PNG- oder JPEG-Bild.")
        inhalt.append(dict(type="image", url="data:" + mime + ";base64," + base64.b64encode(data).decode("ascii")))
    content = teile(z, inhalt) if j["bilder"] else j["prompt"]
    text, _, nutzung = chat(z, [dict(role="user", content=content)])
    return dict(text=text, lauf=str(uuid.uuid4()), nutzung=nutzung)


if __name__ == "__main__":
    try:
        result = auftrag(json.load(sys.stdin))
        print(json.dumps(result, ensure_ascii=False, allow_nan=False))
    except Verbindungsfehler as e:
        print(json.dumps({"fehler": str(e)}))
    except Exception:
        print(json.dumps({"fehler": "Eingabe oder Antwort des Modellservers ungültig."}))
