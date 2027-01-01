// Ein Auftrag speichert keine Sollwerte. Die beiden Beobachtungs-IDs werden
// im bisherigen KIONCAM1-Format als eigenständige Punktpaare übertragen.
let assignments=[], incoming=null
const collapsedTasks=new Set()
const requestKey=t=>['retake',t.projectId,t.areaId,t.taskId]
const observation=(t,k,end)=>'SURVEY/'+t.taskId+'/'+k+'/'+end
const roleOf=k=>k==='M'?'detail':'control'
function reading(t,k,p=current){
  return p?.controls.find(m=>m.area===t.areaId&&m.role===roleOf(k)&&m.a===observation(t,k,'A')&&m.b===observation(t,k,'B'))
}
function validTask(t,p,opening=false){
  const hex=v=>typeof v==='string'&&/^[0-9a-f]{32}$/.test(v)
  return p&&t&&typeof t==='object'&&Object.keys(t).sort().join(' ')==='areaId objectId projectId property schemaVersion sourceRevision taskId'
    &&t.schemaVersion==='kionov.survey-retake/1'&&t.property==='sill'&&hex(t.taskId)&&hex(t.areaId)&&hex(t.projectId)
    &&t.projectId===p.id&&p.areas.some(a=>a.id===t.areaId)&&Number.isSafeInteger(t.sourceRevision)
    &&t.sourceRevision>0&&t.sourceRevision<=p.revision&&(!opening||p.revision===t.sourceRevision)
    &&typeof t.objectId==='string'&&[...t.objectId].length<=100&&t.objectId.trim()===t.objectId&&t.objectId.length>0
    &&!/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(t.objectId)
}
function localTask(s){
  const t=assignments.find(t=>t.taskId===s&&validTask(t,current)&&t.areaId===selected)
  if(!t)throw Error(de('Auftrag und aktuellen Ort prüfen.','Verifica incarico e luogo attuale.',"Check the request and current location."))
  return t
}
const taskName=t=>t.objectId+' · '+de('Brüstung','Davanzale',"Sill height")+' · '+t.taskId.slice(0,8)
function taskHelp(){
  return de('Ab Fertigfußboden bis zur Unterkante der Öffnung messen. Eine zweite, unabhängige Messung mit eigenem Beleg erfassen.','Misura dal pavimento finito al bordo inferiore del vano. Ripeti la misura in modo indipendente con un riscontro distinto.',"Measure from the finished floor to the bottom of the opening. Take an independent check measurement with separate evidence.")
}
function taskView(){
  const tasks=assignments.filter(t=>validTask(t,current)&&t.areaId===selected)
  if(!tasks.length)return ''
  return '<div class="retakes">'+tasks.map(t=>{
    if(collapsedTasks.has(t.taskId))return btn('show-task','rule',taskName(t),'plain',opt('id',t.taskId))
    const a=reading(t,'M'),b=reading(t,'K')
    const button=k=>btn(k==='M'?'main-reading':'check-reading','rule',k==='M'?de('Messung','Misura',"Measurement"):de('Kontrolle','Verifica',"Check"),'outline',opt('id',t.taskId))
    const result=a&&b?note(de('Differenz','Differenza',"Difference")+' '+fmt(Math.abs(a.mm-b.mm))+' mm · '+de('In SURVEY prüfen','Verifica in SURVEY',"Review in SURVEY")):''
    return '<div class="retake"><b>'+esc(taskName(t))+'</b>'+note(taskHelp())+
      '<div class="actions">'+button('M')+(a?button('K'):'')+'</div>'+result+
      btn('hide-task','close',de('Auftrag ausblenden','Nascondi incarico',"Hide request"),'plain',opt('id',t.taskId))+'</div>'
  }).join('')+'</div>'
}
function measurementName(c){
  if(!c.a.startsWith('SURVEY/'))return c.a+' – '+c.b
  const t=taskOf(c)
  return t?taskName(t):de('Nachmessung','Rilievo integrativo',"New measurement")+' · '+c.a.split('/')[1].slice(0,8)
}
function loadRequest(){
  return btn('load-task','folder',de('Nachmessauftrag öffnen','Apri incarico di rilievo',"Open measurement request"),'outline wide')
}
function proposal(file){
  if(!current||!file||file.size<2||file.size>8192)throw Error(de('Auftrag fehlt oder ist zu groß.','Incarico mancante o troppo grande.',"Request missing or too large."))
  const project=current
  return file.text().then(text=>{
    let q
    try{q=JSON.parse(text)}catch{}
    if(current!==project||!validTask(q,project,true))throw Error(de('Anderes Projekt, anderer Stand oder ungültiger Nachmessauftrag.','Progetto o revisione diversi, oppure incarico non valido.',"Different project or revision, or invalid measurement request."))
    if(assignments.some(t=>t.taskId===q.taskId&&t.projectId===q.projectId&&t.areaId===q.areaId))throw Error(de('Dieser Auftrag ist bereits geöffnet.','Incarico già aperto.',"This request is already open."))
    incoming=q
    dialog(de('Nachmessauftrag prüfen','Controlla incarico',"Review measurement request"),minor('pin',names(q.areaId))+pair(de('Fenster','Finestra',"Window"),q.objectId)+pair(de('Stand','Revisione',"Revision"),q.sourceRevision)+note(taskHelp()),'accept-task',de('Am Ort anzeigen','Mostra nel luogo',"Show at location"))
  })
}
async function acceptTask(){
  const q=incoming
  if(!validTask(q,current,true)||assignments.some(t=>t.taskId===q.taskId))throw Error(de('Auftrag oder Revision prüfen.','Controlla incarico e revisione.',"Check request or revision."))
  const project=current
  await tx(['projects','prefs'],(s,abort)=>{
    const get=s('projects').get(q.projectId)
    get.onsuccess=()=>{
      if(!validTask(q,get.result,true)){abort(Error(de('Projekt erneut öffnen.','Riapri il progetto.',"Reopen the project.")));return}
      s('prefs').add(q,requestKey(q))
    }
  })
  assignments.push(q);incoming=null
  if(project===current){selected=q.areaId;tab='capture';await prefs()}
}
function newReading(t,k){
  const found=reading(t,k)
  dimension(found?.id,{...t,k})
}
function taskOf(c){
  if(!c||!c.a.startsWith('SURVEY/'))return null
  return assignments.flatMap(t=>validTask(t,current)?['M','K'].filter(k=>reading(t,k)?.id===c.id).map(k=>({...t,k})):[])[0]||null
}
function bindReading(c,token,k){
  const t=localTask(token)
  if(!['M','K'].includes(k))throw Error(de('Messrolle fehlt.','Ruolo mancante.',"Measurement role missing."))
  const existing=reading(t,k)
  if(existing&&existing.id!==c.id)throw Error(de('Messung bereits vorhanden.','Misura già presente.',"Measurement already recorded."))
  c.role=roleOf(k);c.area=t.areaId;c.a=observation(t,k,'A');c.b=observation(t,k,'B')
  const other=reading(t,k==='K'?'M':'K')
  if(k==='K'&&!other||other&&(normal(other.evidence)===normal(c.evidence)||c.image&&c.image===other.image))
    throw Error(de('Messung und Kontrolle brauchen getrennte Belege.','Misura e verifica richiedono riscontri distinti.',"Measurement and check require separate evidence."))
}
