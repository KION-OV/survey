let stream=null, session=null, motionOn=false, latestAngles=[null,null,null], latestForce=[null,null,null], lastEvent=0
const neat=n=>n!==null&&Number.isFinite(n)&&Math.abs(n)<100000?Math.round(n*1000)/1000:null
const angles=e=>{latestAngles=[e.alpha,e.beta,e.gamma].map(neat);lastEvent=performance.now();sample()}
const force=e=>{const a=e.accelerationIncludingGravity;if(a){latestForce=[a.x,a.y,a.z].map(neat);lastEvent=performance.now();sample()}}
function sample(){
  if(!session||session.finishing||!motionOn)return
  const t=Math.round(performance.now()-session.start), row=[...latestAngles,...latestForce]
  if(t>=0&&t-(session.meta.motion.at(-1)?.[0]??-100)>=100&&row.some(n=>n!==null)&&session.meta.motion.length<6000)session.meta.motion.push([t,...row])
}
function stopSensors(){
  removeEventListener('deviceorientation',angles);removeEventListener('devicemotion',force)
  motionOn=false;latestAngles=[null,null,null];latestForce=[null,null,null];lastEvent=0
}
// Kamera- und Sensorfreigaben können ohne Ergebnis offen bleiben. Ein
// später gestarteter Kamerastream darf nach dem Abbruch nicht weiterlaufen.
let pendingAccess=null
async function requestAccess(label,start,release=()=>{}){
  const gate=new AbortController()
  pendingAccess=gate
  progress(label,0,1)
  const wait=$('#board .progress')
  wait.querySelector('strong').textContent=label
  wait.querySelector('progress').removeAttribute('value')
  let timer
  try{
    return await new Promise((resolve,reject)=>{
      timer=setTimeout(()=>gate.abort(),45000)
      gate.signal.addEventListener('abort',()=>resolve(null),{once:true})
      Promise.resolve(start()).then(value=>{
        if(gate.signal.aborted)release(value)
        else resolve(value)
      },reject)
    })
  }finally{
    clearTimeout(timer)
    if(pendingAccess===gate)pendingAccess=null
  }
}
function stopTracks(source){
  if(source)for(const track of source.getTracks())track.stop()
}
function noPermission(){
  return de('Freigabe ausstehend. Erneut versuchen oder eine Datei wählen.','Autorizzazione in sospeso. Riprova o scegli un file.',"Permission is pending. Try again or choose a file.")
}
async function sensors(){
  if(motionOn){stopSensors();return}
  const possible=[globalThis.DeviceOrientationEvent,globalThis.DeviceMotionEvent].filter(Boolean)
  const grants=await requestAccess(de('Warte auf Sensorfreigabe','In attesa di accesso ai sensori',"Waiting for sensor access"),
    ()=>Promise.allSettled(possible.map(e=>e.requestPermission?e.requestPermission():'granted')))
  if(!grants||document.hidden){if(!cancelled&&!document.hidden)throw Error(noPermission());return}
  if(!grants.some(r=>r.value==='granted'))throw Error(de('Keine Sensorfreigabe. Die Blickrichtung lässt sich von Hand setzen.','Sensori non disponibili. Imposta la direzione manualmente.',"Sensor access unavailable. You can set the direction manually."))
  motionOn=true;addEventListener('deviceorientation',angles);addEventListener('devicemotion',force)
}
function quality(f){
  if(f.sharpness!==null&&f.sharpness<45)return de('Wenig Kontur. Schärfe prüfen.','Pochi dettagli. Verifica la nitidezza.',"Low detail. Check focus.")
  if(f.ext==='heic'||f.ext==='heif')return !f.width?de('Vorschau auf diesem Gerät nicht verfügbar.','Anteprima non disponibile su questo dispositivo.',"Preview unavailable on this device."):''
  return ''
}
async function inspect(file,ext){
  const res={width:0,height:0,sharpness:null}
  if(!formats[ext].startsWith('image/'))return res
  let bitmap,href
  try{
    if(globalThis.createImageBitmap)bitmap=await createImageBitmap(file)
    else {bitmap=new Image();bitmap.src=href=URL.createObjectURL(file);await bitmap.decode()}
    res.width=bitmap.width;res.height=bitmap.height
    const scale=Math.min(1,512/Math.max(res.width,res.height)),canvas=document.createElement('canvas')
    canvas.width=Math.max(1,Math.round(res.width*scale));canvas.height=Math.max(1,Math.round(res.height*scale))
    const ctx=canvas.getContext('2d',{willReadFrequently:true})
    ctx.drawImage(bitmap,0,0,canvas.width,canvas.height)
    const w=canvas.width,h=canvas.height,px=ctx.getImageData(0,0,w,h).data,g=new Float32Array(w*h)
    for(let i=0;i<g.length;i++)g[i]=(px[4*i]*.2126+px[4*i+1]*.7152+px[4*i+2]*.0722)
    if(w>2&&h>2){
      let sum=0,sq=0
      for(let y=1;y<h-1;y++)for(let x=1;x<w-1;x++){const i=y*w+x,edge=g[i-w]+g[i+w]+g[i-1]+g[i+1]-4*g[i];sum+=edge;sq+=edge*edge}
      const count=(w-2)*(h-2)
      res.sharpness=Math.max(0,Math.round((sq/count-(sum/count)**2)*100)/100)
    }
  }catch{
    if(!['heic','heif'].includes(ext))throw Error(de('Bild kann nicht dekodiert werden. Datei prüfen.','Immagine illeggibile. Controlla il file.',"Cannot decode image. Check the file."))
  }finally{if(bitmap?.close)bitmap.close();if(href)URL.revokeObjectURL(href)}
  return res
}
async function signature(file,ext){
  const b=new Uint8Array(await file.slice(0,512).arrayBuffer())
  const ascii=String.fromCharCode(...b),tag=ascii.slice(4,8)
  const ok=({jpg:ascii.startsWith('\xff\xd8\xff'),jpeg:ascii.startsWith('\xff\xd8\xff'),png:ascii.startsWith('\x89PNG\r\n\x1a\n'),mp4:tag==='ftyp',mov:['ftyp','wide','mdat','moov','free'].includes(tag),
    heif:tag==='ftyp',heic:tag==='ftyp',webm:ascii.startsWith('\x1a\x45\xdf\xa3'),ply:/^ply\r?\n/.test(ascii),e57:ascii.startsWith('ASTM-E57'),las:ascii.startsWith('LASF'),laz:ascii.startsWith('LASF'),xyz:!ascii.includes('\x00')&&/[0-9]/.test(ascii)})[ext]
  if(!ok)throw Error(de('Der Dateiinhalt passt nicht zum Format.','Il contenuto non corrisponde al formato.',"File contents do not match the format."))
}
async function addEvidence(file,source,owner,extra={},pid=null){
  if(current.id!==owner.project||!findArea(owner.area))throw Error(de('Projekt oder Ort hat sich geändert.','Il progetto o il luogo è cambiato.',"The project or location has changed."))
  if(!file.size||file.size+total(current)>MAX_TOTAL)throw Error(de('Leere oder zu große Datei.','File vuoto o troppo grande.',"File is empty or too large."))
  const ext=extra.ext||file.name?.split('.').pop().toLowerCase()||Object.keys(formats).find(e=>formats[e]===file.type)
  if(!Object.hasOwn(formats,ext))throw Error(de('Unbekannter Dateityp.','Tipo file non supportato.',"Unsupported file type."))
  await signature(file,ext)
  const checksum=await fingerprint(file,(_,i)=>{checked();if(i%8===0)progress(de('Prüfe Datei','Verifica file',"Checking file"),i*CHUNK,file.size)})
  if(current.captures.some(f=>f.checksum===checksum))throw Error(de('Diese Datei ist schon als Beleg vorhanden.','File già presente tra le prove.',"This file is already attached as evidence."))
  const now=Date.now(),info=await inspect(file,ext)
  const f={id:id(),area:owner.area,side:owner.side,name:file.name||('KIONOV-'+now+'.'+ext),ext,bytes:file.size,checksum,
    captured:file.lastModified>0?file.lastModified:now,source,motion:[],...info,...extra}
  // Echte Blobs ablegen, keine veränderlichen Referenzen auf Dateien des Betriebssystems.
  checked()
  const blob=new Blob([file],{type:formats[ext]})
  await update(p=>p.captures.push(f),[[f.id,blob]],[],pid)
  selectedItem=f.id
  return quality(f)
}
function destination(){return {project:current.id,area:selected,side:direction}}
function liveView(){
  const v=$('#camera')
  if(!v||!stream)return
  v.muted=true;v.playsInline=true;v.srcObject=stream
  monitorCamera(v)
  v.play().catch(()=>{if(document.contains(v))toast(de('Video antippen, um es zu starten.','Tocca il video per avviarlo.',"Tap the video to start playback."))})
}
async function startCamera(){
  if(stream){stopCamera();return}
  try{
    const opened=await requestAccess(de('Warte auf Kamerafreigabe','In attesa di accesso alla fotocamera',"Waiting for camera access"),
      ()=>navigator.mediaDevices.getUserMedia({video:{facingMode:{ideal:'environment'},width:{ideal:2560},height:{ideal:1920}},audio:false}),stopTracks)
    if(!opened)return cancelled||document.hidden?undefined:noPermission()
    if(document.hidden||cancelled){stopTracks(opened);return}
    stream=opened
    const track=stream.getVideoTracks()[0]
    track.onended=()=>{if(session)finishRecording();else {stopCamera();render()}}
  }catch{
    stopCamera()
    throw Error(de('Kein Kamerazugriff. Wähle eine Datei oder nutze die Systemkamera.','Fotocamera non disponibile. Scegli un file o usa la fotocamera di sistema.',"Cannot access the camera. Choose a file or use the device camera."))
  }
}
function stopCamera(){
  clearLens()
  pendingAccess?.abort();stopTracks(stream)
  stream=null;stopSensors()
}
async function shoot(){
  const video=$('#camera'),point=destination(),captured=Date.now(),c=document.createElement('canvas')
  if(!video||video.readyState<2||!video.videoWidth)throw Error(de('Kamera wird vorbereitet. Kurz warten.','Preparazione fotocamera. Attendi.',"Starting camera. Please wait."))
  c.width=video.videoWidth;c.height=video.videoHeight;c.getContext('2d').drawImage(video,0,0)
  const motion=motionOn&&lastEvent&&performance.now()-lastEvent<1000?[[0,...latestAngles,...latestForce]]:[]
  const blob=await new Promise(r=>c.toBlob(r,'image/jpeg',.965))
  if(!blob)throw Error(de('Bild nicht verfügbar. Erneut aufnehmen.','Immagine non disponibile. Riprova.',"Image unavailable. Take it again."))
  return addEvidence(blob,'camera',point,{captured,motion,ext:'jpg'})
}
async function startRecording(){
  if(!stream||session)return
  const mime=['video/mp4','video/webm;codecs=vp8','video/webm'].find(t=>globalThis.MediaRecorder?.isTypeSupported?.(t))
  if(!mime)throw Error(de('Für dieses Gerät die Systemkamera wählen.','Usa la fotocamera di sistema.',"Use the device camera on this device."))
  const recorder=new MediaRecorder(stream,{mimeType:mime,videoBitsPerSecond:8000000,videoKeyFrameIntervalDuration:1000})
  const meta={id:id(),...destination(),ext:mime.startsWith('video/mp4')?'mp4':'webm',motion:[],captured:Date.now(),width:$('#camera').videoWidth,height:$('#camera').videoHeight}
  await tx(['pending'],s=>s('pending').add(meta,meta.id));pending.push(meta)
  const job={meta,recorder,start:performance.now(),flushing:Promise.resolve(),part:0,saved:0,finishing:false,failed:null}
  session=job
  recorder.ondataavailable=ev=>{
    if(!ev.data.size||job.failed)return
    const i=job.part++
    job.flushing=job.flushing.then(async()=>{
      if(job.failed)return
      await writePart(meta.id,i,ev.data)
      job.saved+=ev.data.size
    }).catch(e=>{job.failed=e;finishRecording()})
  }
  recorder.onerror=e=>{job.failed=e.error||Error(de('Aufnahme unterbrochen.','Registrazione interrotta.',"Recording interrupted."));finishRecording()}
  recorder.onstop=()=>saveRecording(job)
  try {recorder.start(1000)}catch(e){session=null;await discard(meta.id);throw e}
  job.flushTimer=setInterval(()=>{
    if(recorder.state==='recording'&&!job.finishing)try{recorder.requestData()}catch{}
  },1250)
  job.timer=setInterval(()=>{
    if(!$('#elapsed'))return
    const seconds=Math.floor((performance.now()-job.start)/1000)
    $('#elapsed').textContent=`${Math.floor(seconds/60)}:${String(seconds%60).padStart(2,'0')} · ${bytes(job.saved)}`
    if(seconds>=600)finishRecording()
  },300)
}
function finishRecording(){
  if(!session||session.finishing)return
  session.finishing=true
  if(session.recorder.state!=='inactive')session.recorder.stop()
}
async function saveRecording(job){
  clearInterval(job.timer);clearInterval(job.flushTimer)
  await job.flushing
  if(session!==job)return
  session=null
  await work(async()=>{
    if(job.failed)throw job.failed
    await recover(job.meta,'camera')
    return de('Video auf dem Gerät gespeichert.','Video salvato sul dispositivo.',"Video saved on this device.")
  })
}
async function recover(meta,source='recovered'){
  const parts=await req(db.transaction('parts').objectStore('parts').getAll(partRange(meta.id)))
  if(!parts.length)throw Error(de('Kein vollständiger Videoblock gespeichert.','Nessun blocco video completo.',"No complete video block was saved."))
  const blob=new Blob(parts,{type:formats[meta.ext]})
  const {captured,width,height,ext,motion}=meta
  await addEvidence(blob,source,meta,{captured,width,height,ext,motion},meta.id)
}
async function discard(pid){
  await tx(['pending','parts'],s=>dropPending(s,pid))
  pending=pending.filter(f=>f.id!==pid)
}
addEventListener('pagehide',()=>{finishRecording();stopCamera()})
document.addEventListener('visibilitychange',()=>{
  if(document.hidden)pendingAccess?.abort()
  if(document.hidden&&stream){finishRecording();stopCamera();if(!session)render()}
})
