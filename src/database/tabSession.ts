// Tab terakhir jendela Kova Database (KD-X3, On start). Hanya alamat tab yang
// disimpan: isi tabel dan SQL yang belum disimpan ke file tidak ikut.
import { watch } from 'vue'
import { openSqlFile } from './queryFiles'
import { connById, db, openTab, type Tab, type TabKind } from './store'

const KEY = 'kova-db-tabs'
const LIMIT = 12
const KINDS: TabKind[] = ['connection', 'object', 'table', 'structure', 'diagram', 'redis', 'mongo', 'settings', 'query']

export interface SavedTab { kind: TabKind; id: string; title: string; connId: string | null; path?: string[]; redisDb?: string; table?: Tab['table']; file?: string; database?: string }
export interface SavedTabs { active: string; tabs: SavedTab[] }

export function saveTabs(tabs: Tab[], active: string): SavedTabs {
  const kept = tabs.filter((t) => KINDS.includes(t.kind) && !t.preview && !t.embedded && (t.kind !== 'query' || t.queryPath)).slice(-LIMIT)
  return { active, tabs: kept.map((t) => ({ kind: t.kind, id: t.id, title: t.title, connId: t.connId, path: t.path, redisDb: t.redisDb, table: t.table,
    file: t.queryPath, database: t.kind === 'query' ? t.queryDatabase : undefined })) }
}

/** Data dari penyimpanan lokal bisa rusak atau dari versi lain: yang tidak dikenali dilewati. */
export function readTabs(raw: string | null, hasConnection: (id: string) => boolean): SavedTabs {
  try {
    const data = JSON.parse(raw ?? '') as SavedTabs
    const tabs = data.tabs.filter((t) => KINDS.includes(t.kind) && typeof t.id === 'string' && typeof t.title === 'string'
      && (t.kind === 'settings' || t.kind === 'query' ? !t.connId || hasConnection(t.connId) : !!t.connId && hasConnection(t.connId))
      && (!['table', 'structure'].includes(t.kind) || !!t.table?.name) && (!['object', 'diagram', 'mongo'].includes(t.kind) || Array.isArray(t.path))
      && (t.kind !== 'query' || !!t.file))
    return { active: String(data.active), tabs }
  } catch { return { active: '', tabs: [] } }
}

export async function restoreTabs(): Promise<void> {
  const saved = readTabs(localStorage.getItem(KEY), (id) => !!connById(id))
  // Dihapus dulu: tab yang membuat jendela gagal tidak dibuka lagi terus-menerus.
  localStorage.removeItem(KEY)
  for (const { file, database, ...tab } of saved.tabs) {
    if (tab.kind !== 'query') openTab(tab)
    else if (await openSqlFile(file!, null, tab.connId, database) && tab.id === saved.active) saved.active = db.active
  }
  if (db.tabs.some((t) => t.id === saved.active)) db.active = saved.active
}

export function rememberTabs(): () => void {
  let timer = 0
  const stop = watch(() => JSON.stringify(saveTabs(db.tabs, db.active)), (value) => {
    window.clearTimeout(timer)
    timer = window.setTimeout(() => localStorage.setItem(KEY, value), 1500)
  }, { immediate: true })
  return () => { stop(); window.clearTimeout(timer) }
}
