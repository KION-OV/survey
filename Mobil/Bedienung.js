let toastTimer
const modal=$('#modal')
const prompts={cancel:()=>de('Abbrechen','Annulla'),save:()=>de('Speichern','Salva')}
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
  modal.innerHTML=`<form data-job="${job}" autocomplete="off"><div class="dhead"><h2 id="modal-heading">${esc(label)}</h2>${icb('close','close',de('Schließen','Chiudi'))}</div>
    <div class="dbody">${inside}<p id="issue" role="alert" hidden></p></div>
    ${job?`<div class="dfoot">${btn('close','',prompts.cancel(),'plain')}<button type="submit" class="solid${danger?' danger':''}">${esc(save)}</button></div>`:''}</form>`
  if(!modal.open)modal.showModal()
  modal.querySelector('.dbody').scrollTop=0
  if(focus)modal.querySelector(focus)?.focus()
}
function inform(e){
  const msg=e.name==='QuotaExceededError'?de('Kein Platz. Bestehende Daten bleiben erhalten. Sicherung erstellen und freien Speicher prüfen.','Spazio esaurito. Dati salvati invariati. Crea una copia e verifica lo spazio.'):e.name==='AbortError'?prompts.cancel():e.message||de('Vorgang fehlgeschlagen.','Operazione non riuscita.')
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
  }catch(e){if(!modal.open)render();inform(e)}
  finally{
    if(form)form.inert=false
    document.querySelectorAll('.progress').forEach(el=>el.remove())
    $('#workspace').removeAttribute('aria-busy');busy=false
  }
}
function places(){
  dialog(de('Ort wählen','Scegli luogo'),areaList()+btn('rename-area','edit',de('Aktuellen Ort ändern','Modifica luogo attuale'),'plain wide',opt('id',selected)))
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
  dialog(a?de('Ort ändern','Modifica luogo'):de('Ort anlegen','Aggiungi luogo'),
    `<input type="hidden" name="id" value="${a?.id||''}">${menu('kind',de('Art','Tipo'),Object.entries(kinds()),a?.kind||next)}
    ${field('name',de('Bezeichnung','Nome'),a?.name||'','required maxlength="100"')}
    ${menu('parent',de('Gehört zu oder führt von','Appartiene a o parte da'),[['-',de('Direkt im Projekt','Livello di progetto')],...opts],p)}
    <div id="target" ${a?.kind==='link'?'':'hidden'}>${menu('to',de('Führt nach','Porta a'),opts.filter(([u])=>u!==a?.id),a?.to||opts.find(([u])=>u!==p)?.[0])}
    ${note(de('Für einen Übergang zwei unterschiedliche Orte wählen.','Per un passaggio scegli due luoghi diversi.'))}</div>`,
    'area',prompts.save(),false,'[name=name]')
  const kind=modal.querySelector('[name=kind]'),to=modal.querySelector('[name=to]')
  const updateLink=()=>{$('#target').hidden=kind.value!=='link';to.disabled=kind.value!=='link'}
  kind.onchange=updateLink;updateLink()
}
function dimension(u){
  const c=current.controls.find(x=>x.id===u)
  const area=c?.area||selected
  const images=current.captures.filter(f=>f.area===area)
  const opts=[['-',de('Kein Dateibezug','Nessun file')],...images.map(f=>[f.id,dirs()[f.side]+' · '+f.name])]
  const required='required maxlength="100"'
  dialog(c?de('Maß ändern','Modifica misura'):de('Maß erfassen','Aggiungi misura'),`<input type="hidden" name="id" value="${c?.id||''}"><input type="hidden" name="area" value="${area}">
    ${minor('pin',names(area))}${menu('role',de('Zweck','Scopo'),Object.entries(purposes()),c?.role||'control')}
    ${field('a',de('Punkt A','Punto A'),c?.a,required)}${field('b',de('Punkt B','Punto B'),c?.b,required)}
    <div class="fields">${field('mm',de('Länge in mm','Lunghezza in mm'),c?.mm,'inputmode="decimal" maxlength="24" required')}
    ${field('sigma',de('Unsicherheit ± mm','Incertezza ± mm'),c?.sigma,'inputmode="decimal" maxlength="24" required')}</div>
    ${field('evidence',de('Messgerät und Nachweis','Strumento e riferimento'),c?.evidence,'required maxlength="250"')}
    ${menu('image',de('Beleg am Ort','Prova del luogo'),opts,c?.image||'-')}
    ${note(de('Kontrollmaße bleiben von der Skalierung getrennt. Fertigungsmaße einzeln vor Ort verifizieren.','Misure di controllo separate dalla scala. Verifica singolarmente in loco le misure di produzione.'))}
    ${c?btn('remove-c','trash',de('Maß löschen','Elimina misura'),'plain remove',opt('id',c.id)):''}`,'dimension')
}
async function evidence(u){
  const f=current.captures.find(v=>v.id===u),bound=current.controls.some(c=>c.image===u)
  if(!f)return
  const info=f.motion.length?de('Sensorwerte','Campioni sensori')+' · '+f.motion.length:de('Keine Sensordaten','Nessun dato sensore')
  const sources={file:de('Datei','File'),picker:de('Systemkamera','Fotocamera di sistema'),camera:de('Kamera','Fotocamera'),recovered:de('Wiederhergestellt','Recuperato')}
  dialog(de('Beleg prüfen','Verifica prova'),`<div class="preview" id="preview"></div>
    <b>${esc(f.name)}</b>${note(sources[f.source]+' · '+time(f.captured)+' · '+bytes(f.bytes))}
    ${quality(f)?minor('warn',quality(f)):''}
    ${minor('device',info)}
    <input type="hidden" name="id" value="${u}">
    ${menu('area',de('Ort','Luogo'),current.areas.map(a=>[a.id,names(a.id)]),f.area)}
    ${menu('side',de('Richtung','Direzione'),Object.entries(dirs()),f.side)}
    ${bound?note(de('Vor Ortswechsel oder Löschen zuerst die Zuordnung zum Maß lösen.','Prima di spostare o eliminare scollega la misura.')):''}
    ${btn('original','save',de('Original speichern','Salva originale'),'plain',opt('id',u))}
    ${bound?'':btn('remove-f','trash',de('Löschen','Elimina'),'plain remove',opt('id',u))}`,'move')
  if(bound)modal.querySelector('[name=area]').disabled=true
  const here=$('#preview'),b=await blobFor(f)
  if(!here?.isConnected)return
  if(!b){here.textContent=de('Beleg fehlt.','Prova mancante.');return}
  const mime=formats[f.ext]
  if(!mime.startsWith('image/')&&!mime.startsWith('video/')){
    here.innerHTML=svg('box',36)+'<span>'+f.ext.toUpperCase()+' · '+de('Scan-Datei','File scansione')+'</span>';return
  }
  const el=document.createElement(mime.startsWith('video/')?'video':'img')
  el.controls=true;el.playsInline=true;el.alt=f.name
  el.onerror=()=>{here.textContent=de('Vorschau nicht lesbar. Original prüfen.','Anteprima illeggibile. Controlla l’originale.')}
  el.src=trackUrl(b,modalUrls);here.replaceChildren(el)
}
function passwordDialog(out){
  const pw=`required type="password" maxlength="1024" autocomplete="${out?'new-password':'off'}"`
  dialog(out?de('Sicherung erstellen','Crea copia cifrata'):de('Sicherung öffnen','Apri copia cifrata'),
    (out?minor('lock',exportName(current)):`<label class="field">${de('Aufnahmeprojekt','Rilievo')}<input type="file" name="backup" accept=".kaufnahme,application/octet-stream" required></label>`)
    +field('pass',de('Kennwort','Password'),'',pw)
    +(out?field('again',de('Wiederholen','Ripeti password'),'',pw):'')
    +(out&&globalThis.showSaveFilePicker?`<label class="tick"><input type="checkbox" name="direct" ${total(current)>500*CHUNK?'checked':''}>${de('Direkt in eine Datei schreiben','Scrivi direttamente in un file')}</label>`:'')
    +note(out?de('Mindestens zwölf Zeichen. Das Kennwort lässt sich nicht zurücksetzen. Die Originaldaten bleiben auf diesem Gerät.','Almeno dodici caratteri. Non è possibile reimpostare la password. Gli originali rimangono sul dispositivo.'):de('Eine bestehende Fassung bleibt erhalten. Bei gleicher Kennung entsteht eine neue Kopie.','La versione esistente viene conservata. Identificativo uguale crea una copia separata.')),
    out?'export':'import',out?de('Verschlüsseln','Cifra'):de('Öffnen','Apri'))
}
function confirmRemove(what,u){
  dialog(de('Vom Gerät entfernen?','Eliminare dal dispositivo?'),`<input type="hidden" name="id" value="${esc(u)}">${note(de('Dieser Eintrag wird dauerhaft aus dem Aufnahmeprojekt auf diesem Gerät entfernt. Vorhandene Sicherungen bleiben erhalten.','Questa voce sarà eliminata dal progetto locale. Le copie di sicurezza restano invariate.'))}`,what,de('Entfernen','Elimina'),true)
}
function number(s){
  if(!/^\s*[0-9]+([.,][0-9]+)?\s*$/.test(s))throw Error(de('Bitte ein Maß in Millimetern eingeben.','Inserisci la misura in millimetri.'))
  return Number(s.trim().replace(',','.'))
}

