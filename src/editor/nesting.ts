// File nesting di Explorer (KE1 K1): lockfile di bawah manifest-nya dan
// `.env.*` di bawah `.env`, seperti VS Code. Hanya berlaku bila induknya ada
// di folder yang sama; selain itu file tampil biasa.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export interface NestEntry { name: string; path: string; dir: boolean }
export interface Nested<T extends NestEntry> { e: T; nested: T[] }

/** Induk (huruf kecil) → nama anak (huruf kecil). */
const RULES: Record<string, string[]> = {
  'composer.json': ['composer.lock'],
  'package.json': ['package-lock.json', 'npm-shrinkwrap.json', 'yarn.lock', 'pnpm-lock.yaml', 'bun.lock', 'bun.lockb'],
  'cargo.toml': ['cargo.lock'],
  'go.mod': ['go.sum'],
  'gemfile': ['gemfile.lock'],
}

/** Nama induk untuk file `name`, bila ada aturan yang cocok. */
export function nestParent(name: string): string | null {
  const n = name.toLowerCase()
  if (n.startsWith('.env.')) return '.env'
  for (const [parent, kids] of Object.entries(RULES)) if (kids.includes(n)) return parent
  return null
}

/** Susun isi satu folder: anak nesting pindah ke `nested` milik induknya. */
export function nestEntries<T extends NestEntry>(entries: T[]): Nested<T>[] {
  const files = new Map<string, T>()
  for (const e of entries) if (!e.dir) files.set(e.name.toLowerCase(), e)
  const kids = new Map<string, T[]>()
  const moved = new Set<T>()
  for (const e of entries) {
    if (e.dir) continue
    const p = nestParent(e.name)
    if (!p || !files.has(p) || p === e.name.toLowerCase()) continue
    const list = kids.get(p) ?? []
    list.push(e)
    kids.set(p, list)
    moved.add(e)
  }
  return entries.filter((e) => !moved.has(e)).map((e) => ({ e, nested: e.dir ? [] : kids.get(e.name.toLowerCase()) ?? [] }))
}
