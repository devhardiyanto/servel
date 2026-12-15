// Pilihan untuk kontrol tab Database project: menu koneksi, tampilan, dan tabel.
import type { MenuItem } from '@/components/ui/UiMenu.vue'
import type { TableRef } from './api'
import { tableId, tableName } from './databaseTools'

export type ConnectionMenuAction = 'edit' | 'env' | 'manual' | 'environment'
export type DatabaseSection = 'data' | 'query' | 'structure' | 'plan'

/** Edit hanya bila ada koneksi terpilih; aksi koneksi nonaktif selama berpindah atau memuat. */
export function connectionMenu(hasSelected: boolean, busy: boolean): MenuItem[] {
  const items: { id: ConnectionMenuAction; label: string; separator?: boolean }[] = [
    ...(hasSelected ? [{ id: 'edit' as const, label: 'Edit connection…' }] : []),
    { id: 'env', label: 'Add connection from env…' },
    { id: 'manual', label: 'Add connection manually…' },
    { id: 'environment', label: 'Open Environment tab', separator: true },
  ]
  return items.map((item) => ({ ...item, disabled: item.id !== 'environment' && busy }))
}

/** Structure butuh tabel terpilih; Explain hanya muncul bila ada rencana. */
export function sectionOptions(hasTable: boolean, hasPlan: boolean): { value: DatabaseSection; label: string; disabled?: boolean }[] {
  return [
    { value: 'data', label: 'Data' },
    { value: 'query', label: 'Query' },
    { value: 'structure', label: 'Structure', disabled: !hasTable },
    ...(hasPlan ? [{ value: 'plan' as const, label: 'Explain' }] : []),
  ]
}

/** Tabel dulu lalu view; view diberi akhiran karena select biasa tidak punya grup. */
export function tableOptions(items: TableRef[]): { value: string; label: string }[] {
  const ordered = [...items.filter((t) => t.kind === 'table'), ...items.filter((t) => t.kind === 'view')]
  return ordered.map((t) => ({ value: tableId(t), label: t.kind === 'view' ? `${tableName(t)} (view)` : tableName(t) }))
}
