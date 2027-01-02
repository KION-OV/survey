let toastTimer
const modal=$('#modal')
const prompts={cancel:()=>de('Abbrechen','Annulla',"Cancel"),save:()=>de('Speichern','Salva',"Save")}
function toast(msg,err=false){
  clearTimeout(toastTimer)
  const el=$('#message')
  if(!msg){el.hidden=true;return}
  el.hidden=false;el.classList.toggle('error',err);el.textContent=msg
  toastTimer=setTimeout(()=>{el.hidden=true},err?8000:4400)
}
function closeModal(){
  if(modal.open)modal.close()
  modal.replaceChildren();releaseUrls(modalUrls)
}
function dialog(label,inside,job='',save=prompts.save(),danger=false,focus=''){
  toast('');releaseUrls(modalUrls)
  modal.innerHTML=`<form data-job="${job}" autocomplete="off"><div class="dhead"><h2 id="modal-heading">${esc(label)}</h2>${icb('close','close',de('Schließen','Chiudi',"Close"))}</div>
    <div class="dbody">${inside}<p id="issue" role="alert" hidden></p></div>
    ${job?`<div class="dfoot">${btn('close','',prompts.cancel(),'plain')}<button type="submit" class="solid${danger?' danger':''}">${esc(save)}</button></div>`:''}</form>`
  if(!modal.open)modal.showModal()
  modal.querySelector('.dbody').scrollTop=0
  if(focus)modal.querySelector(focus)?.focus()
}
function inform(e){
  const msg=e.name==='QuotaExceededError'?de('Kein Platz. Bestehende Daten bleiben erhalten. Sicherung erstellen und freien Speicher prüfen.','Spazio esaurito. Dati salvati invariati. Crea una copia e verifica lo spazio.',"Storage full. Existing data is safe. Create a backup and check available space."):e.name==='AbortError'?prompts.cancel():e.message||de('Vorgang fehlgeschlagen.','Operazione non riuscita.',"Operation failed.")
  const issue=modal.querySelector('#issue')
  if(modal.open&&issue){issue.textContent=msg;issue.hidden=false;issue.scrollIntoView({block:'nearest'})}
  else toast(msg,true)
}
function progress(title,n,of){
  const box=modal.open?modal:$('#board'),target=box.querySelector('.progress')||document.createElement('div')
  if(!target.parentNode){
    target.className='progress'
    target.innerHTML=`<strong role="status"></strong><progress value="0" max="1"></progress>${btn('abort','',prompts.cancel(),'outline')}`
    box.appendChild(target)
  }
  target.querySelector('strong').textContent=title+' · '+Math.floor(100*n/Math.max(1,of))+' %'
  target.querySelector('progress').value=n/Math.max(1,of)
}
async function work(task,close=false,reset=false){
  if(busy)return
  busy=true;cancelled=false;toast('')
  const form=modal.querySelector('form')
  if(form)form.inert=true
  $('#workspace').setAttribute('aria-busy','true')
  try{
    const msg=await task()
    if(close)closeModal()
    render(reset)
    if(msg)toast(msg)
  }catch(e){if(!modal.open||tab==='export')render();inform(e)}
  finally{
    if(form)form.inert=false
    document.querySelectorAll('.progress').forEach(el=>el.remove())
    $('#workspace').removeAttribute('aria-busy');busy=false
  }
}
function places(){
  dialog(de('Ort wählen','Scegli luogo',"Choose location"),areaList()+btn('rename-area','edit',de('Aktuellen Ort ändern','Modifica luogo attuale',"Edit current location"),'plain wide',opt('id',selected)))
}
function areaForm(u){
  const a=findArea(u)
  function descendant(r){
    for(let n=r;n;n=findArea(n.parent))if(a&&n.id===a.id)return true
    return false
  }
  const opts=current.areas.filter(r=>!descendant(r)&&r.kind!=='link').map(r=>[r.id,names(r.id)])
  const next=({site:'facade',level:'room',room:'detail',roof:'detail'})[thisArea().kind]||'level'
  const parent=a?a.parent:next==='level'?null:selected
  const p=parent||'-'
  dialog(a?de('Ort ändern','Modifica luogo',"Edit location"):de('Ort anlegen','Aggiungi luogo',"Add location"),
    `<input type="hidden" name="id" value="${a?.id||''}">${menu('kind',de('Art','Tipo',"Type"),Object.entries(kinds()),a?.kind||next)}
    ${field('name',de('Bezeichnung','Nome',"Name"),a?.name||'','required maxlength="100"')}
    ${menu('parent',de('Gehört zu oder führt von','Appartiene a o parte da',"Belongs to or leads from"),[['-',de('Direkt im Projekt','Livello di progetto',"Project root")],...opts],p)}
    <div id="target" ${a?.kind==='link'?'':'hidden'}>${menu('to',de('Führt nach','Porta a',"Leads to"),opts.filter(([u])=>u!==a?.id),a?.to||opts.find(([u])=>u!==p)?.[0])}
    ${note(de('Für einen Übergang zwei unterschiedliche Orte wählen.','Per un passaggio scegli due luoghi diversi.',"Choose two different locations for a connection."))}</div>`,
    'area',prompts.save(),false,'[name=name]')
  const kind=modal.querySelector('[name=kind]'),to=modal.querySelector('[name=to]')
  const updateLink=()=>{$('#target').hidden=kind.value!=='link';to.disabled=kind.value!=='link'}
  kind.onchange=updateLink;updateLink()
}
function dimension(u,task=null){
  const c=current.controls.find(x=>x.id===u)
  const area=c?.area||selected
  task=task||taskOf(c)
  if(!task&&c?.a.startsWith('SURVEY/'))throw Error(de('Auftragsbezug fehlt. Nachmessauftrag erneut öffnen.','Incarico mancante. Riapri il file.',"Task reference missing. Reopen the measurement request."))
  const images=current.captures.filter(f=>f.area===area)
  const opts=[['-',de('Kein Dateibezug','Nessun file',"No file linked")],...images.map(f=>[f.id,dirs()[f.side]+' · '+f.name])]
  const required='required maxlength="100"'
  dialog(c?de('Maß ändern','Modifica misura',"Edit measurement"):de('Maß erfassen','Aggiungi misura',"Measure"),`<input type="hidden" name="id" value="${c?.id||''}"><input type="hidden" name="area" value="${area}">
    ${minor('pin',names(area))}${task?
      `<input type="hidden" name="task" value="${task.taskId}"><input type="hidden" name="reading" value="${task.k}">${pair(taskName(task),task.k==='M'?de('Messung','Misura',"Measurement"):de('Unabhängige Kontrolle','Verifica indipendente',"Independent check"))}${note(taskHelp(task))}`:
      `${menu('role',de('Zweck','Scopo',"Purpose"),Object.entries(purposes()),c?.role||'control')}
    ${field('a',de('Punkt A','Punto A',"Point A"),c?.a,required)}${field('b',de('Punkt B','Punto B',"Point B"),c?.b,required)}`}
    <div class="fields">${field('mm',de('Länge in mm','Lunghezza in mm',"Length in mm"),c?.mm,'inputmode="decimal" maxlength="24" required')}
    ${field('sigma',de('Unsicherheit ± mm','Incertezza ± mm',"Uncertainty ± mm"),c?.sigma,'inputmode="decimal" maxlength="24" required')}</div>
    ${field('evidence',de('Messgerät und Nachweis','Strumento e riferimento',"Instrument and evidence"),c?.evidence,'required maxlength="250"')}
    ${menu('image',de('Beleg am Ort','Prova del luogo',"Evidence at location"),opts,c?.image||'-')}
    ${note(de('Kontrollmaße bleiben von der Skalierung getrennt. Fertigungsmaße einzeln vor Ort verifizieren.','Misure di controllo separate dalla scala. Verifica singolarmente in loco le misure di produzione.',"Check measurements stay separate from scale measurements. Verify fabrication dimensions individually on site."))}
    ${c?btn('remove-c','trash',de('Maß löschen','Elimina misura',"Delete measurement"),'plain remove',opt('id',c.id)):''}`,'dimension')
}
async function evidence(u){
  const f=current.captures.find(v=>v.id===u),bound=current.controls.some(c=>c.image===u)
  if(!f)return
  const info=f.motion.length?de('Sensorwerte','Campioni sensori',"Sensor readings")+' · '+f.motion.length:de('Keine Sensordaten','Nessun dato sensore',"No sensor data")
  const sources={file:de('Datei','File',"File"),picker:de('Systemkamera','Fotocamera di sistema',"Device camera"),camera:de('Kamera','Fotocamera',"Camera"),recovered:de('Wiederhergestellt','Recuperato',"Recovered")}
  dialog(de('Beleg prüfen','Verifica prova',"Check evidence"),`<div class="preview" id="preview"></div>
    <b>${esc(f.name)}</b>${note(sources[f.source]+' · '+time(f.captured)+' · '+bytes(f.bytes))}
    ${quality(f)?minor('warn',quality(f)):''}
    ${minor('device',info)}
    <input type="hidden" name="id" value="${u}">
    ${menu('area',de('Ort','Luogo',"Location"),current.areas.map(a=>[a.id,names(a.id)]),f.area)}
    ${menu('side',de('Richtung','Direzione',"Direction"),Object.entries(dirs()),f.side)}
    ${bound?note(de('Vor Ortswechsel oder Löschen zuerst die Zuordnung zum Maß lösen.','Prima di spostare o eliminare scollega la misura.',"Unlink the file from the measurement before moving or deleting it.")):''}
    ${btn('original','save',de('Original speichern','Salva originale',"Save original"),'plain',opt('id',u))}
    ${bound?'':btn('remove-f','trash',de('Löschen','Elimina',"Delete"),'plain remove',opt('id',u))}`,'move')
  if(bound)modal.querySelector('[name=area]').disabled=true
  const here=$('#preview'),b=await blobFor(f)
  if(!here?.isConnected)return
  if(!b){here.textContent=de('Beleg fehlt.','Prova mancante.',"Evidence missing.");return}
  const mime=formats[f.ext]
  if(!mime.startsWith('image/')&&!mime.startsWith('video/')){
    here.innerHTML=svg('box',36)+'<span>'+f.ext.toUpperCase()+' · '+de('Scan-Datei','File scansione',"Scan file")+'</span>';return
  }
  const el=document.createElement(mime.startsWith('video/')?'video':'img')
  el.controls=true;el.playsInline=true;el.alt=f.name
  el.onerror=()=>{here.textContent=de('Vorschau nicht lesbar. Original prüfen.','Anteprima illeggibile. Controlla l’originale.',"Preview unavailable. Check the original.")}
  el.src=trackUrl(b,modalUrls);here.replaceChildren(el)
}
function passwordDialog(out){
  const pw=`required type="password" maxlength="1024" autocomplete="${out?'new-password':'off'}"`
  dialog(out?de('Sicherung erstellen','Crea copia cifrata',"Create backup"):de('Sicherung öffnen','Apri copia cifrata',"Open backup"),
    (out?minor('lock',exportName(current)):`<label class="field">${de('Aufnahmeprojekt','Rilievo',"Survey project")}<input type="file" name="backup" accept=".kaufnahme,application/octet-stream" required></label>`)
    +field('pass',de('Kennwort','Password',"Password"),'',pw)
    +(out?field('again',de('Wiederholen','Ripeti password',"Redo"),'',pw):'')
    +(out&&globalThis.showSaveFilePicker?`<label class="tick"><input type="checkbox" name="direct" ${total(current)>500*CHUNK?'checked':''}>${de('Direkt in eine Datei schreiben','Scrivi direttamente in un file',"Write directly to a file")}</label>`:'')
    +note(out?de('Mindestens zwölf Zeichen. Das Kennwort lässt sich nicht zurücksetzen. Die Originaldaten bleiben auf diesem Gerät.','Almeno dodici caratteri. Non è possibile reimpostare la password. Gli originali rimangono sul dispositivo.',"Use at least twelve characters. The password cannot be reset. Originals stay on this device."):de('Eine bestehende Fassung bleibt erhalten. Bei gleicher Kennung entsteht eine neue Kopie.','La versione esistente viene conservata. Identificativo uguale crea una copia separata.',"Existing data is preserved. If the ID already exists, a separate copy is created.")),
    out?'export':'import',out?de('Verschlüsseln','Cifra',"Encrypt"):de('Öffnen','Apri',"Open"))
}
function confirmRemove(what,u){
  dialog(de('Vom Gerät entfernen?','Eliminare dal dispositivo?',"Remove from this device?"),`<input type="hidden" name="id" value="${esc(u)}">${note(de('Dieser Eintrag wird dauerhaft aus dem Aufnahmeprojekt auf diesem Gerät entfernt. Vorhandene Sicherungen bleiben erhalten.','Questa voce sarà eliminata dal progetto locale. Le copie di sicurezza restano invariate.',"This entry will be permanently removed from the survey project on this device. Existing backups will be kept."))}`,what,de('Entfernen','Elimina',"Remove"),true)
}
function number(s){
  if(!/^\s*[0-9]+([.,][0-9]+)?\s*$/.test(s))throw Error(de('Bitte ein Maß in Millimetern eingeben.','Inserisci la misura in millimetri.',"Enter a measurement in millimetres."))
  return Number(s.trim().replace(',','.'))
}

