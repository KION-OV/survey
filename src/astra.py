"""Anonymised local intent selection. The model cannot invoke the editor."""
import http.client
import json
import math
import os
import re
import sys
import threading
import unicodedata

TOOLS=dict(Fotoaufnahmeposition="resurvey",Prüfen="inspect",Auswählen="select",Maßänderung="correct",
           Wandwenden="turn",Fixieren="lock",Entsperren="unlock",Rekonstruieren="reconstruct",
           Einpassen="register",Modellieren="model",Rücknahme="undo",Rückfrage="ask")
TARGETS=dict(Auswahl="selection",Wand="wall",Fenster="window",Tür="door",Öffnung="opening",
             Sichtlücke="gap",Wandfuß="foot",Wandabschluss="top",Dicke="depth")
FIELDS=("none","X","Y","Z","Winkel","Breite","Höhe","Dicke","Links","Brüstung")
UNITS=("none","m","cm","mm","deg")
MODES=("set","add","subtract")


def require(ok,message):
    if not ok:
        raise ValueError(message)


def german_number(text):
    """Check a quoted number independently of the model, including compounds."""
    word=re.sub(r"[\s-]","",text.casefold())
    if re.fullmatch(r"\d+(?:[.,]\d+)?",word):
        return float(word.replace(",","."))
    words="null eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf dreizehn vierzehn fünfzehn sechzehn siebzehn achtzehn neunzehn".split()
    values={name:n for n,name in enumerate(words)}
    values.update(ein=1,eine=1,einen=1,einem=1,einer=1,zwo=2,halb=.5,halben=.5,anderthalb=1.5)
    for n,name in enumerate("zwanzig dreißig vierzig fünfzig sechzig siebzig achtzig neunzig".split(),2):
        values[name.casefold()]=10*n
    def parse(s):
        if s in values:
            return values[s]
        for sep,factor in (("tausend",1000),("hundert",100),("und",1)):
            if sep in s:
                a,b=s.split(sep,1)
                if sep=="und" and not (a and b):
                    raise ValueError()
                return (parse(a) if a else 1)*factor+(parse(b) if b else 0)
        raise ValueError()
    whole,sep,frac=word.partition("komma")
    v=parse(whole)
    if sep:
        zeros=0
        while frac.startswith("null"):
            zeros+=1
            frac=frac[4:]
        if frac:
            v+=float("0."+"0"*zeros+str(parse(frac)))
    return v


def quantity(history,unit):
    # The parser is only a postcondition for proposed changes, never an intent gate.
    pat=r"(?<!\w)([+-]?\d+(?:[.,]\d+)?|[a-zäöüß]+(?:\s+komma\s+[a-zäöüß]+)?)\s*(mm|millimeter[n]?|cm|zentimeter[n]?|m|meter[n]?|grad|°)(?!\w)"
    for message in reversed(history):
        values=[]
        for match in re.finditer(pat,unicodedata.normalize("NFC",message).casefold()):
            word,u=match.groups()
            try:
                x=german_number(word)
            except ValueError:
                continue
            if word.startswith("-"):
                x=-x
            u={"millimeter":"mm","zentimeter":"cm","meter":"m","grad":"deg","°":"deg"}.get(u.rstrip("n"),u)
            values.append((x,u))
        if values:
            if len(values)!=1 or unit not in ("none",values[0][1]):
                return None
            x,u=values[0]
            if math.isfinite(x):
                return x*dict(mm=.001,cm=.01,m=1,deg=1)[u],u
            return None
    return None


def infer(job,rules,props):
    model=os.environ.get("SURVEY_AI_MODEL","").strip()
    require(model,"SURVEY_AI_MODEL und lokalen Inferenzserver einrichten")
    port=int(os.environ.get("SURVEY_AI_PORT","11434"))
    schema=dict(type="object",properties=props,required=list(props),additionalProperties=False)
    history=job.get("history",[])[-4:]
    messages=[dict(role="system",content=rules)]
    for pair in history:
        messages.extend([dict(role="user",content=pair["user"]),dict(role="assistant",content=pair["reply"])])
    state=job["state"]
    selected=state.get("selection")
    context="Aufmaß mit Quellen" if state.get("sources") else "Noch keine Quellen"
    if selected:
        groups=[k for k,label in (("Fenster","windows"),("Türen","doors"),("Sichtlücken","gaps")) if selected.get(label)]
        context+=", ausgewählt: "+selected["type"]+" mit "+", ".join(groups)
        if selected["locked"]:
            context+=", gesperrt"
        if selected["depthMissing"]:
            context+=", Dicke offen"
    if state.get("previous"):
        context+=". Voriger Bezug: "+json.dumps(state["previous"],ensure_ascii=False)
    messages[0]["content"]+=" Kontext zur Orientierung: "+context+"."
    messages.append(dict(role="user",content=job["prompt"]))
    data=dict(model=model,temperature=0,stream=False,max_tokens=128,chat_template_kwargs={"enable_thinking":False},
              response_format=dict(type="json_schema",json_schema=dict(name="Survey",strict=True,schema=schema)),
              messages=messages)
    conn=http.client.HTTPConnection("127.0.0.1",port,timeout=155)
    try:
        conn.request("POST","/v1/chat/completions",json.dumps(data),{"Content-Type":"application/json"})
        response=conn.getresponse()
        require(response.status==200,f"Lokale KI meldet HTTP {response.status}")
        choice=json.loads(response.read(256000))["choices"][0]
        require(choice.get("finish_reason")!="length","Antwort zu lang. Bitte eine einzelne Änderung formulieren.")
        args=json.loads(choice["message"]["content"])
    except TimeoutError:
        raise ValueError("Lokale KI antwortet nicht rechtzeitig. Auslastung prüfen oder erneut versuchen.")
    except OSError:
        raise ValueError("Lokale KI nicht erreichbar. Server und SURVEY_AI_PORT prüfen.")
    finally:
        conn.close()
    require(isinstance(args,dict) and set(args)==set(props),"Keine eindeutige Antwort vom Modell")
    for k,spec in props.items():
        if "enum" in spec:
            require(args[k] in spec["enum"],"Unbekannter Vorschlag")
    return args


