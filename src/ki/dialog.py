"""Auswahl und Prüfung von Vorschlägen. Das Modell hat keinen Zugriff auf den Editor."""
import json
import math
import re
import sys
import unicodedata

TOOLS=dict(Nachmessauftrag="request",Schrägfläche="incline",Aufnahmehilfe="coverage",Brüstungsnachmessung="sill",Bestandszuordnung="associate",Bauteilprüfung="component",
           Fotoaufnahmeposition="resurvey",Prüfen="inspect",Auswählen="select",Maßänderung="correct",
           Wandwenden="turn",Fixieren="lock",Entsperren="unlock",Rekonstruieren="reconstruct",
           Einpassen="register",Modellieren="model",Rücknahme="undo",Rückfrage="ask")
TARGETS=dict(Leitung="pipe",Fassade="facade",Decke="slab",Dach="roof",Treppe="stair",Anlage="plant",Auswahl="selection",Wand="wall",Fenster="window",Tür="door",Öffnung="opening",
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
    for seq in ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen",
                "zero uno due tre quattro cinque sei sette otto nove dieci undici dodici tredici quattordici quindici sedici diciassette diciotto diciannove"):
        values.update({word:i for i,word in enumerate(seq.split())})
    for seq in ("twenty thirty forty fifty sixty seventy eighty ninety","venti trenta quaranta cinquanta sessanta settanta ottanta novanta"):
        for n,t in enumerate(seq.split(),2):
            values[t]=10*n
            units=("one two three four five six seven eight nine" if seq.startswith("twenty") else "uno due tre quattro cinque sei sette otto nove")
            for k,part in enumerate(units.split(),1):
                prefix=t[:-1] if part in ("uno","otto") else t
                values[prefix+part]=n*10+k
    values.update(un=1,una=1,half=.5,mezzo=.5)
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
    whole,sep,frac=re.sub(r"point|virgola","komma",word).partition("komma")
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
    pat=r"(?<!\w)([+-]?\d+(?:[.,]\d+)?|(?:twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)[ -](?:one|two|three|four|five|six|seven|eight|nine)|[a-zäöüß]+(?:\s+(?:komma|point|virgola)\s+[a-zäöüß]+)?)\s*(mm|millimeter[ns]?|millimetres?|millimetr[oi]|cm|zentimeter[n]?|centimet(?:ers?|res?|r[oi])|m|meter[ns]?|metres?|metr[oi]|grad[oi]?|degrees?|°)(?!\w)"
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
            if u.startswith("milli"): u="mm"
            elif u.startswith("centi"): u="cm"
            elif u.startswith("met"): u="m"
            elif u.startswith(("grad","degree")): u="deg"
            values.append((x,u))
        if values:
            if len(values)!=1 or unit not in ("none",values[0][1]):
                return None
            x,u=values[0]
            if math.isfinite(x):
                return x*dict(mm=.001,cm=.01,m=1,deg=1)[u],u
            return None
    return None


class Rueckfrage(Exception):
    pass


def infer(job,rules,props):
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
    if state.get("drawingWindow"):
        context+=", Fenster der Zeichnung"
    if state.get("mobile"):
        context+=", lokale Aufnahmedaten"
    if state.get("inclines"):
        context+=f", {state['inclines']} geneigte Messflächen"
    if state.get("previous"):
        context+=". Voriger Bezug: "+json.dumps(state["previous"],ensure_ascii=False)
    messages[0]["content"]+=" Kontext zur Orientierung: "+context+"."
    messages.append(dict(role="user",content=job["prompt"]))
    messages[0]["content"]+=" Gib nur ein JSON-Objekt nach diesem Schema zurück. Keine Erläuterung. "+json.dumps(schema,ensure_ascii=False)
    if not job["antworten"]:
        raise Rueckfrage(dict(messages=messages,schema=schema))
    args=job["antworten"].pop(0)
    require(isinstance(args,dict) and set(args)==set(props),"Keine eindeutige Antwort vom Modell")
    for k,spec in props.items():
        if "enum" in spec:
            require(args[k] in spec["enum"],"Unbekannter Vorschlag")
    return args


