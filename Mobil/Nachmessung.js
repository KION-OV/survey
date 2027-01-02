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
  const id=v=>typeof v==='string'&&v.trim()===v&&v.length>0&&[...v].length<=100
    &&!/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(v)
  if(!p||!t||typeof t!=='object'||Array.isArray(t))return false
  const keys=Object.keys(t).sort().join(' ')
  const view=t.schemaVersion==='kionov.survey-retake/3'
  if(view){
    if(!['left','right','both'].includes(t.viewpoint))return false
    const want='areaId '+('locator' in t?'locator ':'')+'objectId projectId property schemaVersion sourceRevision taskId viewpoint'
    if(keys!==want)return false
  }else if(t.schemaVersion==='kionov.survey-retake/2'){
    if(keys!=='areaId locator objectId projectId property schemaVersion sourceRevision taskId')return false
  }else if(t.schemaVersion!=='kionov.survey-retake/1'||keys!=='areaId objectId projectId property schemaVersion sourceRevision taskId')return false
  if('locator' in t){
    const l=t.locator
    if(!l||typeof l!=='object'||Object.keys(l).sort().join(' ')!=='count fromStart wallId'||!id(l.wallId)
      ||!Number.isSafeInteger(l.count)||!Number.isSafeInteger(l.fromStart)
      ||l.count<1||l.count>64||l.fromStart<1||l.fromStart>l.count)return false
  }
  return t.property==='sill'&&hex(t.taskId)&&hex(t.areaId)&&hex(t.projectId)&&id(t.objectId)
    &&t.projectId===p.id&&p.areas.some(a=>a.id===t.areaId)&&Number.isSafeInteger(t.sourceRevision)
    &&t.sourceRevision>0&&t.sourceRevision<=p.revision&&(!opening||p.revision===t.sourceRevision)
}
function localTask(s){
  const t=assignments.find(t=>t.taskId===s&&validTask(t,current)&&t.areaId===selected)
  if(!t)throw Error(de('Auftrag und aktuellen Ort prüfen.','Verifica incarico e luogo attuale.',"Check the request and current location."))
  return t
}
const taskName=t=>t.objectId+' · '+de('Brüstung','Davanzale',"Sill height")+' · '+t.taskId.slice(0,8)
function viewpoint(t){
  if(t?.schemaVersion!=='kionov.survey-retake/3')return ''
  return t.viewpoint==='left'?de('Von links','Da sinistra','From the left'):
    t.viewpoint==='right'?de('Von rechts','Da destra','From the right'):
    t.viewpoint==='both'?de('Von links und rechts','Da entrambi i lati','From both sides'):''
}
function taskHelp(t){
  const pos=viewpoint(t)
  const hint=pos?pos+' · '+de('Auf das Fenster blicken und Brüstung mit Fertigboden fotografieren. ','Guarda verso la finestra e fotografa insieme il davanzale e il pavimento finito. ','Face the window and photograph the sill and finished floor together. '):''
  return hint+de('Ab Fertigfußboden bis zur Unterkante der Öffnung messen. Eine zweite, unabhängige Messung mit eigenem Beleg erfassen.','Misura dal pavimento finito al bordo inferiore del vano. Ripeti la misura in modo indipendente con un riscontro distinto.',"Measure from the finished floor to the bottom of the opening. Take an independent check measurement with separate evidence.")
}
// Keine Geometrie aus der Reihenfolge ableiten. A und B sind die Wandenden
// des Entwurfs. Bei langen Reihen gibt die Beschriftung beide Zählrichtungen an.
function locator(t){
  if(!t.locator)return ''
  const {wallId,fromStart:n,count}=t.locator, b=count+1-n
  const title=de('Wand','Parete','Wall')+' '+wallId+' · '+de('Fenster','Finestra','Window')+' '+n+' / '+count
  const label=de(n+'. ab A · '+b+'. ab B',n+'ª da A · '+b+'ª da B','From A: '+n+' · From B: '+b)
  const cells=count<=12?Array.from({length:count},(_,i)=>{
    const x=24+(i+.5)*(248/count),width=Math.min(48,248/count-6)
    const active=n===i+1,ink=active?'#006a7b':'#95a8b4'
    return '<g transform="translate('+x+' 0)" stroke="'+ink+'"><rect x="'+(-width/2)+'" y="7" width="'+width+'" height="28" fill="'+(active?'#d1f6fc':'#fff')+'" stroke-width="'+(active?2:1)+'"/>'+
      (active?'<path d="M0 36v16m-3 -13 3 -3 3 3m-6 10 3 3 3 -3" fill="none" stroke-width="1.5"/><text y="25" text-anchor="middle" stroke="none" fill="#004557" font-weight="700">'+n+'</text>':'<path d="M0 7v28"/>')+'</g>'
  }).join(''):'<text x="148" y="32" fill="#00596c" text-anchor="middle">'+esc(label)+'</text>'
  return '<div class="location-strip"><b>'+esc(title)+'</b><svg viewBox="0 0 296 58" aria-hidden="true" focusable="false"><path d="M22 53H274" stroke="#718391"/><g fill="#132c40" text-anchor="middle" font-weight="600"><text x="10" y="37">A</text><text x="286" y="37">B</text></g>'+cells+'</svg>'+
    '<span>'+(count<=12?esc(label)+' · ':'')+de('Schema','Schema','Diagram')+'</span></div>'
}
function readingLabel(m){
  if(!m)return ''
  const number=v=>de(String(v).replace('.',','),String(v).replace('.',','),String(v))
  return number(m.mm)+' ± '+number(m.sigma)+' mm'
}
function taskView(){
  const tasks=assignments.filter(t=>validTask(t,current)&&t.areaId===selected)
  if(!tasks.length)return ''
  return '<div class="retakes">'+tasks.map(t=>{
    if(collapsedTasks.has(t.taskId))return btn('show-task','rule',taskName(t),'plain',opt('id',t.taskId))
    const a=reading(t,'M'),b=reading(t,'K')
    const button=k=>btn(k==='M'?'main-reading':'check-reading','rule',k==='M'?de('Messung','Misura',"Measurement"):de('Kontrolle','Verifica',"Check"),'outline',opt('id',t.taskId))
    const result=a&&b?note(de('Differenz','Differenza',"Difference")+' '+fmt(Math.abs(a.mm-b.mm))+' mm · '+de('In SURVEY prüfen','Verifica in SURVEY',"Review in SURVEY")):''
    return '<div class="retake"><b>'+esc(taskName(t))+'</b>'+locator(t)+(a&&!b?note(de('Kontrolle fehlt. Miss dieselbe Höhe unabhängig mit einem zweiten Beleg.','Manca la verifica. Misura di nuovo la stessa altezza con un riscontro indipendente.','Check missing. Measure the same height again with independent evidence.')):a&&b?'':note(taskHelp(t)))+
      (a?pair(de('Messung','Misura','Measurement'),readingLabel(a)):'')+(b?pair(de('Kontrolle','Verifica','Check'),readingLabel(b)):'')+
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
  return btn('load-task','folder',de('Nachmessauftrag oder Liste öffnen','Apri incarico o elenco','Open request or checklist'),'outline wide')
}
function proposal(file){
  if(!current||!file||file.size<2||file.size>524288)throw Error(de('Auftrag fehlt oder ist zu groß.','Incarico mancante o troppo grande.',"Request missing or too large."))
  const project=current
  return file.text().then(text=>{
    let q
    try{q=JSON.parse(text)}catch{}
    if(q?.schemaVersion==='kionov.survey-fieldlist/1'&&current===project)return listPreview(q)
    if(current!==project||file.size>8192||!validTask(q,project,true))throw Error(de('Anderes Projekt, anderer Stand oder ungültiger Nachmessauftrag.','Progetto o revisione diversi, oppure incarico non valido.',"Different project or revision, or invalid measurement request."))
    if(assignments.some(t=>t.taskId===q.taskId&&t.projectId===q.projectId&&t.areaId===q.areaId))throw Error(de('Dieser Auftrag ist bereits geöffnet.','Incarico già aperto.',"This request is already open."))
    incoming=q
    dialog(de('Nachmessauftrag prüfen','Controlla incarico',"Review measurement request"),minor('pin',names(q.areaId))+pair(de('Fenster','Finestra',"Window"),q.objectId)+pair(de('Stand','Revisione',"Revision"),q.sourceRevision)+locator(q)+note(taskHelp(q)),'accept-task',de('Am Ort anzeigen','Mostra nel luogo',"Show at location"))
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