modal.addEventListener('submit',e=>{
  e.preventDefault()
  const data=new FormData(e.target),job=e.target.dataset.job,u=data.get('id')
  const s=k=>String(data.get(k)||'').trim(),opt=k=>s(k)==='-'?null:s(k)
  work(async()=>{
    if(job==='create'){
      const p=newProject(s('name'))
      await commit(p,[],[],null,true);setActive(current);tab='capture';await prefs()
    }else if(job==='area'){
      const a={id:u||id(),name:s('name'),kind:s('kind'),parent:opt('parent'),to:s('kind')==='link'?opt('to'):null}
      await update(p=>{if(u)Object.assign(findArea(u,p),a);else p.areas.push(a)})
      selected=a.id;direction='n';await prefs()
    }else if(job==='dimension'){
      const c={id:u||id(),area:s('area'),a:s('a'),b:s('b'),role:s('role'),mm:number(s('mm')),sigma:number(s('sigma')),evidence:s('evidence'),image:opt('image'),recorded:Date.now()}
      await update(p=>{if(u)Object.assign(p.controls.find(i=>i.id===u),c);else p.controls.push(c)})
    }else if(job==='move'){
      await update(p=>{const f=p.captures.find(v=>v.id===u);f.area=s('area')||f.area;f.side=s('side')})
    }else if(job==='remove-c')await update(p=>p.controls=p.controls.filter(c=>c.id!==u))
    else if(job==='remove-f')await update(p=>p.captures=p.captures.filter(f=>f.id!==u),[],[u])
    else if(job==='forget')await discard(u)
    else if(job==='export'){
      progress(de('Schlüssel ableiten','Preparazione chiave'),0,1)
      await exportProject(data)
      return de('Datei am Speicherort prüfen.','Controlla il file salvato.')
    }else if(job==='import'){
      progress(de('Kopie prüfen','Verifica copia'),0,1)
      await importProject(data)
    }else return
    return de('Auf dem Gerät gespeichert.','Salvato sul dispositivo.')
  },true,job==='create'||job==='area'||job==='import')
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
    const source=input.id==='filePick'?'file':'picker'
    work(async()=>{
      let n=0,last='',errors=[]
      for(const file of files){
        if(cancelled)break
        try{
          progress(de('Datei','File')+' '+(n+1),n,files.length)
          last=await addEvidence(file,source,owner);n++
        }catch(e){if(!cancelled)errors.push(file.name+' · '+e.message)}
      }
      input.value=''
      const count=n+' / '+files.length+' '+de('gesichert','salvati')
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
  if(a==='abort'){activeCheck?.abort();cancelled=true;return}
  if(!busy)toast('')
  if(busy)return
  if(session){
    if(a==='stop')finishRecording()
    else toast(de('Zuerst die laufende Aufnahme beenden.','Termina prima la registrazione.'),true)
    return
  }
  switch(a){
    case 'undo':case 'redo':await work(()=>replay(a==='redo'));break
    case 'inspect': await work(inspectArea);break
    case 'menu':
      if(matchMedia('(max-width: 899px)').matches)menuOpen=!menuOpen
      else {slim=!slim;await prefs()}
      positionMenu();break
    case 'close':closeModal();break
    case 'go':await go(u);break
    case 'projects':await go('projects');break
    case 'language':language=de('it','de');await prefs();render();break
    case 'search':if(current){await go('files');$('#filter').focus()}break
    case 'about':
      dialog(de('Aufmaß · Hilfe','Rilievo · Aiuto'),`<ol>
        <li>${de('Lege ein Projekt an. Wähle einen Ort und die zu belegende Seite.','Crea un progetto. Scegli il luogo e il lato da rilevare.')}</li>
        <li>${de('Fotografiere zusammenhängende Bereiche mit sichtbarer Überlappung. Gehe für die nächste Aufnahme ein Stück zur Seite.','Fotografa zone contigue con sovrapposizione visibile. Spostati di lato per la foto successiva.')}</li>
        <li>${de('Erfasse getrennte Strecken für den Maßstab und die Prüfung. Prüfe jede unklare Stelle vor dem Verlassen des Gebäudes.','Usa distanze separate per scala e verifica. Controlla le zone incerte prima di lasciare l’edificio.')}</li>
        <li>${de('Unter Übergabe eine verschlüsselte Datei speichern und die Kopie prüfen.','Salva e verifica una copia cifrata in Consegna.')}</li></ol>
        ${minor('search',de('Strg + K für die Suche · Esc zum Schließen','Ctrl + K per cercare · Esc per chiudere'))}
        ${note(de('Nur freigegebene Motive aufnehmen. Bewegungsdaten sind optional. Sie belegen keine exakte Kamerapose.','Usa solo soggetti autorizzati. I dati di movimento opzionali non determinano la posa esatta.'))}
        <details><summary>Inter · SIL Open Font License</summary>${$('#licence').innerHTML}</details>`)
      break
    case 'create':dialog(de('Neues Aufnahmeprojekt','Nuovo rilievo'),field('name',de('Projektname','Nome progetto'),'','required maxlength="100"')+note(de('Als erster Ort wird die Außenansicht angelegt.','Il primo luogo sarà l’esterno.')),'create',de('Anlegen','Crea'),false,'input');break
    case 'open':
      await work(async()=>{
        const p=await read('projects',u)
        setActive(p,current?.id===u?selected:null,current?.id===u?direction:null)
        tab='capture';await prefs()
      },true,true);break
    case 'places':places();break
    case 'place':
      closeModal();selected=u;direction=Object.keys(dirs()).find(k=>!seen(u).has(k))||'n';await prefs();render(true);break
    case 'side':direction=u;await prefs();render();break
    case 'add-area':areaForm();break
    case 'rename-area':areaForm(u);break
    case 'measure':dimension(u);break
    case 'evidence':await evidence(u);break
    case 'camera':await work(startCamera);break
    case 'shoot':await work(async()=>await shoot()||de('Foto gespeichert.','Foto salvata.'));break
    case 'record':await work(startRecording);break
    case 'sensors':await work(async()=>{await sensors();return motionOn?de('Sensoren angefragt. Nur empfangene Werte werden gespeichert.','Richiesti sensori. Solo i dati ricevuti vengono registrati.'):de('Sensoren aus.','Sensori disattivati.')});break
    case 'system':
      stopCamera();render()
      dialog(de('Systemkamera','Fotocamera di sistema'),actionRow('native-photo','photo',de('Foto aufnehmen','Scatta una foto'))+actionRow('native-video','video',de('Video aufnehmen','Registra un video'))+note(de('Die Systemkamera kann Ton, Ort und weitere Metadaten speichern. Es gelten die Geräteeinstellungen.','La fotocamera di sistema può registrare audio, posizione e metadati in base alle impostazioni del dispositivo.')));break
    case 'native-photo':choose('#photoPick');break
    case 'native-video':choose('#moviePick');break
    case 'files':choose('#filePick');break
    case 'original':
      await work(async()=>{
        const f=current.captures.find(f=>f.id===u),b=await blobFor(f)
        if(!b||await fingerprint(b)!==f.checksum)throw Error(de('Original fehlt oder ist verändert.','Originale mancante o modificato.'))
        saveBlob(b,'KIONOV-'+f.id+'.'+f.ext)
      });break
    case 'remove-f':case 'remove-c':case 'forget':confirmRemove(a,u);break
    case 'resume':await work(async()=>{await recover(pending.find(r=>r.id===u));return de('Wiedergabe des Abschnitts in Belege prüfen.','Verifica il video in Prove.')});break
    case 'restore':passwordDialog(false);break
    case 'encrypt':passwordDialog(true);break
    case 'confirm':
      if(prepared?.id===current.id&&prepared.revision===current.revision){
        const p={...prepared,time:Date.now()}
        await tx(['prefs'],s=>s('prefs').put(p,'copy:'+p.id))
        confirmation=p;prepared=null;render()
      }break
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
    if(busy){cancelled=true;return}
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
  $('#workspace').innerHTML=`<section class="pane"><h1>${de('Lokaler Speicher nicht bereit','Memoria locale non disponibile')}</h1>${note(e.message)}${note(de('Die Originale auf dem Gerät aufbewahren. Speicher und Berechtigungen prüfen, dann erneut öffnen.','Conserva gli originali. Controlla spazio e permessi, quindi riapri.'))}</section>`
})