def ordinals(text):
    """Cross-check explicit ordinals after semantic intent selection."""
    values=[]
    for part in re.findall(r"(?<!\w)(?:\d+\.(?!\d)|[a-zäöüß]+)",text.casefold()):
        if part.endswith("."):
            values.append(int(part[:-1]))
            continue
        named="first second third fourth fifth sixth seventh eighth ninth tenth".split()
        italian="prim second terz quart quint sest settim ottav non decim".split()
        if part in named:
            values.append(named.index(part)+1)
            continue
        if part[-1:] in ("a","o","e","i") and part[:-1] in italian:
            values.append(italian.index(part[:-1])+1)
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
           "Für fehlende Belege oder den nächsten Schritt im Raum wähle Aufnahmehilfe. "
           "Für eine konkrete Kameraposition wähle Fotoaufnahmeposition. "
           "Für einen Messauftrag vor Ort, einen Auftrag fürs Telefon oder ein noch verdecktes Fenster wähle Nachmessauftrag mit Objekt Fenster. "
           "Für das Verwenden oder Prüfen der schon erfassten Brüstungswerte wähle Brüstungsnachmessung mit Objekt Fenster. "
           "Für eine gemessene schräge Fläche als Dachvorschlag wähle Schrägfläche und Objekt Dach. "
           "Ein Platzhalter [Fenster] bezeichnet ein vom Anwender eindeutig benanntes Fenster. Kennungen sind keine Ordnungszahlen. "
           "Verstehe das Anliegen auch auf Italienisch und Englisch. "
           "Ein vorhandenes PLAN-Fenster zuordnen heißt Bestandszuordnung. In beiden Fällen ist das Objekt Fenster. "
           "Für vorhandene Decken, Dächer, Treppen, Fassaden, sichtbare Anlagen oder sichtbare Leitungen nutze Bauteilprüfung. Keine verdeckten Verläufe ergänzen. "
           "Keine Freigabe und keine Veröffentlichung. "
           "Das Objekt ist das konkret genannte Bauteil im Satz. Die Auswahl ist nur der Kontext. "
           "Nummer aus dem zugehörigen Zahlwort als Ziffer übernehmen. Ohne Zahlwort 0. Berücksichtige Rückfragen und Korrekturen. "
           "Für fachfremde oder unklare Aufträge Rückfrage wählen.")
    intent=infer(job,rules,dict(Objekt=options(TARGETS),Nummer=dict(type="integer",minimum=0,maximum=999),
                               Handlung=options(TOOLS)))
    require(type(intent["Nummer"]) is int and 0<=intent["Nummer"]<=999,"Ungültige Objektangabe")
    tool=TOOLS[intent["Handlung"]]
    args=dict(target=TARGETS[intent["Objekt"]],ordinal=intent["Nummer"])
    if tool in ("select","resurvey","inspect","correct","turn","lock","unlock","sill","associate","component","request","incline"):
        explicit=ordinals(job["prompt"])
        if len(explicit)>1 or any(n<1 or n>999 for n in explicit):
            return dict(tool="ask",args=dict(question="Welche einzelne Stelle soll ich zuerst bearbeiten, vom Wandanfang aus gezählt?"))
        if explicit:
            args["ordinal"]=explicit[0]
    if tool=="ask":
        reply=infer(job,"Stelle genau eine kurze, konkrete Rückfrage zum unklaren Aufmaßauftrag. Keine Maße erfinden. Antworte in der Sprache des Anliegens. Verwende weder Eigennamen noch Signatur.",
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


if __name__=="__main__":
    job=json.load(sys.stdin)
    try:
        ergebnis=assistant(job)
    except Rueckfrage as anfrage:
        ergebnis=anfrage.args[0]
    except (ValueError,TypeError,KeyError) as error:
        ergebnis={"fehler":str(error) or "Keine eindeutige Antwort."}
    print(json.dumps(ergebnis,allow_nan=False))
