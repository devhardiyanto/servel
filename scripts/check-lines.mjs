// Batas fisik per file. Mode ketat juga menghitung utang sebelum migrasi selesai.
import { execFileSync } from 'node:child_process'
import { lstatSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export const limit = 400
const root = fileURLToPath(new URL('../', import.meta.url))
const extensions = /\.(?:vue|[cm]?[jt]sx?|rs|css|scss|sass|less|html?|php|ps1|psm1|sh|bash|zsh|cmd|bat|nsh|nsi|py|ya?ml|sql|go|swift|kt|java|c|cpp|h|hpp)$/i

export function isCode(path) {
  return extensions.test(path) || /^assets\/cli\/bin\/[^/.]+$/.test(path)
}

export function countLines(text) {
  if (!text) return 0
  const breaks = text.match(/\r\n?|\n/g)?.length ?? 0
  return breaks + (/[\r\n]$/.test(text) ? 0 : 1)
}

export function exceedsBudget(lines, previous = 0) {
  return lines > Math.max(limit, previous)
}

function git(...args) {
  return execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 })
}

function paths(...args) {
  return git(...args).split('\0').filter(isCode)
}

function check(args) {
  const relative = args[0] === '--base' && args.length === 2
  const report = args[0] === '--report' && args.length === 1
  if (!relative && !report && args.length) throw Error('Usage: check-lines.mjs [--report | --base <commit>]')
  const base = relative && git('rev-parse', '--verify', '--end-of-options', args[1] + '^{commit}').trim()
  const previous = new Set(base ? paths('ls-tree', '-rz', '--name-only', base) : [])
  const deleted = new Set(paths('ls-files', '-z', '--deleted'))
  const files = paths('ls-files', '-z', '--cached', '--others', '--exclude-standard')
    .filter(path => !deleted.has(path))
  const over = files.map(path => {
    const file = resolve(root, path)
    if (!lstatSync(file).isFile()) throw Error('Expected regular source file: ' + path)
    return { path, lines: countLines(readFileSync(file, 'utf8')) }
  })
    .filter(file => file.lines > limit)
    .sort((a, b) => b.lines - a.lines || a.path.localeCompare(b.path))
  let failures = 0
  for (const { path, lines } of over) {
    const old = previous.has(path) ? countLines(git('show', base + ':' + path)) : 0
    if (!report && !exceedsBudget(lines, old)) continue
    console.log(lines + '\t' + path + (base ? ' (limit ' + Math.max(limit, old) + ')' : ''))
    failures++
  }
  console.log(files.length + ' source files, ' + over.length + ' over ' + limit + ' lines.')
  if (!report && failures) process.exitCode = 1
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  check(process.argv.slice(2))
}
