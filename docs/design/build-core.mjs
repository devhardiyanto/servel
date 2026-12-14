// Ekspor tampilan awal yang sama dengan simulasi agar artboard bisa dibuka sendiri.
import { readFile, writeFile } from 'node:fs/promises'
import { runInNewContext } from 'node:vm'

const root = new URL('./artboards/', import.meta.url)
const script = await readFile(new URL('review/core.js', root), 'utf8')
const core = runInNewContext(script + '\ncoreUX')
for (const [index, id] of core.ids.entries()) {
  const title = core.catalog[index][0].replaceAll('&', '&amp;')
  const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${id} · ${title}</title>
<link rel="stylesheet" href="kova.css">
<link rel="stylesheet" href="core.css">
</head>
<body>
${core.snapshot(index+1)}
</body>
</html>
`
  await writeFile(new URL(id + '.html', root), html)
}
