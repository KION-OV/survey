// Flüchtige Bildprüfung. Kein Bildinhalt verlässt die Seite.
const sides=['n','e','s','w']
let analysis=null, activeCheck=null
const checkKey=()=>[current?.id,current?.revision,selected].join('/')
const corner=(a,b)=>dirs()[a]+' / '+dirs()[b]
function grayFrame(image){
  const c=document.createElement('canvas'),w=c.width=160,h=c.height=120,x=c.getContext('2d')
  x.drawImage(image,0,0,w,h)
  const d=x.getImageData(0,0,w,h).data,g=new Uint8Array(w*h)
  for(let i=0;i<g.length;i++)g[i]=(d[i*4]+2*d[i*4+1]+d[i*4+2])/4
  let sum=0,sq=0,n=0
  for(let y=1;y<h-1;y++)for(let i=y*w+1;i<(y+1)*w-1;i++){
    const v=g[i-1]+g[i+1]+g[i-w]+g[i+w]-4*g[i];sum+=v;sq+=v*v;n++
  }
  return {g,sharp:sq/n-(sum/n)**2}
}
// Keine Tiefeninformation aus einem einzelnen Bild ableiten. Die Mitte
// kennzeichnen, wenn sie überstrahlt/abgedunkelt ist oder die zuvor dort
// erkennbaren Kanten bei nahezu gleich bleibendem Bildrand verschwinden.
function hiddenCentre(g,prev){
  let clipped=0,inside=0,outer=0,common=0,changed=0,details=0,old=0
  for(let y=2;y<118;y+=2)for(let x=2;x<158;x+=2){
    const i=160*y+x
    if(x>=60&&x<100&&y>=46&&y<74){
      if(g[i]<12||g[i]>247)clipped++
      if(prev){
        if(Math.abs(g[i]-prev[i])>27)changed++
        if(Math.abs(g[i]-g[i+1])+Math.abs(g[i]-g[i+160])>24)details++
        if(Math.abs(prev[i]-prev[i+1])+Math.abs(prev[i]-prev[i+160])>24)old++
      }
      inside++
    }else if(x<40||x>=120||y<30||y>=90){
      if(prev&&Math.abs(g[i]-prev[i])<15)common++
      outer++
    }
  }
  if(clipped>.89*inside)return de('Bildmitte zu hell oder dunkel. Sicht und Belichtung prüfen.','Centro troppo chiaro o scuro. Controlla visuale ed esposizione.','Centre too light or dark. Check the view and exposure.')
  if(prev&&common>outer*.78&&old>inside*.09&&details<old*.22&&changed>inside*.55)
    return de('Bildmitte möglicherweise verdeckt. Rand seitlich freistellen.','Centro forse coperto. Spostati di lato per vedere il bordo.','Centre may be obscured. Move sideways for a clear view of the edge.')
  return ''
}
// Suchfenster für ähnliche Kanten. Mehrdeutige und kontrastarme Blöcke ignorieren.
function overlap(a,b){
  let usable=0,hits=0
  for(let y=10;y<=100;y+=20)for(let x=10;x<=140;x+=20){
    let min=255,max=0
    for(let i=0;i<10;i+=2)for(let j=0;j<10;j+=2){
      const v=a[160*(y+i)+x+j];min=Math.min(min,v);max=Math.max(max,v)
    }
    if(max-min<40)continue
    usable++
    let best=Infinity,second=Infinity
    for(let dy=-40;dy<=40;dy+=2)for(let dx=-80;dx<=80;dx+=2){
      if(y+dy<0||y+dy>110||x+dx<0||x+dx>150)continue
      let err=0
      for(let i=0;i<10;i+=2)for(let j=0;j<10;j+=2){
        const k=160*(y+i)+x+j
        err+=Math.abs(a[k]-b[k+dy*160+dx])
      }
      if(err<best){second=best;best=err}else if(err<second)second=err
    }
    if(best<450&&best<second*.8)hits++
  }
  return usable>=6?hits/usable:null
}
async function inspectArea(){
  const key=checkKey(),warnings=[],first={},last={},links=new Set(),usable=new Set(),weak=new Set()
  const abort=new AbortController()
  activeCheck=abort
  const files=shots(selected)
  function stop(){if(cancelled||key!==checkKey()||abort.signal.aborted)throw Error(de('Prüfung abgebrochen.','Verifica annullata.',"Check cancelled."))}
  function frame(f,name,img){
    const {g,sharp}=grayFrame(img)
    if(sharp<45){warnings.push(name+' · '+de('möglicherweise unscharf. Ruhig wiederholen.','possibile sfocatura. Ripeti senza muoverti.',"may be blurred. Hold still and try again."));return}
    const d=f.side,prev=last[d],hidden=hiddenCentre(g,prev?.g)
    if(hidden){warnings.push(name+' · '+hidden);return}
    if(prev){
      if(contrast(prev.g,g)<4){
        if(!weak.has(d))warnings.push(name+' · '+de('Blick fast unverändert. Seitlichen Versatz ergänzen.','Vista quasi identica. Riprendi da una posizione laterale.',"Almost the same view. Move sideways."))
        weak.add(d)
        return
      }
      const score=overlap(prev.g,g)
      if(score!==null&&score>=.3)usable.add(d)
      if(score===null||score<.3)warnings.push(prev.name+' → '+name+' · '+de('Überdeckung unklar oder gering. Zwischenbild aufnehmen.','Sovrapposizione incerta o bassa. Aggiungi una foto intermedia.',"Low or uncertain overlap. Take an intermediate photo."))
    }
    first[d]??={g,name};last[d]={g,name}
  }
  try{
    for(const f of files){
      stop();progress(de("Bildprüfung","Verifica immagini","Image check"),files.indexOf(f),files.length)
      const name=dirs()[f.side]+' · '+f.name
      if(!f.motion.some(r=>r.slice(1,4).every(Number.isFinite)))warnings.push(name+' · '+de('Orientierung offen. Bezugspunkt mitfotografieren.','Orientamento incerto. Inquadra un riferimento.',"Orientation uncertain. Include a reference point in the photo."))
      const file=await blobFor(f)
      if(!file||await fingerprint(file,stop)!==f.checksum)throw Error(name+' · '+de('Original fehlt oder verändert','Originale assente o modificato',"Original missing or changed"))
      let url,v,bitmap
      try{
        if(formats[f.ext].startsWith('image')){
          bitmap=await createImageBitmap(file);frame(f,name,bitmap)
        }else if(formats[f.ext].startsWith('video')){
          v=document.createElement('video');v.muted=true;v.playsInline=true
          const wait=event=>new Promise((resolve,reject)=>{
            const finish=fn=>()=>{clearTimeout(timer);v['on'+event]=v.onerror=null;abort.signal.removeEventListener('abort',cancel);fn()}
            const cancel=finish(reject),timer=setTimeout(cancel,7000)
            abort.signal.addEventListener('abort',cancel);v['on'+event]=finish(resolve);v.onerror=cancel
          })
          const loaded=wait('loadeddata');v.src=url=URL.createObjectURL(file);await loaded
          if(!Number.isFinite(v.duration)||v.duration<=0)throw Error()
          const n=Math.min(60,Math.ceil(v.duration))
          for(let i=0;i<n;i++){
            stop();const seek=wait('seeked');v.currentTime=v.duration*(i+.5)/n;await seek
            frame(f,name+' @ '+v.currentTime.toFixed(2)+' s',v)
          }
        }
      }catch{stop();warnings.push(name+' · '+de('Bildprüfung am Desktop erforderlich.','Verifica le immagini sul computer.',"Check this image on the computer."))}
      finally{bitmap?.close();if(url){v.removeAttribute('src');v.load();URL.revokeObjectURL(url)}}
      await new Promise(r=>setTimeout(r,0))
    }
    stop()
    for(const [i,d] of sides.entries()){
      const b=sides[(i+1)%4]
      if(last[d]&&first[b]&&contrast(last[d].g,first[b].g)>=4&&overlap(last[d].g,first[b].g)>=.3)links.add(d)
    }
    for(const d of Object.keys(dirs()))if(last[d]&&!usable.has(d))warnings.push(dirs()[d]+' · '+de('Zweite scharfe Ansicht mit gemeinsamem Bildbereich aufnehmen.','Scatta una seconda vista nitida con dettagli in comune.',"Take a second sharp view with overlapping detail."))
    analysis={key,warnings,links,usable}
  }finally{activeCheck=null}
}
function guide(){
  const result=analysis?.key===checkKey()?analysis:null
  const missing=Object.keys(dirs()).filter(d=>!seen(selected).has(d))
  const gaps=sides.flatMap((d,i)=>result?.links.has(d)?[]:[corner(d,sides[(i+1)%4])])
  const measures=current.controls.filter(m=>m.area===selected&&!m.a.startsWith('SURVEY/'))
  const todo=measures.filter(m=>m.role!=='control').map(m=>m.a+' – '+m.b+' · '+de('unabhängig nachmessen','ripeti con misura indipendente',"take an independent measurement"))
  if(!measures.some(m=>m.role==='control'))todo.push(de('Separate Kontrollstrecke messen.','Misura una distanza di controllo separata.',"Measure a separate check distance."))
  const next=missing.length?dirs()[missing[0]]+' · '+de('Seite aus versetzten Positionen aufnehmen.','Riprendi il lato da posizioni diverse.',"Capture this side from different positions."):
    result?.warnings[0]||(gaps.length?gaps[0]+' · '+de('Beide Seiten gemeinsam aufnehmen.','Inquadra entrambi i lati.',"Include both sides in one shot."):todo[0])||de('Einpassung in SURVEY prüfen.','Verifica la registrazione in SURVEY.',"Check alignment in SURVEY.")
  return `<div class="suggestion">${svg('frames',20)}<div><b>${de('Nächste Aufnahme','Prossima ripresa',"Next shot")}</b>${note(next)}
    ${note(de('Ohne Richtung','Direzioni mancanti',"Missing directions")+' · '+(missing.map(d=>dirs()[d]).join(', ')||'—'))}
    ${note(de('Ecken ohne Bildanschluss','Angoli senza raccordo',"Corners without matching views")+' · '+(gaps.join(', ')||'—'))}
    ${btn('inspect','search',de('Bildfolge prüfen','Verifica sequenza',"Check image sequence"),'outline')}
    ${note(de('Nur Hinweise aus Bildähnlichkeit und Schärfe. Bis zu 60 Stichproben je Video. Orientierung und Maße bleiben zu prüfen.','Solo indizi da somiglianza e nitidezza. Fino a 60 campioni per video. Verifica orientamento e misure.',"Hints from image similarity and focus only. Up to 60 samples per video. Verify orientation and dimensions."))}
    ${[...(result?.warnings||[]),...todo].map(v=>note(v)).join('')}</div></div>`
}

