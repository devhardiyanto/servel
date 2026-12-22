let gridStates=new Map()
function stateFor(name){
 if(!gridStates.has(name))gridStates.set(name,{rules:[],join:'AND',pending:new Map(),focus:'',selected:null})
 return gridStates.get(name)
}
function csvCell(value){
 const s=typeof value==='string'&&/^\s*[=+@-]/.test(value)?"'"+value:String(value)
 return /[",\r\n]/.test(s)?'"'+s.replaceAll('"','""')+'"':s
}
const literal=v=>typeof v==='number'?String(v):"'"+v.replaceAll("'","''")+"'"
function sqlFor(rules,join){
 return rules.map(([key,op,v])=>key+' '+op+' '+literal(v)).join(' '+join+' ')
}
function parseWhere(text,example){
 const rules=[]
 let join='',rest=text.trim().replace(/^WHERE\s+/i,'')
 while(rest){
  const m=/^(\w+)\s*(<>|!=|>=|<=|=|>|<)\s*('(?:[^']|'')*'|-?\d+(?:\.\d+)?)/.exec(rest)
  if(!m||!Object.hasOwn(example,m[1]))throw Error('Use a known column, a comparison and a quoted string or number.')
  const [,key,op,value]=m
  const v=value.startsWith("'")?value.slice(1,-1).replaceAll("''","'"):Number(value)
  if(typeof v!==typeof example[key])throw Error('Check the value type for '+key+'.')
  rules.push([key,op==='<>'?'!=':op,v])
  rest=rest.slice(m[0].length).trim()
  if(!rest)break
  const next=/^(and|or)\s+/i.exec(rest)?.[1].toUpperCase()
  if(!next||join&&next!==join)throw Error('Use only AND or only OR between comparisons.')
  join=next;rest=rest.slice(next.length).trim()
 }
 return {rules,join:join||'AND'}
}
function filteredRows(rows,name){
 const {rules,join}=stateFor(name)
 return rows.filter(row=>!rules.length||rules[join==='AND'?'every':'some'](([key,op,v])=>{
  const x=row[key]
  return {'=':x===v,'!=':x!==v,'>':x>v,'<':x<v,'>=':x>=v,'<=':x<=v}[op]
 }))
}
function smartGrid({main,mode,rows,data,fields,visible,put,button,jump,locked}){
 const name=tableName,s=stateFor(name),storeKey='kova.grid.v1.'+name
 let pref={width:{},density:'Standard'}
 try{Object.assign(pref,JSON.parse(localStorage.getItem(storeKey)))}catch{}
 const save=()=>{try{localStorage.setItem(storeKey,JSON.stringify(pref))}catch{}}
 const redraw=()=>jump(mode)
 const bar=parent=>put(parent,'div','','tools')
 const btn=(parent,label,fn,active=false)=>button(parent,label,fn,active?'sel':'')
 function select(parent,options,value,label){
  const input=put(parent,'select')
  input.setAttribute('aria-label',label)
  options.forEach(v=>put(input,'option',v));input.value=value
  return input
 }
 put(main,'style',`
 .desk .tools{display:flex;flex-wrap:wrap;gap:7px;align-items:center;margin:9px 0}
 .desk .tools :is(input,button,select){padding:5px 9px;font-size:14px}
 .desk .tools input{min-width:70px;max-width:100%}
 .desk .tools .grow{flex:1}
 .desk .sheet{max-height:420px;overflow:auto;border:1px solid #38404d}
 .desk .sheet table{border-spacing:0;border-collapse:separate;table-layout:fixed;width:max-content;min-width:100%}
 .desk .sheet th{position:sticky;top:0;z-index:1}
 .desk .sheet td,.desk .sheet th{padding:4px 9px;white-space:nowrap;text-overflow:ellipsis;overflow:hidden;border-width:0 1px 1px 0}
 .desk .sheet.compact td{padding:1px 8px}
 .desk .sheet td{cursor:pointer}.desk .sheet td.changed{color:#ffd38c;background:#3b3125}
 .desk .sheet td:focus,.desk .sheet th:focus,.desk .sheet td.focus{outline:2px solid #80cdf6;outline-offset:-2px}
 .desk output{display:block;color:#ffb09e}.desk .review{padding:8px 14px;background:#1c2027;border:1px solid #394452}
 .desk .review pre{margin:6px 0;max-height:175px;overflow:auto}
 `)
 function apply(rules,join='AND'){
  Object.assign(s,{rules,join,selected:null});redraw()
 }
 const tools=bar(main)
 btn(tools,'Filter builder',()=>{s.panel=s.panel==='builder'?'':'builder';redraw()},s.panel==='builder')
 btn(tools,'Raw SQL',()=>{s.panel=s.panel==='sql'?'':'sql';redraw()},s.panel==='sql')
 if(fields.includes('status'))for(const v of ['paid','pending','refunded'])btn(tools,v,()=>apply([['status','=',v]]),sqlFor(s.rules,s.join)==="status = '"+v+"'")
 btn(tools,'Reset filters',()=>{s.panel='';apply([])})
 btn(tools,desc?'ID ↓':'ID ↑',()=>{desc=!desc;redraw()})
 const err=put(main,'output')
 if(s.panel==='sql'){
  const line=bar(main);put(line,'b','WHERE')
  const sql=put(line,'input','','grow');sql.value=sqlFor(s.rules,s.join)
  sql.placeholder=name==='orders'?"status = 'paid' AND amount >= 200":"region = 'Jakarta'"
  const run=()=>{try{const a=parseWhere(sql.value,rows[0]);apply(a.rules,a.join)}catch(e){err.textContent=e.message}}
  btn(line,'Apply SQL',run);sql.onkeydown=e=>{if(e.key==='Enter')run()}
  put(main,'small','Sample WHERE only · =, !=, <, >, <=, >= · Combine with AND or OR')
 }else if(s.panel==='builder'){
  const box=put(main,'div','','review'),line=bar(box)
  put(line,'b','Match');const logic=select(line,['AND','OR'],s.join,'Combine conditions')
  const conditions=put(box,'div')
  function condition([key,op,value]=[fields.includes('status')?'status':fields[1],'=','']){
   const r=bar(conditions),col=select(r,fields,key,'Column'),cmp=select(r,['=','!=','<','>','<=','>='],op,'Operator')
   const val=put(r,'input','','grow');val.value=value;val.placeholder='Choose or type a value'
   const list=put(r,'datalist');list.id='suggest-'+(++count);val.setAttribute('list',list.id)
   function suggest(){list.replaceChildren();for(const v of new Set(rows.map(x=>x[col.value])))put(list,'option').value=v}
   suggest();col.onchange=()=>{val.value='';suggest()}
   btn(r,'Remove',()=>r.remove())
  }
  let count=0
  if(s.rules.length)s.rules.forEach(condition);else condition()
  const footer=bar(box)
  btn(footer,'+ Condition',()=>condition())
  button(footer,'Apply filter',()=>{
   const rules=[]
   for(const line of conditions.children){
    const [col,op,val]=line.children
    const n=typeof rows[0][col.value]==='number'
    if(!val.value.trim()||n&&!Number.isFinite(Number(val.value))){err.textContent='Check the value for '+col.value;val.focus();return}
    rules.push([col.value,op.value,n?Number(val.value):val.value])
   }
   apply(rules,logic.value)
  },'pri')
 }
 if(s.rules.length)put(main,'small','WHERE '+sqlFor(s.rules,s.join))
 const options=bar(main)
 const finder=put(options,'input');finder.placeholder='Go to column…';finder.style.width='160px'
 function find(){
  const field=fields.find(f=>f.includes(finder.value.trim().toLowerCase()))
  if(!field||!finder.value.trim()){err.textContent='Choose a matching column.';return}
  hiddenFields=hiddenFields.filter(f=>f!==field);s.focus=field;redraw()
 }
 finder.onkeydown=e=>{if(e.key==='Enter')find()}
 btn(options,'Go',find)
 const density=select(options,['Standard','Compact'],pref.density,'Row density')
 density.onchange=()=>{pref.density=density.value;save();redraw()}
 btn(options,'Auto-fit',()=>{
  for(const f of fields)pref.width[f]=Math.min(360,Math.max(95,28+9*Math.max(f.length,...rows.map(r=>String(r[f]).length))))
  save();redraw()
 })
 if(mode==='D3'){
  for(const f of fields){
   const line=put(main,'label',f),check=put(line,'input');check.type='checkbox';check.checked=visible.includes(f);check.disabled=check.checked&&visible.length===1
   check.onchange=()=>{hiddenFields=check.checked?hiddenFields.filter(x=>x!==f):hiddenFields.concat(f);redraw()}
  }
  const tune=bar(main)
  btn(tune,'Show all',()=>{hiddenFields=[];redraw()})
  if(hiddenFields.length)btn(tune,'Invert',()=>{hiddenFields=visible;redraw()})
  const field=select(tune,visible,visible[0],'Resize column'),width=put(tune,'input')
  width.type='number';width.min=80;width.max=480;width.style.width='90px'
  field.onchange=()=>width.value=pref.width[field.value]||160;field.onchange()
  btn(tune,'Set width (px)',()=>{if(!width.value||!width.checkValidity()){err.textContent='Width must be 80–480 px.';return}pref.width[field.value]=Number(width.value);save();redraw()})
 }
 const stats=bar(main)
 put(stats,'small',data.length+' matching rows · '+visible.length+'/'+fields.length+' columns'+(locked?' · Read-only':''))
 btn(stats,'Review changes ('+s.pending.size+')',()=>jump('D2'))
 const review=put(main,'div')
 if(mode==='D2'){
  review.className='review'
  if(!s.pending.size)put(review,'small','Choose a cell and stage a change to preview SQL.')
  else{
   const stmts=[...s.pending.values()].map(({id,f,v})=>'UPDATE '+name+' SET '+f+' = '+literal(v)+' WHERE id = '+id+';')
   put(review,'pre',stmts.join('\n'))
   const actions=bar(review)
   btn(actions,'Rollback',()=>{s.pending.clear();redraw()})
   if(!locked)button(actions,'Commit to demo',()=>{
    for(const {id,f,v} of s.pending.values())rows.find(r=>r.id===id)[f]=v
    s.pending.clear();s.selected=null;jump('D1')
   },'pri')
  }
 }
 if(s.pending.size&&mode!=="D2")put(main,"small","Highlighted edits are pending. Filters and exports use committed values.")
 const sheet=put(main,'div','','sheet '+pref.density.toLowerCase()),table=put(sheet,'table'),head=put(table,'tr')
 for(const f of visible){
  const th=put(head,'th',f);th.style.width=(pref.width[f]||160)+'px';th.tabIndex=0
  if(s.focus===f){s.focus='';th.focus();th.scrollIntoView({block:'nearest',inline:'center'})}
 }
 if(!data.length)put(sheet,'p','No matching rows. Reset filters to see all rows.')
 const editor=put(main,'div')
 function inspect(r,f,td){
  s.selected=[r.id,f];sheet.querySelector('.focus')?.classList.remove('focus');td.classList.add('focus')
  editor.replaceChildren()
  const line=bar(editor),key=r.id+':'+f
  put(line,'b','#'+r.id+' · '+f)
  const input=put(line,'input','','grow');input.value=s.pending.get(key)?.v??r[f]
  input.readOnly=locked||f==='id'
  if(!input.readOnly)btn(line,'Stage change',()=>{
   const v=typeof r[f]==='number'?Number(input.value):input.value
   if(!input.value.trim()||typeof v==='number'&&!Number.isFinite(v)||typeof v==='string'&&/^[\s]*[=+@-]/.test(v)){err.textContent='Enter a valid sample value.';return}
   if(v===r[f])s.pending.delete(key);else s.pending.set(key,{id:r.id,f,v})
   jump('D2')
  })
  put(editor,'small',JSON.stringify(r))
 }
 for(const r of data){
  const tr=put(table,'tr')
  for(const f of visible){
   const change=s.pending.get(r.id+':'+f),td=put(tr,'td',String(change?.v??r[f]),change?'changed':'')
   td.tabIndex=0;td.title=td.textContent
   td.onclick=()=>inspect(r,f,td);td.onkeydown=e=>{if(e.key==='Enter')td.click()}
   if(s.selected?.[0]===r.id&&s.selected[1]===f)inspect(r,f,td)
  }
 }
}
