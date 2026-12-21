"""Begehung über den gewählten Modellserver oder ChatGPT mit dem lokalen Codex App Server.
Der Modellaufruf hat keine Shell. Nur der Leser erhält die vorab geprüften Dateipfade.
"""
import base64
import hashlib
import io
import json
import math
import os
from pathlib import Path
import queue
import re
import subprocess
import sys
import threading
import time
import wave

MODELL="gpt-6.3-astra"
CONNECTOR="connector_openai_video_tool"
WAHL=("high","xhigh","max")
LIMIT_TON=64*1024*1024

class Fehler(Exception):
    pass

def pruefen(ok,text):
    if not ok:
        raise Fehler(text)

def sicher(s):
    s=re.sub(r'(?:data:[^ ]+|sediment://\S+|https?://\S+|[\w/+=-]{90,})','[…] ',str(s))
    return ' '.join(s.split())[:400]

def sha(p):
    h=hashlib.sha256()
    with p.open('rb') as f:
        for b in iter(lambda:f.read(1024*1024),b''):
            h.update(b)
    return h.hexdigest()

def eingang(p,typ=None):
    f=Path(p)
    pruefen(f.is_absolute() and f.is_file() and not f.is_symlink(),"Lokales Original fehlt.")
    if typ:
        pruefen(f.suffix.lower() in typ,"Nicht unterstütztes Medienformat.")
    return f

def text(t):
    return {"type":"inputText","text":t}

def objekt(p):
    return {"type":"object","properties":p,"additionalProperties":False,"required":list(p)}

def liste(e):
    return {"type":"array","items":e}

ZAHL={"type":"number"}
ID={"type":"integer"}
ZEILE={"type":"string"}
ZEIT={"type":["number","null"]}
ERGEBNIS=objekt(dict(
    befund=ZEILE,
    stellen=liste(objekt(dict(medium=ID,von=ZEIT,bis=ZEIT,
        art={"type":"string","enum":["Bild","Sprache","Geräusch"]},text=ZEILE))),
    stiegen=liste(objekt(dict(name=ZEILE,ort=ZEILE,anker=liste(ZEILE),treppen=liste(ID),stellen=liste(ID),
        indizien=ZEILE,alternative=ZEILE,nachaufnahme=ZEILE))),
    offen=liste(ZEILE)))
LESER={"type":"function","name":"video_ausschnitt","description":
    "Sichte einen anderen Ausschnitt des gewählten Originalfilms, etwa beim Schwenk zum Eingang. "
    "Nummer des Mediums ab 1, von und bis in Originalsekunden, Bilder pro Sekunde, optional nochmals Ton. "
    "Pro Aufruf höchstens 30 Sekunden, 12 Bilder und 6 Bilder/s. Bis zu zwölf Abrufe. Nur gezielt "
    "nachsehen. Die Übersicht und der gewählte Ton liegen bereits bei. Ton nur bei Bedarf nochmals laden.",
    "inputSchema":objekt(dict(medium=ID,von=ZAHL,bis=ZAHL,fps=ZAHL,ton={"type":"boolean"})),
    "deferLoading":False}

def fortschritt(msg):
    # Reine Fortschrittsanzeige, keine Inhalte von Bildern oder Sprache.
    try:
        p=Path("Sichtung.neu")
        p.write_text(msg,encoding="utf-8")
        p.replace("Sichtung.txt")
    except OSError:
        pass

def status(quellen,titel):
    bilder=sum(len(q["bildzeiten"]) if q["weg"]!="foto" else 1 for q in quellen)
    dauer=0.
    gesamt=0.
    vorlage=0
    for q in quellen:
        if q["tonspur"]:gesamt+=q["bis"]-q["von"]
        ende=q["von"]
        for a,b in sorted(q["ton"]):
            dauer+=max(0.,b-max(a,ende))
            ende=max(ende,b)
        vorlage+=len(q["details"])
    angaben=[titel,str(bilder)+(" Bild" if bilder==1 else " Bilder")]
    if dauer:angaben.append(f"{dauer:.1f} von {gesamt:.1f} s Ton".replace('.',','))
    if vorlage:angaben.append(str(vorlage)+(" Abruf" if vorlage==1 else " Abrufe"))
    fortschritt(" · ".join(angaben))

