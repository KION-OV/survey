'use strict'
const {chromium,webkit}=require('playwright')
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs'),{pathToFileURL}=require('node:url')
const url=pathToFileURL(path.resolve(__dirname,'Aufmass.html')).href
const edge=process.argv.includes('--edge'), safari=process.argv.includes('--webkit')
if(edge&&safari)throw Error('Eine Browser-Engine wählen.')
if(safari&&(process.argv.includes('--camera')||!process.argv.includes('--ohne-kamera')&&!process.argv.includes('--planrunde')))throw Error('WebKit mit --ohne-kamera oder --planrunde verwenden. Die Kamera-Abbruchprobe verwendet das Chromium-Protokoll.')
const target=path.resolve(__dirname,process.env.SURVEY_TESTDIR||'../target/mobil',edge?'Edge':safari?'WebKit':'Chromium')
fs.mkdirSync(target,{recursive:true})
const bin=edge?['ProgramFiles(x86)','ProgramFiles'].map(v=>path.join(process.env[v]||'', 'Microsoft/Edge/Application/msedge.exe')).find(f=>fs.existsSync(f)):undefined
if(edge&&!bin)throw new Error('Microsoft Edge wurde nicht gefunden.')
const pass='Nur für die lokale Probe · 3941'
const proof={modus:'Offline · synthetische Dateien · ohne physisches Gerät',einstieg:url.split('/').pop(),ansichten:[],proben:[]}
const log=(k,v=true)=>{proof.proben.push([k,v]);console.log(k,JSON.stringify(v).slice(0,200))}
const fail=[]
let shotFailure='',p,b
async function start(fake=false){
  b=await (safari?webkit:chromium).launch({executablePath:safari?process.env.SURVEY_WEBKIT:bin,args:fake?['--use-fake-device-for-media-stream','--use-fake-ui-for-media-stream']:[]})
  proof.browser={name:safari?'WebKit':edge?'Edge':'Chromium',version:b.version()}
  // WebKit blockiert im simulierten Offline-Modus auch lokale Dateiseiten.
  // HTTP(S) wird vor der Navigation abgefangen, jeder Versuch bricht die Probe ab.
  const ctx=await b.newContext({offline:!safari,viewport:{width:390,height:844},isMobile:true,hasTouch:true,acceptDownloads:true,reducedMotion:'reduce'})
  await ctx.route(/^https?:/,route=>route.abort())
  if(!fake){
    // Nie eine echte Kamera anfragen, auch wenn der Runner Dialoge zulässt.
    await ctx.addInitScript(()=>{
      window.mockStops=0
      Object.defineProperty(navigator,'mediaDevices',{value:{
        getUserMedia:async()=>{
          if(!window.waitForPermission)throw new DOMException('Denied','NotAllowedError')
          return new Promise(ok=>{window.lateAccess=()=>ok({getTracks:()=>[{stop(){window.mockStops++}}]})})
        }
      }})
      const schedule=window.setTimeout.bind(window)
      window.setTimeout=(fn,ms,...a)=>schedule(fn,window.fastAccess&&ms===45000?50:ms,...a)
    })
  }
  if(fake&&edge){
    // Lokaler künstlicher Bildstrom. Edge kann die Chromium-Testkamera in
    // Dateiseiten sperren. Die Seite erhält keinen Zugriff auf ein Gerät.
    await ctx.addInitScript(()=>{
      // Die erste Probe nutzt Blobs. Beim Video decken wir auch den
      // IndexedDB-Speicher ab, der nur Binärblöcke akzeptiert.
      const add=IDBObjectStore.prototype.add
      IDBObjectStore.prototype.add=function(value,...keys){
        if(this.name==='parts'&&value instanceof Blob)throw new DOMException('Blob not supported','DataCloneError')
        return add.call(this,value,...keys)
      }
      Object.defineProperty(navigator.mediaDevices,'getUserMedia',{value:async()=>{
        const c=document.createElement('canvas'),x=c.getContext('2d')
        c.width=640;c.height=480
        let tick=0
        function refresh(){
          x.fillStyle='#192e43';x.fillRect(0,0,c.width,c.height)
          x.strokeStyle='#4cf';x.lineWidth=5
          x.strokeRect(120+20*Math.sin(++tick*.12),110,270,240)
          x.fillStyle='#fff';x.font='20px sans-serif';x.fillText('KIONOV '+tick,170,230)
          if(document.body?.dataset.cover==='on'){x.fillStyle='#000';x.fillRect(220,162,200,150)}
        }
        refresh();setInterval(refresh,45)
        return c.captureStream(20)
      }})
    })
    log('Edge · lokaler Canvas-Teststrom statt Gerätekamera')
  }
  p=await ctx.newPage()
  watch(p)
  await p.goto(url)
  await p.locator('[data-do="create"]').first().waitFor()
  await p.evaluate(()=>document.fonts.ready)
  return ctx
}
function watch(page){
  page.setDefaultTimeout(16000)
  page.on('pageerror',err=>{fail.push(err.message);console.error(err.message)})
  page.on('console',m=>{if(m.type()==='error'&&!/NotAllowedError|Permission denied/.test(m.text()))console.error(m.text().slice(0,300))})
  page.on('request',r=>{if(/^https?:/.test(r.url()))fail.push('Netzversuch '+r.url().slice(0,90))})
}
async function tap(a,u='',scope=''){
  await p.locator(scope+' [data-do="'+a+'"]'+(u?'[data-id="'+u+'"]':'')).first().click()
}
async function nav(u){
  if(await p.locator('#areas').isHidden())await tap('menu')
  await tap('go',u,'#areas')
  await p.locator('#areas [aria-current=page][data-id='+u+']').waitFor({state:'attached'})
}
const input=k=>p.locator('dialog [name='+k+']')
const form=async v=>{for(const [k,s] of Object.entries(v))if(await input(k).evaluate(n=>n.matches('select')))await input(k).selectOption(s);else await input(k).fill(s)}
const submit=async(ok=true)=>{
  await p.locator('dialog [type=submit]').click()
  if(ok)await p.locator('dialog').waitFor({state:'hidden'})
  else {await p.locator('#issue').waitFor({state:'visible'});return p.locator('#issue').textContent()}
}
async function settle(){
  await p.locator('[aria-busy=true]').waitFor({state:'detached'})
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))))
}
async function snap(tag,w=390,h=844){
  await p.setViewportSize({width:w,height:h});await settle()
  const res=await p.evaluate(()=>{
    const live=document.querySelector('.live'),top=document.querySelector('#workspace').getBoundingClientRect().top
    if(live&&live.getBoundingClientRect().top<top-1)throw Error('Live-Auftrag außerhalb des sichtbaren Bereichs')
    if(live&&innerHeight<=500){
      const video=document.querySelector('#camera').getBoundingClientRect()
      const goal=live.querySelector('.live-goal')?.getBoundingClientRect()
      const hint=live.querySelector('#liveHint').getBoundingClientRect()
      const mark=live.querySelector('.reticle').getBoundingClientRect()
      if(goal?.bottom>video.top+1||hint.top<video.bottom-1||Math.abs(mark.top+mark.height/2-video.top-video.height/2)>1)
        throw Error('Hinweis verdeckt das Livebild oder Fadenkreuz liegt neben der Bildmitte')
    }
    const elements=['body','#workspace','.directions','header','footer','dialog[open]','.dbody','.actions']
    return {weite:innerWidth,hoehe:innerHeight,ueberlauf:elements.flatMap(k=>[...document.querySelectorAll(k)].filter(e=>e.clientWidth&&e.scrollWidth-e.clientWidth>2).map(e=>k+':'+(e.scrollWidth-e.clientWidth))),
      fehler:[...document.querySelectorAll('button:not([hidden]),input,select')].filter(e=>e.clientWidth&&e.scrollWidth-e.clientWidth>3&&!e.closest('input[type=file]')).map(e=>e.dataset.do||e.name||e.textContent.slice(0,12))}
  })
  proof.ansichten.push({tag,...res})
  if(res.ueberlauf.length||res.fehler.length)console.warn(tag,JSON.stringify(res))
  await p.screenshot({path:path.join(target,tag+'.png'),animations:'disabled'})
}
async function create(){
  await tap('create');await form({name:'Wohnhaus am Hof'});await submit()
  await p.locator('.face').waitFor()
}
async function evidence(){
  return await p.evaluate(async()=>{
    const db=await new Promise(r=>{const x=indexedDB.open('kionov-survey-aufnahme');x.onsuccess=()=>r(x.result)})
    const read=n=>new Promise(r=>{const x=db.transaction(n).objectStore(n).getAll();x.onsuccess=()=>r(x.result)})
    const projects=await read('projects'),blobs=await read('files'),pending=await read('pending'),parts=await new Promise(r=>{const x=db.transaction('parts').objectStore('parts').getAllKeys();x.onsuccess=()=>r(x.result)})
    const refs=blobs.filter(b=>b.format==='blocks/1')
    const blocks=parts.filter(([id])=>id.startsWith('media-'))
    if(blocks.length!==refs.reduce((n,b)=>n+Math.ceil(b.size/1048576),0)||blocks.some(([id])=>!refs.some(b=>b.ref===id)))throw Error('Fehlende oder verwaiste Dateiblöcke')
    db.close()
    return {projects,blobs:blobs.map(b=>b.size),pending,parts:parts.length-blocks.length,blocks:blocks.length}
  })
}
async function pick(files){
  await p.locator('#filePick').setInputFiles(files)
  await settle()
}
async function suite(){
  const ctx=await start()
  await snap('Start')
  await create()
  await snap('Fassade')
  await tap('add-area');await form({kind:'level',name:'Erdgeschoss'});await submit()
  await tap('add-area');await form({kind:'room',name:'Essen und Küche'});await submit()
  await tap('side','e')
  await p.locator('.directions [aria-pressed=true][data-id=e]').waitFor()
  for(const [w,h] of [[320,568],[375,667],[390,844],[430,932],[720,640],[844,390],[1280,720],[1440,900]])await snap('Raum-'+w,w,h)
  await snap('Aufnahme',390,844)
  await tap('language')
  await p.locator('html[lang=it]').waitFor({state:'attached'})
  await snap('Ripresa',375,667)
  await tap('language')
  await p.locator('html[lang=en]').waitFor({state:'attached'})
  await snap('Capture',320,640)
  await tap('language')
  await p.locator('html[lang=de]').waitFor({state:'attached'})
  await tap('camera');await settle()
  assert.match(await p.locator('#message').textContent(),/Kein Kamerazugriff/)
  log('Kamera abgelehnt, Datei bleibt verfügbar')
  await p.evaluate(()=>{window.waitForPermission=true})
  await tap('camera');await p.locator('#board .progress [data-do=abort]').click();await settle()
  await p.evaluate(()=>window.lateAccess())
  await p.waitForFunction(()=>window.mockStops===1)
  await p.evaluate(()=>{window.fastAccess=true})
  await tap('camera');await settle()
  assert.match(await p.locator('#message').textContent(),/Freigabe ausstehend/)
  await p.evaluate(()=>window.lateAccess())
  await p.waitForFunction(()=>window.mockStops===2)
  await p.evaluate(()=>{window.fastAccess=false;window.waitForPermission=false})
  assert.equal(await p.locator('#camera').count(),0)
  log('Abbruch und Zeitgrenze bei ausstehender Freigabe · verspätete Kamera zweimal gestoppt')
  const imgs=await p.evaluate(()=>{
    const c=document.createElement('canvas'),x=c.getContext('2d')
    c.width=640;c.height=480
    x.fillStyle='#98a8be';x.fillRect(0,0,640,480)
    const flat=c.toDataURL('image/jpeg')
    x.fillStyle='#cad3dd';x.fillRect(0,0,640,220)
    x.fillStyle='#ecf1f3';x.fillRect(60,125,535,306)
    x.fillStyle='#193448';x.beginPath();x.moveTo(32,131);x.lineTo(327,12);x.lineTo(614,131);x.fill()
    x.fillRect(270,272,102,159)
    for(let i=0;i<4;i++){x.fillRect(87+i*127,161,96,83);x.fillStyle='#5bacb4';x.fillRect(93+i*127,167,84,71);x.fillStyle='#193448'}
    return [flat,c.toDataURL('image/png')]
  })
  const photo=(i,name)=>({name,mimeType:i?'image/png':'image/jpeg',buffer:Buffer.from(imgs[i].split(',')[1],'base64')})
  const sharp=photo(1,'Ansicht Ost.png'),flat=photo(0,'Unscharf.jpg')
  if(safari){
    // Gültige JPEG-Kommentare bilden eine Datei über der 1-MiB-Grenze.
    const comment=Buffer.concat([Buffer.from([255,254,255,255]),Buffer.alloc(65533,32)])
    flat.buffer=Buffer.concat([flat.buffer.subarray(0,2),...Array(17).fill(comment),flat.buffer.subarray(2)])
  }
  await tap('files');await pick([sharp,flat])
  let state=await evidence(),q=state.projects[0],room=q.areas[2],outside=q.areas[0]
  assert.equal(q.captures.length,2)
  assert(q.captures[0].sharpness>45&&q.captures[1].sharpness<45)
  assert.equal(q.captures[0].side,'e')
  await tap('inspect');await settle()
  assert.match(await p.locator('.suggestion').textContent(),/Unscharf.jpg.*möglicherweise unscharf/)
  await tap('undo');await settle();assert.equal((await evidence()).blobs.length,1)
  await tap('redo');await settle();assert.equal((await evidence()).blobs.length,2)
  log('Lokaler Speicher',state.blocks?'Binärblöcke':'Blob')
  log('Konturvergleich',q.captures.map(f=>f.sharpness))
  await tap('files');await pick(sharp)
  assert.match(await p.locator('#message').textContent(),/schon als Beleg/)
  await tap('files');await pick({name:'keine.jpg',mimeType:'image/jpeg',buffer:Buffer.from('defekt')})
  assert.match(await p.locator('#message').textContent(),/Dateiinhalt/)
  log('Duplikat und falsche Signatur verworfen')
  await p.reload();await p.locator('.face').waitFor()
  assert.match(await p.locator('.place').textContent(),/Essen und Küche/)
  assert.equal((await evidence()).blobs.length,2)
  log('Offline wieder geöffnet',q.captures.length)
  await tap('measure')
  const dims={a:'Laibung links',b:'Laibung rechts',mm:'1600,25',sigma:'2',evidence:'Laser L1 · Serie 2',image:q.captures[0].id}
  await form(dims);await snap('Kontrolle');await submit()
  await tap('measure');await form({...dims,a:dims.b,b:dims.a,role:'scale'})
  assert.match(await submit(false),/Strecke ist schon/)
  await tap('close')
  log('Skalierung nicht als unabhängige Kontrolle doppelt erfasst')
  const base=(await evidence()).projects[0]
  // Bezug der gespeicherten synthetischen Zeichnung Atelierhaus, W12/F120.
  const binding=require('node:crypto').createHash('sha256').update('["zeichnung","beispiel-atelierhaus","W12",1,3.1,[14.0,9.0],[0.0,9.0],0.35,null,"F120",1.24,1.52,1.46,""]').digest('hex')
  const tag=require('node:crypto').createHash('sha256').update(JSON.stringify(['survey-retake/1',base.id,room.id,'F120',binding,'sill'])).digest('hex').slice(0,32)
  const job={schemaVersion:'kionov.survey-retake/1',projectId:base.id,areaId:room.id,sourceRevision:base.revision,taskId:tag,objectId:'F120',property:'sill'}
  const loadTask=async value=>{
    const picker=p.waitForEvent('filechooser')
    await tap('load-task')
    await (await picker).setFiles({name:'survey.retake.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(value))})
    await settle()
  }
  const level=base.areas.find(a=>a.kind==='level')
  assert.equal(level.id,room.parent)
  const list={schemaVersion:'kionov.survey-fieldlist/1',projectId:base.id,sourceRevision:base.revision,sourceChanged:base.changed,
    levelId:level.id,areas:[{areaId:room.id,steps:[
      {code:'sill',target:'F120'},{code:'blur',captureId:base.captures[1].id,seconds:0.92},
      {code:'turn',side:'e'},{code:'depth',target:'W12 <b>Nord</b>'},
      {code:'distance',target:'G1 · K-2 · A – B'},
      ...Array.from({length:10},(_,i)=>({code:'size',target:'W'+(20+i)}))
    ]}]}
  for(const changed of [{projectId:room.id},{sourceRevision:base.revision-1},{sourceChanged:base.changed-1},{levelId:outside.id},
    {areas:[...list.areas,...list.areas]},{areas:[{areaId:outside.id,steps:[{code:'sill'}]}]},
    {areas:[{areaId:room.id,steps:[{code:'join',captureId:outside.id}]}]},
    {areas:[{areaId:room.id,steps:[{code:'unknown'}]}]},
    {areas:[{areaId:room.id,steps:[{code:'sill',mm:900}]}]}]){
    await loadTask({...list,...changed})
    assert.equal(await p.locator('dialog[open]').count(),0)
    assert.equal(await p.locator('.field-notes').count(),0)
  }
  await loadTask(list);await tap('close');assert.equal(await p.locator('.field-notes').count(),0)
  await loadTask(list);await submit()
  await p.locator('.field-notes').waitFor()
  await p.locator('.field-notes').scrollIntoViewIfNeeded()
  assert.match(await p.locator('.field-notes').innerText(),/F120[^]*Brüstung[^]*Unscharf.jpg · 0.920 s[^]*Ost \/ Süd/)
  await tap('field-next')
  assert.match(await p.locator('.field-notes').innerText(),/W12 <b>Nord<\/b>/)
  assert.match(await p.locator('.field-notes').innerText(),/G1 · K-2 · A – B[^]*Endpunkte[^]*unabhängig/)
  await tap('field-prev')
  await snap('Nachmessliste',320,640)
  await tap('language');await p.locator('html[lang=it]').waitFor({state:'attached'})
  assert.match(await p.locator('.field-notes').innerText(),/davanzale/)
  await snap('Sopralluogo',375,667)
  await tap('language');await p.locator('html[lang=en]').waitFor({state:'attached'})
  assert.match(await p.locator('.field-notes').innerText(),/sill/)
  await snap('Checklist',720,620)
  for(let i=0;i<4;i++)await tap('field-next')
  assert.match(await p.locator('.field-notes').innerText(),/W29/)
  for(let i=0;i<4;i++)await tap('field-prev')
  await tap('field-side','e')
  // Die Richtung war ggf. bereits aktiv. Erst das Schließen der Liste
  // zeigt den Abschluss der Speicherung vor dem Sprachwechsel an.
  await p.locator('.field-notes').waitFor({state:'detached'})
  await p.locator('.directions [aria-pressed=true][data-id=e]').waitFor()
  await tap('language')
  await p.locator('html[lang=de]').waitFor({state:'attached'})
  await p.reload();await p.locator('[data-do=field-open]').waitFor()
  assert.equal(await p.locator('html').getAttribute('lang'),'de')
  await tap('field-open');await tap('field-place',room.id)
  await loadTask(list)
  assert.equal(await p.locator('dialog[open]').count(),0)
  assert.deepEqual((await evidence()).projects[0],base)
  await tap('field-close');await submit()
  assert.equal(await p.locator('[data-do=field-open],.field-notes').count(),0)
  assert.deepEqual((await evidence()).projects[0],base)
  log('Nachmessliste · Projekt unverändert, drei Sprachen, falscher Stand, falscher Ort und Dublette geprüft')
  await loadTask({...job,sourceRevision:base.revision-1})
  assert.equal(await p.locator('[data-do=main-reading]').count(),0)
  for(const test of [
    {...job,viewpoint:'left'},
    {...job,schemaVersion:'kionov.survey-retake/3',viewpoint:'unknown'},
    {...job,schemaVersion:'kionov.survey-retake/3',viewpoint:'both',locator:null},
    {...job,schemaVersion:'kionov.survey-retake/3',viewpoint:'both',height:900}
  ]){
    await loadTask(test)
    assert.equal(await p.locator('dialog[open]').count(),0)
  }
  await loadTask({...job,schemaVersion:'kionov.survey-retake/3',viewpoint:'right'})
  assert.match(await p.locator('dialog[open]').innerText(),/Von rechts/)
  await tap('close')
  await loadTask({...job,schemaVersion:'kionov.survey-retake/2',locator:{wallId:'W12',count:2,fromStart:3}})
  assert.equal(await p.locator('[data-do=main-reading]').count(),0)
  await loadTask(job);await submit()
  await tap('main-reading',tag);await form({mm:'900',sigma:'1',evidence:'Laser R1'});await submit()
  await p.reload();await p.locator('.face').waitFor()
  await tap('check-reading',tag);await form({mm:'902',sigma:'1',evidence:'Laser R1'})
  assert.match(await submit(false),/getrennte Belege/)
  await form({evidence:'Band R2'});await submit()
  await tap('undo');await settle();assert.equal((await evidence()).projects[0].controls.length,2)
  await tap('redo');await settle();assert.equal((await evidence()).projects[0].controls.length,3)
  await p.locator('.retake').scrollIntoViewIfNeeded()
  await snap('Nachmessung',390,844)
  await tap('hide-task',tag)
  await tap('show-task',tag)
  log('F120 · falscher Stand und geteilter Beleg abgewiesen, Messpaar nach Neustart und Rücknahme erhalten')
  await nav('files');await snap('Belege');await tap('evidence',q.captures[0].id)
  assert(await input('area').isDisabled())
  await snap('Beleg')
  await tap('close');await tap('evidence',q.captures[1].id)
  await form({area:outside.id,side:'w'});await submit()
  await nav('capture')
  await tap('add-area');await form({kind:'link',name:'Gartentür',parent:room.id,to:outside.id});await submit()
  q=(await evidence()).projects[0]
  assert.equal(q.captures[1].area,outside.id);assert.equal(q.areas.at(-1).to,outside.id)
  log('Verschieben mit Sperre für verknüpfte Belege und Übergang')
  await nav('export');await snap('Sichern')
  await tap('encrypt');await form({pass,again:'abc'})
  assert.match(await submit(false),/stimmen nicht/)
  await form({again:pass})
  const d=p.waitForEvent('download')
  await submit();const download=await d
  const to=path.join(target,'Probe.kaufnahme')
  await download.saveAs(to)
  const data=fs.readFileSync(to)
  assert(!data.includes(Buffer.from('Wohnhaus'))&&data.slice(0,8).toString()==='KIONCAM1')
  // Die Datei nach einem Neustart wieder einlesen. Nur die Systemauswahl
  // wird nachgebildet. Weder ein Dateiziel noch ein Dienst wird aufgerufen.
  await p.reload();await p.locator('.face').first().waitFor()
  await p.evaluate(()=>{
    window.mockShares=[]
    Object.defineProperties(navigator,{
      canShare:{value:data=>data.files?.length===1&&data.files[0].name.endsWith('.kaufnahme')},
      share:{value:async data=>{
        const file=data.files[0]
        const digest=await crypto.subtle.digest('SHA-256',await file.arrayBuffer())
        window.mockShares.push([Object.keys(data),file.name,file.size,[...new Uint8Array(digest)]])
      }}
    })
    Object.defineProperty(window,'showSaveFilePicker',{value:async()=>{
      const blocks=[]
      return {async createWritable(){return {
        async write(b){blocks.push(new Blob([b]))},async close(){},async abort(){}
      }},async getFile(){return new File(blocks,'Direct.kaufnahme')}}
    }})
  })
  await nav('export');await tap('confirm')
  const corrupt=Buffer.from(data);corrupt[corrupt.length-1]^=1
  await input('backup').setInputFiles({name:'Probe.kaufnahme',mimeType:'application/octet-stream',buffer:corrupt})
  assert.match(await submit(false),/stimmt nicht mit dieser Sicherung/)
  assert.equal(await p.locator('[data-do=share-copy]').count(),0)
  await input('backup').setInputFiles(to);await submit()
  await p.locator('#workspace').getByText(/Datei abgeglichen/).waitFor()
  await snap('Dateiabgleich',360,800)
  assert.deepEqual(await p.evaluate(()=>window.mockShares),[])
  await tap('share-copy');await settle()
  const sent=await p.evaluate(()=>window.mockShares)
  assert.equal(sent.length,1);assert.deepEqual(sent[0][0],['files'])
  assert.match(sent[0][1],/^Aufmass-\w{8}-R\d+\.kaufnahme$/)
  assert.equal(sent[0][2],data.length)
  assert.deepEqual(sent[0][3],[...require('node:crypto').createHash('sha256').update(data).digest()])
  await tap('encrypt');await form({pass,again:pass});await input('direct').check();await submit()
  await p.locator('#workspace').getByText(/Datei abgeglichen/).waitFor()
  await tap('confirm');await input('backup').setInputFiles(to)
  assert.match(await submit(false),/stimmt nicht mit dieser Sicherung/)
  await tap('close')
  assert.equal((await p.evaluate(()=>window.mockShares)).length,1)
  assert.equal(await p.locator('[data-do=share-copy],.verified').count(),0)
  log('Dateiabgleich nach Neustart und Direktablage · beschädigte und andere Kopie abgelehnt · Systemdialog simuliert')
  log('Lokaler verschlüsselter Export in Bytes',data.length)
  for(const mode of ['Kennwort','Tag','Kurz','Lang','Kopf','OK']){
    await tap('restore')
    let buffer=Buffer.from(data)
    if(mode==='Tag')buffer[buffer.length-4]^=1
    if(mode==='Kopf')buffer[13]^=1
    if(mode==='Kurz')buffer=buffer.subarray(0,buffer.length-10)
    if(mode==='Lang')buffer=Buffer.concat([buffer,Buffer.from('!')])
    await input('backup').setInputFiles({name:'Probe.kaufnahme',mimeType:'application/octet-stream',buffer})
    await form({pass:mode==='Kennwort'?pass+' x':pass})
    if(mode==='OK')await submit()
    else {
      assert.match(await submit(false),/ungültig/);await tap('close')
      assert.equal((await evidence()).projects.length,1)
    }
  }
  state=await evidence()
  assert.equal(state.projects.length,2);assert.equal(state.blobs.length,4)
  assert.deepEqual(state.projects[0].captures,state.projects[1].captures)
  assert.deepEqual(state.projects[0].controls,state.projects[1].controls)
  log('Fünf Fehlerfälle ohne Teilimport und identische Wiederherstellung')
  const other=await ctx.newPage();watch(other);await other.goto(url);await other.locator('.face').waitFor()
  await p.bringToFront()
  await tap('add-area');await form({kind:'site',name:'Garten',parent:'-'});await submit()
  await other.bringToFront()
  await other.locator('.heading [data-do=add-area]').click()
  await other.locator('[name=name]').fill('Veraltete Fassung')
  await other.locator('[type=submit]').click()
  await other.locator('#issue').waitFor()
  assert.match(await other.locator('#issue').textContent(),/anderen Fenster/)
  log('Gleichzeitige Bearbeitung erkannt')
  await other.locator('dialog [data-do=close]').first().click()
  await ctx.close()
  await b.close()
}
// Frischer Browser, unveränderte verschlüsselte Sicherung und der echte
// JSON-Auftrag des Desktop-Tests. Verarbeitet nur den synthetischen Testfall.
async function planrunde(){
  await start()
  const original=path.resolve(process.env.SURVEY_MOBIL_PROBE)
  const ticket=path.resolve(process.env.SURVEY_PLAN_TICKET)
  const job=JSON.parse(fs.readFileSync(ticket,'utf8'))
  assert.equal(job.objectId,'item/2')
  await tap('restore')
  await input('backup').setInputFiles(original)
  await form({pass});await submit()
  await p.locator('.face').first().waitFor()
  const base=(await evidence()).projects[0]
  assert.equal(base.revision,job.sourceRevision)
  assert.equal(base.id,job.projectId)
  const notes=JSON.parse(fs.readFileSync(process.env.SURVEY_LISTE,'utf8'))
  assert.equal(notes.sourceChanged,base.changed)
  const openNotes=p.waitForEvent('filechooser')
  await tap('load-task');await (await openNotes).setFiles(path.resolve(process.env.SURVEY_LISTE))
  await settle();await submit()
  await p.locator('.field-notes').waitFor()
  assert.match(await p.locator('.field-notes').innerText(),/Diese Seite/)
  assert.deepEqual((await evidence()).projects[0],base)
  await tap('field-hide')
  const picker=p.waitForEvent('filechooser')
  await tap('load-task');await (await picker).setFiles(ticket)
  await settle();await submit()
  if(job.viewpoint==='left'){
    assert.match(await p.locator('.retake').innerText(),/Von links/)
    assert.equal(job.locator.wallId,'item/1')
  }
  await tap('main-reading',job.taskId)
  if(job.viewpoint==='left')assert.match(await p.locator('dialog[open]').innerText(),/Von links/)
  const bild=base.captures.find(c=>c.area===job.areaId).id
  await form({mm:'900',sigma:'1',evidence:'Laser Fenster P2 · Reihe A',image:bild});await submit()
  await p.reload();await p.locator('.face').first().waitFor()
  await tap('check-reading',job.taskId)
  await form({mm:'902',sigma:'1',evidence:'Band Fenster P2 · Reihe B',image:bild})
  assert.match(await submit(false),/getrennte Belege/)
  await form({image:'-'});await submit()
  await tap('field-open')
  assert.match(await p.locator('.field-notes').innerText(),/Ältere Aufnahme/)
  await tap('field-hide')
  const now=(await evidence()).projects[0]
  assert.equal(now.controls.at(-2).image,bild)
  assert.equal(now.controls.at(-1).image,null)
  assert.deepEqual(now.captures,base.captures)
  assert.deepEqual(now.controls.slice(0,base.controls.length),base.controls)
  assert.equal(now.controls.length,base.controls.length+2)
  if(job.locator){
    assert.deepEqual(job.locator,{wallId:'item/1',count:2,fromStart:1})
    assert.match(await p.locator('.retake .location-strip').innerText(),/item\/1/)
  }
  await p.locator('.retake').scrollIntoViewIfNeeded()
  assert.match(await p.locator('.retake').innerText(),/902 ± 1 mm/)
  await snap('PLAN-Fenster',390,844)
  await nav('export');await tap('encrypt');await form({pass,again:pass})
  const d=p.waitForEvent('download')
  await submit();await (await d).saveAs(path.join(target,'PLAN.kaufnahme'))
  log('PLAN item/2 · Auftrag aus SURVEY und zwei neue Belege, übrige Aufnahme unverändert')
  await b.close()
}
async function camera(){
  await start(true);await create()
  const base=(await evidence()).projects[0]
  const job={schemaVersion:'kionov.survey-retake/3',viewpoint:'left',projectId:base.id,areaId:base.areas[0].id,sourceRevision:base.revision,taskId:'ab'.repeat(16),objectId:'F120',property:'sill',locator:{wallId:'W12',count:3,fromStart:2}}
  const picker=p.waitForEvent('filechooser')
  await tap('load-task')
  await (await picker).setFiles({name:'survey.retake.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(job))})
  await settle();await submit()
  await p.reload();await p.locator('.retake').waitFor()
  assert.match(await p.locator('.retake').textContent(),/Von links/)
  await tap('camera')
  await p.locator('#camera').waitFor()
  await p.waitForFunction(()=>document.querySelector('video')?.readyState>=2)
  await p.waitForFunction(()=>document.querySelector('#liveHint')?.textContent.length>10)
  assert.match(await p.locator('.live-goal').textContent(),/F120.*Von links.*Fertigboden/)
  await snap('Live',390,844)
  await snap('Live-klein',667,375)
  await snap('Live-breit',844,390)
  const controls=await p.locator('.capture [data-do=system]').boundingBox()
  assert(controls.y+controls.height<=365,'Systemkamera im Querformat nicht vollständig sichtbar')
  if(edge){
    await p.setViewportSize({width:375,height:667});await settle()
    await p.evaluate(()=>document.body.dataset.cover='on')
    await p.locator('.live.obstructed').waitFor()
    assert.match(await p.locator('#liveHint').textContent(),/Bildmitte/)
    await snap('Sicht',375,667)
    await p.evaluate(()=>delete document.body.dataset.cover)
    await p.locator('.live.obstructed').waitFor({state:'detached'})
    log('F120 · Live-Ziel und vorübergehend verdeckte Bildmitte')
  }
  await tap('shoot');await settle()
  assert.equal((await evidence()).projects[0].captures[0].source,'camera')
  await tap('record');await p.locator('[data-do=stop]').waitFor()
  await snap('Aufzeichnung-breit',844,390)
  await p.waitForTimeout(2250);await tap('stop')
  await p.locator('[data-do=record]').waitFor();await settle()
  let s=await evidence()
  assert.equal(s.projects[0].captures.length,2);assert.equal(s.pending.length,0);assert.equal(s.parts,0)
  if(edge)assert(s.blocks>0,'Video fehlt im Blockspeicher')
  log('Simulierte Kamera mit Foto und Video',s.projects[0].captures.map(f=>[f.ext,f.bytes]))
  await tap('record');await p.locator('[data-do=stop]').waitFor()
  const begin=Date.now()
  do{await p.waitForTimeout(500);s=await evidence()}while(s.parts<2&&Date.now()-begin<13500)
  log('Sekunden bis zu zwei gesicherten Videoblöcken',(Date.now()-begin)/1000)
  s=await evidence();assert(s.parts>0)
  const ctx=p.context()
  const again=await ctx.newPage();watch(again)
  const session=await ctx.newCDPSession(p)
  await Promise.race([session.send('Page.crash').catch(()=>{}),new Promise(r=>setTimeout(r,2000))])
  await p.close().catch(()=>{})
  p=again
  await p.goto(url);await p.locator('[data-do=resume]').waitFor()
  await tap('resume');await settle()
  s=await evidence()
  assert.equal(s.projects[0].captures.at(-1).source,'recovered')
  assert.equal(s.pending.length,0);assert.equal(s.parts,0)
  log('Videoabschnitte nach Abbruch des Test-Tabs erhalten',s.projects[0].captures.at(-1).bytes)
  await nav('files')
  const last=s.projects[0].captures.at(-1)
  await tap('evidence',last.id)
  await p.waitForFunction(()=>document.querySelector('#preview video')?.readyState>=2||document.querySelector('#preview')?.textContent.includes('nicht lesbar'),null,{timeout:10000})
  const video=await p.evaluate(()=>{const v=document.querySelector('#preview video');return v?[v.videoWidth,v.videoHeight,v.readyState]:null})
  assert(video&&video[0]>0&&video[1]>0,'Kein dekodierbares Bild nach Wiederherstellung')
  log('Bild aus wiederhergestelltem Video dekodiert',video)
  await tap('close')
  await nav('export');await tap('encrypt');await form({pass,again:pass})
  const req=p.waitForEvent('download')
  await submit()
  await (await req).saveAs(path.join(target,'Kamera.kaufnahme'))
  log('Verschlüsselte Kamera- und Videoprobe für den Desktop')
}
;(async()=>{
  try{
    if(process.argv.includes('--planrunde'))await planrunde()
    else {
      if(!process.argv.includes('--camera'))await suite()
      if(!process.argv.includes('--ohne-kamera'))await camera()
    }
    assert.deepEqual(fail,[])
    const bad=proof.ansichten.filter(v=>v.ueberlauf.length||v.fehler.length)
    assert.deepEqual(bad,[])
    fs.writeFileSync(path.join(target,'Ergebnis.json'),JSON.stringify(proof,null,2))
    console.log('OK · '+proof.ansichten.length+' Ansichten')
  }catch(e){
    console.error(e.message.slice(0,1300),e.stack.split('\n').filter(s=>s.includes('Pruefen.cjs')).join('\n'))
    if(p&&!p.isClosed()){
      await p.screenshot({path:path.join(target,'Letzter-Fehler.png'),timeout:6000}).catch(()=>{})
      console.error(await p.locator('body').innerText({timeout:3000}).then(s=>s.slice(-540)).catch(()=>''))
    }
    process.exitCode=1
  }finally{if(b?.isConnected())await b.close()}
})()
