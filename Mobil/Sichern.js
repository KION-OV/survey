let cancelled=false
const MAGIC='KIONCAM1', ROUNDS=600000, enc=new TextEncoder()
function phrase(s){
  const n=enc.encode(s)
  if([...s].length<12||n.length>1024||!s.trim())throw Error(de('Mindestens zwölf Zeichen und höchstens 1024 UTF-8-Bytes eingeben.','Inserisci almeno dodici caratteri e al massimo 1024 byte UTF-8.',"Use at least twelve characters and up to 1,024 UTF-8 bytes."))
  return n
}
function checked(){
  if(cancelled)throw Error(de('Abgebrochen. Das lokale Projekt ist unverändert.','Operazione annullata. Progetto locale invariato.',"Cancelled. The local project is unchanged."))
}
async function keyring(head,pass,op){
  const data=phrase(pass)
  try {
    const k=await crypto.subtle.importKey('raw',data,'PBKDF2',false,['deriveKey'])
    const key=await crypto.subtle.deriveKey({name:'PBKDF2',salt:head.slice(20,36),iterations:ROUNDS,hash:'SHA-256'},k,{name:'AES-GCM',length:256},false,[op])
    checked()
    let record=0
    return block=>{
      checked()
      if(record>=2**32)throw Error(de('Zu viele Blöcke.','Troppi blocchi.',"Too many blocks."))
      const nonce=new Uint8Array(12),aad=new Uint8Array(52)
      nonce.set(head.subarray(36,44))
      new DataView(nonce.buffer).setUint32(8,record++)
      aad.set(head);aad.set(nonce.subarray(8),48)
      return crypto.subtle[op]({name:'AES-GCM',iv:nonce,additionalData:aad,tagLength:128},key,block)
    }
  }finally{data.fill(0)}
}
function sizeOnDisk(p,meta){
  return 48+meta+16+p.captures.reduce((n,f)=>n+f.bytes+Math.ceil(f.bytes/CHUNK)*16,0)
}
async function pack(p,pass,handle){
  check(p);checked()
  const manifest=enc.encode(JSON.stringify(p))
  const head=new Uint8Array(48),view=new DataView(head.buffer)
  head.set(enc.encode(MAGIC));view.setUint32(8,1,true);view.setUint32(12,ROUNDS,true);view.setUint32(16,CHUNK,true)
  crypto.getRandomValues(head.subarray(20,44));view.setUint32(44,manifest.length+16,true)
  const size=sizeOnDisk(p,manifest.length)
  if(size>512*CHUNK&&!handle)throw Error(de('Über 512 MiB direkt in eine Datei schreiben oder kleinere Projekte nutzen.','Oltre 512 MiB salva direttamente in un file o usa progetti più piccoli.',"For more than 512 MiB, write directly to a file or use smaller projects."))
  const seal=await keyring(head,pass,'encrypt')
  const parts=[],out=handle?await handle.createWritable():null
  let done=0
  async function send(block){
    checked()
    const bytes=block.byteLength
    if(out)await out.write(block)
    else parts.push(new Blob([block]))
    done+=bytes
    progress(de('Verschlüsseln','Cifratura',"Encrypt"),done,size)
  }
  try{
    await send(head);await send(await seal(manifest))
    for(const f of p.captures){
      const blob=await blobFor(f,p,true)
      if(!blob||blob.size!==f.bytes||await fingerprint(blob,async b=>send(await seal(b)))!==f.checksum)throw Error(de('Original fehlt oder ist verändert.','Originale assente o modificato.',"Original file missing or changed.")+' '+f.name)
    }
    checked()
    if(size!==done)throw Error(de('Länge stimmt nicht.','Lunghezza errata.',"Length mismatch."))
    if(out)await out.close()
    else return new Blob(parts,{type:'application/octet-stream'})
  }catch(e){if(out)await out.abort().catch(()=>{});throw e}
  finally{manifest.fill(0)}
}
async function unpack(input,pass){
  const invalid=()=>Error(de('Kennwort oder Aufnahmeprojekt ungültig. Es wurde nichts übernommen.','Password o file non valido. Nessun dato importato.',"Invalid password or survey file. Nothing was imported."))
  const head=new Uint8Array(await input.slice(0,48).arrayBuffer())
  if(head.length!==48||new TextDecoder().decode(head.slice(0,8))!==MAGIC)throw invalid()
  const view=new DataView(head.buffer),len=view.getUint32(44,true)
  if(view.getUint32(8,true)!==1||view.getUint32(12,true)!==ROUNDS||view.getUint32(16,true)!==CHUNK||len<18||len>MAX_META+16||len+48>input.size)throw invalid()
  const open=await keyring(head,pass,'decrypt')
  let pos=48
  async function decode(n){
    const block=await input.slice(pos,pos+n).arrayBuffer()
    pos+=n
    if(block.byteLength!==n)throw invalid()
    progress(de('Prüfe Kopie','Verifica copia',"Checking copy"),pos,input.size)
    checked()
    try{return await open(block)}catch{throw invalid()}
  }
  const bytes=await decode(len)
  let p
  try {p=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes));check(p)}catch{throw invalid()}
  if(input.size!==sizeOnDisk(p,len-16))throw invalid()
  const list=[]
  for(const f of p.captures){
    const parts=[]
    for(let n=0;n<f.bytes;n+=CHUNK)parts.push(new Blob([await decode(Math.min(CHUNK,f.bytes-n)+16)]))
    const b=new Blob(parts,{type:formats[f.ext]})
    if(await fingerprint(b)!==f.checksum)throw invalid()
    await signature(b,f.ext)
    list.push([f.id,b])
  }
  checked()
  if(pos!==input.size)throw invalid()
  return {p,list}
}
function saveBlob(blob,name){
  const url=URL.createObjectURL(blob),a=document.createElement('a')
  a.href=url;a.download=name;document.body.appendChild(a);a.click();a.remove()
  setTimeout(()=>URL.revokeObjectURL(url),120000)
}
function exportName(p){return 'Aufmass-'+p.id.slice(0,8)+'-R'+p.revision+'.kaufnahme'}
async function exportProject(data){
  const p=current,pass=data.get('pass')
  if(pass!==data.get('again'))throw Error(de('Die Kennwörter stimmen nicht überein.','Le password non coincidono.',"Passwords do not match."))
  phrase(pass)
  const handle=data.has('direct')?await showSaveFilePicker({suggestedName:exportName(p),types:[{description:de('Aufnahmeprojekt','Rilievo',"Survey project"),accept:{'application/octet-stream':['.kaufnahme']}}]}):null
  const blob=await pack(p,pass,handle)
  if(blob)saveBlob(blob,exportName(p))
  prepared={id:p.id,revision:p.revision,time:Date.now()}
}
async function importProject(data){
  const file=data.get('backup')
  if(!file?.size)throw Error(de('Eine .kaufnahme-Datei auswählen.','Seleziona un file .kaufnahme.',"Choose a .kaufnahme file."))
  const {p,list}=await unpack(file,data.get('pass'))
  const exists=await read('projects',p.id)
  if(exists){p.id=id();p.name=[...p.name].slice(0,88).join('')+de(' · Kopie',' · Copia'," · Copy");p.revision=0}
  await commit(p,list,[],null,true,!exists)
  setActive(current)
  await prefs();tab='capture'
}