def auftragsprozess(survey):
    # Den Prozess und nur seine Kindprozesse an diesen Auftrag binden.
    # Bei Abbruch in SURVEY schließt Windows den letzten Job-Handle und
    # beendet damit auch den zur Begehung gestarteten Codex-Client.
    if os.name!="nt":
        return
    import ctypes as c
    from ctypes import wintypes as w
    class Grenzen(c.Structure):
        _fields_=[("zeiten",c.c_longlong*2),("flags",w.DWORD),("speicher",c.c_size_t*2),
            ("prozesse",w.DWORD),("affinitaet",c.c_size_t),("prio",w.DWORD*2),
            ("io",c.c_ulonglong*6),("prozess_job",c.c_size_t*4)]
    api=c.WinDLL("kernel32",use_last_error=True)
    api.CreateJobObjectW.restype=w.HANDLE
    api.SetInformationJobObject.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD]
    api.AssignProcessToJobObject.argtypes=[w.HANDLE,w.HANDLE]
    api.GetCurrentProcess.restype=w.HANDLE
    api.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD]
    api.OpenProcess.restype=w.HANDLE
    api.WaitForSingleObject.argtypes=[w.HANDLE,w.DWORD]
    api.WaitForSingleObject.restype=w.DWORD
    job=api.CreateJobObjectW(None,None)
    grenze=Grenzen()
    grenze.flags=0x2000
    if not (job and api.SetInformationJobObject(job,9,c.byref(grenze),c.sizeof(grenze))
            and api.AssignProcessToJobObject(job,api.GetCurrentProcess())):
        raise Fehler("Windows konnte den abbruchfähigen Auftrag nicht starten. "+str(c.WinError(c.get_last_error())))

    # Eine Windows-Venv kann einen zusätzlichen Python-Starter verwenden.
    # Auch dessen Abbruch oder das Schließen von SURVEY beendet den Auftrag.
    def beobachten(handle):
        if api.WaitForSingleObject(handle,0xffffffff)==0:
            os._exit(5)
    for pid in {os.getppid(),survey}:
        handle=api.OpenProcess(0x00100000,False,pid)
        pruefen(handle,"Der Aufrufer der Begehung ist nicht mehr verfügbar.")
        threading.Thread(target=beobachten,args=(handle,),daemon=True).start()