// Im Sucher bleiben nur kleine Graustufenbilder im Arbeitsspeicher.
// Beim Wechsel von Ort, Richtung oder Kamera wird der Vergleich verworfen.
let lensTimer=0, lensFrame=0
function clearLens(){
  lensFrame++
  clearTimeout(lensTimer)
}
function contrast(a,b){
  let d=0
  for(let i=0;i<a.length;i+=4)d+=Math.abs(a[i]-b[i])
  return d*4/a.length
}
function viewHint(previous,frame){
  if(frame.sharp<45)return de('Wenig Kontur. Ruhig halten und scharfstellen.','Pochi dettagli. Tieni fermo il telefono e metti a fuoco.',"Low detail. Hold still and focus.")
  if(!previous)return de('Markante Kante und Bezugspunkt mit aufnehmen.','Inquadra un bordo riconoscibile e un riferimento.',"Include a clear edge and a reference point.")
  if(contrast(previous,frame.g)<4)return de('Fast derselbe Blick. Einen Schritt zur Seite gehen.','Vista quasi uguale. Spostati di un passo di lato.',"Nearly the same view. Move a step sideways.")
  const score=overlap(previous,frame.g)
  if(score===null)return de('Kein eindeutiger Anschluss. Mehr Struktur ins Bild nehmen.','Raccordo incerto. Inquadra più dettagli riconoscibili.',"No clear match. Include more distinct features.")
  if(score<.3)return de('Wenig Überdeckung. Etwas zurück und ein Zwischenbild aufnehmen.','Poca sovrapposizione. Torna indietro e scatta una foto intermedia.',"Little overlap. Step back and take an intermediate photo.")
  return de('Gemeinsame Details sichtbar. Aus versetzter Position aufnehmen.','Dettagli comuni visibili. Scatta da una posizione diversa.',"Common features visible. Take a shot from a different position.")
}
function liveGoal(){
  const tasks=assignments.filter(t=>validTask(t,current)&&t.areaId===selected&&!collapsedTasks.has(t.taskId)&&(!reading(t,'M')||!reading(t,'K')))
  let goal
  if(tasks.length===1){
    const t=tasks[0]
    const id=[...t.objectId]
    const short=id.length<=25?t.objectId:id.slice(0,12).join('')+'…'+id.slice(-8).join('')+' · '+t.taskId.slice(0,8)
    goal=short+' · '+(viewpoint(t)?viewpoint(t)+' · ':'')+(reading(t,'M')?
      de('Höhe unabhängig kontrollieren','Verifica indipendente dell’altezza','Check height independently'):
      de('Brüstung und Fertigboden zusammen zeigen','Inquadra davanzale e pavimento finito','Include the sill and finished floor'))
  }else if(tasks.length>1){
    goal=tasks.length+' '+de('offene Aufträge · Ziel auswählen','incarichi aperti · scegli elemento','open requests · choose target')
  }else{
    const i=sides.indexOf(direction)
    if(i>=0&&seen(selected).has(direction)&&!(analysis?.key===checkKey()&&analysis.links.has(direction)))
      goal=corner(direction,sides[(i+1)%4])+' · '+de('Beide Seiten zeigen','Inquadra entrambi i lati','Show both sides')
    else if(!seen(selected).has(direction))goal=dirs()[direction]+' · '+de('Erste Ansicht fehlt','Manca la prima vista','First view missing')
  }
  return goal?'<div class="live-goal">'+esc(goal)+'</div>':''
}
function monitorCamera(v){
  clearLens()
  const key=lensFrame, target=$('#liveHint'), dir=direction, place=selected
  const valid=()=>key===lensFrame&&stream&&v.isConnected&&target?.isConnected&&dir===direction&&place===selected
  let previous=null, videoAnchor=null
  const last=shots(place).filter(f=>f.side===dir&&formats[f.ext].startsWith('image/')).at(-1)
  if(last)(async()=>{
    let bitmap
    try{
      const data=await blobFor(last)
      if(!data||!valid())return
      bitmap=await createImageBitmap(data,{resizeWidth:320,resizeHeight:240})
      const f=grayFrame(bitmap)
      if(valid()&&f.sharp>=45&&!hiddenCentre(f.g))previous=f.g
    }catch{}finally{bitmap?.close()}
  })()
  function tick(){
    if(!valid())return
    if(!document.hidden&&v.readyState>=2&&v.videoWidth){
      try{
        const frame=grayFrame(v)
        const ref=videoAnchor||previous,hidden=hiddenCentre(frame.g,ref)
        const hint=hidden||viewHint(ref,frame)
        target.closest('.live').classList.toggle('obstructed',!!hidden)
        if(session&&frame.sharp>=45&&!hidden)videoAnchor=frame.g
        const hasPose=motionOn&&performance.now()-lastEvent<1600&&latestAngles.every(Number.isFinite)
        const label=dirs()[dir]+' · '+hint+(hasPose?'':' '+de('Ausrichtung offen.','Orientamento incerto.',"Orientation uncertain."))
        if(target.textContent!==label)target.textContent=label
      }catch{target.textContent=de('Bild vor dem Speichern prüfen.','Controlla la ripresa prima di salvare.',"Check the image before saving.")}
    }
    lensTimer=setTimeout(tick,820)
  }
  tick()
}
