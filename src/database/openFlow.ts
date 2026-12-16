// Buka koneksi SQL langsung ke daftar tabel (OT-02): database bawaan, lalu
// schema bawaan bila ada, sampai grup Tables. Pemanggil menyediakan pemuat
// node pohon, jadi modul ini tidak bergantung pada store.
import type { TreeNode } from './api'

const TABLES = /^tables?$/i
const SCHEMAS = ['public', 'dbo', 'main']

/**
 * Langkah berikut dari daftar anak. Kedalaman 0 hanya memilih database:
 * `preferred` (database di koneksi), atau satu-satunya database. Di bawahnya:
 * grup Tables, lalu schema bawaan atau satu-satunya schema.
 */
export function defaultStep(items: TreeNode[], depth: number, preferred: string | null): TreeNode | null {
  if (depth === 0) {
    const dbs = items.filter((n) => n.kind === 'database')
    return dbs.find((n) => n.name === preferred) ?? (dbs.length === 1 ? dbs[0] : null)
  }
  const group = items.find((n) => n.kind === 'group' && TABLES.test(n.name))
  if (group) return group
  const schemas = items.filter((n) => n.kind === 'schema')
  return SCHEMAS.map((name) => schemas.find((n) => n.name === name)).find(Boolean) ?? (schemas.length === 1 ? schemas[0] : null)
}

export interface DefaultView {
  /** Path node yang dibuka di pohon, dari atas. */
  expand: string[][]
  /** Database atau schema terdalam: ringkasannya dibuka di tab. */
  overview: TreeNode | null
}

/** Telusuri pohon sampai grup Tables. Berhenti bila pilihan tidak jelas atau gagal dimuat. */
export async function findDefault(load: (path: string[]) => Promise<TreeNode[] | null>, preferred: string | null): Promise<DefaultView> {
  const view: DefaultView = { expand: [], overview: null }
  let path: string[] = []
  for (let depth = 0; depth < 4; depth++) {
    const items = await load(path)
    const next = items && defaultStep(items, depth, preferred)
    if (!next) break
    view.expand.push(next.path)
    if (next.kind === 'group') {
      await load(next.path)
      break
    }
    view.overview = next
    path = next.path
  }
  return view
}
