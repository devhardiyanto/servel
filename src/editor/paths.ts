// Helper path untuk Kova Editor. Path selalu absolut dengan pemisah folder
// root (`\` di Windows, `/` di Unix). Windows tidak membedakan huruf besar
// kecil, jadi perbandingan memakai huruf kecil bila pemisahnya `\`.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export function sepOf(path: string): '\\' | '/' {
  return path.includes('\\') ? '\\' : '/'
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path
}

export function dirName(path: string): string {
  const i = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  if (i <= 0) return path.slice(0, i + 1)
  // `C:\a` → `C:\`, bukan `C:`
  if (/^[A-Za-z]:$/.test(path.slice(0, i))) return path.slice(0, i + 1)
  return path.slice(0, i)
}

export function joinPath(dir: string, name: string): string {
  const sep = sepOf(dir)
  return dir.endsWith(sep) ? dir + name : dir + sep + name
}

function norm(p: string): string {
  return sepOf(p) === '\\' ? p.toLowerCase() : p
}

export function samePath(a: string, b: string): boolean {
  return norm(a) === norm(b)
}

/** `p` sama dengan `dir` atau berada di dalamnya. */
export function isInside(p: string, dir: string): boolean {
  const a = norm(p)
  const d = norm(dir)
  if (a === d) return true
  const sep = sepOf(dir)
  return a.startsWith(d.endsWith(sep) ? d : d + sep)
}

/** Ganti awalan `from` dengan `to` (rename folder memindahkan isinya). */
export function movedPath(p: string, from: string, to: string): string | null {
  if (!isInside(p, from)) return null
  return to + p.slice(from.length)
}

/** Path relatif dengan `/`, atau path asli bila di luar root. */
export function relPath(p: string, root: string): string {
  if (!isInside(p, root)) return p
  return p.slice(root.length).replace(/^[\\/]+/, '').replace(/\\/g, '/')
}

/** Nama untuk file atau folder baru: `a/b` dibuat bertingkat seperti VS Code. */
export function splitNewName(name: string): string[] {
  return name.split(/[\\/]/).map((s) => s.trim()).filter(Boolean)
}
