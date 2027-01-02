// Runs only in the disposable test application, never in Aufmass.html.
// The native runner starts the second phase in a fresh application process.
(phase => {
  'use strict'
  if(window.surveyProbeRunning)return
  window.surveyProbeRunning=true
  const result={phase,width:innerWidth,height:innerHeight,secure:isSecureContext,
    crypto:!!crypto.subtle,storage:!!window.indexedDB,steps:[]}
  const end=()=>{window.surveyTestResult=JSON.stringify(result)}
  const get=selector=>document.querySelector(selector)
  const check=(test,text)=>{if(!test)throw Error(text)}
  const wait=async(test,text)=>{
    for(let i=0;i<320;i++){
      if(test())return
      if(get('#issue')?.textContent?.trim())throw Error(get('#issue').textContent)
      await new Promise(resolve=>setTimeout(resolve,70))
    }
    throw Error(text+' · '+(get('#message')?.textContent||'').slice(0,150))
  }
  const action=(what,id)=>get('[data-do="'+what+'"]'+(id?'[data-id="'+id+'"]':''))
  const settled=()=>wait(()=>!get('[aria-busy=true]'),'UI busy')
  const tap=async(what,id)=>{
    const node=action(what,id)
    check(node&&!node.disabled,'Button '+what)
    node.click()
    await settled()
  }
  const file=(input,value)=>{
    const payload=new DataTransfer()
    payload.items.add(value)
    input.files=payload.files
    input.dispatchEvent(new Event('change',{bubbles:true}))
  }
  const submit=async(values={})=>{
    const f=get('dialog[open] form')
    check(!!f,'Dialog missing')
    for(const [name,value] of Object.entries(values)){
      const input=f.elements.namedItem(name)
      if(value instanceof File)file(input,value)
      else input.value=value
    }
    check(f.checkValidity(),'Form values')
    f.querySelector('[type=submit]').click()
    await wait(()=>!get('dialog[open]'),'Saving dialog')
    await settled()
  }
  const read=async()=>{
    const request=r=>new Promise((resolve,reject)=>{
      r.onsuccess=()=>resolve(r.result)
      r.onerror=()=>reject(r.error)
    })
    const db=await request(indexedDB.open('kionov-survey-aufnahme'))
    try{return await request(db.transaction('projects').objectStore('projects').getAll())}
    finally{db.close()}
  }
  const main=async()=>{
    await wait(()=>phase==='initial'?action('create'):action('measure'),'Start page')
    check(result.crypto&&result.storage,'WebCrypto or IndexedDB unavailable')
    if(phase==='initial'){
      const beforeStart=await read()
      result.initialRevisions=beforeStart.map(p=>p.revision)
      check(beforeStart.length===0,'Fresh app profile required')
      await tap('create');await submit({name:'Synthetische Ortsprobe'})
      await tap('add-area');await submit({name:'Erdgeschoss',kind:'level'})
      await tap('add-area');await submit({name:'Büro',kind:'room'})
      await tap('side','e')
      result.steps.push('project')
      const canvas=document.createElement('canvas')
      canvas.width=480;canvas.height=360
      const x=canvas.getContext('2d')
      x.fillStyle='#fff';x.fillRect(0,0,480,360)
      x.fillStyle='#124c6e';x.fillRect(66,56,180,210)
      x.fillStyle='#d5eff6';x.fillRect(78,68,156,186)
      x.fillStyle='#124c6e';x.fillRect(150,68,12,186)
      const png=await new Promise(r=>canvas.toBlob(r,'image/png'))
      // The chooser is simulated. The application reads and stores the file.
      get('#filePick').click=()=>{}
      await tap('files')
      file(get('#filePick'),new File([png],'Feld.png',{type:'image/png'}))
      await settled()
      const [before]=await read()
      check(before.captures.length===1&&before.captures[0].width===480,'Synthetic image')
      result.steps.push('photo')
      await tap('measure')
      await submit({a:'A',b:'B',mm:'1400',sigma:'2',role:'control',evidence:'Band K2'})
      await tap('undo');check((await read())[0].controls.length===0,'Undo')
      await tap('redo')
      result.steps.push('measure','undo','redo')
      await tap('language')
      await wait(()=>document.documentElement.lang==='it','Italian')
      await tap('language')
      await wait(()=>document.documentElement.lang==='en','English')
      check(get('#workspace').scrollWidth<=get('#workspace').clientWidth+2,'Overflow')
      result.steps.push('it','en')
    }else{
      check(document.documentElement.lang==='en','Language was not restored')
      check(get('.place').textContent.includes('Büro'),'Room was not restored')
      result.steps.push('coldStart')
    }
    const projects=await read(),p=projects[0]
    check(projects.length===1&&p.name==='Synthetische Ortsprobe'&&p.areas.length===3,'Project changed')
    check(p.captures.length===1&&p.captures[0].side==='e'&&p.controls.length===1&&p.controls[0].mm===1400,'Measurement changed')
    result.revision=p.revision
    result.project=p.id
    if(phase==='initial')return
    const map=new Map(),make=URL.createObjectURL.bind(URL)
    let encrypted
    URL.createObjectURL=blob=>{const url=make(blob);map.set(url,blob);return url}
    HTMLAnchorElement.prototype.click=function(){
      if(this.download.endsWith('.kaufnahme'))encrypted=new File([map.get(this.href)],this.download,{type:'application/octet-stream'})
    }
    const pass='Ortsprobe ohne Echtdaten'
    await tap('go','export')
    await tap('encrypt')
    await submit({pass,again:pass})
    check(encrypted?.size>48&&await encrypted.slice(0,8).text()==='KIONCAM1','KIONCAM1')
    result.steps.push('encrypt')
    result.bytes=encrypted.size
    await tap('confirm');await submit({backup:encrypted})
    result.steps.push('verify')
    await tap('restore');await submit({pass,backup:encrypted})
    const after=await read()
    const clone=after.find(m=>m.id!==p.id)
    check(after.length===2&&JSON.stringify(p)===JSON.stringify(after.find(m=>m.id===p.id)),'Original changed')
    check(['controls','areas','captures'].every(k=>JSON.stringify(p[k])===JSON.stringify(clone[k])),'Copy differs')
    result.steps.push('restore')
  }
  main().then(()=>{result.ok=true;end()}).catch(e=>{
    result.ok=false;result.error=String(e).slice(0,270);result.trace=(e.stack||'').split('\n').slice(0,3);end()
  })
})('TEST_PHASE')
