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
  const key=checkKey(),warnings=[],first={},last={},links=new Set()
  const abort=new AbortController()
  activeCheck=abort
  const files=shots(selected)
  function stop(){if(cancelled||key!==checkKey()||abort.signal.aborted)throw Error(de('Prüfung abgebrochen.','Verifica annullata.'))}
  function frame(f,name,img){
    const {g,sharp}=grayFrame(img)
    if(sharp<45){warnings.push(name+' · '+de('möglicherweise unscharf. Ruhig wiederholen.','possibile sfocatura. Ripeti senza muoverti.'));return}
    const d=f.side,prev=last[d]
    if(prev){
      const score=overlap(prev.g,g)
      if(score===null||score<.3)warnings.push(prev.name+' → '+name+' · '+de('Überdeckung unklar oder gering. Zwischenbild aufnehmen.','Sovrapposizione incerta o bassa. Aggiungi una foto intermedia.'))
    }
    first[d]??={g,name};last[d]={g,name}
  }
  try{
    for(const f of files){
      stop();progress(de("Bildprüfung","Verifica immagini"),files.indexOf(f),files.length)
      const name=dirs()[f.side]+' · '+f.name
      if(!f.motion.some(r=>r.slice(1,4).every(Number.isFinite)))warnings.push(name+' · '+de('Orientierung offen. Bezugspunkt mitfotografieren.','Orientamento incerto. Inquadra un riferimento.'))
      const file=await blobFor(f)
      if(!file||await fingerprint(file,stop)!==f.checksum)throw Error(name+' · '+de('Original fehlt oder verändert','Originale assente o modificato'))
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
      }catch{stop();warnings.push(name+' · '+de('Bildprüfung am Desktop erforderlich.','Verifica le immagini sul computer.'))}
      finally{bitmap?.close();if(url){v.removeAttribute('src');v.load();URL.revokeObjectURL(url)}}
      await new Promise(r=>setTimeout(r,0))
    }
    stop()
    for(const [i,d] of sides.entries()){
      const b=sides[(i+1)%4]
      if(last[d]&&first[b]&&overlap(last[d].g,first[b].g)>=.3)links.add(d)
    }
    analysis={key,warnings,links}
  }finally{activeCheck=null}
}
function guide(){
  const result=analysis?.key===checkKey()?analysis:null
  const missing=Object.keys(dirs()).filter(d=>!seen(selected).has(d))
  const gaps=sides.flatMap((d,i)=>result?.links.has(d)?[]:[corner(d,sides[(i+1)%4])])
  const measures=current.controls.filter(m=>m.area===selected)
  const todo=measures.filter(m=>m.role!=='control').map(m=>m.a+' – '+m.b+' · '+de('unabhängig nachmessen','ripeti con misura indipendente'))
  if(!measures.some(m=>m.role==='control'))todo.push(de('Separate Kontrollstrecke messen.','Misura una distanza di controllo separata.'))
  const next=missing.length?dirs()[missing[0]]+' · '+de('Seite aus versetzten Positionen aufnehmen.','Riprendi il lato da posizioni diverse.'):
    result?.warnings[0]||(gaps.length?gaps[0]+' · '+de('Beide Seiten gemeinsam aufnehmen.','Inquadra entrambi i lati.'):todo[0])||de('Einpassung in SURVEY prüfen.','Verifica la registrazione in SURVEY.')
  return `<div class="suggestion">${svg('frames',20)}<div><b>${de('Nächste Aufnahme','Prossima ripresa')}</b>${note(next)}
    ${note(de('Ohne Richtung','Direzioni mancanti')+' · '+(missing.map(d=>dirs()[d]).join(', ')||'—'))}
    ${note(de('Ecken ohne Bildanschluss','Angoli senza raccordo')+' · '+(gaps.join(', ')||'—'))}
    ${btn('inspect','search',de('Bildfolge prüfen','Verifica sequenza'),'outline')}
    ${note(de('Nur Hinweise aus Bildähnlichkeit und Schärfe. Bis zu 60 Stichproben je Video. Orientierung und Maße bleiben zu prüfen.','Solo indizi da somiglianza e nitidezza. Fino a 60 campioni per video. Verifica orientamento e misure.'))}
    ${[...(result?.warnings||[]),...todo].map(v=>note(v)).join('')}</div></div>`
}
