// Status git untuk Explorer (KE1 K1). Rust (`editor_git_status`) menjalankan
// `git status --porcelain=v1 -z --ignored` per folder; di sini path-nya
// dicari cepat, termasuk file di dalam folder yang belum dilacak atau
// diabaikan (git meringkasnya sebagai satu folder).
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export type GitLetter = 'M' | 'U' | 'A' | 'D' | 'R' | 'C' | 'I'
export interface GitFile { path: string; status: GitLetter; dir: boolean }
export interface GitFolder {
  folder: string
  /** `no-git`: git tidak ada di PATH; `not-repo`: folder bukan repo git. */
  state: 'ok' | 'no-git' | 'not-repo' | 'error'
  message: string
  files: GitFile[]
}

export const GIT_LABEL: Record<GitLetter, string> = {
  M: 'Modified', U: 'Untracked', A: 'Added', D: 'Deleted', R: 'Renamed', C: 'Conflict', I: 'Ignored',
}

function key(p: string): string {
  const s = p.replace(/[\\/]+$/, '')
  return s.includes('\\') ? s.toLowerCase() : s
}
function parent(p: string): string {
  const i = Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\'))
  return i > 0 ? p.slice(0, i) : ''
}

export interface GitLookup {
  /** Huruf status file atau folder, termasuk yang diwarisi dari folder induk (U, I). */
  status(path: string): GitLetter | null
  ignored(path: string): boolean
}

export function gitLookup(folders: GitFolder[]): GitLookup {
  const files = new Map<string, GitLetter>()
  const dirs = new Map<string, GitLetter>()
  const roots = folders.map((f) => key(f.folder))
  for (const f of folders) {
    for (const g of f.files) {
      // Entri pertama menang (git bisa melaporkan path yang sama dua kali).
      const k = key(g.path)
      if (!files.has(k)) files.set(k, g.status)
      if (g.dir && (g.status === 'U' || g.status === 'I') && !dirs.has(k)) dirs.set(k, g.status)
    }
  }
  function status(path: string): GitLetter | null {
    const k = key(path)
    const own = files.get(k)
    if (own) return own
    for (let p = parent(k); p && !roots.includes(p); p = parent(p)) {
      const d = dirs.get(p)
      if (d) return d
    }
    return null
  }
  return { status, ignored: (p) => status(p) === 'I' }
}

/** Kalimat untuk folder tanpa status git (K8), atau null bila status jalan. */
export function gitNote(f: GitFolder, name: string): string | null {
  if (f.state === 'no-git') return 'Git was not found, so file status letters are off. Install Git, then reopen this window.'
  if (f.state === 'not-repo') return `${name} is not a git repository. Status letters show once it is one.`
  if (f.state === 'error') return `Couldn't read git status: ${f.message || 'git failed'}.`
  return null
}
