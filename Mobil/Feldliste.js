// Read-only site notes. No project edits, external actions or measurements.
// Only controlled codes in the bundled text catalogue select an instruction.
let fieldLists=[],incomingList=null,openField='',fieldPage=0
const fieldKey=(project,level)=>['survey-list',project,level]
const fieldTitle=()=>de('Nachmessliste','Elenco dei rilievi','Site checklist')
const fieldBad=()=>de('Liste, Geschoss oder Aufnahmestand passen nicht zusammen.','Elenco, piano o revisione del rilievo non corrispondono.','Checklist, storey or survey revision do not match.')
const olderList=(q,p)=>q.sourceRevision!==p.revision||q.sourceChanged!==p.changed
function belongsTo(a,id,places){
  for(let i=0;a&&i<=12;i++){
    if(a.kind==='level')return a.id===id
    a=places.get(a.parent)
  }
  return false
}
function validList(q,p,opening=false){
  const hex=v=>typeof v==='string'&&/^[a-f0-9]{32}$/.test(v)
  const plain=v=>v&&typeof v==='object'&&!Array.isArray(v)
  const pos=v=>Number.isSafeInteger(v)&&v>0
  if(!p||!plain(q)||q.schemaVersion!=='kionov.survey-fieldlist/1'
    ||Object.keys(q).sort().join(' ')!=='areas levelId projectId schemaVersion sourceChanged sourceRevision'
    ||!hex(q.projectId)||!hex(q.levelId)||q.projectId!==p.id||!pos(q.sourceRevision)||!pos(q.sourceChanged)
    ||q.sourceRevision>p.revision||q.sourceRevision===p.revision&&q.sourceChanged!==p.changed
    ||opening&&olderList(q,p)||!Array.isArray(q.areas)||!q.areas.length||q.areas.length>p.areas.length)return false
  const places=new Map(p.areas.map(a=>[a.id,a]))
  const pictures=new Map(p.captures.map(f=>[f.id,f]))
  const used=new Set()
  let n=0
  for(const a of q.areas){
    if(!plain(a)||Object.keys(a).sort().join(' ')!=='areaId steps'||!hex(a.areaId)||used.has(a.areaId)
      ||!belongsTo(places.get(a.areaId),q.levelId,places)||!Array.isArray(a.steps)||!a.steps.length)return false
    used.add(a.areaId)
    for(const s of a.steps){
      if(++n>4096||!plain(s)||typeof s.code!=='string'||!Object.hasOwn(fieldTexts,s.code)
        ||Object.keys(s).some(k=>!['code','target','captureId','seconds','side'].includes(k)))return false
      if('target' in s&&(typeof s.target!=='string'||!s.target||[...s.target].length>100||s.target.trim()!==s.target
          ||/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(s.target)))return false
      if(['turn','side'].includes(s.code)){
        if(typeof s.side!=='string'||!['n','e','s','w','up','down'].includes(s.side)
          ||s.code==='turn'&&!sides.includes(s.side))return false
      }else if('side' in s)return false
      if(['orientation','blur','join'].includes(s.code)){
        if(!hex(s.captureId)||pictures.get(s.captureId)?.area!==a.areaId)return false
      }else if('captureId' in s)return false
      if('seconds' in s&&(!s.captureId||!Number.isFinite(s.seconds)||s.seconds<0))return false
    }
  }
  return true
}
function listName(q){
  return fieldTitle()+' · '+names(q.levelId)+' · R'+q.sourceRevision
}
function listPreview(q){
  if(!validList(q,current,true))throw Error(fieldBad())
  if(fieldLists.some(f=>f.projectId===q.projectId&&f.levelId===q.levelId))throw Error(de('Für dieses Geschoss ist bereits eine Liste geöffnet. Zuerst die alte Liste schließen.','Per questo piano esiste già un elenco. Chiudilo prima di aprirne uno nuovo.','A checklist for this storey is already open. Close it before loading another.'))
  incomingList=q
  const summary=q.areas.map(a=>pair(names(a.areaId),a.steps.length)).join('')
  dialog(fieldTitle(),minor('pin',names(q.levelId)+' · R'+q.sourceRevision)+summary+note(de('Nur Hinweise zur Begehung. Bitte Quelle und Orte prüfen. Die Liste ändert keine Maße.','Solo indicazioni per il sopralluogo. Verifica fonte e luoghi. L’elenco non modifica alcuna misura.','Site visit notes only. Check the source and locations. This list leaves measurements unchanged.')),'field-accept',de('Liste öffnen','Apri elenco','Open checklist'))
}
async function acceptList(){
  const q=incomingList
  if(!validList(q,current,true))throw Error(fieldBad())
  const project=current
  await tx(['projects','prefs'],(s,abort)=>{
    const get=s('projects').get(q.projectId)
    get.onsuccess=()=>{
      if(!validList(q,get.result,true)){abort(Error(fieldBad()));return}
      s('prefs').add(q,fieldKey(q.projectId,q.levelId))
    }
  })
  incomingList=null
  fieldLists.push(q)
  if(current===project){
    fieldPage=0;openField=q.levelId;tab='capture'
    if(!q.areas.some(a=>a.areaId===selected))selected=q.areas[0].areaId
    await prefs()
  }
}
async function closeList(id){
  const q=fieldLists.find(f=>f.projectId===current?.id&&f.levelId===id)
  if(!q)throw Error(fieldBad())
  await tx(['prefs'],(s,abort)=>{
    const key=fieldKey(q.projectId,id)
    const get=s('prefs').get(key)
    get.onsuccess=()=>{
      if(JSON.stringify(get.result)!==JSON.stringify(q)){abort(Error(fieldBad()));return}
      s('prefs').delete(key)
    }
  })
  fieldLists=fieldLists.filter(f=>f!==q)
  openField='';fieldPage=0
}
function fieldLine(s,pics){
  const parts=[]
  if(s.target)parts.push(s.target)
  if(s.side)parts.push(s.code==='turn'?corner(s.side,sides[(sides.indexOf(s.side)+1)%4]):dirs()[s.side])
  if(s.captureId)parts.push(pics.get(s.captureId).name)
  if('seconds' in s)parts.push(s.seconds.toFixed(3)+' s')
  const label=parts.length?'<b>'+esc(parts.join(' · '))+'</b>':''
  const show=s.side?btn('field-side','frames',dirs()[s.side],'plain',opt('id',s.side)):''
  return '<li>'+label+'<span>'+esc(de(...fieldTexts[s.code]))+'</span>'+show+'</li>'
}
function fieldView(){
  return fieldLists.filter(f=>f.projectId===current.id).map(q=>{
    const ok=validList(q,current)
    const title=ok?listName(q):fieldTitle()+' · R'+q.sourceRevision
    const clear=btn('field-close','close',de('Liste schließen','Chiudi elenco','Close checklist'),'plain',opt('id',q.levelId))
    if(!ok)return '<section class="field-notes">'+note(fieldBad())+clear+'</section>'
    if(openField!==q.levelId)return btn('field-open','rule',title,'outline wide',opt('id',q.levelId))
    const older=olderList(q,current)?note(de('Ältere Aufnahme. Die Liste ist ein früherer Stand. Den aktuellen Befund in SURVEY prüfen.','Rilievo precedente. L’elenco è riferito a una revisione precedente. Verifica lo stato attuale in SURVEY.','Earlier survey. This list is a snapshot. Check the current observations in SURVEY.')):''
    const choose=q.areas.map(a=>btn('field-place','pin',names(a.areaId)+' · '+a.steps.length,a.areaId===selected?'solid':'outline',opt('id',a.areaId))).join('')
    const lines=q.areas.find(a=>a.areaId===selected)?.steps||[]
    const size=3, start=Math.min(fieldPage,Math.max(0,Math.floor((lines.length-1)/size)))*size
    const range=lines.length>size?'<div class="field-range">'+(start+1)+'–'+Math.min(start+size,lines.length)+' / '+lines.length+'</div>':''
    const pics=new Map(current.captures.map(f=>[f.id,f]))
    const items=lines.slice(start,start+size).map(s=>fieldLine(s,pics)).join('')
    const paging=range+(start?btn('field-prev','turn',de('Zurück','Indietro','Back'),'plain'):'')+
      (start+size<lines.length?btn('field-next','arrow',de('Weitere Hinweise','Altre indicazioni','More notes'),'plain'):'')
    return '<section class="field-notes"><b>'+esc(title)+'</b>'+older+'<div class="field-places">'+choose+'</div>'+
      (items?'<ol start="'+(start+1)+'">'+items+'</ol>':'')+'<div class="field-paging">'+paging+'</div>'+
      btn('field-hide','close',de('Einklappen','Comprimi','Collapse'),'plain')+clear+'</section>'
  }).join('')
}