class Server:
    def __init__(self,programm,direkt=False):
        self.direkt=direkt
        self.events=queue.Queue()
        self.id=0
        self.turn=None
        self.ende=None
        self.text=""
        self.verbrauch={}
        self.leser=None
        selbst=Path.cwd()
        # Keine Schlüssel und keine Umleitung an einen anderen Modellanbieter.
        env=os.environ.copy()
        for k in ("OPENAI_API_KEY","OPENAI_BASE_URL","CODEX_API_KEY","CODEX_THREAD_ID","CODEX_INTERNAL_ORIGINATOR_OVERRIDE"):
            env.pop(k,None)
        self.start=time.monotonic()
        opts=['features.shell_tool=false','features.hooks=false','web_search="disabled"',
            'mcp_servers={}','features.multi_agent=false','apps._default.enabled=false',
            'features.apps='+("true" if direkt else "false")]
        if direkt:opts.append('apps.'+CONNECTOR+'.enabled=true')
        self.proc=subprocess.Popen([programm,'app-server','--listen','stdio://',
            *[a for v in opts for a in ('-c',v)]],env=env,cwd=selbst,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0))
        threading.Thread(target=self.pumpe,daemon=True).start()

    def pumpe(self):
        try:
            for line in self.proc.stdout:
                if line.startswith(b"{"):
                    self.events.put(json.loads(line))
        finally:
            self.events.put(None)

    def send(self,r):
        self.proc.stdin.write((json.dumps(r,ensure_ascii=False,separators=(',',':'))+'\n').encode('utf-8'))
        self.proc.stdin.flush()

    def next(self,ende):
        try:
            r=self.events.get(timeout=max(.01,ende-time.monotonic()))
        except queue.Empty:
            raise Fehler("Zeitlimit im Codex App Server. Anmeldung und Verbindung prüfen.")
        pruefen(r is not None,"Codex App Server beendet. Eine aktuelle Codex CLI mit ChatGPT-Login erforderlich.")
        if "method" not in r:
            return r
        name,p=r['method'],r.get("params") or {}
        if "id" in r:
            if name=='item/tool/call' and p.get('threadId')==self.auswertung and p.get('tool')==LESER["name"] and self.leser:
                try:
                    result=self.leser.ausschnitt(p['arguments'])
                    pruefen(result,"Keine auswertbaren Medien in diesem Zeitfenster.")
                    self.send(dict(id=r['id'],result=dict(success=True,contentItems=result)))
                    status(self.leser.quellen,"Ausschnitt übermittelt")
                except (Fehler,ValueError,TypeError,KeyError) as e:
                    self.send(dict(id=r['id'],result=dict(success=False,contentItems=[text(sicher(e))])))
            else:
                self.send(dict(id=r["id"],error=dict(code=-32601,message="Für diesen Prüfauftrag nicht freigegeben.")))
        elif p.get("threadId")==self.auswertung and self.auswertung:
            if name=="item/completed" and p['item']['type']=="mcpToolCall":
                self.werkzeug(p['item'])
            if name=="item/completed" and p['item']['type']=="agentMessage":
                self.text=p["item"]["text"]
            if name=="thread/tokenUsage/updated":
                self.verbrauch=p["tokenUsage"]["total"]
            if name=="turn/completed":
                self.ende=p['turn']
        return None

    def request(self,m,parameter,zeit=150):
        self.id+=1
        nr=self.id
        self.send(dict(id=nr,method=m,params=parameter))
        ende=time.monotonic()+zeit
        while True:
            r=self.next(ende)
            if r is not None and r.get("id")==nr:
                if r.get("error"):
                    raise Fehler(m+" · "+sicher(r["error"].get("message","Keine Antwort")))
                return r.get("result") or {}

    def thread(self,**kwargs):
        if not self.direkt:kwargs["environments"]=[]
        r=self.request('thread/start',dict(model=MODELL,modelProvider="openai",allowProviderModelFallback=False,
            approvalPolicy="never",sandbox="read-only",ephemeral=True,selectedCapabilityRoots=[],**kwargs))
        pruefen(r.get("model")==MODELL and r.get("modelProvider")=="openai","GPT-6.3 über OpenAI nicht verfügbar.")
        return r["thread"]["id"]

    def verbinden(self):
        self.auswertung=None
        self.request("initialize",dict(clientInfo=dict(name="kionov-survey",version="0.1.0"),
            capabilities=dict(experimentalApi=True)))
        self.send(dict(method="initialized"))
        info=self.request("account/read",dict(refreshToken=False))
        pruefen((info.get('account') or {}).get('type')=="chatgpt","Mit ChatGPT in der lokalen Codex CLI anmelden.")
    def datei_anmelden(self,job,datei,q):
        # Nur die unveränderte Arbeitskopie in einem getrennten Kontext.
        # Der Client übersetzt einen lokalen Pfad in die Video-Referenz des Kontos.
        self.datei=datei
        self.meta=None
        self.auswertung=self.thread(cwd=str(Path.cwd()),baseInstructions=
            "Du bist der KI-Agent in KIONOV.survey. Verwende nur OpenAI Video Understanding für die ausgewählte Aufnahme.")
        bitte=("Rufe für SURVEY genau einmal video_understanding.get_metadata mit dem unten angegebenen "
            "vollständigen Pfad auf. Keine Bild- oder Tonauswertung in diesem technischen Schritt, "
            "keine weiteren Werkzeuge, keine weiteren Dateien, kein video_view. "
            "Antworte nur mit der Dauer oder dem Fehler. Pfad zum ausgewählten Original:\n"+str(datei))
        self.request("turn/start",dict(threadId=self.auswertung,model=MODELL,effort=job["stufe"],
            input=[dict(type="text",text=bitte)]))
        ende=self.start+600
        while self.ende is None:
            pruefen(time.monotonic()<ende,"Video konnte nicht rechtzeitig bereitgestellt werden.")
            self.next(ende)
        pruefen(self.ende.get('status')=='completed' and self.meta,
            "Original konnte nicht geöffnet werden. Video Understanding und ChatGPT-Anmeldung prüfen. "+sicher(self.text))
        meta=self.meta
        self.ref=meta.get("source_ref")
        pruefen(isinstance(self.ref,str) and self.ref.startswith("sediment://file_") and
            abs(sekunden(meta["duration_seconds"])-q["bis"])<max(.4,q["bis"]*.01)
            and meta["has_audio"]==q["tonspur"],"Laufzeit, Tonspur oder Videoreferenz der Antwort stimmt nicht.")
        q["bis"]=sekunden(meta["duration_seconds"])
        fortschritt(f"Original geöffnet · {q['bis']:.1f} Sekunden".replace(".",","))
        return dict(lauf=self.auswertung,verbrauch=self.zaehler(),dauer_ms=round((time.monotonic()-self.start)*1000.))

    def werkzeug(self,it):
        pruefen(self.direkt and it.get("server")=="codex_apps" and
            it.get("tool")=="video_understanding.get_metadata","Unzulässiges Werkzeug bei der Bereitstellung.")
        parameter=aus_json(it.get("arguments"))
        pruefen(self.meta is None and Path(parameter.get("path","")).resolve()==self.datei.resolve(),
            "Das gewählte Original stimmt nicht mit dem Auftrag überein.")
        if it.get("status")=="completed":
            self.meta=kopf(it)

    def seite(self,arg):
        # Die Ereignisanzeige eines Modelllaufs kürzt große Ergebnisse. Nur
        # das vollständige Werkzeugresultat liefert belastbare Zeitmarken.
        r=self.request("mcpServer/tool/call",dict(threadId=self.auswertung,
            server="codex_apps",tool="video_understanding.video_view",
            arguments=dict(source_ref=self.ref,**arg)),240)
        if r.get("isError"):
            meldung=next((x.get("text") for x in r.get("content",[]) if x.get("type")=="text"),"")
            raise Fehler("Video Understanding · "+sicher(meldung))
        return r["content"]

    def fragen(self,job,inhalt,leser):
        self.leser=leser if job["video"] in ("leser","original") else None
        self.auswertung=self.thread(isolatedDynamicTools=True,
            baseInstructions="Du bist der KI-Agent in KIONOV.survey. Prüfe nur die angehängten Aufnahmen und Modellbezüge.",
            developerInstructions=job["regel"],dynamicTools=[LESER] if self.leser else [])
        self.request("turn/start",dict(threadId=self.auswertung,model=MODELL,effort=job["stufe"],
            input=inhalt,outputSchema=ERGEBNIS),300)
        status(leser.quellen,"An das Modell übermittelt")
        ende=self.start+3480
        while self.ende is None:
            pruefen(time.monotonic()<ende,"Zeitlimit der Sichtung erreicht.")
            self.next(ende)
        if self.ende.get('status')!='completed':
            raise Fehler("KI-Agent · "+sicher((self.ende.get('error') or {}).get('message','Prüfung abgebrochen.')))
        try:
            r=json.loads(self.text)
        except ValueError:
            raise Fehler("Keine strukturierte Antwort zu den Aufnahmen. Keine Änderung.")
        return dict(lauf=self.auswertung,verbrauch=self.zaehler(),ergebnis=r)

    def zaehler(self):
        u=self.verbrauch
        return {k:u[v] for k,v in [('input_tokens','inputTokens'),('output_tokens','outputTokens'),
            ('reasoning_output_tokens','reasoningOutputTokens')] if v in u}

    def schliessen(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(3)
        except (OSError,subprocess.TimeoutExpired):
            self.proc.terminate()
            try:self.proc.wait(3)
            except subprocess.TimeoutExpired:self.proc.kill()

def sekunden(wert):
    pruefen(type(wert) in (float,int) and math.isfinite(wert) and wert>=0.,"Ungültige Filmsekunde.")
    return float(wert)

def data_url(mime,data):
    return "data:"+mime+";base64,"+base64.b64encode(data).decode('ascii')

def bilddaten(mime,data):
    return {"type":"inputImage","imageUrl":data_url(mime,data)}

def bildzeit(q):
    return round(q,4)

def videoinfo(path):
    try:
        import av
    except ImportError:
        raise Fehler("Für Bild und Ton das Paket av in der lokalen SURVEY-Python-Umgebung ergänzen.")
    with av.open(str(path),options={"protocol_whitelist":"file"}) as c:
        pruefen(c.streams.video,"Keine Videospur gefunden.")
        v=c.streams.video[0]
        dauer=float(v.duration*v.time_base) if v.duration and v.time_base else (c.duration or 0.)/av.time_base
        if c.streams.audio:
            audio=c.streams.audio[0]
            if audio.duration is not None and audio.time_base:
                t0=float((v.start_time or 0)*v.time_base)
                ende=float(((audio.start_time or 0)+audio.duration)*audio.time_base)-t0
                dauer=max(dauer,ende)
        pruefen(math.isfinite(dauer) and dauer>0. and v.width*v.height<=70_000_000,"Dauer oder Auflösung des Videos ungültig.")
        return dauer,bool(c.streams.audio)

def tonspur(path,von,bis):
    # Keine Stille erfinden, auch bei später einsetzendem oder abreißendem Ton.
    # Zeitbasis wie beim zugehörigen Bild, einschließlich Bild-/Tonversatz.
    import av
    rate=16000
    mit=[]
    with av.open(str(path),options={"protocol_whitelist":"file"}) as c:
        if not c.streams.audio:
            return []
        audio=c.streams.audio[0]
        video=c.streams.video[0]
        null=float((video.start_time or 0)*video.time_base)
        if von>2.:
            c.seek(int((null+von-1.5)*av.time_base),backward=True)
        rs=av.AudioResampler(format="s16",layout="mono",rate=rate)
        start=ende=None
        daten=bytearray()
        def fertig():
            if len(daten)>=400:
                buf=io.BytesIO()
                with wave.open(buf,'wb') as w:
                    w.setnchannels(1)
                    w.setframerate(rate)
                    w.setsampwidth(2)
                    w.writeframes(bytes(daten))
                mit.append((start/rate,ende/rate,buf.getvalue()))
            daten.clear()
        import itertools
        for frame in itertools.chain(c.decode(audio),[None]):
            for f in rs.resample(frame):
                if f.pts is None or f.time_base is None:
                    pruefen(ende is not None,"Zeitbezug der Tonspur fehlt.")
                    ix=ende
                else:
                    ix=round((float(f.pts*f.time_base)-null)*rate)
                lo=max(round(von*rate),ix,ende or 0)
                hi=min(round(bis*rate),ix+f.samples)
                if hi<=lo:
                    continue
                if ende is None or lo>ende+1 or len(daten)>=2*rate*60:
                    fertig()
                    start=lo
                daten.extend(bytes(f.planes[0])[2*(lo-ix):2*(hi-ix)])
                ende=hi
            if ende is not None and ende>=round(bis*rate):
                break
            if frame and frame.pts is not None and frame.time_base and float(frame.pts*frame.time_base)-null>bis+1:
                break
        fertig()
    pruefen(len(mit)<=64,"Viele Lücken im Ton. Kürzeren Zeitabschnitt wählen.")
    return mit

def ueberblick(dauer):
    return min(36,max(10,math.ceil(dauer/5.)))

def bilder_lesen(path,von,bis,fps,limit):
    import cv2 as cv
    cv.setNumThreads(1)
    clip=cv.VideoCapture(str(path))
    try:
        rate=clip.get(cv.CAP_PROP_FPS)
        pruefen(clip.isOpened() and math.isfinite(rate) and rate>0,"Videostrom nicht lesbar.")
        if von>1:clip.set(cv.CAP_PROP_POS_MSEC,(von-1.)*1000.)
        naechste=von
        frames=[]
        while clip.grab():
            s=clip.get(cv.CAP_PROP_POS_MSEC)/1000.
            if not math.isfinite(s) or s<=0:
                s=(clip.get(cv.CAP_PROP_POS_FRAMES)-1)/rate
            if s+0.0005<naechste:continue
            if s>=bis-0.0005:break
            ok,bild=clip.retrieve()
            if not ok:continue
            if max(bild.shape[:2])>1536:
                faktor=1536/max(bild.shape[:2])
                bild=cv.resize(bild,None,fx=faktor,fy=faktor,interpolation=cv.INTER_AREA)
            ok,folge=cv.imencode(".jpg",bild,[cv.IMWRITE_JPEG_QUALITY,94])
            if not ok:continue
            frames.append((s,bytes(folge)))
            naechste=max(naechste+1./fps,s+0.5/fps)
            if len(frames)>=limit:break
        return frames
    finally:
        clip.release()

def foto(path):
    from PIL import Image,ImageOps
    with Image.open(path) as raw:
        pruefen(raw.width*raw.height<=70_000_000,"Das Bild ist zu groß.")
        img=ImageOps.exif_transpose(raw).convert('RGB')
        img.thumbnail((2200,2200))
        data=io.BytesIO()
        img.save(data,format="JPEG",quality=95)
        return bilddaten("image/jpeg",data.getvalue())

class Leser:
    def __init__(self,server,job):
        self.server=server
        self.job=job
        self.quellen=[]
        self.pfade=[]
        self.gesamt=0
        self.tonbytes=0
        self.anfragen=0

    def pruefen(self):
        for p,q in zip(self.pfade,self.quellen):
            pruefen(sha(p)==q['sha'],"Original hat sich während des Vorgangs geändert.")

    def ton(self,q,von,bis,blob):
        pruefen(von>=q["von"]-.05 and bis<=q["bis"]+.05 and bis>von,"Ton außerhalb des gewählten Zeitabschnitts.")
        self.tonbytes+=len(blob)
        pruefen(self.tonbytes<=LIMIT_TON and len(blob)<36*1024*1024,
            "Ton zu umfangreich. Einen kürzeren Zeitabschnitt wählen.")
        q["ton"].append([bildzeit(max(q["von"],von)),bildzeit(min(q["bis"],bis))])
        return [text(f"Medium {q['nr']} · Originalton {von:.3f} bis {bis:.3f} Sekunden."),
            {"type":"inputAudio","audioUrl":data_url("audio/wav",blob)}]

    def bild(self,q,zeit,inhalt):
        pruefen(zeit>=q["von"]-.05 and zeit<=q["bis"]+.05,"Bild außerhalb des Zeitabschnitts.")
        q['bildzeiten'].append(bildzeit(zeit))
        return [text(f"Medium {q['nr']} · Bild bei {zeit:.3f} Sekunden."),inhalt]

    def lokal(self,q,von,bis,fps,ton,standbilder=None,detail=False):
        p=self.pfade[q['nr']-1]
        aus=[]
        if standbilder is not None:
            for img in standbilder:
                datei=eingang(img["pfad"])
                zeit=sekunden(img["zeit"])
                aus.append(text("Beleg #"+str(img["nr"])))
                aus+=self.bild(q,zeit,foto(datei))
        else:
            for zeit,blob in bilder_lesen(p,von,bis,fps,12 if detail else 48):
                aus+=self.bild(q,zeit,bilddaten("image/jpeg",blob))
        if ton and q['tonspur']:
            for a,b,w in tonspur(p,von,bis):
                aus+=self.ton(q,a,b,w)
        return aus

    def original(self,q,a,b,f,ton,detail=False):
        teile=[]
        medien=["frames"] if f else []
        if ton and q["tonspur"]:medien.append("audio")
        arg=dict(start=a,end=b,modalities=medien)
        if f:arg.update(fps=f,resolution=720 if detail else 480)
        gesehen=set()
        ausgang=len(q["bildzeiten"])
        while True:
            pruefen(len(gesehen)<120,"Zu viele Seiten. Für einen Ausschnitt den lokalen Leser wählen.")
            seite=self.server.seite(arg)
            pruefen(seite and seite[0]["type"]=="text","Kopf des Videowerkzeugs fehlt.")
            kopf=aus_json(seite[0]["text"])
            pruefen(abs(sekunden(kopf.get("duration_seconds"))-q["bis"])<.05 and
                kopf.get("has_audio")==q["tonspur"],"Videowerkzeug meldet abweichende Quelldaten.")
            n=len(q["bildzeiten"])
            vorher=len(q["ton"])
            zeile=None
            for v in seite[1:]:
                art=v["type"]
                if art=="text":
                    zeile=v.get("text","")
                    continue
                pruefen(zeile and art in ("image","audio"),"Medienblock ohne Zeitangabe.")
                blob=medienblock(v)
                pruefen(blob,"Videowerkzeug hat einen unvollständigen Medienblock geliefert.")
                if art=="image":
                    t=zeitwert(zeile,r"(?:timestamp_seconds|timestamp|frame at|time_seconds|time|at )")
                    mime=v.get("mimeType") or v.get("mime_type")
                    pruefen(f and mime in ("image/png","image/jpeg","image/webp")
                            and t is not None and a-.05<=t<=b+.05,"Bild außerhalb des Auftrags.")
                    teile+=self.bild(q,t,bilddaten(mime,blob))
                else:
                    t=zeitwert(zeile,r"(?:start_seconds|start|from|audio at|audio \[)")
                    pruefen(ton and t is not None and a-.05<=t<b,"Ton außerhalb des Auftrags.")
                    with wave.open(io.BytesIO(blob),'rb') as w:
                        dauer=w.getnframes()/w.getframerate()
                        pruefen(w.getnframes()*w.getnchannels()*w.getsampwidth()<=len(blob),"Ton unvollständig.")
                    pruefen(t+dauer<=b+.05,"Tonabschnitt länger als angefordert.")
                    teile+=self.ton(q,t,min(b,t+dauer),blob)
                zeile=None
            count=len(q["bildzeiten"])-n
            pruefen(count==kopf.get("frame_count",0),"Die gemeldeten Bildzeiten sind unvollständig.")
            if count or vorher!=len(q["ton"]):
                q["details"].append([a,b,float(count)])
                status(self.quellen,"Vom Videowerkzeug abgerufen")
            prior=kopf.get("next_cursor")
            if not prior:break
            pruefen(isinstance(prior,str) and prior not in gesehen,"Videowerkzeug wiederholt dieselbe Seite.")
            gesehen.add(prior)
            arg["cursor"]=prior
        if detail:
            pruefen(len(q["bildzeiten"])-ausgang<=12,"Zu viele Bilder. Kleineren Ausschnitt wählen.")
        return teile

    def ausschnitt(self,arg):
        self.anfragen+=1
        pruefen(self.anfragen<=12,"Weitere Ausschnitte in einem Folgeauftrag prüfen.")
        n=arg["medium"]
        pruefen(type(n)==int and 1<=n<=len(self.quellen),"Medium nicht angehängt.")
        q=self.quellen[n-1]
        a,b,f=map(sekunden,[arg["von"],arg["bis"],arg["fps"]])
        pruefen(q["weg"] in ("leser","original") and q['von']<=a<b<=q["bis"]+.0005 and
                0.<f<=6. and b-a<=30. and (b-a)*f<=12.00001,"Zeitspanne oder Bildanzahl außerhalb des Auftrags.")
        pruefen(type(arg.get("ton"))==bool,"Tonauswahl prüfen.")
        ton=arg["ton"]
        pruefen(not ton or self.job["ton"],"Ton für diesen Auftrag ausgeschaltet.")
        return self.nachsehen(q,a,min(b,q["bis"]),f,ton)

    def nachsehen(self,q,a,b,f,ton):
        vorher=len(q["bildzeiten"])
        details=len(q["details"])
        nton=len(q["ton"])
        umfang=self.gesamt,self.tonbytes
        try:
            v=self.fenster(q,a,b,f,ton,detail=True)
        except Exception:
            # Nie eine verworfene Werkzeugantwort als gelieferten Beleg zählen.
            del q["bildzeiten"][vorher:]
            del q["ton"][nton:]
            del q["details"][details:]
            self.gesamt,self.tonbytes=umfang
            raise
        if q["weg"]!="original" and v:q['details'].append([a,b,float(len(q["bildzeiten"])-vorher)])
        return v

    def fenster(self,q,a,b,f,ton,bilder=None,detail=False):
        if q["weg"]=="original":
            teile=self.original(q,a,b,f,ton,detail)
        else:
            teile=self.lokal(q,a,b,f,ton,bilder,detail)
        self.gesamt+=sum(len(t.get("imageUrl",""))+len(t.get("audioUrl","")) for t in teile)
        pruefen(self.gesamt<120*1024*1024,"Medien zu umfangreich. Ausschnitt verkleinern.")
        return teile

    def laden(self):
        job=self.job
        anhang=[]
        neben=[]
        for i,k in enumerate(job["dateien"],1):
            p=eingang(k["pfad"])
            self.pfade.append(p)
            q=dict(nr=i,sha=k["sha"],name=k["name"],weg="foto",von=0.,bis=0.,
                   tonspur=False,ton=[],bildzeiten=[],details=[],bilder=[b['nr'] for b in k["bilder"]])
            self.quellen.append(q)
            pruefen(sha(p)==q['sha'],"Prüfwert des Originalbelegs stimmt nicht mehr.")
            if not k["film"]:
                pruefen(len(k["bilder"])==1,"Fotobeleg ist nicht eindeutig.")
                anhang+=[text(f"Medium {i} · Foto · Beleg #{q['bilder'][0]}"),foto(p)]
                continue
            dauer,q["tonspur"]=videoinfo(p)
            q["von"]=sekunden(k["von"])
            q["bis"]=min(float(k["bis"]) if k["bis"] is not None else dauer,dauer)
            q["weg"]=job["video"]
            a,b=q["von"],q["bis"]
            pruefen(b>a,"Zeitfenster außerhalb des Videos.")
            pruefen(not job["ton"] or not q["tonspur"] or b-a<=1200.,
                "Für den vollständigen Ton Abschnitte von höchstens 20 Minuten wählen.")
            if q["weg"]=="original":
                pruefen(p.suffix.lower() in (".mp4",".webm") and len(job["dateien"])==1 and
                        job["ton"] and not a and k["bis"] is None,
                        "Für den Direktversuch genau eine ganze MP4- oder WebM-Datei mit Ton wählen.")
                return None
            pruefen(q["weg"] in ("bildfolge","leser"),"Videoweg prüfen.")
            anhang.append(text(f"Medium {i} · Video · von {a:.3f} bis {b:.3f} Sekunden."))
            filme=sum(1 for x in job["dateien"] if x["film"])
            anzahl=min(ueberblick(b-a),(48-len(job["dateien"])+filme)//filme)
            v=self.fenster(q,a,b,min(4.,anzahl/(b-a)),job["ton"],k['bilder'] if q["weg"]=="bildfolge" else None)
            if q["weg"]=="leser" and q["bildzeiten"] and b-q["bildzeiten"][-1]>2. and anzahl+1<=(48-len(job["dateien"])+filme)//filme:
                v+=self.fenster(q,max(a,b-1.5),b,.5,False)
            pruefen(q["bildzeiten"],"Keine Bilder aus dem Zeitfenster.")
            if job["ton"] and q["tonspur"] and not q["ton"]:
                neben.append(f"Medium {i} · Im Ausschnitt fehlen verwertbare Audiodaten.")
            anhang+=v
        pruefen(self.quellen,"Keine Anhänge.")
        pruefen(self.tonbytes<=LIMIT_TON and sum(len(q["bildzeiten"]) or 1 for q in self.quellen)<=48,
                "Höchstens 48 Anfangsbilder je Medienauftrag. Weniger Dateien oder Zeitpunkte wählen.")
        return self.eingabe(anhang,neben)

    def eingabe(self,anhang,neben):
        self.pruefen()
        eingabe=auftragstext(self.job,self.quellen,neben)
        inhalt=[dict(type="text",text=eingabe)]
        for t in anhang:
            if t['type']=='inputText':
                inhalt.append(dict(type="text",text=t['text']))
            elif t['type']=='inputImage':
                inhalt.append(dict(type="image",url=t["imageUrl"]))
            else:
                inhalt.append(dict(type="audio",url=t["audioUrl"]))
        return inhalt

def auftragstext(job,quellen,neben):
    beleg=[{k:v for k,v in q.items() if k not in ["sha","details","name"]} for q in quellen]
    return "SURVEY, Eingabe als Daten:\n"+json.dumps(dict(kontext=job["kontext"],medien=beleg,hinweise=neben),
        ensure_ascii=False,separators=(',',':'))

def aus_json(daten):
    if isinstance(daten,str):
        try:return json.loads(daten)
        except ValueError:return {}
    return daten if isinstance(daten,dict) else {}

def kopf(item):
    result=item.get("result") or {}
    d=result.get("structured_content") or result.get("structuredContent")
    if not d:
        for obj in result.get("content",[]):
            if obj.get("type")=="text":
                d=aus_json(obj.get("text"))
                if d:break
    return d or {}

def medienblock(b):
    daten=b.get('data')
    if not daten:return None
    try:return base64.b64decode(daten,validate=True)
    except ValueError:return None

def zeitwert(s,muster):
    match=re.search(muster+r'[^0-9\n]{0,15}([0-9]+(?:[.,][0-9]+)?)',s,re.IGNORECASE)
    return float(match.group(1).replace(',','.')) if match else None

def lokalzeiten(p,zeiten):
    # Die vom Videowerkzeug gelieferten Zeitmarken können gerundet sein.
    # Für die spätere Originalansicht nur tatsächlich auffindbare Frames
    # mit lokalem Zeitstempel im Register ablegen. Keine Bildauswertung.
    import cv2 as cv
    cv.setNumThreads(1)
    clip=cv.VideoCapture(str(p))
    try:
        rate=clip.get(cv.CAP_PROP_FPS)
        pruefen(clip.isOpened() and math.isfinite(rate) and rate>0,"Zeitregister des Films nicht lesbar.")
        ziel=sorted(set(zeiten))
        aus=[]
        gross=min(.125,.65/rate+.002)
        i=0
        alt=None
        while i<len(ziel) and clip.grab():
            t=clip.get(cv.CAP_PROP_POS_MSEC)/1000.
            if t<=0. or not math.isfinite(t):t=(clip.get(cv.CAP_PROP_POS_FRAMES)-1)/rate
            while i<len(ziel) and ziel[i]<=t:
                k=ziel[i]
                z=alt if alt is not None and abs(alt-k)<abs(t-k) else t
                if abs(z-k)<=gross:aus.append([k,round(z,3)])
                i+=1
            alt=t
        for k in ziel[i:]:
            if alt is not None and abs(alt-k)<=gross:aus.append([k,round(alt,3)])
        return aus
    finally:
        clip.release()

def fehlender_ton(q):
    # Die Bild- und Tonseiten können getrennte Grenzen haben. Aus einem
    # abgerufenen Zeitfenster folgt noch kein lückenloser Ton.
    ende=q["von"]
    for a,b in sorted(q["ton"]):
        if a-ende>.05:
            yield ende,a
        ende=max(ende,b)
    if q["bis"]-ende>.05:
        yield ende,q["bis"]

def ergaenze_ton(leser,q,teile,neben):
    # Fehlende Abschnitte einmal gezielt am selben Original nachsehen.
    # Keinen Quellenwechsel oder Ausschnitt aus einem anderen Film zulassen.
    if not q["tonspur"]:return
    luecken=list(fehlender_ton(q))
    for a,b in luecken[:12]:
        fortschritt(f"Ton im Original nachfordern · {a:.2f} bis {b:.2f} s".replace(".",","))
        try:
            teile+=leser.nachsehen(q,a,b,0.,True)
        except Fehler:
            neben.append(f"Tonabruf {a:.2f}–{b:.2f} s fehlgeschlagen. Keine Aussage zu diesem Abschnitt.")
    for a,b in fehlender_ton(q):
        neben.append(f"Ton im Original von {a:.3f} bis {b:.3f} Sekunden nicht belegt.")

def video_direkt(job,leser):
    """Der Agent öffnet ein ungekürztes Original mit OpenAI Video Understanding.
    Die räumliche Interpretation erhält die überprüften Medienteile und darf
    beim selben Original gezielt Zeitfenster nachfordern."""
    import shutil
    q=leser.quellen[0]
    p=leser.pfade[0]
    datei=Path.cwd()/("Aufnahme"+p.suffix.lower())
    pruefen(not datei.exists(),"Temporärer Filmname bereits belegt.")
    pruefen(p.stat().st_size+70*1024*1024<shutil.disk_usage(Path.cwd()).free,
        "Kein Platz für eine getrennte Arbeitskopie. Den Leser für lokale Ausschnitte wählen.")
    with p.open("rb") as src,datei.open("xb") as dst:
        shutil.copyfileobj(src,dst,1024*1024)
    pruefen(sha(datei)==q["sha"],"Arbeitskopie weicht vom Video ab.")
    fortschritt("Video wird über das angemeldete ChatGPT-Konto bereitgestellt")
    dienst=Server(job["codex"],direkt=True)
    try:
        dienst.verbinden()
        vor=dienst.datei_anmelden(job,datei,q)
        leser.server=dienst
        pruefen(sha(datei)==q["sha"],"Videokopie während der Sichtung verändert.")
        pruefen(q["bis"]<=1200.,"Für längere Filme den lokalen Leser abschnittsweise nutzen.")
        bilder=ueberblick(q["bis"])
        teile=leser.fenster(q,0.,q["bis"],min(4.,bilder/q["bis"]),True)
        pruefen(q["bildzeiten"],"Keine abrufbaren Bilder im Original.")
        neben=["Vollständiges Original bei OpenAI Video Understanding. Die Bildzeiten sind Stichproben. "
            "Mit video_ausschnitt kannst du gezielt am selben Film nachsehen. Keine Wiederholung des gesamten Rundgangs."]
        ergaenze_ton(leser,q,teile,neben)
        # Auch den Filmschluss prüfen, falls das Raster vorher endet.
        ende=min(q["bis"],dienst.meta.get("video_duration_seconds") or q["bis"])
        if ende-q["bildzeiten"][-1]>2.0:
            try:
                teile+=leser.nachsehen(q,max(0.,ende-1.6),ende,1.,False)
            except Fehler:
                neben.append(f"Letzter Abruf fehlgeschlagen. Bilder nur bis {q['bildzeiten'][-1]:.3f} s.")
        pruefen(not q["tonspur"] or q["ton"],
            "Keine nachweisbare Tonspur im Werkzeugergebnis. Für Bild und Ton den lokalen Leser wählen.")
        inhalt=leser.eingabe(teile,neben)
        ausgabe=bewertung(job,leser,inhalt)
        ausgabe["vorbereitung"]=vor
        status([q],"Zeitmarken mit dem Original abgleichen")
        q["lokalzeiten"]=lokalzeiten(p,q["bildzeiten"])
        pruefen(sha(datei)==q["sha"],"Videokopie während der Sichtung verändert.")
        return ausgabe
    finally:
        dienst.schliessen()

def bewertung(job,leser,inhalt):
    if "ziel" in job:
        import runpy
        adapter=runpy.run_path(str(Path(__file__).with_name("modellserver.py")))
        werkzeug=LESER if job["video"]=="leser" else None
        status(leser.quellen,"Modellserver · Begehung prüfen")
        try:
            result=adapter["begehung"](job["ziel"],job["regel"],inhalt,leser,ERGEBNIS,werkzeug)
        except adapter["Verbindungsfehler"] as e:
            raise Fehler(str(e)) from None
        except Fehler:
            raise
        except Exception:
            raise Fehler("Die Antwort des Modellservers ist für die Begehung unvollständig.") from None
        leser.pruefen()
        return result
    s=Server(job["codex"])
    try:
        s.verbinden()
        result=s.fragen(job,inhalt,leser)
    finally:
        s.schliessen()
    leser.pruefen()
    return result

def ausfuehren(job):
    pruefen(("ziel" in job) != ("codex" in job), "Eindeutige Verbindung auswählen.")
    if "ziel" in job:
        pruefen(job["video"] in ("leser","bildfolge"),"Für diesen Server eine Bildfolge oder den Videoleser wählen.")
    else:
        pruefen(job["stufe"] in WAHL and job["video"] in ("original","leser","bildfolge"),"Auftrag oder Denkstufe prüfen.")
    for k in ("OPENAI_API_KEY","OPENAI_BASE_URL","CODEX_API_KEY","CODEX_THREAD_ID","CODEX_INTERNAL_ORIGINATOR_OVERRIDE"):
        os.environ.pop(k,None)
    auftragsprozess(job["survey"])
    fortschritt("Dateien, Zeitbereich und Tonspur prüfen")
    leser=Leser(None,job)
    inhalt=leser.laden()
    if inhalt is None:
        result=video_direkt(job,leser)
    else:
        result=bewertung(job,leser,inhalt)
    result["quellen"]=leser.quellen
    return result

if __name__=="__main__":
    try:
        ergebnis=ausfuehren(json.load(sys.stdin))
        print(json.dumps(ergebnis,ensure_ascii=False,allow_nan=False))
    except Exception as e:
        print(sicher(e) if isinstance(e,Fehler) else type(e).__name__+" · "+sicher(e),file=sys.stderr)
        sys.exit(1)