modal.addEventListener('submit',e=>{
  e.preventDefault()
  const data=new FormData(e.target),job=e.target.dataset.job,u=data.get('id')
  const s=k=>String(data.get(k)||'').trim(),opt=k=>s(k)==='-'?null:s(k)
  work(async()=>{
    if(job==='field-accept'){
      await acceptList()
    }else if(job==='field-close'){
      await closeList(u)
    }else if(job==='accept-task'){
      await acceptTask()
    }else if(job==='create'){
      const p=newProject(s('name'))
      await commit(p,[],[],null,true);setActive(current);tab='capture';await prefs()
    }else if(job==='area'){
      const a={id:u||id(),name:s('name'),kind:s('kind'),parent:opt('parent'),to:s('kind')==='link'?opt('to'):null}
      await update(p=>{if(u)Object.assign(findArea(u,p),a);else p.areas.push(a)})
      selected=a.id;direction='n';await prefs()
    }else if(job==='dimension'){
      const c={id:u||id(),area:s('area'),a:s('a'),b:s('b'),role:s('role'),mm:number(s('mm')),sigma:number(s('sigma')),evidence:s('evidence'),image:opt('image'),recorded:Date.now()}
      if(s('task'))bindReading(c,s('task'),s('reading'))
      else if(c.a.startsWith('SURVEY/')||c.b.startsWith('SURVEY/'))throw Error(de('Diese Punktkennung gehört zu einer Nachmessung.','Questo codice appartiene a un incarico.',"This point ID belongs to a measurement request."))
      await update(p=>{if(u)Object.assign(p.controls.find(i=>i.id===u),c);else p.controls.push(c)})
    }else if(job==='move'){
      await update(p=>{const f=p.captures.find(v=>v.id===u);f.area=s('area')||f.area;f.side=s('side')})
    }else if(job==='remove-c')await update(p=>p.controls=p.controls.filter(c=>c.id!==u))
    else if(job==='remove-f')await update(p=>p.captures=p.captures.filter(f=>f.id!==u),[],[u])
    else if(job==='forget')await discard(u)
    else if(job==='export'){
      progress(de('Schlüssel ableiten','Preparazione chiave',"Deriving key"),0,1)
      if(await exportProject(data))return
      return de('Datei am Speicherort prüfen.','Controlla il file salvato.',"Check the saved file.")
    }else if(job==='compare'){
      await checkCopy(data.get('backup'),confirmation)
      return
    }else if(job==='import'){
      progress(de('Kopie prüfen','Verifica copia',"Verify backup"),0,1)
      await importProject(data)
    }else return
    return de('Auf dem Gerät gespeichert.','Salvato sul dispositivo.',"Saved on device.")
  },true,job==='create'||job==='area'||job==='import'||job==='field-accept')
})
function choose(selector){
  fileOwner=destination()
  closeModal()
  const picker=$(selector);picker.value='';picker.click()
}
for(const input of document.querySelectorAll('body > input[type=file]')){
  input.addEventListener('change',()=>{
    const files=[...input.files],owner=fileOwner
    if(!files.length||!owner)return
    if(input.id==='taskPick'){
      input.value=''
      work(()=>proposal(files[0]))
      return
    }
    const source=input.id==='filePick'?'file':'picker'
    work(async()=>{
      let n=0,last='',errors=[]
      for(const file of files){
        if(cancelled)break
        try{
          progress(de('Datei','File',"File")+' '+(n+1),n,files.length)
          last=await addEvidence(file,source,owner);n++
        }catch(e){if(!cancelled)errors.push(file.name+' · '+e.message)}
      }
      input.value=''
      const count=n+' / '+files.length+' '+de('gesichert','salvati',"saved")
      if(errors.length)throw Error(count+' · '+errors[0])
      return count+(last?' · '+last:'')
    })
  })
}
async function go(k){
  if(k!=='projects'&&!current)return
  if(k!=='capture')stopCamera()
  menuOpen=false;closeModal()
  if(k==='projects')await loadList()
  tab=k;query='';render(true)
}
async function action(a,u){
  if(a==='abort'){activeCheck?.abort();pendingAccess?.abort();cancelled=true;return}
  if(!busy)toast('')
  if(busy)return
  if(session){
    if(a==='stop')finishRecording()
    else toast(de('Zuerst die laufende Aufnahme beenden.','Termina prima la registrazione.',"Stop recording first."),true)
    return
  }
  switch(a){
    case 'undo':case 'redo':await work(()=>replay(a==='redo'));break
    case 'inspect': await work(inspectArea);break
    case 'load-task':choose('#taskPick');break
    case 'field-close':
      dialog(fieldTitle(),'<input type="hidden" name="id" value="'+esc(u)+'">'+note(de('Nur die Hinweisliste von diesem Gerät entfernen? Aufnahme und Messaufträge bleiben erhalten.','Vuoi rimuovere soltanto l’elenco da questo dispositivo? Rilievo e incarichi restano disponibili.','Remove this checklist from the device? The survey and measurement requests will stay available.')),'field-close',de('Liste schließen','Chiudi elenco','Close checklist'))
      break
    case 'field-side':
      if(!Object.hasOwn(dirs(),u))throw Error(fieldBad())
      direction=u;openField='';await prefs();render(true);break
    case 'field-hide':openField='';render(true);break
    case 'field-open':openField=u;fieldPage=0;render(true);break
    case 'field-prev':fieldPage=Math.max(0,fieldPage-1);render(true);break
    case 'field-next':fieldPage++;render(true);break
    case 'field-place':
      if(!findArea(u,current))throw Error(fieldBad())
      selected=u;fieldPage=0;direction=Object.keys(dirs()).find(k=>!seen(u).has(k))||'n';await prefs();render(true);break
    case 'hide-task':collapsedTasks.add(localTask(u).taskId);render();break
    case 'show-task':collapsedTasks.delete(localTask(u).taskId);render();break
    case 'main-reading':newReading(localTask(u),'M');break
    case 'check-reading':newReading(localTask(u),'K');break
    case 'menu':
      if(matchMedia('(max-width: 899px)').matches)menuOpen=!menuOpen
      else {slim=!slim;await prefs()}
      positionMenu();break
    case 'close':closeModal();break
    case 'go':await go(u);break
    case 'projects':await go('projects');break
    case 'language':language=de('it','en',"de");await prefs();render();break
    case 'search':if(current){await go('files');$('#filter').focus()}break
    case 'about':
      dialog(de('Aufmaß · Hilfe','Rilievo · Aiuto',"Survey help"),`<ol>
        <li>${de('Lege ein Projekt an. Wähle einen Ort und die zu belegende Seite.','Crea un progetto. Scegli il luogo e il lato da rilevare.',"Create a project. Choose a location and the side to record.")}</li>
        <li>${de('Fotografiere zusammenhängende Bereiche mit sichtbarer Überlappung. Gehe für die nächste Aufnahme ein Stück zur Seite.','Fotografa zone contigue con sovrapposizione visibile. Spostati di lato per la foto successiva.',"Capture adjacent areas with visible overlap. Move sideways before the next shot.")}</li>
        <li>${de('Erfasse getrennte Strecken für den Maßstab und die Prüfung. Prüfe jede unklare Stelle vor dem Verlassen des Gebäudes.','Usa distanze separate per scala e verifica. Controlla le zone incerte prima di lasciare l’edificio.',"Use different distances for scale and checks. Review uncertain areas before leaving the building.")}</li>
        <li>${de('Unter Übergabe eine verschlüsselte Datei speichern und die Kopie prüfen.','Salva e verifica una copia cifrata in Consegna.',"Under Transfer, save an encrypted file and check your copy.")}</li></ol>
        ${minor('search',de('Strg + K für die Suche · Esc zum Schließen','Ctrl + K per cercare · Esc per chiudere',"Ctrl + K to search · Esc to close"))}
        ${note(de('Nur freigegebene Motive aufnehmen. Bewegungsdaten sind optional. Sie belegen keine exakte Kamerapose.','Usa solo soggetti autorizzati. I dati di movimento opzionali non determinano la posa esatta.',"Only record what you have permission to capture. Motion data is optional and cannot establish the exact camera pose."))}
        <details><summary>Inter · SIL Open Font License</summary>${$('#licence').innerHTML}</details>`)
      break
    case 'create':dialog(de('Neues Aufnahmeprojekt','Nuovo rilievo',"New survey project"),field('name',de('Projektname','Nome progetto',"Project name"),'','required maxlength="100"')+note(de('Als erster Ort wird die Außenansicht angelegt.','Il primo luogo sarà l’esterno.',"The first location is the exterior.")),'create',de('Anlegen','Crea',"Create"),false,'input');break
    case 'open':
      await work(async()=>{
        const p=await read('projects',u)
        setActive(p,current?.id===u?selected:null,current?.id===u?direction:null)
        tab='capture';await prefs()
      },true,true);break
    case 'places':places();break
    case 'place':
      closeModal();selected=u;fieldPage=0;direction=Object.keys(dirs()).find(k=>!seen(u).has(k))||'n';await prefs();render(true);break
    case 'side':direction=u;await prefs();render();break
    case 'add-area':areaForm();break
    case 'rename-area':areaForm(u);break
    case 'measure':dimension(u);break
    case 'evidence':await evidence(u);break
    case 'camera':await work(startCamera);break
    case 'shoot':await work(async()=>await shoot()||de('Foto gespeichert.','Foto salvata.',"Photo saved."));break
    case 'record':await work(startRecording);break
    case 'sensors':await work(async()=>{await sensors();return motionOn?de('Sensoren angefragt. Nur empfangene Werte werden gespeichert.','Richiesti sensori. Solo i dati ricevuti vengono registrati.',"Sensor access requested. Only readings received will be stored."):de('Sensoren aus.','Sensori disattivati.',"Sensors off.")});break
    case 'system':
      stopCamera();render()
      dialog(de('Systemkamera','Fotocamera di sistema',"Device camera"),actionRow('native-photo','photo',de('Foto aufnehmen','Scatta una foto',"Take photo"))+actionRow('native-video','video',de('Video aufnehmen','Registra un video',"Record video"))+note(de('Die Systemkamera kann Ton, Ort und weitere Metadaten speichern. Es gelten die Geräteeinstellungen.','La fotocamera di sistema può registrare audio, posizione e metadati in base alle impostazioni del dispositivo.',"The device camera may record audio, location and other metadata. Device settings apply.")));break
    case 'native-photo':choose('#photoPick');break
    case 'native-video':choose('#moviePick');break
    case 'files':choose('#filePick');break
    case 'original':
      await work(async()=>{
        const f=current.captures.find(f=>f.id===u),b=await blobFor(f)
        if(!b||await fingerprint(b)!==f.checksum)throw Error(de('Original fehlt oder ist verändert.','Originale mancante o modificato.',"Original file missing or changed."))
        saveBlob(b,'KIONOV-'+f.id+'.'+f.ext)
      });break
    case 'remove-f':case 'remove-c':case 'forget':confirmRemove(a,u);break
    case 'resume':await work(async()=>{await recover(pending.find(r=>r.id===u));return de('Wiedergabe des Abschnitts in Belege prüfen.','Verifica il video in Prove.',"Check playback of this section in Evidence.")});break
    case 'restore':passwordDialog(false);break
    case 'encrypt':passwordDialog(true);break
    case 'confirm':
      if(!copied(confirmation))throw obsoleteCopy()
      dialog(de('Kopie prüfen','Verifica copia',"Verify backup"),
        minor('lock',exportName(current)+' · '+bytes(confirmation.size))+
        note(de('Wähle die gespeicherte Datei. Die Prüfung liest sie nur und verändert das Projekt nicht.','Scegli il file salvato. La verifica lo legge senza modificare il progetto.',"Choose the saved file. This check reads it without changing your project."))+
        `<label class="field">${de('Gespeicherte Kopie','Copia salvata',"Saved copy")}<input type="file" name="backup" accept=".kaufnahme,application/octet-stream" required></label>`,
        'compare',de('Datei abgleichen','Confronta file',"Compare file"))
      break
    case 'share-copy':
      await work(shareCopy);break
  }
}
document.addEventListener('click',e=>{
  const b=e.target.closest('button[data-do]')
  if(b&&!b.disabled)action(b.dataset.do,b.dataset.id).catch(inform)
  if(e.target.id==='camera')e.target.play().catch(inform)
})
document.addEventListener('input',e=>{
  if(e.target.id==='filter'){
    query=e.target.value;observer?.disconnect();releaseUrls(renderUrls)
    $('#rows').innerHTML=itemRows();thumbs()
  }
})
modal.addEventListener('cancel',e=>{e.preventDefault();if(busy)cancelled=true;else closeModal()})
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&!modal.open){
    if(busy){activeCheck?.abort();pendingAccess?.abort();cancelled=true;return}
    if(menuOpen){menuOpen=false;positionMenu();return}
    if(!session&&stream){stopCamera();render()}
  }
  if(modal.open||e.repeat)return
  if((e.ctrlKey||e.metaKey)&&!e.target.matches('input,textarea')&&['z','y'].includes(e.key.toLowerCase())){
    e.preventDefault();action(e.shiftKey||e.key.toLowerCase()==='y'?'redo':'undo').catch(inform)
  }
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();action('search').catch(inform)}
  if(e.key==='F1'){e.preventDefault();action('about').catch(inform)}
})
matchMedia('(max-width: 899px)').addEventListener('change',()=>{menuOpen=false;positionMenu()})
openDb().then(()=>render(true)).catch(e=>{
  $('#workspace').innerHTML=`<section class="pane"><h1>${de('Lokaler Speicher nicht bereit','Memoria locale non disponibile',"Local storage unavailable")}</h1>${note(e.message)}${note(de('Die Originale auf dem Gerät aufbewahren. Speicher und Berechtigungen prüfen, dann erneut öffnen.','Conserva gli originali. Controlla spazio e permessi, quindi riapri.',"Keep the original files on the device. Check storage and permissions, then reopen."))}</section>`
})
