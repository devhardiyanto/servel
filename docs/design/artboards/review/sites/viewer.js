// Index seluruh ekspor dengan ID stabil. Status hanya berasal dari checklist Database.
const repo = 'https://github.com/devhardiyanto/servel/blob/' + revision + '/'
const partial = new Set(Object.keys(boards).filter(id=>/<dc-import\s+name="App"/.test(offlineBoards[id].markup)))
for(const [i,id] of coreUX.ids.entries()){
  boards[id][0] = coreUX.catalog[i][0]
  hints[id] = coreUX.catalog[i][1]
  limits[id] = 'Contoh lokal. Tidak menjalankan proses, mengubah file, atau memakai clipboard sistem.'
}
const categories = [
  ['Koneksi', /^KD-C/],['Objek',/^KD-O/],['Data & grid',/^KD-D/],['Query',/^KD-Q/],
  ['Skema & transfer',/^KD-S/],['Redis & MongoDB',/^KD-R/],['Proteksi & status',/^KD-X/],
  ['Database di project',/^N-F/],['Peta Database',/^(FM-2|SB-DB|SB-KD|C-KovaDB|K-UX1[56])/],
  ['Sitemap',/^Main$/],['Onboarding',/^FA/],['Tambah project',/^FB/],['Pemulihan project',/^FC/],
  ['Services',/^FD/],['Runtimes',/^FE/],['Update',/^FF/],['Logs',/^FG/],['Environment',/^FH/],
  ['Port, service & runtime',/^(F[I-L]-|A4-)/],['Project & Inspector',/^N-[AB]/],
  ['Log, Artisan & Profile',/^N-[CDE]/],['Template & akses',/^N-G/],['Layar & keadaan',/^S-/],
  ['Kova UX',/^K-UX/],['Editor · Workspace',/^WS-[SW]/],['Editor · File & bahasa',/^WS-[FL]/],
  ['Editor · Shell',/^WS-[EAK]/],['Editor · Peta',/^(SB-ED|C-Editor|FM-3)/],
  ['Storyboard',/^(FM|SB)-/],['Komponen',/^C-/]
]
const group = id => categories.find(([,pattern])=>pattern.test(id))?.[0] ?? 'Lainnya'
const domain = id => audit[id] || /^(N-F|FM-2|SB-DB|SB-KD|C-KovaDB|K-UX1[56])/.test(id) ? 'Database'
  : /^(WS-|SB-ED|C-Editor|FM-3)/.test(id) ? 'Editor' : 'Kova'
