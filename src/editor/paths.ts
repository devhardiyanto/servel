// Path absolut dengan pemisah root; bila pemisahnya `\` perbandingan memakai huruf kecil.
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

/** Kunci file: huruf besar diabaikan hanya untuk path Windows. */
export function pathKey(p: string): string {
  return sepOf(p) === '\\' ? p.toLowerCase() : p
}

export function samePath(a: string, b: string): boolean {
  return pathKey(a) === pathKey(b)
}

/** `p` sama dengan `dir` atau berada di dalamnya. */
export function isInside(p: string, dir: string): boolean {
  const a = pathKey(p)
  const d = pathKey(dir)
  if (a === d) return true
  const sep = sepOf(dir)
  return a.startsWith(d.endsWith(sep) ? d : d + sep)
}

/** Folder workspace terdalam yang memuat `p` (workspace bisa memuat folder induk dan anaknya). */
export function rootFor(roots: string[], p: string): string | null {
  let best: string | null = null
  for (const r of roots) if (isInside(p, r) && (best === null || r.length > best.length)) best = r
  return best
}

/**
 * Keterangan di samping nama tab: nama folder di workspace, ditambah folder
 * induk bila masih ada tab lain bernama sama. Urutannya sama dengan `paths`.
 */
export function tabHints(paths: string[], roots: string[]): string[] {
  const infos = paths.map((p) => {
    const root = rootFor(roots, p)
    const rel = root === null ? p : relPath(p, root)
    return { name: baseName(p), folder: root === null ? '' : baseName(root), dirs: rel.split(/[\\/]/).filter(Boolean).slice(0, -1) }
  })
  return infos.map((it, i) => {
    const same = infos.filter((x, j) => j !== i && x.name === it.name && x.folder === it.folder)
    const out = roots.length > 1 && it.folder ? [it.folder] : []
    if (same.length) {
      let k = 1
      const tail = (d: string[]) => d.slice(-k).join('/')
      while (k < it.dirs.length && same.some((x) => tail(x.dirs) === tail(it.dirs))) k++
      out.push(tail(it.dirs) || './')
    }
    return out.join(' · ')
  })
}

/** Letak file dari path tampilan: `acme-api/app/Http/A.php` di workspace menjadi `acme-api · app/Http`. */
export function placeOf(rel: string, multi: boolean): string {
  const dirs = rel.split('/').slice(0, -1)
  if (!multi || dirs.length < 2) return dirs.join('/')
  return `${dirs[0]} · ${dirs.slice(1).join('/')}`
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
