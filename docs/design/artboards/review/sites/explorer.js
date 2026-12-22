let inspectorOpen=true
function explorer({el,side,main,nav,mode,target,label,p,put,button,jump}){
 const desk=el.querySelector('.desk')
 put(desk,'style',`
 .desk{grid-template-columns:266px minmax(0,1fr);grid-template-rows:auto minmax(0,1fr) auto;position:relative}
 .desk aside{overflow:auto}.desk aside button{font-size:14px;padding:5px 8px;text-align:left;overflow-wrap:anywhere}
 .desk aside button.sel,.desk aside button:hover{background:#243945}
 .desk summary{cursor:pointer;padding:6px 0;color:#bac7d2;overflow-wrap:anywhere}
 .desk details details{margin-left:12px}.desk input{width:100%;margin:8px 0}
 .desk .split{display:grid;grid-template-columns:minmax(0,1fr) 285px;gap:18px}
 .desk .inspect{border-left:1px solid #303640;padding-left:15px;overflow-wrap:anywhere}
 .desk .inspect button{font-size:13px;margin:3px 3px 3px 0}
 .desk .prop{border-bottom:1px solid #282e36;padding:10px 0}
 .desk .prop small{display:block;margin-bottom:3px}
 .desk .popup{position:absolute;background:#20252c;padding:6px;border:1px solid #454f5c;border-radius:7px;box-shadow:0 10px 25px #0006;width:220px;z-index:3}
 .desk .popup button{display:block;text-align:left;border:none;width:100%;background:transparent}
 .desk .popup button:hover,.desk .popup button:focus{background:#304457}
 .desk .path{color:#9ab0c4;font:13px monospace;overflow-wrap:anywhere;margin:12px 0 22px}
 .desk .actions{display:flex;gap:7px;margin:18px 0;flex-wrap:wrap}
 .desk tr{cursor:default}.desk :focus-visible{outline:2px solid #80cfef}
 `)
 const db=(label===p.type&&(p.settings?.db||p.db))||'acme_shop'
 const schema=label==='PostgreSQL'?(p.specific||'public'):label==='SQL Server'?'dbo':'main'
 const fields=t=>Object.keys(samples[t][0])
 const search=put(side,'input');search.type='search';search.placeholder='Find tables or columns';search.setAttribute('aria-label',search.placeholder)
 const tree=put(side,'div')
 let selectedField='',tab='Overview',popup,trigger
 function close(){popup?.remove();popup=null}
 function switchTable(t,field=''){
  if(t!==tableName){tableName=t;hiddenFields=[];statusFilter='';activeRow=0;desc=false}
  selectedField=field;tab='Overview';close();drawTree();draw()
 }
 function action(t,k){switchTable(t);jump(k)}
 function menu(anchor,t){
  close();trigger=anchor
  popup=put(desk,'div','','popup');popup.setAttribute('role','group')
  const scale=desk.getBoundingClientRect().width/1200||1
  const rect=anchor.getBoundingClientRect(),base=desk.getBoundingClientRect()
  popup.style.left=Math.max(8,Math.min(970,(rect.left-base.left)/scale+22))+'px'
  popup.style.top=Math.max(8,Math.min(695,(rect.bottom-base.top)/scale))+'px'
  const item=(name,fn)=>button(popup,name,()=>{close();fn()})
  if(t){
   item('Open data',()=>action(t,'D1'));item('Structure',()=>action(t,'S1'))
   item('New query on '+t,()=>action(t,'Q1'));item('Export…',()=>action(t,'D4'))
   item('Inspect relationships',()=>{switchTable(t);tab='Relationships';inspectorOpen=true;draw()})
  }else{
   const level=anchor.closest('details')?.parentElement.closest('details')
   if(!level)item('Connections',()=>jump('C1'))
   else item('Show tables',()=>{search.value='';drawTree();draw()})
   item(anchor.parentElement.open?'Collapse':'Expand',()=>{anchor.parentElement.open=!anchor.parentElement.open})
   item('Search database',()=>jump('D6'));item('New query',()=>jump('Q1'))
   item('Find object',()=>search.focus())
  }
  popup.querySelector('button').focus()
 }
 desk.onpointerdown=e=>{if(!popup?.contains(e.target))close()}
 desk.onkeydown=e=>{if(e.key==='Escape'&&popup){close();trigger.focus()}}
 function context(b,t){b.oncontextmenu=e=>{e.preventDefault();e.stopPropagation();menu(b,t)}}
 function group(parent,text,open=true){
  const node=put(parent,'details');node.open=open
  const title=put(node,'summary',text);context(title)
  return node
 }
 let active
 function drawTree(){
  tree.replaceChildren();active=null
  const query=search.value.trim().toLowerCase()
  const connection=group(tree,target),database=group(connection,db)
  const tables=group(group(database,schema),'Tables')
  for(const t of Object.keys(samples)){
   const matches=fields(t).filter(c=>(t+'.'+c).includes(query))
   if(query&&!matches.length)continue
   const b=button(tables,'▦  '+t,()=>switchTable(t),t===tableName?'sel':'')
   context(b,t);b.ondblclick=()=>action(t,'D1')
   if(t===tableName)active=b
   if(query)for(const field of matches)button(tables,'   ↳ '+field,()=>switchTable(t,field))
  }
  if(!tables.querySelector('button'))put(tables,'small','No matching objects')
  if(!query&&label!=='SQLite'){
   const system=group(connection,'System',false)
   const names={PostgreSQL:['postgres','template0','template1'],'SQL Server':['master','model','msdb','tempdb']}
   for(const n of names[label]||['information_schema','mysql','performance_schema','sys']){
    button(system,n,()=>{main.replaceChildren();put(main,'h3',n);put(main,'p','System database · Metadata only in this demo.')})
   }
  }
 }
 search.oninput=()=>{close();drawTree()}
 search.onkeydown=e=>{if(e.key==='Enter')tree.querySelector('button')?.click()}
 function draw(){
  nav.replaceChildren();main.replaceChildren()
  const t=tableName,cols=fields(t)
  button(nav,'Overview',()=>draw(),'sel')
  for(const [name,k] of [['Data','D1'],['Structure','S1'],['SQL','Q1'],['Export','D4']])button(nav,name,()=>jump(k))
  const toggle=button(nav,inspectorOpen?'Hide inspector':'Show inspector',()=>{inspectorOpen=!inspectorOpen;draw()})
  toggle.setAttribute('aria-expanded',String(inspectorOpen))
  put(main,'div',[target,db,schema,t].join('  /  '),'path')
  const split=put(main,'div','',inspectorOpen?'split':'')
  const grid=put(split,'div')
  put(grid,'h2',t)
  put(grid,'small',samples[t].length+' rows  ·  '+cols.length+' columns')
  const actions=put(grid,'div','','actions')
  button(actions,'Open data',()=>jump('D1'),'pri')
  button(actions,'Actions ▾',e=>menu(e.currentTarget,t))
  const table=put(grid,'table'),header=put(table,'tr')
  for(const k of ['Column','Type','Key'])put(header,'th',k)
  for(const c of cols){
   const row=put(table,'tr','',selectedField===c?'sel':'')
   button(put(row,'td'),c,()=>{selectedField=c;inspectorOpen=true;tab='Overview';draw()})
   put(row,'td',typeof samples[t][0][c]==='number'?'INTEGER':'TEXT')
   put(row,'td',c==='id'?'PK':c==='customer'?'FK':c==='name'?'Unique':'—')
  }
  if(!inspectorOpen)return
  const info=put(split,'div','','inspect')
  put(info,'h3','Inspector')
  for(const name of ['Overview','Indexes','Relationships'])button(info,name,()=>{tab=name;draw()},name===tab?'sel':'')
  function prop(k,v){const line=put(info,'div','','prop');put(line,'small',k);put(line,'span',v)}
  if(tab==='Overview'){
   prop('Database',db);prop('Schema',schema);prop('Primary key','id')
   if(selectedField){prop('Column',selectedField);prop('Example',samples[t][0][selectedField])}
  }else if(tab==='Indexes'){
   prop(t+'_pkey','Unique · id')
   if(t==='customers')prop('customers_name_key','Unique · name')
  }else{
   prop(t==='orders'?'References':'Referenced by','orders.customer → customers.name')
   const dest=t==='orders'?'customers':'orders'
   button(info,'Inspect '+dest+' →',()=>{search.value='';switchTable(dest,dest==='orders'?'customer':'name')})
  }
 }
 drawTree();draw()
 if(mode==='O2')menu(active,tableName)
 if(mode==='O3')search.focus()
}
