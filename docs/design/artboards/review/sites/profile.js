let dirtyProfile=false
function discardProfile(){
 if(!dirtyProfile)return true
 if(!window.confirm('Discard unsaved connection changes?'))return false
 dirtyProfile=false;draft=null;editExisting=false;editing=-1;pane='General';form=freshProfile()
 return true
}
window.addEventListener('beforeunload',e=>{if(dirtyProfile){e.preventDefault();e.returnValue=true}})
function mapProfile(c){
 const get=k=>c.local[k]??c.values[c.keys[k]]??''
 form={...freshProfile(c.type),...c.settings,type:c.type,name:c.name,host:get('Host'),port:get('Port')||ports[c.type],db:get('Database'),user:get('User'),prod:c.production,env:true}
 editing=-1;pane='General';dirtyProfile=true;go('KD-C3',true)
}
function previewUrl(f){
 if(f.type==='SQLite')return 'sqlite:///'+encodeURIComponent(f.db||'database.db')
 const scheme={'SQL Server':'sqlserver',Redis:f.tls==='Require'?'rediss':'redis'}[f.type]||f.type.toLowerCase()
 const host=/^[a-z0-9.:-]+$/i.test(f.host)?f.host:'invalid-host'
 return scheme+'://'+(f.user?encodeURIComponent(f.user)+':••••@':'')+host+':'+Number(f.port)+'/'+encodeURIComponent(f.db||'')
}
function profileEditor({body,add,btn,row,nav,open}){
 const f=form,file=f.type==='SQLite',redis=f.type==='Redis',mongo=f.type==='MongoDB'
 add(body,'h2',(editing<0&&!editExisting?'New connection':'Edit connection')+' · '+f.type)
 const origin=row()
 add(origin,'strong',f.env?'Environment · '+draft.source:'Manual')
 if(f.env)btn(origin,'Edit mapping',()=>{draft.name=f.name;draft.production=f.prod;draft.settings={...f};nav('C8')})
 else if(editing<0)btn(origin,'Use project .env',()=>nav('C7'))
 const tabs=row()
 for(const t of file?['General','Advanced']:['General','TLS / SSL','SSH tunnel','Advanced']){
  btn(tabs,t,()=>{pane=t;nav(t==='SSH tunnel'?'C4':'C3')},pane===t?'active':'')
 }
 const panel=add(body,'div','','panel')
 const url=add(body,'code',previewUrl(f))
 const msg=add(body,'output');msg.setAttribute('role','status')
 const actions=row()
 function changed(){dirtyProfile=true;msg.textContent='';url.textContent=previewUrl(f)}
 function field(title,key,kind='text',hint=''){
  const line=add(panel,'label',title)
  const input=add(line,Array.isArray(kind)?'select':'input')
  if(Array.isArray(kind)){kind.forEach(v=>add(input,'option',v));f[key]??=kind[0]}
  else input.type=kind
  if(kind==='checkbox')input.checked=!!f[key]
  else input.value=f[key]??''
  input.placeholder=hint
  input.oninput=()=>{if(kind!=='password')f[key]=kind==='checkbox'?input.checked:input.value;changed()}
  return input
 }
 if(pane==='General'){
  field('Name','name')
  if(!file){
   field('Host','host').readOnly=!!f.env
   field('Port','port','number').readOnly=!!f.env
  }
  field(file?'Database file':redis?'Database index':'Database','db',redis?'number':'text',redis?'0':'').readOnly=!!f.env
  if(!file){
   field(redis?'ACL user':'User','user').readOnly=!!f.env
   if(!f.env)field('Demo password','pw','password','Example only · never saved')
  }
  field('Production lock','prod','checkbox')
  add(panel,'small',f.env?'Change linked fields or override individual values in Edit mapping.':'Use sample values only. Try offline.test as host to simulate a timeout.')
 }else if(pane==='TLS / SSL'){
  field('TLS mode','tls',['Prefer','Require','Verify full','Disable'])
  field('CA certificate','ca','text','ca.pem')
  field('Client certificate','cert','text','client.pem')
  field('Client key path','keyFile','text','client.key')
  add(panel,'small','Example file names only. Files are never read or uploaded.')
 }else if(pane==='SSH tunnel'){
  field('Use SSH','ssh','checkbox')
  field('SSH host','bastion');f.sshPort??=22;field('SSH port','sshPort','number')
  field('SSH user','sshuser')
  const auth=field('Authentication','auth',['Private key','Password','SSH agent'])
  const path=field('Private key path','identity'),pw=field('Demo password','sshPassword','password')
  auth.onchange=()=>{path.parentNode.hidden=auth.value!=='Private key';pw.parentNode.hidden=auth.value!=='Password'}
  auth.onchange()
 }else{
  field('Timeout (s)','timeout','number')
  if(file)field('Open read-only','readOnly','checkbox')
  else{
   const option={PostgreSQL:['Schema','public'],MySQL:['Character set','utf8mb4'],MariaDB:['Character set','utf8mb4'],MongoDB:['Auth source','admin'],'SQL Server':['Instance','MSSQLSERVER'],Redis:['Key prefix','session:']}[f.type]
   if(option)field(option[0],'specific','text',option[1])
   add(panel,'h3','Visible databases')
   const choices=[...new Set([f.db,...(redis?['0','1','2','3']:['orders','analytics','archive'])].filter(Boolean))]
   f.visible??=choices
   for(const name of choices){
    const label=add(panel,'label',name)
    const box=add(label,'input');box.type='checkbox';box.checked=f.visible.includes(name)
    box.onchange=()=>{f.visible=choices.filter(x=>x===name?box.checked:f.visible.includes(x));changed()}
   }
  }
 }
 function valid(test){
  const port=n=>Number.isInteger(+n)&&n>0&&n<=65535
  const fail=!f.name.trim()?'Enter a connection name.':file&&!f.db.trim()?'Choose a database file.':!file&&(!f.host.trim()||!port(f.port))?'Check host and port.':redis&&f.db&&!/^\d+$/.test(f.db)?'Enter a non-negative Redis index.':!(f.timeout>0)?'Advanced · Enter a positive timeout.':!file&&!f.visible?.length&&f.visible?'Select at least one database.':f.ssh&&(!f.bastion||!f.sshuser||!port(f.sshPort)||f.auth==='Private key'&&!f.identity)?'SSH · Check host, port, user and authentication.':!!f.cert!==!!f.keyFile?'TLS · Supply both client certificate and key.':test&&f.host==='offline.test'?'Demo timeout. Change host to localhost and retry.':''
  msg.textContent=fail||'Demo configuration valid · No network request sent.'
  msg.style.color=fail?'#ffaba1':'#99d6bc'
  return !fail
 }
 function save(online){
  if(!valid(online))return
  dirtyProfile=false
  if(f.env){
   Object.assign(connection,structuredClone(draft),{settings:structuredClone(f),name:f.name,production:f.prod})
   removed=false;draft=null;editExisting=false;form=freshProfile()
   if(online)enterProfile(connection,true);else nav('C9')
  }else{
   const i=editing<0?profiles.length:editing
   profiles[i]={...structuredClone(f),online};editing=i;chosen=i
   if(online)enterProfile(profiles[i]);else open(i)
  }
 }
 btn(actions,'Test connection',()=>valid(true))
 btn(actions,'Cancel',()=>{if(discardProfile())nav(f.env?'C9':'C1')})
 btn(actions,'Save',()=>save(false))
 btn(actions,'Save & connect',()=>save(true),'primary')
}
