const iconPaths={
  menu:'M3 5h18M3 12h18M3 19h18',
  folder:'M3 6a2 2 0 0 1 2-2h5l3 3h7a1 1 0 0 1 1 1v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
  camera:'M3 7h4l2-3h6l2 3h4v13H3z M16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z',
  frames:'M8 3H3v5M16 3h5v5M3 16v5h5m8 0h5v-5M8 12h8m-4-4v8',
  photo:'M3 4h18v16H3z M4 17l5-5 3 3 4-5 5 6 M10 9a1.5 1.5 0 1 0-3 0 1.5 1.5 0 0 0 3 0',
  video:'M3 6h12v12H3z M15 10l6-3v10l-6-3z',
  plus:'M5 12h14M12 5v14',close:'M5 5l14 14m0-14L5 19',
  arrow:'M9 5l7 7-7 7',back:'M20 12H4m7-7-7 7 7 7',
  check:'M4 13l5 5L20 6',
  search:'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0zM16 16l5 5',
  help:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4.5 2.6C12 12.5 12 13 12 14m0 3h.01',
  box:'M3 7l9-5 9 5v10l-9 5-9-5z M3 7l9 5 9-5m-9 5v10',
  save:'M4 15v5h16v-5M12 3v12m-5-5 5 5 5-5',
  lock:'M5 10h14v11H5z M8 10V7a4 4 0 0 1 8 0v3m-4 4v3',
  rule:'M3 15 15 3l6 6L9 21z M12 6l3 3m-6 0 2 2m-5 1 3 3',
  device:'M6 3h12v18H6z M11 18h2',
  area:'M3 3h18v18H3z M12 3v8h9m-18 2h5m4 8v-5',
  door:'M2 21h20M6 21V3h12v18m-4-9h1',
  pin:'M19 10c0 5-7 11-7 11s-7-6-7-11a7 7 0 0 1 14 0 M14.5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0',
  list:'M8 6h13M8 12h13M8 18h13M3 6h.1M3 12h.1M3 18h.1',
  edit:'M14 5l5 5M3 21l5-1L21 7l-4-4L4 16z',
  warn:'M12 3 2 21h20zM12 9v5m0 3h.1',stop:'M5 5h14v14H5z',
  trash:'M3 6h18M9 5V3h6v2M6 7l1 14h10l1-14m-8 3v7m4-7v7',
  map:'M3 5l6-2 6 2 6-2v16l-6 2-6-2-6 2zm6-2v16m6-14v16',
  turn:'M3 7v5h5M4 11a8 8 0 1 1 2 7',
  light:'M9 18h6m-5 3h4m-5-6a6 6 0 1 1 6 0',
}
const svg=(name,w=20)=>`<svg width="${w}" height="${w}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${iconPaths[name]||iconPaths.area}"/></svg>`
const $=s=>document.querySelector(s)
const esc=s=>String(s??'').replace(/[<>"'&]/g,k=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'})[k])
const de=(a,b,c)=>language==='it'?b:language==='en'?c:a
const id=()=>Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('')
const fmt=n=>new Intl.NumberFormat(de('de-DE','it-IT','en-GB'),{maximumFractionDigits:2}).format(n)
const bytes=n=>n>1048576?fmt(n/1048576)+' MiB':fmt(n/1024)+' KiB'
const time=t=>new Date(t).toLocaleString(de('de-DE','it-IT','en-GB'),{day:'2-digit',month:'2-digit',year:'numeric',hour:'2-digit',minute:'2-digit'})
const btn=(action,icon,label,cls='',attrs='')=>`<button type="button" class="${cls}" data-do="${action}" ${attrs}>${icon?svg(icon):''}${esc(label)}</button>`
const icb=(action,icon,title,attr='')=>btn(action,icon,'','icon',`title="${esc(title)}" aria-label="${esc(title)}" ${attr}`)
const field=(name,title,content='',attrs='')=>`<label class="field">${esc(title)}<input name="${name}" value="${esc(content)}" ${attrs}></label>`
const menu=(name,title,items,chosen)=>`<label class="field">${esc(title)}<select name="${name}" required>${items.map(([v,t])=>`<option value="${esc(v)}"${v===chosen?' selected':''}>${esc(t)}</option>`).join('')}</select></label>`
