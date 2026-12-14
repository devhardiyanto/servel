// Siapkan salinan portabel untuk membuka galeri lewat file:// tanpa server.
import { mkdir, readFile, readdir, writeFile, copyFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { join } from 'node:path'

const root = fileURLToPath(new URL('./artboards/', import.meta.url))
const output = fileURLToPath(new URL('./dist/', import.meta.url))
const read = (name) => readFile(join(root, name), 'utf8')
const boards = {}
const styles = {}
for (const file of (await readdir(root)).sort()) {
  if (!file.endsWith('.html') || file === 'index.html') continue
  const source = await read(file)
  const markup = source.match(/<body>([\s\S]*?)<\/body>/i)?.[1]
  const sheets = [...source.matchAll(/href="([\w-]+\.css)"/g)].map((match) => match[1])
  if (!markup) throw new Error('Incomplete artboard: ' + file)
  for (const sheet of sheets) styles[sheet] ??= await read(sheet)
  boards[file.slice(0, -5)] = { markup, sheets }
}

await mkdir(join(output, 'review'), { recursive: true })
for (const name of ['catalog.js', 'search.js', 'demo.js', 'viewer.js']) {
  await copyFile(join(root, 'review', name), join(output, 'review', name))
}
const bundle =
  'window.offlineBoards = ' +
  JSON.stringify(boards) +
  ';\nwindow.offlineStyles = ' +
  JSON.stringify(styles) +
  ';\n'
await writeFile(join(output, 'review/screens.js'), bundle)
await copyFile(join(root, 'review/core.js'), join(output, 'review/core.js'))
await writeFile(
  join(output, 'index.html'),
  (await read('index.html')).replace('<!-- offline bundle -->', '<script src="review/screens.js"></script>'),
)
console.log(Object.keys(boards).length + ' artboards: ' + join(output, 'index.html'))
