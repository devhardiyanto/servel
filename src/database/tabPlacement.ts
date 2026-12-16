// Penempatan tab baru (OT-01, OT-03). Fungsi murni: store memanggilnya lalu
// menyalin hasilnya ke `db.tabs` dan `db.active`.
import type { Tab } from './databaseState'

/** `replaced`: id tab pratinjau atau Welcome yang dibuang, untuk dibersihkan pemanggil. */
export interface Placement { tabs: Tab[]; active: string; replaced?: string }

/**
 * Tab dengan `preview` menggantikan tab pratinjau lain yang boleh diganti
 * (`replaceable`), di posisi yang sama. Membuka tab yang sudah ada tanpa
 * `preview` menjadikannya tetap. Tab Welcome yang sendirian diganti oleh tab
 * pertama yang dibuka.
 */
export function placeTab(tabs: Tab[], tab: Tab, replaceable: (id: string) => boolean): Placement {
  const next = tabs.slice()
  const i = next.findIndex((t) => t.id === tab.id)
  if (i >= 0) {
    const keepPreview = !!next[i].preview && !!tab.preview
    next.splice(i, 1, { ...next[i], ...tab, preview: keepPreview || undefined })
    return { tabs: next, active: tab.id }
  }
  const fresh: Tab = { ...tab, preview: tab.preview || undefined }
  if (next.length === 1 && next[0].kind === 'welcome' && tab.kind !== 'welcome') return { tabs: [fresh], active: tab.id, replaced: next[0].id }
  const old = tab.preview ? next.findIndex((t) => t.preview && replaceable(t.id)) : -1
  if (old < 0) {
    next.push(fresh)
    return { tabs: next, active: tab.id }
  }
  const replaced = next[old].id
  next.splice(old, 1, fresh)
  return { tabs: next, active: tab.id, replaced }
}

/** Jadikan tab pratinjau tetap. Mengembalikan true bila ada yang berubah. */
export function pinTab(tabs: Tab[], id: string): boolean {
  const t = tabs.find((x) => x.id === id)
  if (!t?.preview) return false
  t.preview = undefined
  return true
}
