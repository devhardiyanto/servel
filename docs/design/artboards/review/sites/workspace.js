const workScreens=['O1','O2','O3','D1','D2','D3','D4','Q1','S1','R1','R2'].map(x=>'KD-'+x)
for(const key of workScreens){
 hints[key]='Data contoh · Klik tabel atau kolom. Filter, jalankan SELECT contoh, lalu periksa cakupan ekspor.'
 limits[key]='Simulasi lokal tanpa server. SELECT terbatas pada contoh yang tersedia. File CSV hanya berisi data sintetis.'
}
for(const key of ['KD-D1','KD-D2','KD-D3']) hints[key]='Filter builder atau Raw SQL untuk WHERE sederhana. Pilih sel lalu Stage change. Commit hanya mengubah data simulasi.'
for(const key of ['KD-O1','KD-O2','KD-O3']) hints[key]='Pilih tabel, klik kanan untuk aksi, atau cari nama kolom. Buka Relationships untuk menelusuri relasi contoh.'
let sessionProfile,tableName='orders',statusFilter='',hiddenFields=[],desc=false,activeRow=0
function enterProfile(profile,env=false){
 switchSamples(profile)
 sessionProfile={...profile,env}
 go('KD-'+(profile.type==='Redis'?'R1':profile.type==='MongoDB'?'R2':'O1'),true)
}
let samples={
 orders:Array.from({length:16},(_,i)=>({id:4100+i,customer:['Akira','Nadia','Mira','Noah','Dimas'][i%5],status:['paid','pending','paid','refunded'][i%4],amount:125+i*23,created_at:'2026-12-'+(10+i)})),
 customers:['Akira','Nadia','Mira','Noah','Dimas'].map((name,i)=>({id:i+1,name,region:['Jakarta','Bandung','Surabaya'][i%3]}))
}
const sampleBase=structuredClone(samples),sampleSessions=new Map()
sampleSessions.set(profiles[0],{data:samples,states:gridStates})
function switchSamples(profile){
 if(!sampleSessions.has(profile))sampleSessions.set(profile,{data:structuredClone(sampleBase),states:new Map()})
 const session=sampleSessions.get(profile);samples=session.data;gridStates=session.states
 hiddenFields=[];desc=false
}
function workspace(el,id){
 const mode=id.slice(3),docMode=mode==='R2',kv=mode==='R1'||docMode
 const p=sessionProfile||profiles[0]
 const label=kv?(docMode?'MongoDB':'Redis'):['MongoDB','Redis'].includes(p.type)?'PostgreSQL':p.type
 const target=label===p.type?p.name:docMode?'Activity':kv?'Cache':'Orders'
 el.innerHTML=`<style>
 .desk{height:960px;background:#14171c;color:#e4e9ee;font:15px/1.5 system-ui;display:grid;grid-template:52px 1fr 34px / 216px 1fr}
 .desk *{box-sizing:border-box}.desk header,.desk footer,.desk nav{display:flex;align-items:center;gap:8px;padding:10px 14px;border-bottom:1px solid #303640;flex-wrap:wrap}
 .desk header,.desk footer{grid-column:1/-1;background:#1b1f25}.desk footer{padding:5px 16px}
 .desk aside{border-right:1px solid #303640;background:#111419;padding:15px 10px}
 .desk section{min-width:0;overflow:auto}.desk main{padding:12px 18px}
 .desk button,.desk input,.desk select,.desk textarea{font:inherit;background:#1e232b;border:1px solid #343c47;color:inherit;padding:6px 10px;border-radius:5px}
 .desk button{cursor:pointer}.desk button:hover,.desk .sel{color:#99dcfb;background:#243945}
 .desk aside button{display:block;width:100%;text-align:left;background:transparent;border:0;margin:3px 0}
 .desk .pri{background:#85d4f3;color:#10181c}.desk small,.desk footer{font-size:13px;color:#a1afbf}
 .desk pre,.desk textarea{font:15px/1.7 monospace;width:100%;white-space:pre-wrap;overflow-wrap:anywhere;background:#101317;padding:16px;color:#a6ddc0}
 .desk table{width:100%;border-collapse:collapse;font:14px/1.6 monospace}
 .desk td,.desk th{padding:7px 9px;border:1px solid #303640;text-align:left}
 .desk th{color:#b4cedc;background:#1d222a}.desk tr:hover{background:#202a34}
 .desk label{display:inline-flex;gap:5px;padding:7px}.desk h3{font-size:17px;margin:14px 0}
 </style><div class="desk"><header></header><aside></aside><section><nav></nav><main></main></section><footer></footer></div>`
 const q=s=>el.querySelector(s),side=q('aside'),main=q('main'),nav=q('nav')
 function put(parent,tag,text='',cls=''){const n=document.createElement(tag);n.textContent=text;n.className=cls;parent.append(n);return n}
 function button(parent,title,fn,cls=''){const b=put(parent,'button',title,cls);b.onclick=fn;return b}
 const jump=k=>go('KD-'+k,true)
 button(q('header'),'‹ Connections',()=>jump('C1'))
 put(q('header'),'b',target+'  /  '+label)
 put(q('header'),'small','●  Demo session  ·  '+(p.production||p.prod?'Production · Read-only':'Sample data'))
 put(side,'small','WORKSPACE')
 for(const [k,t] of [['O1','Explorer'],['Q1','New query'],['R1','Redis keys'],['R2','MongoDB documents']])button(side,t,()=>jump(k),mode===k?'sel':'')
 put(side,'hr').style.border='1px solid #303640'
 if(['O1','O2','O3'].includes(mode))return explorer({el,side,main,nav,mode,target,label,p,put,button,jump})
 put(side,'small','ACME SHOP   /   TABLES')
 function select(name){tableName=name;hiddenFields=[];statusFilter='';activeRow=0;desc=false;jump('D1')}
 for(const t of Object.keys(samples))button(side,'▦  '+t+'   ·   '+samples[t].length,()=>select(t),!kv&&t===tableName?'sel':'')
 button(side,'Search database',()=>jump('D6'))
 put(q('footer'),'small','Local preview   /   No server requests   /   '+target)
 if(kv){
  put(nav,'b',docMode?'activity.events':'db0   /   Keys')
  const search=put(nav,'input');search.placeholder=docMode?'Filter documents':'Filter keys'
  const list=put(main,'div'),details=put(main,'pre')
  function refresh(){
   list.replaceChildren();details.textContent='No matches'
   const entries=samples.orders.slice(0,8).map(r=>docMode?{_id:'evt_'+r.id,event:r.status,order:r}:{key:'order:'+r.id,type:'hash',ttl:r.amount+' s',value:r})
   for(const x of entries.filter(x=>JSON.stringify(x).toLowerCase().includes(search.value.toLowerCase()))){
    const b=button(list,x.key||x._id,()=>{details.textContent=JSON.stringify(x,null,2)})
    if(list.childElementCount===1)b.click()
   }
  }
  search.oninput=refresh;refresh();return
 }
 const rows=samples[tableName],fields=Object.keys(rows[0]),visible=fields.filter(f=>!hiddenFields.includes(f))
 const data=filteredRows(rows,tableName)
 if(desc)data.reverse()
 for(const [k,t] of [['O1','Overview'],['D1','Data'],['D2','Changes'],['D3','Columns'],['S1','Structure'],['Q1','SQL'],['D4','Export']])button(nav,t,()=>jump(k),mode===k?'sel':'')
 put(main,'h3',tableName+'   /   '+rows.length+' rows')
 function grid(parent,items,cols,inspect=false){
  const table=put(parent,'table'),header=put(table,'tr')
  cols.forEach(c=>put(header,'th',c))
  const detail=inspect?put(parent,'pre'):null
  items.forEach((item,i)=>{
   const tr=put(table,'tr')
   cols.forEach(c=>put(tr,'td',item[c]))
   if(inspect){
    tr.style.cursor='pointer'
    tr.onclick=()=>{activeRow=i;table.querySelector('.sel')?.classList.remove('sel');tr.className='sel';detail.textContent=JSON.stringify(item,null,2)}
    if(i===activeRow)tr.click()
   }
  })
 }
 const schema=fields.map(f=>({column:f,type:typeof rows[0][f]==='number'?'INTEGER':'TEXT',constraint:f==='id'?'PRIMARY KEY':'NOT NULL'}))
 if(mode==='S1'){
  grid(main,schema,Object.keys(schema[0]))
  put(main,'pre','CREATE TABLE '+tableName+' (\n  '+schema.map(s=>Object.values(s).join(' ')).join(',\n  ')+'\n);');return
 }
 if(mode==='Q1'){
  const editor=put(main,'textarea');editor.rows=5;editor.value='SELECT * FROM '+tableName+' LIMIT 5;'
  const bar=put(main,'nav'),result=put(main,'div')
  button(bar,'Run sample',()=>{
   result.replaceChildren()
   const m=/^select\s+\*\s+from\s+(orders|customers)(?:\s+limit\s+(\d+))?;?$/i.exec(editor.value.trim())
   if(!m)return put(result,'p','Demo supports SELECT * FROM orders or customers with optional LIMIT. No changes applied.')
   const src=samples[m[1].toLowerCase()]
   grid(result,src.slice(0,Number(m[2]??src.length)),Object.keys(src[0]))
  },'pri');return
 }
 if(mode==='D4'){
  if(stateFor(tableName).pending.size)put(main,"p","CSV includes committed values only. Review pending edits in Changes.")
  const scope=put(main,'select')
  for(const s of ['Visible columns','All columns'])put(scope,'option',s)
  const preview=put(main,'pre')
  function csv(){const cols=scope.selectedIndex?fields:visible;return [cols,...data.map(r=>cols.map(c=>r[c]))].map(r=>r.map(csvCell).join(',')).join('\r\n')}
  scope.onchange=()=>preview.textContent=csv();scope.onchange()
  button(main,'Download CSV · '+data.length+' rows',()=>{
   const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([csv()],{type:'text/csv'}));a.download=tableName+'.csv';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000)
  },'pri');return
 }
 smartGrid({main,mode,rows,data,fields,visible,put,button,jump,locked:!!(p.production||p.prod||p.readOnly||p.settings?.readOnly)})
}
