// Path:baris di baris log (Laravel, PHP, Vite, Go, Node) untuk dibuka di
// Kova Editor (MVP 4). Tanpa import supaya bisa diuji dengan `node --test`.

export interface LogLink { path: string; line: number; absolute: boolean }

// Absolut: `C:\dev\app\User.php:12`, `C:/dev/x.ts:3:5`, `/home/dev/x.go:7`,
// atau gaya PHP `in C:\dev\x.php on line 12`.
const ABS = /(?<![\w.@-])((?:[A-Za-z]:[\\/]|\/)[^\s:'"()<>|,]+\.[A-Za-z0-9]{1,8})(?::(\d+)(?::\d+)?|\s+on\s+line\s+(\d+)|\((\d+)\))/
// Relatif: `src/App.vue:12:5`, `app/Models/User.php:40`.
const REL = /(?:^|[\s(])((?:[\w.@-]+[\\/])+[\w.@-]+\.[A-Za-z0-9]{1,8}):(\d+)(?::\d+)?/

export function findLogLink(text: string): LogLink | null {
  const a = ABS.exec(text)
  if (a) {
    const line = Number(a[2] ?? a[3] ?? a[4])
    if (line > 0) return { path: a[1], line, absolute: true }
  }
  const r = REL.exec(text)
  if (r && !r[1].startsWith('http')) {
    const line = Number(r[2])
    if (line > 0) return { path: r[1], line, absolute: false }
  }
  return null
}

/** Folder project yang memuat path absolut (huruf besar/kecil diabaikan di Windows). */
export function projectFor(path: string, folders: string[]): string | null {
  const win = /^[A-Za-z]:/.test(path)
  const norm = (p: string) => {
    const s = p.replace(/[\\/]+/g, '/').replace(/\/$/, '')
    return win ? s.toLowerCase() : s
  }
  const p = norm(path)
  let best: string | null = null
  for (const f of folders) {
    const n = norm(f)
    if (n && (p === n || p.startsWith(n + '/')) && (!best || f.length > best.length)) best = f
  }
  return best
}