def ordinals(text):
    """Cross-check explicit German ordinals after semantic intent selection."""
    values=[]
    for part in re.findall(r"(?<!\w)(?:\d+\.(?!\d)|[a-zäöüß]+)",text.casefold()):
        if part.endswith("."):
            values.append(int(part[:-1]))
            continue
        stem=re.sub(r"e[rnms]?$","",part)
        irregular={"erst":1,"dritt":3,"siebt":7,"acht":8}
        if stem in irregular:
            values.append(irregular[stem])
        elif stem.endswith("t"):
            base=stem[:-2] if stem.endswith("st") and stem not in ("sechst","sechzehnt") else stem[:-1]
            try:
                value=german_number(base)
            except ValueError:
                continue
            if value>0 and value==int(value):
                values.append(int(value))
    return values


def assistant(job):
    def options(keys):
        return dict(type="string",enum=list(keys))
    rules=("Ordne dem aktuellen Anliegen im Gebäudeaufmaß die gewünschte Handlung und das genannte Objekt zu. "
           "Bei Fragen zum geeigneten Blickpunkt oder fehlenden Bildbelegen ist die Handlung Fotoaufnahmeposition. "
           "Das Objekt ist das konkret genannte Bauteil im Satz. Die Auswahl ist nur der Kontext. "
           "Nummer aus dem zugehörigen Zahlwort als Ziffer übernehmen. Ohne Zahlwort 0. Berücksichtige Rückfragen und Korrekturen. "
           "Für fachfremde oder unklare Aufträge Rückfrage wählen.")
    intent=infer(job,rules,dict(Objekt=options(TARGETS),Nummer=dict(type="integer",minimum=0,maximum=999),
                               Handlung=options(TOOLS)))
    require(type(intent["Nummer"]) is int and 0<=intent["Nummer"]<=999,"Ungültige Objektangabe")
    tool=TOOLS[intent["Handlung"]]
    args=dict(target=TARGETS[intent["Objekt"]],ordinal=intent["Nummer"])
    if tool in ("select","resurvey","inspect","correct","turn","lock","unlock"):
        explicit=ordinals(job["prompt"])
        if len(explicit)>1 or any(n<1 or n>999 for n in explicit):
            return dict(tool="ask",args=dict(question="Welche einzelne Stelle soll ich zuerst bearbeiten, vom Wandanfang aus gezählt?"))
        if explicit:
            args["ordinal"]=explicit[0]
    if tool=="ask":
        reply=infer(job,"Stelle genau eine kurze, konkrete Rückfrage zum unklaren Aufmaßauftrag. Keine Maße erfinden.",
                    dict(question=dict(type="string")))
        require(isinstance(reply["question"],str),"Rückfrage fehlt")
        args["question"]=reply["question"][:320]
    if tool=="correct":
        history=job.get("history",[])
        args.update(infer(job,"Welche einzelne Maßkorrektur ist gemeint? Absolute Maße set, relativ nach rechts oder oben add, "
                          "links oder unten subtract. Bei Öffnungen Links für horizontal, Brüstung für vertikal. "
                          "Einheit der Frage, unverändert. Unklar ist none.",
                          dict(field=options(FIELDS),unit=options(UNITS),mode=options(MODES))))
        # Reuse a previous amount only when answering an outstanding clarification.
        sources=[job["prompt"]]
        if history and history[-1].get("pending"):
            sources.insert(0,history[-1]["user"])
        amount=quantity(sources,args["unit"])
        if not amount or args["field"]=="none" or (args["field"]=="Winkel")!=(amount[1]=="deg"):
            return dict(tool="ask",args=dict(question="Welches einzelne Maß soll ich ändern und um wie viel oder auf welchen Wert? Bitte die Einheit dazusagen."))
        args["value"],args["unit"]=amount
    return dict(tool=tool,args=args)


def watch():
    os.read(0,1)
    os._exit(2)


if __name__=="__main__":
    job=json.loads(sys.stdin.buffer.readline())
    threading.Thread(target=watch,daemon=True).start()
    try:
        print(json.dumps(assistant(job),allow_nan=False),flush=True)
    except Exception as error:
        print(json.dumps(dict(error=str(error) or type(error).__name__)),flush=True)
