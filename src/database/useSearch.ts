// Cari objek di semua koneksi tersambung (KD-O3, Ctrl P). Hasil dari
// ketikan lama dibuang bila ketikan baru sudah dikirim.
import { ref, watch, type Ref } from 'vue'
import { connById, openTable, revealNode, searchObjects, type SearchResult } from './store'

export function useObjectSearch(text: Ref<string>, delay = 180) {
  const results = ref<SearchResult[]>([])
  const busy = ref(false)
  const failed = ref<string[]>([])
  const searched = ref(0)
  let seq = 0
  let timer: ReturnType<typeof setTimeout> | null = null

  watch(text, (q) => {
    if (timer) clearTimeout(timer)
    const s = ++seq
    if (!q.trim()) {
      results.value = []
      busy.value = false
      return
    }
    busy.value = true
    timer = setTimeout(async () => {
      const r = await searchObjects(q.trim())
      if (s !== seq) return
      results.value = r.results
      failed.value = r.failed
      searched.value = r.searched
      busy.value = false
    }, delay)
  }, { immediate: true })

  return { results, busy, failed, searched }
}

/** `acme_shop · acme-shop · Default`: database (atau schema) dan koneksi. */
/** Nama hasil cari; kolom memakai `tabel.kolom` seperti KD-O3. */
export function hitLabel(r: SearchResult): string {
  return r.hit.kind === 'column' ? `${r.hit.table.name}.${r.hit.match}` : r.hit.match
}

/** Ikon per jenis objek. */
export function hitIcon(r: SearchResult): string {
  return ({ column: 'column', view: 'view', routine: 'func', trigger: 'trigger' } as Record<string, string>)[r.hit.kind] ?? 'table'
}

export function hitWhere(r: SearchResult): string {
  const t = r.hit.table
  const place = t.schema ? `${t.database}.${t.schema}` : t.database
  return [place, connById(r.connId)?.name ?? ''].filter(Boolean).join(' · ')
}

export function openHit(r: SearchResult): void {
  const k = r.hit.kind
  if (k === 'table' || k === 'view') openTable(r.connId, r.hit.table)
  else if (k === 'column') openTable(r.connId, r.hit.table, r.hit.path[r.hit.path.length - 1])
  else void revealNode(r.connId, r.hit.path)
}
