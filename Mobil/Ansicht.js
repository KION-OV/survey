const navItems=()=>[
  ['projects','folder',de('Projekte','Progetti',"Projects")],
  ['capture','camera',de('Aufnahme','Rilievo',"Capture")],
  ['files','list',de('Belege','Prove',"Evidence")],
  ['export','lock',de('Übergabe','Consegna',"Transfer")]
]
const heading=(kicker,txt,side='')=>`<div class="heading"><div><div class="kicker">${esc(kicker)}</div><h1>${esc(txt)}</h1></div>${side}</div>`
const note=s=>`<p class="note">${esc(s)}</p>`
const minor=(k,txt)=>`<div class="minor">${svg(k,16)}<span>${esc(txt)}</span></div>`
const pair=(n,v)=>`<div class="pair"><span>${esc(n)}</span><b>${esc(v)}</b></div>`
const opt=(k,v)=>`data-${k}="${esc(v)}"`
const empty=txt=>`<p class="empty">${esc(txt)}</p>`
const outer=a=>['facade','site','roof'].includes(a.kind)
const areaIcon=a=>({link:'door',room:'area',level:'list',plant:'box',facade:'frames',roof:'box',stair:'turn',site:'map',detail:'rule'})[a.kind]
const countBy=(a,side)=>shots(a).filter(f=>f.side===side).length
const badge=(label,k='check')=>`<span class="tag">${svg(k,15)}${esc(label)}</span>`
const clip=s=>`<span class="clip">${esc(s)}</span>`
const actionRow=(act,icon,name,detail='',attributes='',right='arrow',active=false)=>`<button data-do="${act}" class="row${active?' active':''}" ${attributes}>${svg(icon,22)}<span><b>${esc(name)}</b>${detail?`<small>${esc(detail)}</small>`:''}</span>${right?svg(right,18):''}</button>`
function art(){
  return `<svg class="house" viewBox="0 0 360 200" fill="none" stroke="#bce3f2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <g stroke="#325068" stroke-width=".8"><path d="M5 153 240 18M30 170 269 33M56 185 292 49M88 198 317 66M134 198 348 75M203 190 350 105M233 199 353 130M7 111 164 200M9 85 214 199M28 66 256 193M57 54 298 189M87 36 324 169M109 22 345 155M149 13 350 127"/></g>
  <g stroke-width="1.15"><path fill="#14273b" d="M66 90 166 32 276 94 174 154z"/>
  <path fill="#1e3b50" d="M66 94 117 44 175 67 175 166 66 105z"/><path fill="#1f344b" d="M66 76 174 135 174 174 66 114z"/>
  <path fill="#1a3248" d="M174 135 242 96 242 135 174 174z"/>
  <path fill="#213d55" d="M66 42 174 102 174 135 66 76z"/><path fill="#172a3d" d="M174 102 208 51 242 64 242 96 174 135z"/>
  <path fill="#31556a" d="M58 42 101 4 210 63 170 104z"/><path d="M74 51 114 11m-20 51 40-40m-20 51 41-40m-20 51 40-40m-19 51 41-40"/>
  <path d="M100 4 207 49 247 64 210 61M207 49 174 102 246 63" fill="#263d52"/>
  <path d="M66 77 174 136 242 97M66 81 174 140 242 101"/>
  <g fill="#0c1b2c"><path d="M77 57 100 70 100 84 77 71zM114 77 130 86 130 100 114 91zM142 92 162 103 162 117 142 106zM77 91 96 102 96 116 77 105zM108 108 122 116 122 145 108 137zM132 123 161 139 161 160 132 144zM186 105 205 94 205 108 186 119zM217 87 231 79 231 93 217 101zM186 140 205 129 205 150 186 161z"/></g>
  <path d="M88 64v13m62 19v14m-5 20v20m51-51v14m0 21v21"/>
  <path fill="#17384b" stroke="#59e3ee" d="M215 115 256 90 303 115 260 141zM215 115 260 141 260 168 215 143zM260 141 303 115 303 143 260 168z"/><path stroke="#59e3ee" d="M216 120 260 145 303 120m-30 18v21m16-30v21m-43-13v21m-16-29v21M224 118 265 95m-16 37 40-24"/>
  </g><g stroke="#43d5e6"><path d="M24 55V31h24m264 0h24v24M24 149v23h24m264 0h24v-23" stroke-width="2"/><path stroke-dasharray="4 4" d="M33 123 124 176 199 178 322 110"/></g>
  </svg>`
}
function projects(){
  const blank=!library.length
  return `<section class="pane projects">
    ${heading(de('Aufmaß','Rilievo',"Survey"),de('Aufnahmeprojekte','Progetti di rilievo',"Survey projects"),blank?'':btn('create','plus',de('Neu','Nuovo',"New"),'solid'))}
    <div class="columns">
      <div>
        ${blank?`<div class="art drawing">${art()}</div>
          <h2>${de('Das Gebäude aufnehmen','Rileva l’edificio',"Survey a building")}</h2>
          <p>${de('Beginne draußen. Ordne dann jedem Raum seine Fotos, Videos und Maße zu.','Inizia all’esterno. Associa poi foto, video e misure a ogni locale.',"Start outside. Then group photos, videos and measurements by room.")}</p>
          ${btn('create','plus',de('Projekt anlegen','Crea progetto',"Create project"),'solid wide')}`:`<div class="ruled">${library.map(p=>actionRow('open','folder',p.name,`${p.captures.length} ${de(p.captures.length===1?'Datei':'Dateien','file',p.captures.length===1?'file':'files')} · ${time(p.changed)}`,opt('id',p.id),'arrow',p.id===current?.id)).join('')}</div>`}
        ${btn('restore','lock',de('Sicherung öffnen','Apri copia cifrata',"Open backup"),'plain wide')}
      </div>
      <aside><h3>${de('Auf diesem Gerät','Su questo dispositivo',"On this device")}</h3>
        ${minor('device',de('Ohne Netzwerk nutzbar','Utilizzabile senza rete',"Works offline"))}
        ${note(de('Bilder und Maße bleiben im lokalen Browserspeicher. Sichere eine verschlüsselte Kopie vor dem Gerätewechsel und vor dem Löschen von Browserdaten.','Dati salvati nel browser locale. Salva una copia cifrata prima di cambiare dispositivo o cancellare i dati del browser.',"Photos and measurements stay in this browser. Save an encrypted copy before switching devices or clearing browser data."))}
        ${minor('lock',de('Kein Versand an KI oder Cloud','Nessun invio a IA o cloud',"Nothing is sent to AI or the cloud"))}
      </aside>
    </div>
  </section>`
}
function mapView(){
  const a=thisArea(),done=seen(a.id),isOut=outer(a)
  const focus=({n:0,e:90,s:180,w:270})[direction]
  const walls=['n','e','s','w']
  const result=analysis?.key===checkKey()?analysis:null
  const line=d=>result?.usable.has(d)?'#6ce1b0':done.has(d)?'#f7be75':'#b7cbdd'
  const perimeter=walls.map((d,i)=>`<g transform="rotate(${i*90} 165 118)">
    <path d="M101 55H220" stroke="${d===direction?'#43d5e6':line(d)}" stroke-width="${d===direction?5:3}"/>
    <path d="M128 50H169M202 50H218" stroke="#7193ac"/>
    <path d="M94 46V30m142 16V30M94 37H138m54 0h44m-146-4 8 8m134-8 8 8" stroke="#47687e"/>
    </g>`).join('')
  const corners=walls.map((d,i)=>`<g transform="rotate(${i*90} 165 118)">
    <circle cx="229" cy="55" r="7" stroke="#fff" fill="${result?.links.has(d)?'#00788c':'#914707'}"/>
    <text transform="rotate(${-i*90} 229 55)" x="229" y="59" font-size="12" text-anchor="middle" fill="#fff">${result?.links.has(d)?'~':'?'}</text>
    </g>`).join('')
  const keys=walls.map((d,i)=>{
    const x=[165,247,165,83][i],y=[37,118,200,118][i]
    return `<g transform="translate(${x} ${y})"><text text-anchor="middle" y="5" font-size="13" font-weight="600" fill="${direction===d?'#43d5e6':line(d)}">${dirs()[d][0]}</text><text x="15" y="5" text-anchor="middle" fill="${line(d)}" font-size="12">${result?.usable.has(d)?'~':done.has(d)?'!':'–'}</text></g>`
  }).join('')
  const beam=focus===undefined?`<g stroke="#43d5e6" fill="#43d5e6" fill-opacity=".09"><circle cx="165" cy="118" r="38"/><circle cx="165" cy="118" r="18"/><path d="M147 118h36m-18-18v36"/></g>`:
    `<g transform="rotate(${focus} 165 118)"><path d="${isOut?'M165 10 101 55H229Z':'M165 127 101 55H229Z'}" fill="#43d5e6" fill-opacity=".2" stroke="#43d5e6" stroke-dasharray="3 4"/>
    <circle cx="165" cy="${isOut?10:127}" r="6.5" fill="#43d5e6" stroke="#101b2c" stroke-width="2"/></g>`
  return `<div class="drawing face">
    <svg viewBox="0 0 330 236" role="img" aria-label="${esc(de('Schema der erfassten Richtungen','Schema delle direzioni rilevate',"Recorded directions"))}">
    <g fill="none" stroke-linecap="square">
    <path d="M93 46H237V190H93Z" stroke="#86a4b9" stroke-width=".8" fill="#132a42"/>
    <path d="M101 113v67h128V55M100 55v30" stroke="#48647d" stroke-width="1.5"/>
    ${isOut?'<path d="M101 55 146 99H184L229 55M101 181 146 137H184L229 181M146 99V137m38-38V137M101 118h45m38 0h45" stroke="#47677f"/>':'<path d="M101 83H132A31 31 0 0 1 101 114M101 83v31" stroke="#63859c"/><path d="M130 171h74m-77 0h78" stroke="#47677f"/>'}
    ${perimeter}${beam}${keys}${corners}</g></svg>
    <div class="diagram-key"><b>${de('Schema','Schema',"Diagram")}</b><span>${done.size} / 6</span></div>
    </div><div class="map-note">${de('– fehlt · ! zweite Sicht prüfen · ~ ähnlich · ? Ecke offen','– manca · ! verifica la seconda vista · ~ simile · ? angolo aperto',"– missing · ! check second view · ~ similar · ? corner open")}</div>`
}
function dirButtons(){
  return `<div class="directions" aria-label="${de('Blickrichtung wählen','Scegli direzione',"Choose a direction")}">${Object.entries(dirs()).map(([k,v])=>`<button data-do="side" data-id="${k}" aria-pressed="${direction===k}" ${session?'disabled':''}>${v}${countBy(selected,k)?`<small>${countBy(selected,k)}</small>`:''}</button>`).join('')}</div>`
}
function locationRow(a){
  const n=seen(a.id).size
  return actionRow('place',areaIcon(a),a.name,[kinds()[a.kind],a.parent?names(a.parent):'',a.to?'→ '+names(a.to):'',n+' / 6'].filter(Boolean).join(' · '),opt('id',a.id),'arrow',a.id===selected)
}
function areaList(){
  return `<div class="titled"><h3>${de('Orte','Luoghi',"Locations")} · ${current.areas.length}</h3>${icb('add-area','plus',de('Ort anlegen','Nuovo luogo',"Add location"))}</div>
    <div class="ruled">${current.areas.map(locationRow).join('')}</div>`
}
function lost(){
  return pending.filter(r=>r.project===current.id&&session?.meta.id!==r.id).map(r=>`<section class="attention">
    <h3>${de('Video unterbrochen','Registrazione interrotta',"Video interrupted")}</h3>
    ${note(names(r.area)+' · '+time(r.captured))}
    ${note(de('Gesicherte Abschnitte lassen sich eventuell abspielen. Prüfe den Beleg nach der Wiederherstellung.','I blocchi salvati potrebbero essere leggibili. Verifica il risultato dopo il recupero.',"You may be able to play the saved sections. Check the recording after recovery."))}
    <div class="actions">${btn('resume','turn',de('Wiederherstellen','Recupera',"Recover"),'outline',opt('id',r.id))}${icb('forget','trash',de('Abschnitte verwerfen','Elimina blocchi',"Discard sections"),opt('id',r.id))}</div>
  </section>`).join('')
}
function capture(){
  const a=thisArea(),f=shots(selected).at(-1)
  const badges=[kinds()[a.kind],a.parent?names(a.parent):'',a.to?'→ '+names(a.to):''].filter(Boolean)

  return `<section class="pane capture">
    <div class="heading"><button class="place" data-do="places">${svg('pin',22)}<span><small>${esc(badges.join(' · '))}</small><b>${esc(a.name)}</b></span>${svg('arrow',18)}</button>${icb('add-area','plus',de('Ort anlegen','Nuovo luogo',"Add location"))}</div>
    ${lost()}
    ${stream?'':fieldView()}
    <div class="columns">
      <div>
        ${stream?`<div class="live${session?' recording':''}"><div class="finder"><video autoplay muted playsinline id="camera"></video><b id="elapsed" ${session?'':'hidden'}>0:00</b><div class="reticle"></div>${session?'':icb('camera','close',de('Kamera aus','Chiudi fotocamera',"Turn off camera"))}</div>${liveGoal()}<span id="liveHint" aria-live="polite"></span></div>`:mapView()}
        ${dirButtons()}
        ${session?btn('stop','stop',de('Video beenden','Ferma video',"Stop recording"),'solid wide danger'):stream?
          `<div class="actions">${btn('shoot','camera',de('Foto','Foto',"Photo"),'solid large')}${btn('record','video',de('Video','Video',"Video"),'outline large')}</div>
          ${btn('sensors','frames',motionOn?de('Bewegungssensoren aus','Disattiva sensori',"Turn off motion sensors"):de('Bewegungssensoren nutzen','Usa sensori di movimento',"Use motion sensors"),'plain wide')}
          ${minor('device',de('Ohne Ton · bis 10 Min. je Clip','Senza audio · fino a 10 min. per video',"No sound · up to 10 min per clip"))}`:
          `<div class="actions">${btn('camera','camera',de('Kamera','Fotocamera',"Camera"),'solid large')}${btn('files','folder',de('Dateien','File',"Files"),'outline large')}</div>`}
        ${!session?`<div class="actions sub">${btn('measure','rule',de('Maß erfassen','Misura',"Measure"),'plain')}${btn('system','device',de('Systemkamera','Fotocamera di sistema',"Device camera"),'plain')}</div>`:''}
        ${!stream?taskView()+guide()+loadRequest():""}
        ${!session&&f?`<div class="ruled">${evidenceRow(f)}</div>`:''}
      </div>
      <aside>${!session?btn('undo','turn',de('Rückgängig','Annulla',"Undo"),'plain',back.length?'':'disabled')+btn('redo','turn',de('Wiederholen','Ripeti',"Redo"),'plain',forward.length?'':'disabled'):''}${areaList()}
        ${note(de('Die sechs Richtungen sind eine Aufnahmehilfe. Erst der geometrische Abgleich zeigt Lücken und Abweichungen.','Le sei direzioni guidano le riprese. Il confronto geometrico evidenzierà lacune e scostamenti.',"The six directions help you plan the capture. Check the geometry to find gaps and deviations."))}
        ${btn('rename-area','edit',de('Ort ändern','Modifica luogo',"Edit location"),'plain',opt('id',selected))}
      </aside>
    </div>
  </section>`
}

