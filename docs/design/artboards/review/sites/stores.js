const storeCache=new WeakMap()
function storeDemo({main,nav,put,button,docMode,locked}){
 if(!storeCache.has(samples))storeCache.set(samples,{events:samples.orders.map(r=>({_id:'evt_'+r.id,event:r.status,amount:r.amount})),collections:['events'],indexes:{events:['_id']},db:{},messages:[]})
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
  function render(){
   status.textContent='';view.replaceChildren()
   const keys=state.db[db.value]??=samples.orders.slice(0,db.selectedIndex?3:8).map((r,i)=>({key:(i%2?'order':'session')+':'+r.id,ttl:r.amount,value:r}))
   if(tab.selectedIndex===3)return put(view,'pre','Sample slow log\n#42   13.4 ms   HGETALL order:4101')
   if(tab.selectedIndex){
    const input=put(view,'input'),out=put(view,'pre')
    if(tab.selectedIndex===2){
     input.placeholder='Message for demo channel'
     out.textContent=state.messages.join('\n')
     write(view,'Publish locally',()=>{if(input.value.trim())state.messages.push(input.value);render()})
    }else{
     input.placeholder='PING, DBSIZE, TTL key'
     button(view,'Run',()=>{
      const [cmd,key]=input.value.trim().split(/\s+/)
      out.textContent=String(({PING:'PONG',DBSIZE:keys.length,TTL:keys.find(k=>k.key===key)?.ttl??-2})[cmd.toUpperCase()]??'Unsupported demo command')
     })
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
  const list=state[key].filter(d=>json(d).toLowerCase().includes(filter.value.toLowerCase())).sort((a,b)=>(a.amount-b.amount)*(sort.selectedIndex?-1:1))
  const tools=put(view,'nav')
  put(tools,'small','Indexes · '+state.indexes[key].join(', '))
  write(tools,'Index selected field',()=>{if(projection.selectedIndex&&!state.indexes[key].includes(projection.value))state.indexes[key].push(projection.value);render()})
  write(tools,'Create collection',()=>{
   const n='events_'+state.collections.length
   state.collections.push(n);state[n]=[];state.indexes[n]=['_id'];put(collection,'option',n);collection.value=n;filter.value='';render()
  })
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
