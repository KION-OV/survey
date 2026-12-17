"""Local-only command proposal. No project files or image processing dependencies."""
import json
import os
import sys
import threading


def require(condition,message):
    if not condition:
        raise ValueError(message)


def assistant(job):
    import http.client
    model=os.environ.get("SURVEY_AI_MODEL","").strip()
    require(model,"SURVEY_AI_MODEL und lokalen OpenAI-kompatiblen Inferenzserver einrichten")
    port=int(os.environ.get("SURVEY_AI_PORT","11434"))
    conn=http.client.HTTPConnection("127.0.0.1",port,timeout=42)
    tools=[]
    for name,description in [("turn","Wandachse umkehren und Öffnungen spiegeln"),("select","Bauteil anzeigen"),("resurvey","Gezielte Nachaufnahme mit Begründung"),
                             ("correct","Nur eine vom Nutzer ausdrücklich bezifferte Korrektur vorschlagen"),
                             ("reconstruct","Auswahl räumlich auswerten"),("register","Einpassen und Bauteile erkennen")]:
        properties={"reason":{"type":"string"}}
        if name=="correct":
            properties.update(field={"type":"string","enum":["X","Y","Z","Winkel","Breite","Höhe","Dicke"]},
                              value={"type":"number"})
        if name in ("turn","select","correct","resurvey"):
            properties["index"]={"type":"integer"}
        tools.append(dict(type="function",function=dict(name=name,description=description,
                     parameters=dict(type="object",properties=properties,required=list(properties)))))
    data=dict(model=model,temperature=0,tools=tools,stream=False,max_tokens=160,
              chat_template_kwargs={"enable_thinking":False},messages=[
        dict(role="system",content="Du bist Astra. Verwende genau ein Werkzeug. Maße in Meter, Winkel in Grad. Indizes ab null. Keine Maße schätzen. Begründe knapp auf Deutsch."),
        dict(role="user",content=json.dumps(job,ensure_ascii=False))])
    if model=="grat":
        # A compact, closed command vocabulary avoids a long tool schema on the CPU server.
        context=[[x["index"],x["kind"],int(x["locked"])] for x in job["items"][:48]]
        data.pop("tools")
        data.update(max_tokens=64,response_format={"type":"json_object"},messages=[
            dict(role="system",content='Genau ein JSON-Objekt {"tool":"select","index":0,"reason":"Begründung auf Deutsch"}. Werkzeuge select, turn (Wand wenden), resurvey, reconstruct, register, correct. Nur correct mit explizitem field (X,Y,Z,Winkel,Breite,Höhe,Dicke) und value in m oder Grad.'),
            dict(role="user",content=json.dumps([job["prompt"],context],ensure_ascii=False,separators=(",",":")))])
    try:
        conn.request("POST","/v1/chat/completions",json.dumps(data),{"Content-Type":"application/json"})
        response=conn.getresponse()
        require(response.status==200,f"Lokale KI meldet HTTP {response.status}")
        choice=json.loads(response.read(256000))["choices"][0]
        require(choice.get("finish_reason")!="length","Antwort zu lang. Bitte eine einzelne Änderung formulieren.")
        message=choice["message"]
    except TimeoutError:
        raise ValueError("Lokale KI antwortet nicht rechtzeitig. Auslastung prüfen oder erneut versuchen.")
    except OSError:
        raise ValueError("Lokale KI nicht erreichbar. Server und SURVEY_AI_PORT prüfen.")
    finally:
        conn.close()
    if model=="grat" and not message.get("tool_calls"):
        args=json.loads(message.get("content") or "{}")
        require(isinstance(args,dict),"Keine gültige Werkzeugantwort")
        call={"name":args.pop("tool",None),"arguments":args}
        message={"tool_calls":[{"function":call}]}
    calls=message.get("tool_calls",[])
    require(len(calls)==1,"Modell lieferte keinen eindeutigen Werkzeugvorschlag")
    call=calls[0]["function"]
    args=call["arguments"]
    if isinstance(args,str):
        args=json.loads(args)
    require(isinstance(args,dict) and call["name"] in {t["function"]["name"] for t in tools},
            "Ungültiger Werkzeugvorschlag")
    if call["name"] in ("turn","select","correct","resurvey"):
        require(type(args.get("index")) is int and 0<=args["index"]<len(job["items"]),
                "Bauteil im Vorschlag fehlt. Index angeben.")
    if call["name"]=="correct":
        import re,math
        value=args.get("value")
        require(args.get("field") in ("X","Y","Z","Winkel","Breite","Höhe","Dicke") and
                type(value) in (float,int) and math.isfinite(value),"Feld oder Messwert fehlt")
        numbers=re.findall(r"(?<![\w.,])[-+]?\d+(?:[.,]\d+)?",job["prompt"])
        require(any(float(n.replace(",","."))==value for n in numbers),
                "Korrektur ausdrücklich in Metern oder Grad angeben. Keine Schätzung übernommen.")
    require(isinstance(args.get("reason"),str) and args["reason"].strip(),"Begründung fehlt")
    return dict(tool=call["name"],args=args)


def watch():
    # The Rust UI closes the pipe when cancelling. Exit disconnects the HTTP request.
    os.read(0,1)
    os._exit(2)


if __name__=="__main__":
    job=json.loads(sys.stdin.buffer.readline())
    threading.Thread(target=watch,daemon=True).start()
    try:
        print(json.dumps(assistant(job),allow_nan=False),flush=True)
    except Exception as error:
        print(json.dumps(dict(error=str(error) or type(error).__name__)),flush=True)
