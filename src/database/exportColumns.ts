import type { Column, SchemaColumn } from './api'

export type ColumnScope = 'visible' | 'all' | 'custom'

/** Baris yang dibaca backend sekali jalan dari tabel tanpa primary key (`EXPORT_UNKEYED`). */
export const UNKEYED_ROWS = 20_000
/** Baris per halaman saat mengekspor tabel ber-primary key (`EXPORT_PAGE`). */
export const PAGE_ROWS = 2000

/** Posisi kolom yang ikut, sesuai urutan grid. Hasil query bisa punya nama kembar. */
export function exportedColumns(names: string[], hidden: string[], scope: ColumnScope, custom: ReadonlySet<number>): number[] {
  const all = names.map((_, i) => i)
  if (scope === 'all') return all
  if (scope === 'custom') return all.filter((i) => custom.has(i))
  return all.filter((i) => !hidden.includes(names[i]))
}

/** Kolom yang membuat INSERT gagal dijalankan: wajib tetapi tidak ikut, dan yang diisi server. */
export function insertProblems(columns: SchemaColumn[], names: string[]): { missing: string[]; generated: string[] } {
  const has = new Set(names)
  return {
    missing: columns.filter((c) => !has.has(c.name) && !c.nullable && c.default === null && !c.autoIncrement && !c.generated).map((c) => c.name),
    generated: columns.filter((c) => has.has(c.name) && c.generated).map((c) => c.name),
  }
}

/** Risiko baris berulang atau terlewat; `null` bila satu kali baca sudah cukup. */
export function pagingRisk(columns: Column[], total: number | null): 'unkeyed' | 'changes' | null {
  const more = (rows: number) => total === null || total > rows
  if (!columns.some((c) => c.primaryKey)) return more(UNKEYED_ROWS) ? 'unkeyed' : null
  return more(PAGE_ROWS) ? 'changes' : null
}

/** `a, b and c`; daftar panjang dipotong. */
export function nameList(names: string[], max = 3): string {
  if (names.length > max) return `${names.slice(0, max).join(', ')} and ${names.length - max} more`
  return names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`
}
