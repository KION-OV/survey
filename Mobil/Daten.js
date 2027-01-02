let db, current=null, tab='projects', language='de', selected='', direction='n', busy=false, menuOpen=false, slim=false
let pending=[], library=[], selectedItem='', modalUrls=[], renderUrls=[], fileOwner=null, query=''
const CHUNK=1048576, MAX_TOTAL=128*1024**3, MAX_ITEMS=10000, MAX_META=16*1024**2
const dirs=()=>({n:de('Nord','Nord',"North"),e:de('Ost','Est',"East"),s:de('Süd','Sud',"South"),w:de('West','Ovest',"West"),up:de('Oben','Alto',"Up"),down:de('Unten','Basso',"Down")})
const kinds=()=>({site:de('Grundstück','Lotto',"Site"),facade:de('Fassade','Facciata',"Façade"),level:de('Geschoss','Piano',"Storey"),room:de('Raum','Locale',"Room"),link:de('Übergang','Passaggio',"Connection"),stair:de('Treppe','Scala',"Stairs"),roof:de('Dach','Tetto',"Roof"),plant:de('Anlage','Impianto',"Equipment"),detail:de('Detail','Dettaglio',"Detail")})
const purposes=()=>({scale:de('Skalierung','Scala del modello',"Scale"),control:de('Kontrolle','Verifica',"Check"),detail:de('Anschlussdetail','Dettaglio',"Joint detail"),fabrication:de('Fertigungsmaß','Misura di produzione',"Fabrication dimension")})
const formats={jpg:'image/jpeg',jpeg:'image/jpeg',png:'image/png',heic:'image/heic',heif:'image/heif',mp4:'video/mp4',mov:'video/quicktime',webm:'video/webm',e57:'application/octet-stream',ply:'application/octet-stream',las:'application/octet-stream',laz:'application/octet-stream',xyz:'text/plain'}
const newArea=(name,kind='facade',parent=null,to=null)=>({id:id(),name,kind,parent,to})
const newProject=name=>({version:1,id:id(),name,revision:0,changed:Date.now(),areas:[newArea(de('Außenansichten','Esterni',"Exterior views"))],captures:[],controls:[]})
const nid=r=>Object.fromEntries(r.map(v=>[v.id,v]))
const findArea=(ref,p=current)=>p?.areas.find(r=>r.id===ref)
const names=(ref,p=current)=>{
  let parts=[]
  for(let n=findArea(ref,p);n;n=findArea(n.parent,p))parts.unshift(n.name)
  return parts.join(' / ')
}
const total=p=>p.captures.reduce((n,f)=>n+f.bytes,0)
const thisArea=()=>findArea(selected)
const shots=a=>current.captures.filter(f=>f.area===a)
const seen=a=>new Set(shots(a).map(f=>f.side))
const normal=s=>s.trim().replace(/\s+/g,' ').toLowerCase()
function check(p) {
  function must(ok){if(!ok)throw Error(de('Angaben im Aufnahmeprojekt prüfen.','Controlla i dati del rilievo.',"Check the survey project data."))}
  const string=(s,n)=>typeof s==='string'&&s===s.trim()&&s.length>0&&[...s].length<=n&&!/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(s)
  const ids=new Set(), files=new Set(), segments=new Set(), areas=new Set()
  const uid=u=>{must(typeof u==='string'&&/^[0-9a-f]{32}$/.test(u)&&!ids.has(u));ids.add(u)}
  const date=d=>Number.isSafeInteger(d)&&d>0&&d<=8640000000000000
  const exact=(obj,keys)=>must(obj&&typeof obj==='object'&&Object.keys(obj).sort().join(' ')===keys.split(' ').sort().join(' '))
  exact(p,'version id name revision changed areas captures controls')
  must(p.version===1&&string(p.name,100)&&Number.isSafeInteger(p.revision)&&p.revision>=0&&date(p.changed))
  uid(p.id)
  for(const a of [p.areas,p.captures,p.controls])must(Array.isArray(a)&&a.length<=MAX_ITEMS)
  must(p.areas.length>0&&p.areas.length<=2048)
  const by=nid(p.areas)
  for(const a of p.areas){
    exact(a,'id name kind parent to')
    uid(a.id);must(string(a.name,100)&&Object.hasOwn(kinds(),a.kind))
    const key=(a.parent||'-')+':'+normal(a.name)
    if(areas.has(key))throw Error(de('Diesen Ort gibt es hier schon.','Questo luogo esiste già.',"This location already exists here."))
    areas.add(key)
    let loc=a
    for(let i=0;loc.parent!==null;i++){
      must(i<12&&Object.hasOwn(by,loc.parent));loc=by[loc.parent];must(loc.kind!=='link')
    }
    must(a.kind==='link'?a.parent&&Object.hasOwn(by,a.to)&&a.to!==a.id&&a.to!==a.parent&&by[a.to].kind!=='link':a.to===null)
  }
  must(total(p)<=MAX_TOTAL)
  const capture=nid(p.captures)
  for(const f of p.captures){
    exact(f,'id area side name ext bytes checksum captured source width height sharpness motion')
    uid(f.id);must(Object.hasOwn(by,f.area)&&Object.hasOwn(dirs(),f.side)&&Object.hasOwn(formats,f.ext))
    must(string(f.name,255)&&Number.isSafeInteger(f.bytes)&&f.bytes>0&&date(f.captured)&&['file','picker','camera','recovered'].includes(f.source))
    must(/^[0-9a-f]{64}$/.test(f.checksum)&&!files.has(f.checksum));files.add(f.checksum)
    for(const n of [f.width,f.height])must(Number.isInteger(n)&&n>=0&&n<=250000)
    must(f.sharpness===null||Number.isFinite(f.sharpness)&&f.sharpness>=0&&f.sharpness<=1e7)
    must(Array.isArray(f.motion)&&f.motion.length<=6000)
    let last=-1
    for(const m of f.motion){
      must(Array.isArray(m)&&m.length===7&&m.every(n=>n===null||Number.isFinite(n)&&Math.abs(n)<1e9))
      must(Number.isInteger(m[0])&&m[0]>=last);last=m[0]
    }
  }
  for(const c of p.controls){
    exact(c,'id area role a b mm sigma evidence image recorded')
    uid(c.id)
    must(Object.hasOwn(by,c.area)&&Object.hasOwn(purposes(),c.role)&&string(c.a,100)&&string(c.b,100)&&string(c.evidence,250)&&date(c.recorded))
    must(Number.isFinite(c.mm)&&c.mm>=0.1&&c.mm<=10000000&&Number.isFinite(c.sigma)&&c.sigma>=0.001&&c.sigma<=100000&&c.sigma<=c.mm)
    must(c.image===null||Object.hasOwn(capture,c.image)&&capture[c.image].area===c.area)
    const pair=[normal(c.a),normal(c.b)].sort()
    if(pair[0]===pair[1])throw Error(de('Zwei unterschiedliche Punkte nennen.','Indica due punti distinti.',"Name two different points."))
    const key=JSON.stringify([c.area,...pair])
    if(segments.has(key))throw Error(de('Diese Strecke ist schon erfasst. Zur Korrektur das Maß bearbeiten.','Misura già presente. Per correggerla modifica la misura.',"This distance has already been recorded. Edit the existing measurement to correct it."))
    segments.add(key)
  }
  must(new TextEncoder().encode(JSON.stringify(p)).length<=MAX_META)
}
function req(r){return new Promise((ok,bad)=>{r.onsuccess=()=>ok(r.result);r.onerror=()=>bad(r.error)})}
function tx(names,start){
  return new Promise((ok,bad)=>{
    const t=db.transaction(names,'readwrite')
    let reason
    t.oncomplete=()=>ok()
    t.onabort=()=>bad(reason||t.error||Error(de('Speichern abgebrochen.','Salvataggio annullato.',"Save cancelled.")))
    const abort=e=>{reason=e;t.abort()}
    try {start(n=>t.objectStore(n),abort)}catch(e){abort(e)}
  })
}
async function openDb(){
  if(!globalThis.crypto?.subtle||!globalThis.indexedDB)throw Error(de('Für dieses Gerät einen aktuellen Browser mit lokalem Speicher und WebCrypto verwenden.','Usa un browser con archiviazione locale e WebCrypto.',"Use an up-to-date browser with local storage and WebCrypto on this device."))
  const r=indexedDB.open('kionov-survey-aufnahme',1)
  r.onupgradeneeded=()=>{for(const t of ['projects','files','prefs','pending','parts'])r.result.createObjectStore(t)}
  db=await req(r)
  db.onversionchange=()=>db.close()
  await clearStages()
  await loadList()
  const savedPrefs=await all('prefs')
  fieldLists=savedPrefs.filter(t=>t?.schemaVersion==='kionov.survey-fieldlist/1')
  assignments=savedPrefs.filter(t=>['kionov.survey-retake/1','kionov.survey-retake/2','kionov.survey-retake/3'].includes(t?.schemaVersion))
  const pref=await read('prefs','last')
  if(pref){language=['de','it','en'].includes(pref.lang)?pref.lang:'de';slim=!!pref.slim}
  const p=library.find(p=>p.id===pref?.id)
  if(p){setActive(p,pref?.place,pref?.dir);tab='capture'}
}
const read=(table,k)=>req(db.transaction(table).objectStore(table).get(k))
const all=table=>req(db.transaction(table).objectStore(table).getAll())
async function loadList(){
  library=(await all('projects')).sort((a,b)=>b.changed-a.changed)
  pending=await all('pending')
}
const back=[],forward=[]
function setActive(p,loc,dir){
  openField='';fieldPage=0
  back.length=forward.length=0;analysis=null;confirmation=null;sharedCopy=null
  check(p);current=p;selected=findArea(loc,p)?loc:p.areas[0].id;direction=Object.hasOwn(dirs(),dir)?dir:'n'
  query='';selectedItem=''
}
const prefs=()=>tx(['prefs'],s=>s('prefs').put({lang:language,id:current?.id||null,place:selected,dir:direction,slim},'last'))
// Manche WebKit-Speicher akzeptieren in IndexedDB keine Blobs. Nur bei diesem
// Fehler denselben Schreibvorgang mit Binärblöcken wiederholen. Quoten- und
// Revisionsfehler müssen weiterhin zum Abbruch führen.
let binaryParts=false
async function durable(save,blocks){
  if(!binaryParts){
    try{return await save()}catch(e){
      if(e.name!=='DataCloneError'&&!/Blob(?:\/File)?(?: data)? .*stor|stor.*Blob/i.test(e.message))throw e
      binaryParts=true
    }
  }
  return blocks()
}
function writePart(pid,part,b){
  const put=value=>tx(['parts'],s=>s('parts').add(value,[pid,part]))
  return durable(()=>put(b),async()=>put(await b.arrayBuffer()))
}
const partRange=pid=>IDBKeyRange.bound([pid,0],[pid,Number.MAX_SAFE_INTEGER])
function dropPending(s,pid){s('pending').delete(pid);s('parts').delete(partRange(pid))}
// Der Projektstand erhält die Verweise auf die Daten erst zusammen mit
// der erfolgreichen Revisionsprüfung. Abgebrochene Importe bleiben privat.
const blockError=()=>Error(de('Dateiblöcke fehlen oder sind verändert. Original prüfen.','Blocchi del file assenti o modificati. Verifica l’originale.','File blocks missing or changed. Check the original.'))
const isBlocks=b=>b?.format==='blocks/1'&&/^media-[0-9a-f]{32}$/.test(b.ref)
const stageKey=ref=>['stage',ref]
async function clearStages(){
  const stages=(await all('prefs')).filter(b=>isBlocks(b)&&b.until<Date.now())
  if(stages.length)await tx(['prefs','parts'],s=>{
    for(const b of stages){
      const key=stageKey(b.ref),r=s('prefs').get(key)
      r.onsuccess=()=>{if(r.result?.until===b.until){s('parts').delete(partRange(b.ref));s('prefs').delete(key)}}
    }
  })
}
async function stageFiles(p,blobs,save){
  const refs=[],files=[]
  try{
    for(const [key,blob] of blobs){
      const f=p.captures.find(c=>c.id===key),ref='media-'+id(),b={format:'blocks/1',ref,size:blob.size}
      if(!f||blob.size!==f.bytes)throw blockError()
      await tx(['prefs'],s=>s('prefs').add({...b,until:Date.now()+86400000},stageKey(ref)))
      refs.push(ref)
      const hash=await fingerprint(blob,(bytes,i)=>{
        checked()
        return tx(['parts'],s=>s('parts').add(bytes,[ref,i]))
      })
      if(hash!==f.checksum)throw blockError()
      files.push([key,b])
    }
    checked()
    await save(files)
  }catch(e){
    await tx(['prefs','parts'],s=>{for(const ref of refs){s('prefs').delete(stageKey(ref));s('parts').delete(partRange(ref))}})
    throw e
  }
}
async function commit(p,blobs=[],remove=[],pid=null,create=false,preserve=false){
  check(p)
  const base=p.revision
  // Eine Wiederherstellung auf einem neuen Gerät behält den aufgenommenen
  // Stand. Erst bei einer tatsächlichen Bearbeitung entsteht die Folgerevision.
  if(!(create&&preserve))p={...p,revision:base+1,changed:Date.now()}
  check(p)
  const save=files=>tx(['projects','files','pending','parts','prefs'],(s,abort)=>{
    const existing=s('projects').get(p.id)
    existing.onsuccess=()=>{
      if(create?existing.result!==undefined:existing.result?.revision!==base){
        abort(Error(de('Das Projekt hat sich in einem anderen Fenster geändert. Erneut öffnen.','Progetto modificato in un’altra finestra. Riaprilo.',"Project changed in another window. Reopen it.")));return
      }
      try{
        for(const [key,blob] of files){
          if(isBlocks(blob)){
            const k=stageKey(blob.ref),r=s('prefs').get(k)
            r.onsuccess=()=>{if(!r.result)abort(blockError());else s('prefs').delete(k)}
          }
          s('files').add(blob,[p.id,key])
        }
        for(const key of remove){
          const k=[p.id,key],r=s('files').get(k)
          r.onsuccess=()=>{if(isBlocks(r.result))s('parts').delete(partRange(r.result.ref))}
          s('files').delete(k)
        }
        if(pid)dropPending(s,pid)
        s('prefs').delete('copy:'+p.id)
        s('projects').put(p,p.id)
      }catch(e){abort(e)}
    }
  })
  if(blobs.length)await durable(()=>save(blobs),()=>stageFiles(p,blobs,save))
  else await save([])
  current=p;confirmation=null;sharedCopy=null
  library=[p,...library.filter(r=>r.id!==p.id)]
  if(pid)pending=pending.filter(f=>f.id!==pid)
}
async function update(change,files=[],remove=[],pid=null){
  const next=structuredClone(current)
  change(next)
  const before=current,removed=[]
  for(const key of remove){
    const blob=await blobFor(before.captures.find(f=>f.id===key),before)
    if(!blob)throw Error(de('Original fehlt.','Originale mancante.',"Original missing."))
    removed.push([key,blob])
  }
  await commit(next,files,remove,pid)
  back.push({before,after:current,files,removed})
  if(back.length>20)back.shift()
  forward.length=0
}
async function replay(redo){
  const from=redo?forward:back,entry=from.at(-1)
  if(!entry)return
  const p=redo?entry.after:entry.before,add=redo?entry.files:entry.removed,del=redo?entry.removed:entry.files
  if(p.id!==current.id)throw Error(de('Projekt gewechselt.','Progetto cambiato.',"Project changed."))
  await commit({...p,revision:current.revision},add,del.map(pair=>pair[0]))
  from.pop();(redo?back:forward).push(entry)
  if(!thisArea())selected=current.areas[0].id
  await prefs()
}
async function blobFor(f,p=current,stream=false){
  const data=await read('files',[p.id,f.id])
  if(!isBlocks(data))return data
  if(data.size!==f.bytes)throw blockError()
  async function block(i){
    const value=await read('parts',[data.ref,i])
    if(!(value instanceof ArrayBuffer)||value.byteLength!==Math.min(CHUNK,data.size-i*CHUNK))throw blockError()
    return value
  }
  // Beim Export wird immer nur der aktuelle MiB-Block gelesen.
  if(stream)return {size:data.size,slice:start=>({arrayBuffer:()=>block(start/CHUNK)})}
  const blocks=[]
  for(let i=0;i*CHUNK<data.size;i++)blocks.push(new Blob([await block(i)]))
  return new Blob(blocks,{type:formats[f.ext]})
}
const hex=b=>Array.from(new Uint8Array(b),n=>n.toString(16).padStart(2,'0')).join('')
async function fingerprint(file,callback){
  const blocks=new Uint8Array(32*Math.ceil(file.size/CHUNK))
  for(let i=0;i<blocks.byteLength/32;i++){
    const block=await file.slice(i*CHUNK,(i+1)*CHUNK).arrayBuffer()
    blocks.set(new Uint8Array(await crypto.subtle.digest('SHA-256',block)),i*32)
    if(callback)await callback(block,i)
  }
  return hex(await crypto.subtle.digest('SHA-256',blocks))
}