function evidenceRow(f){
  const k=formats[f.ext].startsWith('image/')?'photo':formats[f.ext].startsWith('video/')?'video':'box'
  const warning=f.source==='recovered'?de('Wiedergabe prüfen.','Verifica il video.',"Check playback."):quality(f)
  return `<button class="row evidence" data-do="evidence" ${opt('id',f.id)}>
    <span class="thumb" ${k==='photo'?opt('thumb',f.id):''}>${svg(k,24)}</span>
    <span><b>${esc(f.name)}</b><small>${esc(names(f.area))} · ${dirs()[f.side]} · ${bytes(f.bytes)}</small>${warning?`<small class="caution">${warning}</small>`:''}</span>${svg('arrow',18)}</button>`
}
function itemRows(){
  const q=normal(query),accept=s=>normal(s).includes(q)
  const files=current.captures.slice().reverse().filter(f=>accept([f.name,names(f.area),dirs()[f.side],f.ext].join(' ')))
  const measures=current.controls.slice().reverse().filter(c=>accept([measurementName(c),c.a,c.b,names(c.area),purposes()[c.role],c.evidence,c.mm].join(' ')))
  return `<div class="columns"><div><h3>${de('Dateien','File',"Files")} · ${files.length}</h3>
    ${files.length?`<div class="ruled">${files.map(evidenceRow).join('')}</div>`:empty(de('Keine passenden Aufnahmen.','Nessuna ripresa corrispondente.',"No matching recordings."))}
    ${btn('go','camera',de('Zur Aufnahme','Vai al rilievo',"Go to capture"),'plain',opt('id','capture'))}</div>
    <aside><h3>${de('Maße','Misure',"Measurements")} · ${measures.length}</h3>
    ${measures.length?`<div class="ruled">${measures.map(c=>actionRow('measure','rule',measurementName(c)+' · '+fmt(c.mm)+' mm',names(c.area)+' · '+purposes()[c.role]+' · ±'+fmt(c.sigma)+' mm',opt('id',c.id))).join('')}</div>`:empty(de('Noch keine passenden Maße.','Nessuna misura corrispondente.',"No matching measurements yet."))}
    ${btn('measure','plus',de('Maß erfassen','Nuova misura',"Measure"),'plain')}</aside></div>`
}
function filesPage(){
  return `<section class="pane">${heading(current.name,de('Belege und Maße','Prove e misure',"Evidence and measurements"),icb('files','plus',de('Dateien hinzufügen','Aggiungi file',"Add files")))}
  <label class="filter">${svg('search')}<input id="filter" type="search" value="${esc(query)}" placeholder="${de('Ort, Datei oder Maß suchen','Cerca luogo, file o misura',"Find a location, file or measurement")}" aria-label="${de('Belege suchen','Cerca prove',"Find evidence")}"></label>
  ${lost()}<div id="rows">${itemRows()}</div></section>`
}
function exportPage(){
  const warnings=current.captures.filter(f=>quality(f)||f.source==='recovered').length
  const waiting=pending.filter(f=>f.project===current.id).length
  const notyet=current.areas.filter(a=>!shots(a.id).length).length
  const copies=current.controls.filter(m=>m.role==='control'&&!m.a.startsWith('SURVEY/')).length
  const checks=[
    waiting?de('Unterbrochene Videos sind nicht in der Sicherung.','I video interrotti non sono nella copia.',"The backup excludes interrupted videos."):'',warnings?de('Belege prüfen','Prove da verificare',"Check evidence")+' · '+warnings:'',
    notyet?de('Orte ohne Beleg','Luoghi senza file',"Locations without evidence")+' · '+notyet:'',copies?'':de('Unabhängige Kontrollmaße fehlen.','Mancano misure di controllo indipendenti.',"Independent check measurements are missing.")
  ].filter(Boolean)
  const expected=copied(confirmation)
  const confirmed=expected&&Number.isFinite(confirmation.verified)
  const sharing=confirmed&&sharedCopy&&sharedCopy.hash===confirmation.hash
  return `<section class="pane">${heading(current.name,de('Lokale Übergabe','Consegna locale',"Local transfer"))}
   <div class="columns">
   <div><h3>${de('Datei für den PC','File per il computer',"File for your computer")}</h3>
   ${pair(de('Stand','Revisione',"Revision"),'R'+current.revision+' · '+time(current.changed))}
   ${pair(de('Orte','Luoghi',"Locations"),current.areas.length)}${pair(de('Belege','Prove',"Evidence"),current.captures.length+' · '+bytes(total(current)))}
   ${pair(de('Maße','Misure',"Measurements"),current.controls.length)}${pair(de('Kontrollstrecken','Distanze di controllo',"Check distances"),copies)}
   ${checks.length?`<div class="notices">${checks.map(v=>minor('warn',v)).join('')}</div>`:''}
   ${btn('encrypt','lock',de('Sicherung erstellen','Crea copia cifrata',"Create backup"),'solid wide')}
   ${expected?`<div class="attention${confirmed?' verified':''}" role="status">
      ${confirmed?minor('check',de('Datei abgeglichen','File verificato',"File verified")+' · '+time(confirmation.verified)):
        note(de('Wähle die gespeicherte Datei zum Vergleich aus. Erst danach ist die Kopie überprüft.','Seleziona il file salvato per confrontarlo. La copia risulta verificata solo dopo il confronto.',"Select the saved file to verify that it exactly matches this backup."))}
      ${minor('lock',exportName(current)+' · '+bytes(confirmation.size))}
      ${sharing?btn('share-copy','arrow',de('Verschlüsselte Kopie teilen …','Condividi copia cifrata …',"Share encrypted copy …"),'outline wide'):''}
      ${btn('confirm','check',confirmed?de('Erneut abgleichen','Verifica di nuovo',"Verify again"):de('Gespeicherte Datei prüfen','Verifica file salvato',"Verify saved file"),(confirmed?'plain':'outline')+' wide')}
   </div>`:note(de('Für diese Revision liegt noch keine abgeglichene Kopie vor.','Nessuna copia verificata per questa revisione.',"This revision has no verified backup yet."))}
   ${btn('restore','turn',de('Sicherung öffnen','Apri copia cifrata',"Open backup"),'plain wide')}</div>
   <aside><h3>${de('Übergabe am Schreibtisch','Passaggio al computer',"Continue on your computer")}</h3>
   <ol><li>${de('Kennwort sicher und getrennt aufbewahren.','Conserva la password separatamente.',"Keep the password safe and separate.")}</li>
   <li>${de('Die Datei mit der Endung .kaufnahme per Kabel oder als lokale Datei auf den Rechner übertragen.','Trasferisci il file .kaufnahme al computer via cavo o con una copia locale.',"Transfer the .kaufnahme file to the computer by cable or as a local file.")}</li>
   <li>${de('Im Projekt unter Aufmaß die Aufnahme öffnen. Erst die Vorschau und dann die Zuordnung prüfen.','Nel progetto apri il rilievo, verifica l’anteprima e poi le associazioni.',"Open the capture in your project under Survey. Check the preview and then the assignments.")}</li></ol>
   ${minor('lock',de('AES-256-GCM · keine Kontodaten','AES-256-GCM · senza account',"AES-256-GCM · no account data"))}
   ${note(de('Die Kopie enthält Originaldateien mit eventuell vorhandenen Standortdaten. Vor dem Teilen prüfen.','La copia contiene gli originali con eventuali dati di posizione. Controlla prima di condividerla.',"The backup includes originals that may contain location data. Check before sharing."))}</aside></div></section>`
}
function releaseUrls(list){for(const u of list)URL.revokeObjectURL(u);list.length=0}
const trackUrl=(blob,list)=>{const u=URL.createObjectURL(blob);list.push(u);return u}
const observer=globalThis.IntersectionObserver?new IntersectionObserver(es=>es.forEach(e=>{if(e.isIntersecting)thumbnail(e.target)}),{root:$('#workspace'),rootMargin:'60px'}):null
async function thumbnail(el){
  observer?.unobserve(el)
  const f=current.captures.find(f=>f.id===el.dataset.thumb)
  if(!f||f.bytes>40*CHUNK||f.width===0)return
  try{
    const b=await blobFor(f)
    if(!b||!el.isConnected)return
    const img=new Image()
    img.alt='';img.loading='lazy';img.decoding='async'
    img.src=trackUrl(b,renderUrls)
    img.onload=()=>{if(el.isConnected)el.replaceChildren(img)}
  }catch{}
}
function thumbs(){for(const el of document.querySelectorAll('[data-thumb]'))observer?observer.observe(el):thumbnail(el)}
function positionMenu(){
  $('#board').classList.toggle('slim',slim);$('#board').classList.toggle('drawer',menuOpen)
  $('#burger').setAttribute('aria-expanded',String(matchMedia('(max-width: 899px)').matches?menuOpen:!slim))
  $('#shade').hidden=!menuOpen
}
function render(reset=false){
  if(!current)tab='projects'
  if(tab!=='export')sharedCopy=null
  const main=$('#workspace'),pos=reset?0:main.scrollTop
  observer?.disconnect();releaseUrls(renderUrls)
  document.documentElement.lang=language
  document.title=de('KIONOV.survey · Aufmaß','KIONOV.survey · Rilievo',"KIONOV.survey · Field survey")
  const head=(selector,icon,label,disabled=false)=>{
    const b=$(selector);b.title=label;b.setAttribute('aria-label',label);b.innerHTML=svg(icon);b.disabled=disabled
  }
  head('#burger','menu',de('Menü','Menu',"Menu"))
  head('#help','help',de('Hilfe','Aiuto',"Help"))
  head('#search','search',de('Suchen','Cerca',"Search"),!current)
  $('#shade').setAttribute('aria-label',de('Menü schließen','Chiudi menu',"Close menu"))
  $('#lang').textContent=de('IT','EN',"DE");$('#lang').title=de('Italiano','English',"Deutsch")
  $('#headname').textContent=current?.name||de('Aufmaß','Rilievo',"Survey")
  const nav=$('#areas')
  nav.setAttribute('aria-label',de('Arbeitsbereiche','Aree di lavoro',"Workspaces"))
  nav.innerHTML=`<h2>${de('Aufmaß','Rilievo',"Survey")}</h2>`+navItems().map(([k,i,l])=>btn('go',i,l,'navitem',`data-id="${k}" title="${l}" aria-label="${l}" ${tab===k?'aria-current="page"':''} ${k!=='projects'&&!current?'disabled':''}`).replace('</svg>','</svg><span>').replace('</button>','</span></button>')).join('')
  positionMenu()
  main.innerHTML=({projects,capture,files:filesPage,export:exportPage})[tab]()
  main.scrollTop=stream?0:pos
  if(stream){
    const live=main.querySelector('.live')
    if(live){
      const start=live.getBoundingClientRect().top-main.getBoundingClientRect().top
      if(start+live.clientHeight+138>main.clientHeight)main.scrollTop=Math.max(0,start-6)
    }
  }
  $('#state').innerHTML=`<span>${svg('device',15)} ${de('Lokal','Locale',"Local")}${current?' · R'+current.revision:''}</span><span>${current?esc(current.name):'KIONOV.survey'}</span><span>${current?current.captures.length+' '+de(current.captures.length===1?'Datei':'Dateien','file',current.captures.length===1?'file':'files')+' · '+bytes(total(current)):de('Ohne Konto','Senza account',"No account")}</span>`
  if(stream)liveView()
  thumbs()
  if(tab==='export'){
    const p=current
    const previous=confirmation
    read('prefs','copy:'+p.id).then(s=>{
      const active=copied(s,p)?s:null
      if(current===p&&tab==='export'&&previous===confirmation&&
         (active?.hash!==previous?.hash||active?.verified!==previous?.verified)){
        confirmation=active;sharedCopy=null;render()
      }
    }).catch(()=>{})
  }
}
