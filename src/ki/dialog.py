"""Auswahl und Prüfung von Vorschlägen. Das Modell hat keinen Zugriff auf den Editor."""
import json
import math
import re
import sys
import unicodedata

TOOLS=dict(Geschossauswertung="storey",Nachmessauftrag="request",Schrägfläche="incline",Aufnahmehilfe="coverage",Brüstungsnachmessung="sill",Bestandszuordnung="associate",Bauteilprüfung="component",
           Fotoaufnahmeposition="resurvey",Prüfen="inspect",Auswählen="select",Maßänderung="correct",
           Wandwenden="turn",Fixieren="lock",Entsperren="unlock",Rekonstruieren="reconstruct",
           Einpassen="register",Modellieren="model",Rücknahme="undo",Rückfrage="ask")
TARGETS=dict(Geschoss="level",Leitung="pipe",Fassade="facade",Decke="slab",Dach="roof",Treppe="stair",Heizkörper="radiator",Anlage="plant",Auswahl="selection",Wand="wall",Fenster="window",Tür="door",Öffnung="opening",
             Sichtlücke="gap",Wandfuß="foot",Wandabschluss="top",Dicke="depth")
FIELDS=("none","X","Y","Z","Winkel","Breite","Höhe","Dicke","Links","Brüstung")
UNITS=("none","m","cm","mm","deg")
MODES=("set","add","subtract")


def require(ok,message):
    if not ok:
        raise ValueError(message)


# Das Sprachmodell ordnet die Aufgabe zu. Ein Wert muss sich vollständig
# und eindeutig im Text der fragenden Person nachweisen lassen.
_SMALL = {
    "de": "null eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf dreizehn vierzehn fünfzehn sechzehn siebzehn achtzehn neunzehn",
    "it": "zero uno due tre quattro cinque sei sette otto nove dieci undici dodici tredici quattordici quindici sedici diciassette diciotto diciannove",
    "en": "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen",
}
_TENS = {
    "de": "zwanzig dreißig vierzig fünfzig sechzig siebzig achtzig neunzig",
    "it": "venti trenta quaranta cinquanta sessanta settanta ottanta novanta",
    "en": "twenty thirty forty fifty sixty seventy eighty ninety",
}
_NUMBERS = {}
for lang, seq in _SMALL.items():
    digits = seq.split()
    table = {name: n for n, name in enumerate(digits)}
    for n, t in enumerate(_TENS[lang].casefold().split(), 2):
        table[t] = 10 * n
        for k, unit in enumerate(digits[1:10], 1):
            if lang == "de":
                word = ("ein" if k == 1 else unit) + "und" + t
            elif lang == "it" and k in (1, 8):
                word = t[:-1] + unit
            else:
                word = t + unit
            table[word] = n * 10 + k
    _NUMBERS[lang] = table
_NUMBERS["de"].update(ein=1, eine=1, einen=1, einem=1, einer=1, zwo=2)
_NUMBERS["it"].update(un=1, una=1)
_HUNDRED = {"de": "hundert", "it": "cento", "en": "hundred"}
_THOUSAND = {"de": "tausend", "it": "mila", "en": "thousand"}


