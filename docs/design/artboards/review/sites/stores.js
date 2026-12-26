const storeCache=new WeakMap()
function storeDemo({main,nav,put,button,docMode,locked}){
 if(!storeCache.has(samples))storeCache.set(samples,{events:samples.orders.map(r=>({_id:'evt_'+r.id,event:r.status,amount:r.amount})),collections:['events'],indexes:{events:['_id']},db:{},messages:[],logs:[]})
 const state=storeCache.get(samples)
 const select=(items,label)=>{const n=put(nav,'select');items.forEach(x=>put(n,'option',x));n.setAttribute('aria-label',label);return n}
 const status=put(main,'output');status.setAttribute('role','status')
 const view=put(main,'div')
 const json=x=>JSON.stringify(x,null,2)
 function write(parent,label,cb){const b=button(parent,label,cb);b.disabled=locked;return b}
 if(!docMode){
  const db=select(Array.from({length:16},(_,i)=>'db'+i),'Database')
  const tab=select(['Keys','Command line','Pub/Sub','Slow log'],'Redis tab')
  const search=put(nav,'input');search.placeholder='Filter keys'
  const channel=put(nav,'input');channel.placeholder='Channel';channel.value='events'
  let subscribed=true
  function render(){
   channel.hidden=tab.selectedIndex!==2;search.hidden=tab.selectedIndex!==0

   status.textContent='';view.replaceChildren()
   const keys=state.db[db.value]??=samples.orders.slice(0,db.selectedIndex?3:8).map((r,i)=>({key:(i%2?'order':'session')+':'+r.id,ttl:r.amount,value:r}))
   if(tab.selectedIndex===3){
    put(view,'h3','Slow log · illustrative timings')
    const seconds=put(view,'input');seconds.type='number';seconds.min=0;seconds.value=10
    put(view,'small',' Minimum duration (ms)')
    const log=put(view,'pre')
    seconds.oninput=()=>{log.textContent=[{ms:13.4,cmd:'HGETALL order:4101'},...state.logs].filter(x=>x.ms>=Number(seconds.value)).map(x=>x.ms+' ms    '+x.cmd).join('\n')||'No matching commands'}
    seconds.oninput();return
   }
   if(tab.selectedIndex){
    const input=put(view,'input'),out=put(view,'pre')
    if(tab.selectedIndex===2){
     input.placeholder='Message'
     const refresh=()=>out.textContent=subscribed?state.messages.filter(m=>m.channel===channel.value).map(m=>m.text).join('\n')||'Listening…':'Unsubscribed'
     channel.oninput=refresh;refresh()
     button(view,subscribed?'Unsubscribe':'Subscribe',()=>{subscribed=!subscribed;render()})
     write(view,'Publish locally',()=>{
      if(!input.value.trim()||!channel.value.trim())return
      if(subscribed)state.messages.push({channel:channel.value,text:input.value})
      input.value='';refresh()
     })
    }else{
     input.placeholder='PING, DBSIZE, TTL key'
     put(view,'p','PING · DBSIZE · KEYS * · HGETALL key · TTL key · EXPIRE key seconds')
     function run(){
      const [cmd,key,arg]=input.value.trim().split(/\s+/)
      const row=keys.find(k=>k.key===key)
      const command=cmd.toUpperCase()
      let result='Unsupported demo command'
      if(command==='PING')result='PONG'
      if(command==='DBSIZE')result=keys.length
      if(command==='TTL')result=row?.ttl??-2
      if(command==='KEYS'&&key==='*')result=keys.map(x=>x.key).join('\n')
      if(command==='HGETALL')result=row?json(row.value):'Key not found'
      if(command==='EXPIRE'){
       if(locked)result='Read-only connection'
       else if(!row||!Number.isSafeInteger(+arg)||+arg<=0)result='Check key and seconds'
       else{row.ttl=+arg;result=1}
      }
      state.logs.unshift({ms:command==='KEYS'?12:1,cmd:command})
      out.textContent=String(result)
     }
     button(view,'Run',run);input.onkeydown=e=>{if(e.key==='Enter')run()}
    }
    return
   }
   const groups=put(view,'div'),details=put(view,'div')
   for(const prefix of ['order','session']){
    const matches=keys.filter(x=>x.key.startsWith(prefix+':')&&x.key.includes(search.value))
    if(!matches.length)continue
    const group=put(groups,'details');group.open=true;put(group,'summary',prefix+' · '+matches.length)
    matches.forEach(k=>button(group,k.key,()=>{
     details.replaceChildren();put(details,'pre',json(k))
     const ttl=put(details,'input');ttl.type='number';ttl.value=k.ttl
     write(details,'Save TTL (s)',()=>{
      if(!Number.isSafeInteger(+ttl.value)||+ttl.value<1){status.textContent='Enter whole seconds above zero.';return}
      k.ttl=+ttl.value;details.querySelector('pre').textContent=json(k);status.textContent='Demo TTL updated.'
     })
    }))
   }
   if(!groups.childElementCount)put(groups,'p','No matching keys')
  }
  db.onchange=tab.onchange=search.oninput=render;render();return
 }
 const collection=select(state.collections,'Collection')
 const filter=put(nav,'input');filter.placeholder='Event or text'
 const projection=select(['All fields','_id','event','amount'],'Projection')
 const sort=select(['Amount ↑','Amount ↓'],'Sort')
 function render(){
  view.replaceChildren();status.textContent=''
  const key=collection.value
  const text=filter.value.trim()
  let match=d=>json(d).toLowerCase().includes(text.toLowerCase())
  if(text.startsWith('{')){
   try{
    const query=JSON.parse(text)
    if(!Object.entries(query).every(([k,v])=>['_id','event','amount'].includes(k)&&['number','string'].includes(typeof v)))throw Error()
    match=d=>Object.entries(query).every(([k,v])=>d[k]===v)
   }catch{status.textContent='Use equality only, e.g. {"event":"paid"}. Operators are disabled.';return}
  }
  const list=state[key].filter(match).sort((a,b)=>(a.amount-b.amount)*(sort.selectedIndex?-1:1))
  const tools=put(view,'nav')
  put(tools,'small','Indexes · '+state.indexes[key].join(', '))
  write(tools,'Index selected field',()=>{if(projection.selectedIndex&&!state.indexes[key].includes(projection.value))state.indexes[key].push(projection.value);render()})
  const field=projection.value
  if(field!=='_id'&&state.indexes[key].includes(field)){
   write(tools,'Drop '+field+' index',()=>{if(confirm('Drop this sample index?')){state.indexes[key]=state.indexes[key].filter(x=>x!==field);render()}})
  }
  if(key!=='events')write(tools,'Drop collection',()=>{
   if(!confirm('Remove '+key+' and its demo documents?'))return
   state.collections.splice(state.collections.indexOf(key),1);delete state[key];delete state.indexes[key]
   collection.remove(collection.selectedIndex);collection.value='events';render()
  })
  write(tools,'Create collection',()=>{
   let i=1;while(state.collections.includes('events_'+i))i++;const n='events_'+i
   state.collections.push(n);state[n]=[];state.indexes[n]=['_id'];put(collection,'option',n);collection.value=n;filter.value='';render()
  })
  put(view,'small','Filter by text or equality JSON · '+list.length+' matching documents')
  const rows=put(view,'div'),detail=put(view,'div')
  function edit(d){
   detail.replaceChildren()
   const area=put(detail,'textarea');area.rows=7;area.value=json(d);area.readOnly=locked
   write(detail,'Save document',()=>{
    try{
     const x=JSON.parse(area.value)
     if(x._id!==d._id||typeof x.event!=='string'||!x.event.trim()||!Number.isFinite(x.amount))throw Error()
     const i=state[key].indexOf(d)
     if(i<0)state[key].push(x);else state[key][i]=x
     render();status.textContent='Document saved in this demo.'
    }catch{status.textContent='Keep _id unchanged. Supply valid JSON with event text and numeric amount.'}
   })
  }
  write(tools,'New document',()=>edit({_id:'new_'+state[key].length,event:'pending',amount:0}))
  for(const d of list)button(rows,projection.selectedIndex?String(d[projection.value]):d._id+' · '+d.event,()=>edit(d))
  if(list.length)edit(list[0]);else put(rows,'p','No matching documents')
 }
 collection.onchange=projection.onchange=sort.onchange=filter.oninput=render;render()
}
