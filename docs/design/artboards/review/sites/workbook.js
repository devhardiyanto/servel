// Small, single-sheet OOXML export for the offline sample. Store strings as text, never formulas.
function workbook(columns,rows){
 const encode=s=>new TextEncoder().encode(s)
 const xml=s=>String(s).replace(/[\x00-\x08\x0b\x0c\x0e-\x1f]/g,'').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;')
 const sheet=[columns,...rows].map((row,i)=>{
  const cells=row.map((v,j)=>{
   const addr=String.fromCharCode(65+j)+(i+1)
   return typeof v==='number'?'<c r="'+addr+'"><v>'+v+'</v></c>':'<c r="'+addr+'" t="inlineStr"><is><t xml:space="preserve">'+xml(v)+'</t></is></c>'
  })
  return '<row r="'+(i+1)+'">'+cells.join('')+'</row>'
 }).join('')
 const ns='http://schemas.openxmlformats.org/'
 const rel=ns+'officeDocument/2006/relationships'
 const ss=ns+'spreadsheetml/2006/main'
 const link=(type,path)=>'<Relationships xmlns="'+ns+'package/2006/relationships"><Relationship Id="rId1" Type="'+rel+'/'+type+'" Target="'+path+'"/></Relationships>'
 const files={
  '[Content_Types].xml':'<Types xmlns="'+ns+'package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>',
  '_rels/.rels':link('officeDocument','xl/workbook.xml'),
  'xl/workbook.xml':'<workbook xmlns="'+ss+'" xmlns:r="'+rel+'"><sheets><sheet name="Results" sheetId="1" r:id="rId1"/></sheets></workbook>',
  'xl/_rels/workbook.xml.rels':link('worksheet','worksheets/sheet1.xml'),
  'xl/worksheets/sheet1.xml':'<worksheet xmlns="'+ss+'"><sheetData>'+sheet+'</sheetData></worksheet>'
 }
 // ZIP STORE records, little endian. Only the five fixed paths above enter the archive.
 const parts=[],directory=[]
 const u16=n=>[n&255,n>>>8&255],u32=n=>[...u16(n),...u16(n>>>16)]
 let size=0
 for(const [path,body] of Object.entries(files)){
  const name=encode(path),bytes=encode(body)
  let crc=-1
  for(const b of bytes){crc^=b;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0)}
  const meta=[20,0,0,0,0,0,0,0,33,0,...u32(~crc),...u32(bytes.length),...u32(bytes.length),...u16(name.length),0,0]
  const header=new Uint8Array([80,75,3,4,...meta,...name])
  directory.push(80,75,1,2,20,0,...meta,...Array(10).fill(0),...u32(size),...name)
  parts.push(header,bytes);size+=header.length+bytes.length
 }
 const n=Object.keys(files).length
 parts.push(new Uint8Array([...directory,80,75,5,6,0,0,0,0,...u16(n),...u16(n),...u32(directory.length),...u32(size),0,0]))
 return new Blob(parts,{type:'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'})
}