def _integer(s, lang, max_scale=1000):
    table = _NUMBERS[lang]
    if s in table:
        return table[s]
    if lang == "it":
        s = s.replace("mille", "unomila")
        # centottanta, duecentotto
        s = re.sub(r"cent(?=ott)", "cento", s)
    for scale, sep in ((1000, _THOUSAND[lang]), (100, _HUNDRED[lang])):
        if scale > max_scale or sep not in s:
            continue
        lead, tail = s.split(sep, 1)
        if not lead and lang == "en":
            raise ValueError()
        count = _integer(lead, lang, scale // 10) if lead else 1
        if not 0 < count < (1000 if scale == 1000 else 10):
            raise ValueError()
        if lang == "en" and tail.startswith("and"):
            tail = tail[3:]
            if not tail:
                raise ValueError()
        rest = _integer(tail, lang, scale // 10) if tail else 0
        if rest >= scale:
            raise ValueError()
        return count * scale + rest
    raise ValueError()


def german_number(text):
    """Einen vollständigen deutschen, italienischen oder englischen Wert lesen."""
    raw = unicodedata.normalize("NFC", text).strip().casefold().replace("tré", "tre")
    if re.fullmatch(r"[+-]?\d+(?:[.,]\d+)?", raw):
        if len(raw) > 24:
            raise ValueError()
        return float(raw.replace(",", "."))
    if not raw or len(raw)>150 or re.search(r"\d|[^\w\s-]", raw):
        raise ValueError()
    half = {"halb": .5, "halben": .5, "halbe": .5, "anderthalb": 1.5,
            "eineinhalb": 1.5, "half": .5, "half a": .5, "mezzo": .5, "mezza": .5}
    if raw in half:
        return half[raw]
    simple = re.sub(r"[\s-]", "", raw)
    for lang, sep in (("de", "komma"), ("it", "virgola"), ("en", "point")):
        whole, marker, frac = simple.partition(sep)
        try:
            v = _integer(whole, lang)
            if not marker:
                return v
            if not frac:
                raise ValueError()
            # Dezimalstellen können einzeln oder als ein Zahlwort vorliegen.
            digits = _SMALL[lang].split()[:10]
            part = frac
            decimals = ""
            while part:
                found = next((i for i, d in enumerate(digits) if part.startswith(d)), None)
                if found is None:
                    break
                decimals += str(found)
                part = part[len(digits[found]):]
            if part:
                decimals = str(_integer(frac, lang))
            if len(decimals)>12:
                raise ValueError()
            return float(f"{v}.{decimals}")
        except ValueError:
            continue
    raise ValueError()


_UNITS_RE = re.compile(
    r"(?<![^\W\d_])(mm|millimeter[ns]?|millimetres?|millimetr[oi]|cm|zentimeter[n]?|"
    r"centimet(?:ers?|res?|r[oi])|m|meter[ns]?|metres?|metr[oi]|grad[oi]?|degrees?|°)(?!\w)"
)
_JOIN = {"komma", "point", "virgola", "and", "und", "e", "a", "or", "oder", "oppure", "o",
         "to", "bis", "between", "zwischen", "tra", "fra", "minus", "meno", "plus", "più", "negative",
         "hundred", "thousand", "hundert", "tausend", "cento", "mila", "mille", "half"}


def _amount(prefix):
    # Kein letztes Bruchstück aus einer zusammengesetzten oder beschädigten
    # Angabe übernehmen. Insbesondere 1/2, 1 200, 1,2.3 und 2–3 offen lassen.
    words = list(re.finditer(r"\d+(?:[.,]\d+)?|[^\W\d_]+(?:-[^\W\d_]+)*|[^\s]", prefix))
    if not words:
        return None
    start = end = len(words)-1
    while start > 0 and end-start < 22:
        word = words[start-1].group()
        if word in ("+", "-", "−", "–", "±", "/", "×", "…", "÷", "—"):
            if word in ("+", "-", "−") and start == end and words[end].group()[0].isdigit():
                start -= 1
                continue
            raise ValueError()
        if word in (",", ".", ":"):
            if start > 1 and words[start-2].group()[0].isdigit():
                raise ValueError()
            break
        if word in _JOIN:
            start -= 1
            continue
        # Eine Kennung wie F120 ist keine zweite Maßzahl.
        if word[0].isdigit() and start > 1 and words[start-2].end() == words[start-1].start() and words[start-2].group()[-1].isalpha():
            break
        try:
            german_number(word)
        except ValueError:
            break
        start -= 1
    if end-start >= 22:
        raise ValueError()
    # Einleitende Präposition, Artikel und Konjunktion sind kein Teil einer
    # Zahl. Nur ganz am Anfang überspringen, nie zwischen zwei Zahlen.
    if start < end and words[start].group() in ("to", "a", "and", "und", "e"):
        start += 1
    if start == end and start > 0 and words[start-1].end() == words[start].start() and words[start-1].group()[-1].isalnum():
        raise ValueError()
    value = prefix[words[start].start():].strip().replace("−","-")
    return german_number(value)


def quantity(history, unit):
    for message in reversed(history):
        text = unicodedata.normalize("NFC", message).casefold()
        matches = list(_UNITS_RE.finditer(text))
        if not matches:
            # Neue Zahlen ohne eindeutige Einheit widersprechen einem
            # möglichen alten Wert aus der offenen Rückfrage.
            if re.search(r"(?<!\w)\d", text):
                return None
            for part in re.findall(r"[^\W\d_]+", text):
                try:
                    german_number(part)
                except ValueError:
                    continue
                return None
            continue
        if len(matches) != 1:
            return None
        match = matches[0]
        u = match.group()
        if u.startswith("milli"):
            u = "mm"
        elif u.startswith(("centi", "zenti")):
            u = "cm"
        elif u.startswith("met"):
            u = "m"
        elif u.startswith(("grad", "degree", "°")):
            u = "deg"
        if unit not in ("none", u):
            return None
        try:
            x = _amount(text[:match.start()].rstrip())
        except ValueError:
            return None
        if x is None or not math.isfinite(x):
            return None
        return x * dict(mm=.001, cm=.01, m=1, deg=1)[u], u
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
    text=unicodedata.normalize("NFC",text).casefold()
    values=[int(v) for v in re.findall(r"(?<!\w)(\d{1,4})(?:st|nd|rd|th|ª|º)\b",text)]
    for part in re.findall(r"(?<!\w)(?:\d+\.(?!\d)|[a-zäöüß]+)",text):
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
        # „Erst die Lage prüfen“ wählt keine erste Öffnung. Ein
        # gewöhnliches Zahlwort wie „acht“ kann ein Messwert sein.
        if stem==part:
            continue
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


def listed_numbers(text):
    """Prüfe eine vom Modell genannte Nummer unabhängig vom Messwert."""
    text=unicodedata.normalize("NFC",text).casefold()
    values=[]
    for m in re.finditer(r"(?<![\w.,+\-])(\d{1,4})(?!\w|[.,]\d)",text):
        after=text[m.end():].lstrip()
        if not _UNITS_RE.match(after):
            values.append(int(m[1]))
    for match in re.finditer(r"\b(?:nummer|numero|number|nr\.?|no\.?)\s+([^\W\d_]+)\b",text):
        if _UNITS_RE.match(text[match.end():].lstrip()):
            continue
        try:
            values.append(german_number(match[1]))
        except ValueError:
            pass
    return values


# Die Aufgabe wird semantisch gewählt. Ein wörtlich belegter Hinweis zur
# Lage eines Bauteils ist noch keine Anweisung, wo die Kamera stehen soll.
_LOCATION = re.compile(
    r"\b(?:link|recht)(?:e|er|es|en|em)\s+\[?(?:fenster|öffnung|laibung|brüstung|wand)\b|"
    r"\b(?:fenster|öffnung|laibung|brüstung|wand)\]?\s+(?:ganz\s+)?(?:links|rechts)\b|"
    r"\b(?:left|right)(?:[- ]hand)?\s+(?:window|opening|jamb|sill|wall|\[fenster\])\b|"
    r"\b(?:window|opening|jamb|sill|wall)\s+on\s+the\s+(?:left|right)\b|"
    r"\b(?:finestra|apertura|spalletta|davanzale|parete)\s+(?:(?:di|a)\s+)?(?:sinistr[ao]|destr[ao])\b"
)
_SIDE = (
    re.compile(r"\b(?:links\w*|linke\w*|left\w*|sinistr\w*|sx)\b"),
    re.compile(r"\b(?:rechts\w*|rechte\w*|right\w*|destr\w*|dx)\b"),
    re.compile(r"\b(?:beid\w*|beiderseits|both|entramb\w*|tutt[ei] e due)\b")
)

def position_hint(text,choice,quote):
    if choice in ("Ohne","Unklar"):
        return choice
    if len(quote)<2 or quote not in text:
        return "Unklar"
    clean,n=_LOCATION.subn(" ",text.casefold())
    if n and not any(p.search(clean) for p in _SIDE):
        return "Ohne"
    fragment=_LOCATION.sub(" ",quote.casefold())
    left,right,both=(bool(p.search(fragment) and p.search(clean)) for p in _SIDE)
    if re.search(r"\b(?:nicht|not|non)\s+(?:von|from|da)\b",fragment):
        return "Unklar"
    if both or left and right:
        if re.search(r"\b(?:oder|or|oppure|o)\b",fragment) or choice!="Beide":
            return "Unklar"
    elif choice=="Beide" or (choice=="Links" and not left) or (choice=="Rechts" and not right):
        return "Unklar"
    return choice


def assistant(job):
    def options(keys):
        return dict(type="string",enum=list(keys))
    rules=("Ordne dem aktuellen Anliegen im Gebäudeaufmaß die gewünschte Handlung und das genannte Objekt zu. "
           "Für alle Räume einer Etage oder [Geschoss] mit offenen Messstellen wähle Geschossauswertung mit Objekt Geschoss. "
           "Bei [Geschoss] ist das Geschoss eindeutig benannt, Nummer 0. "
           "Für fehlende Belege oder den nächsten Schritt im Raum wähle Aufnahmehilfe. "
           "Für eine konkrete Kameraposition wähle Fotoaufnahmeposition. "
           "Für einen Messauftrag vor Ort, einen Auftrag fürs Telefon oder ein noch verdecktes Fenster wähle Nachmessauftrag mit Objekt Fenster. "
           "Für das Verwenden oder Prüfen der schon erfassten Brüstungswerte wähle Brüstungsnachmessung mit Objekt Fenster. "
           "Für eine gemessene schräge Fläche als Dachvorschlag wähle Schrägfläche und Objekt Dach. "
           "Ein Platzhalter [Fenster] bezeichnet ein vom Anwender eindeutig benanntes Fenster. Kennungen sind keine Ordnungszahlen. "
           "Verstehe das Anliegen auch auf Italienisch und Englisch. "
           "Ein vorhandenes PLAN-Fenster zuordnen heißt Bestandszuordnung. In beiden Fällen ist das Objekt Fenster. "
           "Für vorhandene Decken, Dächer, Treppen, Fassaden, sichtbare Heizkörper, Geräte oder Leitungen nutze Bauteilprüfung. Keine verdeckten Verläufe ergänzen. "
           "Keine Freigabe und keine Veröffentlichung. "
           "Das Objekt ist das konkret genannte Bauteil im Satz. Die Auswahl ist nur der Kontext. "
           "Nummer aus dem zugehörigen Zahlwort als Ziffer übernehmen. Ohne Zahlwort 0. Berücksichtige Rückfragen und Korrekturen. "
           "Für fachfremde oder unklare Aufträge Rückfrage wählen.")
    intent=infer(job,rules,dict(Objekt=options(TARGETS),Nummer=dict(type="integer",minimum=0,maximum=999),
                               Handlung=options(TOOLS)))
    require(type(intent["Nummer"]) is int and 0<=intent["Nummer"]<=999,"Ungültige Objektangabe")
    tool=TOOLS[intent["Handlung"]]
    args=dict(target=TARGETS[intent["Objekt"]],ordinal=intent["Nummer"])
    # Der Bezug wurde im Editor gegen die lokalen Räume aufgelöst.
    # Auch ein allgemeiner Arbeitswunsch bleibt auf dieses Geschoss begrenzt.
    if job["state"].get("storey") and tool in ("coverage","reconstruct","inspect") and args["target"] in ("level","selection"):
        tool="storey"
    if tool in ("select","resurvey","inspect","correct","turn","lock","unlock","sill","associate","component","request","incline"):
        explicit=ordinals(job["prompt"])
        listed=listed_numbers(job["prompt"])
        n=args["ordinal"]
        previous=job["state"].get("previous") or {}
        turns=job.get("history",[])
        same=(turns and not turns[-1].get("pending") and previous.get("target")==args["target"]
              and previous.get("ordinal")==n)
        if (len(explicit)>1 or len(listed)>1 or any(not 1<=v<=999 for v in explicit+listed)
                or explicit and (n not in (0,explicit[0]) or listed and listed!=explicit)
                or not explicit and listed and listed!=[n]
                or n and not explicit and not listed and not same):
            return dict(tool="ask",args=dict(question="Welche einzelne Stelle soll ich zuerst bearbeiten, vom Wandanfang aus gezählt?"))
        if explicit:
            args["ordinal"]=explicit[0]
    if tool=="select" and args["target"]=="selection":
        return dict(tool="ask",args=dict(question="Welches Bauteil meinst du?"))
    if tool=="request":
        side=infer(job,"Ist ausdrücklich ein Standpunkt für eine neue Fensteraufnahme gewünscht? "
                   "Betrachte den Blick von vorn zum Fenster. Links, Rechts oder Beide bezeichnen, von wo fotografiert werden soll. "
                   "Die Position des Fensters oder der Verdeckung, die Wandrichtung und die Lage des Messpunkts sind kein Standpunkt. "
                   "Ohne ausdrücklichen Aufnahmewunsch Ohne wählen und Wortlaut leer lassen. "
                   "Sonst als Wortlaut die genaue Passage aus der aktuellen Eingabe unverändert übernehmen. "
                   "Bei unklaren Alternativen Unklar wählen. Auch Italienisch und Englisch verstehen.",
                   dict(Standpunkt=options(["Ohne","Links","Rechts","Beide","Unklar"]),Wortlaut=dict(type="string")))
        choice=side["Standpunkt"]
        quote=side["Wortlaut"].strip() if isinstance(side["Wortlaut"],str) else ""
        choice=position_hint(job["prompt"],choice,quote)
        if choice=="Unklar":
            return dict(tool="ask",args=dict(question="Von welcher Seite soll das Fenster fotografiert werden?"))
        if choice!="Ohne":
            args["viewpoint"]={"Links":"left","Rechts":"right","Beide":"both"}[choice]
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
        if not amount or (amount[0] < 0 and args["mode"]!="set") or args["field"]=="none" or (args["field"]=="Winkel")!=(amount[1]=="deg"):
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
