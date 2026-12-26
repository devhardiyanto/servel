const toolsCache=new WeakMap()
function dataTools({mode,main,put,button,grid,fields,visible,data,jump,locked}){
 const name=tableName
 if(!toolsCache.has(samples))toolsCache.set(samples,{history:[],snippets:[],targets:{}})
 const state=toolsCache.get(samples)
 const bar=put(main,'nav')
 function choice(items,title){
  const el=put(bar,'select');el.setAttribute('aria-label',title)
  items.forEach(v=>put(el,'option',v));return el
 }
 if(mode==='D4'){
  const dialog=put(bar,'a','Preview export dialog')
  dialog.href='KD-D4-columns.html'
  dialog.target='_blank'
  dialog.rel='noopener'
  dialog.style.color='inherit'
  const fmt=choice(['CSV','JSON','Markdown','SQL INSERT','XLSX'],'Format')
  const scope=choice(['Visible columns','All columns','Custom'],'Columns')
  const sep=choice(['Comma','Semicolon','Tab'],'Delimiter')
  const header=put(put(bar,'label','Header'),'input');header.type='checkbox';header.checked=true
  const custom=put(main,'div')
  const boxes=fields.map(k=>{const b=put(put(custom,'label',k),'input');b.type='checkbox';b.checked=visible.includes(k);return b})
  const note=put(main,'p'),pre=put(main,'pre');pre.style.cssText='max-height:390px;overflow:auto'
  let file
  const download=button(main,'Download',()=>{
   const a=document.createElement('a')
   a.href=URL.createObjectURL(file||new Blob([pre.textContent],{type:'text/plain;charset=utf-8'}))
   a.download=name+'.'+['csv','json','md','sql','xlsx'][fmt.selectedIndex]
   a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1500)
  },'pri')
  function render(){
   custom.hidden=scope.selectedIndex!==2
   const cols=[visible,fields,fields.filter((_,i)=>boxes[i].checked)][scope.selectedIndex]
   const rows=data.map(r=>cols.map(k=>r[k]))
   const format=fmt.value
   sep.disabled=header.disabled=format!=='CSV'
   file=null;download.disabled=!cols.length
   download.textContent='Download '+format
   note.textContent=data.length+' committed rows · '+cols.length+' columns · Pending edits excluded'
   pre.hidden=format==='XLSX';main.querySelector('table')?.remove()
   if(!cols.length){pre.hidden=false;pre.textContent='Select a column to continue.';return}
   if(format==='XLSX'){file=workbook(cols,rows);return grid(main,data,cols)}
   if(format==='JSON')pre.textContent=JSON.stringify(data.map(r=>Object.fromEntries(cols.map(c=>[c,r[c]]))),null,2)
   if(format==='SQL INSERT')pre.textContent=rows.map(r=>'INSERT INTO '+name+' ('+cols.join(', ')+') VALUES ('+r.map(literal).join(', ')+');').join('\n')
   if(format==='Markdown')pre.textContent=[cols,cols.map(()=> '---'),...rows].map(r=>'| '+r.map(v=>String(v).replaceAll('|','\\|')).join(' | ')+' |').join('\n')
   if(format==='CSV'){
    const delimiter=[',',';','\t'][sep.selectedIndex]
    pre.textContent=[...(header.checked?[cols]:[]),...rows].map(r=>r.map(v=>{
     const cell=csvCell(v)
     return cell.includes(delimiter)&&!cell.startsWith('"')?'"'+cell+'"':cell
    }).join(delimiter)).join('\r\n')
   }
  }
  main.onchange=render;render();return
 }
 if(mode.startsWith('Q')){
  const editor=put(main,'textarea');editor.rows=4
  editor.value=state.sql??('SELECT * FROM '+name+' LIMIT 5;')
  editor.oninput=()=>state.sql=editor.value
  const output=put(main,'div')
  function run(plan){
   output.replaceChildren()
   const sql=editor.value.trim()
   const m=/^select\s+\*\s+from\s+(orders|customers)(?:\s+limit\s+(\d+))?;?$/i.exec(sql)
   if(!m)return put(output,'p','Only SELECT * FROM orders or customers with optional LIMIT is supported.')
   const src=samples[m[1].toLowerCase()],rows=src.slice(0,Number(m[2]??src.length))
   if(plan){
    put(output,'h3','Illustrative plan · no server timings')
    put(output,'pre','Limit  ·  '+rows.length+' rows\n  └─ Table scan  ·  '+m[1]+'  ·  '+src.length+' available')
    grid(output,[{node:'Limit',rows:rows.length,source:m[1]},{node:'Table scan',rows:src.length,source:m[1]}],['node','rows','source'])
    const meter=put(output,'progress');meter.max=src.length;meter.value=rows.length
    put(output,'small','  '+rows.length+' of '+src.length+' rows returned')
   }else{state.history.unshift(sql);grid(output,rows,Object.keys(src[0]))}
  }
  function library(){
   output.replaceChildren()
   for(const [k,list] of [['History',state.history],['Snippets',state.snippets]]){
    put(output,'h3',k)
    if(!list.length)put(output,'small','Nothing saved this session.')
    for(const text of list)button(output,text,()=>{editor.value=text;editor.oninput()})
   }
  }
  button(bar,'Run sample',()=>run(false),'pri')
  button(bar,'Explain',()=>run(true))
  button(bar,'History & snippets',library)
  button(bar,'Save snippet',()=>{if(editor.value.trim())state.snippets.unshift(editor.value);library()})
  if(mode==='Q2')library()
  if(mode==='Q3')run(true)
  return
 }
 const target=state.targets[name]??=[]
 const schemaKey='schema_'+name
 const staging=state[schemaKey]??=fields.slice(0,-1)
 if(mode==='S3'){
  put(bar,'b',name+' → staging.'+name)
  const diff=fields.filter(f=>!staging.includes(f))
  put(main,'p',diff.length+' missing columns · '+target.length+' staging rows')
  grid(main,fields.map(f=>({column:f,source:typeof samples[name][0][f]==='number'?'INTEGER':'TEXT',staging:staging.includes(f)?'Present':'Missing'})),['column','source','staging'])
  if(diff.length){
   put(main,'pre',diff.map(f=>'ALTER TABLE '+name+' ADD COLUMN '+f+' TEXT;').join('\n'))
   const ack=put(put(main,'label','Confirm schema change in staging'),'input');ack.type='checkbox';ack.disabled=locked
   const apply=button(main,'Apply schema',()=>{staging.push(...diff);jump('S3')})
   apply.disabled=true;ack.onchange=()=>apply.disabled=!ack.checked||locked
  }
  button(main,'Preview transfer',()=>jump('S4'));return
 }
 const source=choice(['Filtered rows','Generate sample data'],'Source')
 const count=put(bar,'input');count.type='number';count.min=1;count.max=50;count.value=5
 const note=put(main,'p'),preview=put(main,'div')
 const ack=put(put(main,'label','Confirm append to staging'),'input');ack.type='checkbox'
 const apply=button(main,'Append to demo',()=>{target.push(...batch.map(x=>Object.fromEntries(staging.map(k=>[k,x[k]]))));update()},'pri')
 let batch
 function update(){
  count.disabled=!source.selectedIndex
  const size=Number(count.value)
  batch=source.selectedIndex?Array.from({length:Number.isInteger(size)&&size>=1&&size<=50?size:0},(_,i)=>({...samples[name][i%samples[name].length],id:10000+target.length+i})):data
  preview.replaceChildren()
  const duplicate=batch.some(x=>target.some(y=>x.id===y.id))
  note.textContent='Staging · '+target.length+' saved · '+batch.length+' incoming'+(locked?' · Read-only':duplicate?' · Duplicate IDs':!batch.length?' · No rows to append':'')
  put(preview,'small','Preview · '+staging.join(', ')+ (staging.length<fields.length?' · Missing columns excluded. Open Compare to sync.':''))
  grid(preview,batch.slice(0,6),staging)
  if(target.length){put(preview,'h3','Staging · latest rows');grid(preview,target.slice(-4),staging)}
  ack.checked=false;ack.disabled=locked||duplicate||!batch.length;apply.disabled=true
  ack.onchange=()=>apply.disabled=ack.disabled||!ack.checked
 }
 source.onchange=count.oninput=update;update()
}