const groups = [...new Set([...categories.map(x=>x[0]), ...Object.keys(boards).map(group)])]
const ids = Object.keys(boards).sort((a,b)=>groups.indexOf(group(a))-groups.indexOf(group(b))||a.localeCompare(b,'en',{numeric:true}))
const pages = id => id==='Main'?1:/^S-/.test(id)?3:/^C-/.test(id)?4:/^WS-/.test(id)?6:/^(FM|SB)-/.test(id)?7:/^KD-/.test(id)?8:/^K-UX/.test(id)?9:2
const filters = {
  'Semua artboard':()=>true,
  'Kova Database · KD':id=>!!audit[id],
  'Database & konteks terkait':id=>domain(id)==='Database',
  'KD · Ada selisih':id=>audit[id]?.state==='Ada selisih',
  'KD · Belum diaudit':id=>audit[id]?.state==='Belum diaudit',
  'KD · Sesuai':id=>audit[id]?.state==='Sesuai',
  'Kova utama':id=>domain(id)==='Kova',
  'Kova Editor':id=>domain(id)==='Editor',
  'Simulasi interaktif':id=>!!hints[id],
  'Ekspor parsial':id=>partial.has(id)||id==='C-Controls'
}
for(const [i,label] of Object.entries({1:'Sitemap',2:'User flows',3:'Screens & states',4:'Components',6:'Kova Editor',7:'Peta alur UI',8:'Kova Database',9:'Kova UX recovery'})){
  filters['Canvas '+i+' · '+label]=id=>pages(id)===+i
}
for (const [key,test] of Object.entries(filters)){
  $('scope').add(new Option(key+' ('+ids.filter(test).length+')',key))
}
const appearance = state => state==='Sesuai'?'good':state==='Ada selisih'?'gap':'todo'
let current,live,frame,width,height,scale,noticeTimer,results=[],fitWidth=true
function toast(text){
  $('notice').textContent=text
  $('notice').hidden=false
  clearTimeout(noticeTimer)
  noticeTimer=setTimeout(()=>$('notice').hidden=true,2500)
}
function go(id,simulate=live){
  if(!Object.hasOwn(boards,id))return
  const target='#'+id+(simulate&&hints[id]?'/demo':'')
  if(location.hash===target)render()
  else location.hash=target
}
function match(){
  const terms=$('search').value.toLowerCase().trim().split(/\s+/)
  return ids.filter(id=>{
    if(!filters[$('scope').value](id))return false
    const text=[id,domain(id),group(id),boards[id][0],audit[id]?.note,...(audit[id]?.files||[])].join(' ').toLowerCase()
    return terms.every(term=>text.includes(term))
  })
}
function updateList(scroll=false){
  const list=$('list')
  list.replaceChildren()
  results=match()
  $('total').textContent=results.length+' dari '+ids.length+' artboard'
  for(const name of groups){
    const members=results.filter(id=>group(id)===name)
    if(!members.length)continue
    const h=document.createElement('h2')
    h.textContent=name
    const count=document.createElement('span')
    count.textContent=members.length
    h.append(count)
    list.append(h)
    for(const id of members){
      const b=document.createElement('button'), code=document.createElement('code')
      code.textContent=id
      b.append(code,boards[id][0])
      if(audit[id]){
        const dot=document.createElement('i')
        dot.className=appearance(audit[id].state)
        dot.title=audit[id].state
        dot.setAttribute('aria-label',dot.title)
        b.append(dot)
      }
      if(current===id)b.setAttribute('aria-current','true')
      b.onclick=()=>{fold(false);go(id)}
      list.append(b)
    }
  }
  if(!results.length)list.textContent='Tidak ada artboard yang cocok.'
  if(scroll)list.querySelector('[aria-current]')?.scrollIntoView({block:'nearest'})
  const i=results.indexOf(current)
  $('pos').textContent=(i<0?'–':i+1)+' / '+results.length
  $('prev').disabled=i<1
  $('next').disabled=!results.length||i===results.length-1
}
function detail(){
  const el=$('details'), data=audit[current]
  el.replaceChildren()
  function line(text){const p=document.createElement('p');p.textContent=text;el.append(p)}
  function link(path,label){
    const a=document.createElement('a')
    a.href=repo+path;a.target='_blank';a.rel='noopener';a.textContent=label+' ↗'
    el.append(a)
  }
  if(data){
    line('Audit repo v3.39.13 · '+data.state+' · Implementasi '+data.built)
    if(data.note)line(data.note)
    data.files.forEach(path=>link(path,path.split('/').pop()))
    link('docs/tasks/kova-database-artboard-checklist.md','Checklist KD')
  }
  if(partial.has(current))line('Ekspor Git hanya memuat alur dan anotasi untuk bagian App. Prototipe aslinya memerlukan runtime canvas.')
  if(current==='C-Controls')line('Nilai dinamis ditampilkan sebagai ekspresi canvas.')
  if(hints[current])line(limits[current])
  const doc=domain(current)
  link('docs/kova'+(doc==='Kova'?'':'-'+doc.toLowerCase())+'.md','Peta kode '+doc)
  link('docs/design/README.md','Panduan ekspor')
  const related = data ? ['C','O'].includes(current[3])?'SB-KD1':['D','Q'].includes(current[3])?'SB-KD2':'SB-KD3' : null
  const neighbors = new Set([related,...ids.filter(id=>id!==current&&group(id)===group(current))])
  if(neighbors.size>1){
    el.append(document.createElement('br'))
    for(const id of neighbors)if(id){
      const b=document.createElement('button')
      b.textContent=id;b.title=boards[id][0];b.onclick=()=>go(id,false);el.append(b)
    }
  }
}
function fit(amount){
  if(!frame)return
  const available=$('stage').clientWidth-(innerWidth<=680?18:34)
  scale=amount??Math.max(.04,Math.min(1.25,available/width))
  $('sheet').style.width=width*scale+'px'
  $('sheet').style.height=height*scale+'px'
  frame.style.transform='scale('+scale+')'
  $('zoom').textContent=Math.round(scale*100)+'%'
}
function render(){
  const [id,mode]=location.hash.slice(1).split('/')
  if(dirtyProfile && !(mode==='demo' && ((['KD-C3','KD-C4'].includes(current) && (['KD-C3','KD-C4'].includes(id)||form.env&&id==='KD-C8')) || (['KD-C6','KD-C8'].includes(current) && id==='KD-C3'))) && !discardProfile()){history.replaceState(null,"","#"+current+"/demo");return}
  current=Object.hasOwn(boards,id)?id:'KD-C1'
  live=!!hints[current]&&mode==='demo'
  if(!match().includes(current))clearFilter()
  const [title,w,h]=boards[current]
  const demoCore=live&&coreUX.ids.includes(current)
  width=demoCore?1060:w
  height=demoCore?640:h
  $('title').textContent=title
  $('title').title=title
  document.title=current+' · '+title+' | Kova'
  $('id').textContent=current
  $('trail').textContent='Canvas '+pages(current)+'  /  '+group(current)
  $('status').textContent=audit[current]?.state||''
  $('status').className=appearance(audit[current]?.state)
  $('partial').textContent=partial.has(current)||current==='C-Controls'?'Ekspor parsial':''
  $('size').textContent=width+' × '+height+' px'
  $('modes').hidden=!hints[current]
  $('original').setAttribute('aria-pressed',String(!live))
  $('demo').setAttribute('aria-pressed',String(live))
  $('source').href=repo+'docs/design/artboards/'+current+'.html'
  $('tip').hidden=!live
  $('tip').textContent=live?hints[current]:''
  updateList(true)
  detail()
  if(frame)frame.dispatchEvent(new Event('dispose'))
  const screen=offlineBoards[current]
  frame=document.createElement('div')
  frame.style.cssText='position:relative;width:'+width+'px;height:'+height+'px'
  frame.lang='en'
  const root=frame.attachShadow({mode:'open'})
  const style=document.createElement('style')
  style.textContent=(demoCore?['kova.css','core.css']:screen.sheets).map(s=>offlineStyles[s].replaceAll(':root{',':host{')).join('\n')
  const content=document.createElement('div')
  if(!demoCore)content.innerHTML=screen.markup
  content.querySelectorAll('script,link').forEach(node=>node.remove())
  for(const node of content.querySelectorAll('dc-import[name="App"]')){
    const label=['screen','variant','mode','overlay'].map(attr=>node.getAttribute(attr)).filter(Boolean).join(' · ')
    const [w,h]=(node.getAttribute('hint-size')||'1200px,760px').split(',')
    node.style.cssText='display:grid;place-content:center;text-align:center;gap:12px;background:#181d25;color:#b5bfce;border:1px dashed #586274;font:18px system-ui'
    node.style.width=w;node.style.height=h
    const b=document.createElement('b')
    b.textContent=label
    node.replaceChildren(b,'Pratinjau App hanya tersedia di canvas asli.')
  }
  content.inert=!live
  root.append(style,content)
  $('sheet').replaceChildren(frame)
  if(live)(demoCore?coreUX.mount:simulateBoard)(content,current)
  $('stage').scrollTo(0,0)
  fitWidth=true;fit()
}
function fold(open){document.body.classList.toggle('open',open)}
function clearFilter(){$('search').value='';$('scope').selectedIndex=0}
$('revision').href=repo+'docs/design'
$('menu').onclick=()=>{fold(true);$('search').focus()}
$('close').onclick=()=>fold(false)
$('scope').onchange=()=>{updateList();if(results.length&&!results.includes(current))go(results[0])}
$('search').oninput=()=>updateList()
$('search').onkeydown=e=>{if(e.key==='Enter'&&results.length){fold(false);go(results[0])}}
$('reset').onclick=()=>{clearFilter();updateList(true)}
$('info').onclick=()=>{
  $('details').hidden=!$('details').hidden
  $('info').setAttribute('aria-expanded',String(!$('details').hidden))
}
$('copy').onclick=async()=>{
  try{await navigator.clipboard.writeText(new URL('#'+current+(live?'/demo':''),location.href).href);toast('Tautan '+current+' disalin')}
  catch{toast('Gunakan alamat halaman di browser untuk menyalin tautan.')}
}
$('prev').onclick=()=>go(results[results.indexOf(current)-1])
$('next').onclick=()=>go(results[results.indexOf(current)+1])
$('zoom').onclick=()=>{fitWidth=true;fit()}
$('plus').onclick=()=>{fitWidth=false;fit(Math.min(3,scale*1.25))}
$('minus').onclick=()=>{fitWidth=false;fit(Math.max(.04,scale/1.25))}
document.addEventListener('keydown',e=>{
  if(e.key==='Escape')fold(false)
  if(e.target.matches('input,select,textarea')||e.ctrlKey||e.metaKey||e.altKey||e.target===frame)return
  if(e.key==='/'){e.preventDefault();fold(true);$('search').focus()}
  if(e.key==='ArrowLeft')$('prev').click()
  if(e.key==='ArrowRight')$('next').click()
})
document.querySelector('main').addEventListener('click',e=>{if(!e.target.closest('#menu'))fold(false)})
new ResizeObserver(()=>{if(fitWidth)fit()}).observe($('stage'))

window.addEventListener('hashchange',render)
$('original').onclick=()=>go(current,false)
$('demo').onclick=()=>go(current,true)
