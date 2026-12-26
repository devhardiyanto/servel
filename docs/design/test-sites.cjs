// Uji DOM galeri offline. Jalankan sesudah build-review.mjs --sites.
const path = require('node:path')
process.chdir(path.join(__dirname, 'dist/sites'))
async function run(scenario) {
const fs=require('fs'),{JSDOM}=require('jsdom')
const w=new JSDOM(fs.readFileSync('index.html','utf8'),{url:'https://example.org',runScripts:'outside-only'}).window,d=w.document
w.ResizeObserver=class{observe(){}}
w.structuredClone=structuredClone;w.TextEncoder=TextEncoder;w.Blob=Blob
w.HTMLElement.prototype.scrollTo=()=>{}
w.HTMLElement.prototype.scrollIntoView=()=>{}
w.eval([...d.scripts].map(s=>fs.readFileSync(s.getAttribute('src'),'utf8')).join('\n;\n')+'\n;window.routes=Object.keys(hints)')
const wait=()=>new Promise(r=>setTimeout(r,30))
async function click(t,root=d.querySelector('#sheet div').shadowRoot){
 const b=[...root.querySelectorAll('button')].find(b=>b.textContent.includes(t));if(!b)throw Error(t);b.click();await wait();console.log(w.location.hash)
}
const root=()=>d.querySelector('#sheet div').shadowRoot
const assert=require('node:assert/strict')
const change=(el,v)=>{el.value=v;el.dispatchEvent(new w.Event('input',{bubbles:true}))}
w.addEventListener('error', e => { console.error(e.message); process.exitCode=1 })
if(scenario==='config'){
await (async()=>{
w.confirm=()=>false
w.location.hash='KD-C6/demo';await wait()
await click('Duplicate')
const host=()=>root().querySelectorAll('input')[1]
change(host(),'offline.test')
await click('Test connection')
assert.match(root().querySelector('output').textContent,/timeout/)
await click('Cancel')
assert.equal(host().value,'offline.test')
change(host(),'localhost')
await click('Advanced')
root().querySelector('input[type=checkbox]').click()
await click('TLS / SSL');await click('SSH tunnel');await click('General')
await click('Save')
assert.match(root().querySelector('main').textContent,/Orders copy/)
w.location.hash='KD-C8/demo';await wait()
await click('Review configuration')
assert.ok(host().readOnly)
await click('Advanced');await click('General');await click('Save')
assert.equal(w.location.hash,'#KD-C9/demo')
console.log('PASS')
})()
}
if(scenario==='grid'){
const one=s=>root().querySelector(s),all=s=>[...root().querySelectorAll(s)]
const count=()=>all('.sheet tr').length-1
await (async()=>{
 w.location.hash='KD-D1/demo';await wait()
 await click('Filter builder')
 assert.equal(all('datalist option').length,3)
 change(one('[list]'),'paid')
 await click('+ Condition')
 all('[aria-label=Column]')[1].value='amount'
 all('[aria-label=Operator]')[1].value='>='
 all('[list]')[1].value='200'
 await click('Apply filter');assert.equal(count(),6)
 one('[aria-label="Combine conditions"]').value='OR'
 await click('Apply filter');assert.equal(count(),14)
 await click('Raw SQL')
 change(one('input.grow'),"status = 'pending' AND amount > 200")
 await click('Apply SQL');assert.equal(count(),3)
 await click('Export');assert.equal(one('pre').textContent.split('\n').length,4)
 await click('Data');await click('Reset filters')
 const cell=()=>all('.sheet td')[3]
 async function stage(){
  cell().click();change(one('input.grow'),'888');await click('Stage change')
  assert.match(one('.review pre').textContent,/amount = 888 WHERE id = 4100/)
 }
 await stage();await click('Rollback');assert.equal(cell().textContent,'125')
 await stage();await click('Commit to demo');assert.equal(cell().textContent,'888')
 await click('Columns');await click('Auto-fit')
 one('input[type=number]').value=230;await click('Set width')
 assert.equal(one('th').style.width,'230px')
 one('input[placeholder^="Go to"]').value='amount';await click('Go')
 assert.equal(root().activeElement.textContent,'amount')
 console.log('PASS')
})()
}
if(scenario==='explorer'){
await (async()=>{
 w.location.hash='KD-O2/demo';await wait()
 await click('Inspect relationships');await click('Inspect customers')
 assert.match(root().querySelector('.inspect').textContent,/Akira/)
 await click('Indexes');assert.match(root().querySelector('.inspect').textContent,/Unique · name/)
 await click('Hide inspector');assert.ok(!root().querySelector('.inspect'))
 await click('Show inspector')
 w.location.hash='KD-O3/demo';await wait()
 const s=root().querySelector('input');s.value='amount';s.dispatchEvent(new w.Event('input'))
 await click('↳ amount')
 assert.match(root().querySelector('.inspect').textContent,/125/)
 root().querySelector('details button').dispatchEvent(new w.MouseEvent('contextmenu',{bubbles:true}))
 await click('New query on orders')
 assert.match(root().querySelector('textarea').value,/FROM orders/)
 console.log('PASS')
})()
}
if(scenario==='tools'){
const jump=async k=>{w.location.hash='KD-'+k+'/demo';await wait()}
const one=s=>root().querySelector('main '+s)
const pick=(title,n)=>{const a=root().querySelector('[aria-label="'+title+'"]');a.selectedIndex=n;a.dispatchEvent(new w.Event('change',{bubbles:true}))}
await (async()=>{
await jump('Q1');await click('Run sample');await click('History & snippets');assert.match(one('div').textContent,/SELECT/)
await click('Explain');assert.match(one('pre').textContent,/scan/)
await jump('D4');pick('Format',1);assert.equal(JSON.parse(one('pre').textContent).length,16)
pick('Format',3);assert.match(one('pre').textContent,/INSERT INTO/)
await jump('S3');await click('Preview transfer');pick('Source',1);one('input[type=checkbox]').click();await click('Append to demo');assert.match(one('p').textContent,/5 saved/)
await jump('R1');await click('order:4101');await click('Save TTL');pick('Redis tab',1);change(one('input'),'PING');await click('Run');assert.equal(one('pre').textContent,'PONG')
await jump('R2');change(one('textarea'),'{');await click('Save document');assert.match(one('output').textContent,/valid JSON/);await click('Create collection');await click('New document');await click('Save document');assert.match(one('output').textContent,/saved/)
console.log('PASS')
})()
}
if(scenario==='coverage'){
 for(const route of w.routes){
  w.location.hash=route+'/demo';await wait()
  assert.equal(d.getElementById('id').textContent,route)
  assert.equal(d.getElementById('demo').getAttribute('aria-pressed'),'true')
  assert.ok(root().textContent.length>0)
 }
 console.log('PASS routes',w.routes.length)
}
if(scenario==='review'){
 const jump=async k=>{w.location.hash='KD-'+k+'/demo';await wait()}
 const q=s=>root().querySelector(s)
 function choose(title,n){const el=q('[aria-label="'+title+'"]');el.selectedIndex=n;el.dispatchEvent(new w.Event('change',{bubbles:true}))}
 await jump('D4')
 const dialog=q('a[href="KD-D4-columns.html"]')
 assert.ok(dialog)
 const preview=new JSDOM(fs.readFileSync(dialog.getAttribute('href'),'utf8'),{runScripts:'outside-only'})
 const doc=preview.window.document
 for(const link of doc.querySelectorAll('link[rel=stylesheet]')) assert.ok(fs.existsSync(link.getAttribute('href')))
 preview.window.eval(doc.scripts[0].textContent)
 const byId=id=>doc.getElementById(id)
 const selectMode=n=>byId('cols').children[n].click()
 byId('save').click()
 assert.doesNotMatch(byId('msg').textContent,/customer_id/)
 selectMode(1)
 byId('save').click()
 assert.match(byId('msg').textContent,/customer_id/)
 selectMode(2)
 assert.equal(doc.querySelectorAll('#list input:checked').length,5)
 doc.querySelectorAll('#list input:checked').forEach(input=>input.click())
 assert.ok(byId('copy').disabled && byId('save').disabled)
 byId('list').children[2].click()
 byId('copy').click()
 assert.match(byId('msg').textContent,/200 rows · customer_id$/)
 byId('save').click()
 assert.match(byId('msg').textContent,/311 rows · customer_id$/)
 byId('fmt').children[3].click()
 assert.ok(byId('copy').disabled)
 preview.window.close()
 let file
 w.URL.createObjectURL=b=>{file=b;return 'blob:sample'}
 w.URL.revokeObjectURL=()=>{}
 w.HTMLAnchorElement.prototype.click=()=>{}
 choose('Format',4);await click('Download XLSX')
 const bytes=Buffer.from(await file.arrayBuffer())
 assert.equal(bytes.readUInt32LE(0),0x04034b50)
 assert.ok(bytes.includes('xl/worksheets/sheet1.xml'))
 await jump('S3')
 assert.ok(q('main button').disabled)
 q('main input').click();await click('Apply schema')
 assert.match(q('main p').textContent,/0 missing/)
 await jump('R1');choose('Redis tab',2);change(q('main input'),'sample');await click('Publish locally')
 assert.match(q('main pre').textContent,/sample/)
 choose('Redis tab',3);assert.match(q('main pre').textContent,/HGETALL/)
 await jump('R2')
 change(q('nav input'),'{"event":"paid"}')
 assert.equal(q('main output').textContent,'')
 choose('Projection',3);await click('Index selected field')
 assert.match(q('main small').textContent,/amount/)
 w.confirm=()=>true;await click('Drop amount index')
 change(q('nav input'),'{"$where":"test"}')
 assert.match(q('main output').textContent,/disabled/)
 await jump('C1');await click('Cache');await click('Connect',root().querySelector('main'))
 assert.match(q('nav').textContent,/Writes locked/)
 await click('order:4101');assert.ok([...root().querySelectorAll('button')].find(b=>b.textContent==='Save TTL (s)').disabled)
 console.log('PASS review')
}
w.close()
}
;(async()=>{for(const key of ['config','explorer','grid','tools','review','coverage'])await run(key)})().catch(err=>{console.error(err);process.exitCode=1})
