const connectionScreens=['KD-C1','KD-C2','KD-C3','KD-C4','KD-C6','N-F9']
for(const key of connectionScreens){
 hints[key]='Simulasi lokal · Gunakan data fiktif. Coba New connection, Edit, atau Project connections.'
 limits[key]='Data hanya selama halaman terbuka. Tes koneksi dan status merupakan simulasi tanpa akses server.'
}
const ports={PostgreSQL:5432,MySQL:3306,MariaDB:3306,Redis:6379,MongoDB:27017,'SQL Server':1433,SQLite:''}
const freshProfile=(type='PostgreSQL')=>({type,name:'',host:'localhost',port:ports[type],db:'',user:'',tls:'Prefer',timeout:10,prod:false})
const profiles=[
 {...freshProfile(),name:'Orders',db:'orders',user:'dev',online:true},
 {...freshProfile('Redis'),name:'Cache',host:'cache.example.org',port:6380,tls:'Require',prod:true},
 {...freshProfile('MySQL'),name:'Analytics',db:'analytics'}
]
let chosen=0,editing=-1,form=freshProfile(),pane='General'
function mountConnections(el,id){
 if(form.env&&!draft){form=freshProfile();pane='General';editing=-1}
 const nav=(target)=>go(target.startsWith('N-')?target:'KD-'+target,true)
 const project=id==='N-F9'
 const config=['KD-C3','KD-C4'].includes(id)
 if(id==='KD-C4')pane='SSH tunnel'
 else if(config&&pane==='SSH tunnel')pane='General'
 el.innerHTML=`<style>
 .cx{height:100%;display:grid;grid-template-columns:244px 1fr;color:#e4e6eb;background:#16181d;font:15px/1.5 system-ui}
 .cx *{box-sizing:border-box}.cx aside{background:#111317;border-right:1px solid #30343b;padding:20px 12px}
 .cx main{padding:36px 5%;overflow:auto}.cx h2{font-size:23px;margin:4px 0 22px}
 .cx small,.cx p{color:#aab1bc}.cx small{display:block;font-size:13px}
 .cx button,.cx input,.cx select{background:#23262d;color:inherit;border:1px solid #393e48;padding:8px 13px;border-radius:6px;font:inherit}
 .cx button{cursor:pointer}.cx button:hover,.cx button.active{background:#263944;color:#97dbfa}
 .cx button.primary{background:#83cfee;color:#101217;font-weight:600}
 .cx aside button,.cx .item{display:block;width:100%;text-align:left;border:none;background:none;margin:5px 0;overflow-wrap:anywhere}
 .cx .item{padding:15px 8px;border-bottom:1px solid #30343b;border-radius:0}
 .cx .row{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin:15px 0}
 .cx label{display:grid;grid-template-columns:165px 1fr;align-items:center;margin:13px 0}
 .cx input,.cx select{background:#101216;min-width:0}.cx input[type=checkbox]{justify-self:start}
 .cx output{display:block;color:#94d6eb;min-height:24px}.cx .right{float:right;color:#abc4ce;font-size:13px}

 .cx main{padding:26px 42px}.cx h2{margin:4px 0 12px}.cx .panel{padding:10px 22px 20px;background:#1b1e24;border:1px solid #323842;border-radius:8px}
 .cx [hidden]{display:none}.cx code{display:block;padding:14px 0;color:#a5d8f5;overflow-wrap:anywhere}.cx label{margin:9px 0;grid-template-columns:190px 1fr}
 .cx input:read-only:not([type=checkbox]){color:#aabaca}.cx :focus-visible{outline:2px solid #86d5fa;outline-offset:2px}
 .cx{grid-template-columns:244px minmax(0,1fr);grid-template-rows:minmax(0,1fr)}.cx aside{overflow:auto}.cx code,.cx h2,.cx button{overflow-wrap:anywhere}.cx main{min-width:0}.cx .row:last-child{position:sticky;bottom:0;background:#16181d;padding:10px 0;border-top:1px solid #343c47}
 </style><div class="cx" style="height:${boards[id][2]}px"><aside><b>　Kova Database</b></aside><main><small>ACME SHOP　 /　 DATABASE</small></main></div>`
 const side=el.querySelector('aside'),body=el.querySelector('main')
 function add(parent,tag,text='',cls=''){
  const n=document.createElement(tag);n.className=cls;n.textContent=text;parent.append(n);return n
 }
 function btn(parent,title,action,cls=''){const b=add(parent,'button',title,cls);b.onclick=action;return b}
 function row(){return add(body,'div','','row')}
 function edit(i){editing=i;form=structuredClone(profiles[i]);pane='General';nav('C3')}
 function open(i){if(!discardProfile())return;chosen=i;nav('C6')}
 btn(side,'＋ New connection',()=>nav('C2'),'primary')
 btn(side,'Project connections',()=>nav('N-F9'),project?'active':'')
 btn(side,'From environment…',()=>nav('C7'))
 add(side,'hr').style.border='1px solid #2b3037'
 profiles.forEach((p,i)=>{
  const b=btn(side,(p.online?'● ':'○ ')+p.name,()=>open(i),chosen===i&&!project?'active':'')
  add(b,'small',p.type+' · '+(p.prod?'Production':'Development'))
 })
 btn(side,'Environment links →',()=>nav('C9'))
 if(id==='KD-C2'){
  add(body,'h2','New connection')
  add(body,'p','Manual connection · Choose a database engine')
  Object.keys(ports).forEach(t=>btn(body,t+'　›',()=>{form=freshProfile(t);editing=-1;pane='General';nav('C3')},'item'))
  btn(row(),'Use project .env instead',()=>nav('C7'))
 }else if(config){
  profileEditor({body,add,btn,row,nav,open})
 }else if(id==='KD-C6'){
  const p=profiles[chosen]
  if(p.online)btn(row(),'Open workspace →',()=>enterProfile(p),'primary')
  add(body,'h2',p.name)
  add(body,'p',[p.type,p.type==='SQLite'?p.db:p.host+':'+p.port,p.prod?'Production · Read-only':'Development',p.online?'Connected':'Disconnected'].join('　·　'))
  const actions=row()
  btn(actions,'Edit connection',()=>edit(chosen))
  btn(actions,'Duplicate',()=>{editing=-1;form={...structuredClone(p),name:p.name+' copy',online:false};dirtyProfile=true;pane='General';nav('C3')})
  btn(actions,p.online?'Disconnect':'Connect',()=>{p.online=!p.online;if(p.online)enterProfile(p);else open(chosen)},'primary')
  btn(actions,'Project connections',()=>nav('N-F9'))
 }else{
  add(body,'h2',project?'Project connections':'Welcome to Kova Database')
  add(body,'p',profiles.length+' manual connections · '+profiles.filter(p=>p.online).length+' connected')
  profiles.forEach((p,i)=>{
   const b=btn(body,'',()=>{chosen=i;if(project)nav('N-F9');else open(i)},'item '+(project&&chosen===i?'active':''))
   add(b,'span',p.online?'● Connected':'○ Disconnected','right')
   add(b,'b',p.name);add(b,'small',p.type+' · Manual · '+(p.prod?'Read-only':'Development'))
  })
  btn(body,removed?'Add environment connection　›':connection.name+' · '+connection.type+' · ENV　›',()=>nav(removed?'C7':'C9'),'item')
  const actions=row()
  btn(actions,'＋ New connection',()=>nav('C2'))
  btn(actions,'Add from .env',()=>nav('C7'))
  if(project)btn(actions,'Open in Kova Database · '+profiles[chosen].name,()=>open(chosen),'primary')
 }
}
