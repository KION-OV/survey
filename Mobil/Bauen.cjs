'use strict'
// Erstellt aus lokalen KIONOV-Dateien einen eigenständigen Einstieg.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto')
const read=file=>fs.readFileSync(path.resolve(__dirname,file),'utf8').trim()
const data=(name,mime='image/png')=>'data:'+mime+';base64,'+fs.readFileSync(path.resolve(__dirname,'../assets/',name)).toString('base64')
const catalogue=JSON.parse(read('Feldliste.json'))
if(!Object.values(catalogue).every(row=>Array.isArray(row)&&row.length===3&&row.every(s=>typeof s==='string'&&s.trim())))throw Error('Feldliste: Sprache fehlt')
const script="(()=>{\n'use strict';\nconst fieldTexts="+JSON.stringify(catalogue)+";\n"+['Symbole','Daten','Aufnehmen','Sichern','Pruefblick','Nachmessung','Feldliste','Ansicht','Bedienung'].map(f=>read(f+'.js')).join('\n')+'\n})();'
new Function(script)
const src='sha256-'+crypto.createHash('sha256').update(script.replaceAll('\r\n','\n')).digest('base64')
let html=read('Fenster.html').replace('{{CSS}}',()=>read('../KIONOV-Design/App.css')+'\n'+read('Mobil.css'))
  .replace('{{KIONOV}}',data('KIONOV-Farbe.png')).replace('{{ICON}}',data('KIONOV-128.png'))
  .replace('{{REG}}',data('Inter-Regular.ttf','font/ttf')).replace('{{SEM}}',data('Inter-SemiBold.ttf','font/ttf'))
  .replace('{{LICENCE}}',()=>read('../assets/Inter-Lizenz.txt').replaceAll('&','&amp;').replaceAll('<','&lt;'))
  .replace('{{HASH}}',src).replace('{{CODE}}',()=>script)
if(/\{\{[A-Z]+\}\}/.test(html)||/<\/script/i.test(script))throw Error('Fehlender Inhalt oder ungültiger Skriptblock')
fs.writeFileSync(path.resolve(__dirname,'Aufmass.html'),html+'\n')
console.log('Aufmass.html · '+Math.round(html.length/1024)+' KiB · '+src)
