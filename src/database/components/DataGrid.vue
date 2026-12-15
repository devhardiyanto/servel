<script setup lang="ts">
// Grid data tabel (KD-D1–D3). Baris baru di atas, lalu satu halaman baris
// dari backend. Keyboard: panah pindah sel, Enter atau F2 edit, Esc batal,
// Space membuka panel sel, Delete menandai baris terpilih untuk dihapus,
// Ctrl C menyalin sel. Klik header untuk sort (Shift untuk beberapa kolom),
// klik kanan header untuk filter cepat.
import { computed, nextTick, ref, watch } from 'vue'
import type { CellValue, Column, Sort } from '../api'
import { alignRight, cellKind, cellText, editText, needsViewer, parseInput } from '../cells'
import type { MarkedCells, SearchCell } from '../tableSearch'
import { selectGridRow } from '../gridSelection'
import { isDeleted, pendingValue, type EditBuffer } from '../editBuffer'

export type RowRef = { kind: 'row'; index: number } | { kind: 'insert'; id: number }
export interface CellPos { row: number; col: number }

const props = defineProps<{
  columns: Column[]
  rows: CellValue[][]
  buffer: EditBuffer
  sorts: Sort[]
  readOnly: boolean
  offset: number
  hidden: string[]
  marks?: MarkedCells
  focusColumn?: string
  preview?: { deleted: boolean; updated: string[] }
}>()
const emit = defineEmits<{
  edit: [ref: RowRef, column: string, value: CellValue]
  sort: [column: string, multi: boolean]
  headerMenu: [column: string, x: number, y: number]
  openCell: [ref: RowRef, column: string]
  deleteRows: []
}>()

/** Baris terpilih (indeks tampilan). */
const selected = defineModel<number[]>('selected', { required: true })
const active = defineModel<CellPos | null>('active', { required: true })
const editing = ref<{ pos: CellPos; text: string } | null>(null)
const root = ref<HTMLElement | null>(null)
let rowAnchor: number | null = null

const originalColumns = computed(() => props.columns.length - (props.preview?.updated.length ?? 0))
const cols = computed(() => props.columns.slice(0, originalColumns.value).map((c, i) => ({ c, i })).filter((x) => !props.hidden.includes(x.c.name)))

interface ViewRow { ref: RowRef; values: CellValue[]; isNew: boolean; deleted: boolean; label: string }
const view = computed<ViewRow[]>(() => {
  const out: ViewRow[] = []
  for (const ins of props.buffer.inserts) {
    out.push({ ref: { kind: 'insert', id: ins.id }, values: props.columns.map((c) => ins.values[c.name] ?? null), isNew: true, deleted: false, label: '+' })
  }
  props.rows.forEach((r, i) => {
    out.push({ ref: { kind: 'row', index: i }, values: r, isNew: false, deleted: props.preview?.deleted || isDeleted(props.buffer, props.columns, r), label: String(props.offset + i + 1) })
  })
  return out
})

function insertValue(id: number, col: string): CellValue | undefined {
  return props.buffer.inserts.find((x) => x.id === id)?.values[col]
}

/** Nilai yang tampil (dengan perubahan tertunda) dan apakah sel berubah. */
function cellState(vr: ViewRow, ci: number): { value: CellValue; changed: boolean; old: CellValue; unset: boolean } {
  const col = props.columns[ci]
  if (vr.ref.kind === 'insert') {
    const v = insertValue(vr.ref.id, col.name)
    return { value: v ?? null, changed: false, old: null, unset: v === undefined }
  }
  const orig = vr.values[ci] ?? null
  const update = props.preview?.updated.findIndex((name) => name === col.name || name.toLowerCase() === col.name.toLowerCase()) ?? -1
  if (update >= 0) {
    const value = vr.values[originalColumns.value + update] ?? null
    return { value, changed: value !== orig, old: orig, unset: false }
  }
  const p = pendingValue(props.buffer, props.columns, vr.values, col.name)
  return p === undefined ? { value: orig, changed: false, old: orig, unset: false } : { value: p, changed: true, old: orig, unset: false }
}

function sortOf(name: string): { dir: 'asc' | 'desc'; n: number } | null {
  const i = props.sorts.findIndex((s) => s.column === name)
  return i < 0 ? null : { dir: props.sorts[i].desc ? 'desc' : 'asc', n: i + 1 }
}

function canEdit(vr: ViewRow, ci: number): boolean {
  if (props.readOnly || vr.deleted) return false
  const col = props.columns[ci]
  if (!col.editable) return false
  return vr.ref.kind === 'insert' || !needsViewer(vr.values[ci] ?? null)
}

function focusCell(pos: CellPos): void {
  active.value = pos
  void nextTick(() => root.value?.querySelector<HTMLElement>(`[data-cell="${pos.row}:${pos.col}"]`)?.focus())
}

function startEdit(pos: CellPos, initial?: string): void {
  const vr = view.value[pos.row]
  if (!vr) return
  const ci = cols.value[pos.col]?.i
  if (ci === undefined) return
  if (!canEdit(vr, ci)) {
    emit('openCell', vr.ref, props.columns[ci].name)
    return
  }
  editing.value = { pos, text: initial ?? editText(cellState(vr, ci).value) }
  void nextTick(() => {
    const el = root.value?.querySelector<HTMLInputElement>('.dg-edit')
    el?.focus()
    if (initial === undefined) el?.select()
  })
}

function commit(move: 0 | 1 = 0): void {
  const ed = editing.value
  if (!ed) return
  editing.value = null
  const vr = view.value[ed.pos.row]
  const ci = cols.value[ed.pos.col]?.i
  if (vr && ci !== undefined) {
    const col = props.columns[ci]
    const cur = cellState(vr, ci)
    const next = parseInput(ed.text, col)
    // Sel NULL yang tidak diketik apa-apa tetap NULL.
    if (!(cur.value === null && ed.text === '')) emit('edit', vr.ref, col.name, next)
  }
  focusCell({ row: Math.min(view.value.length - 1, ed.pos.row + move), col: ed.pos.col })
}

function cancelEdit(): void {
  const ed = editing.value
  editing.value = null
  if (ed) focusCell(ed.pos)
}

function selectRow(row: number, e: MouseEvent | KeyboardEvent): void {
  const next = selectGridRow({ anchor: rowAnchor, rows: selected.value }, row, e)
  rowAnchor = next.anchor
  selected.value = next.rows
}

function cellClick(row: number, col: number, e: MouseEvent): void {
  if (editing.value) {
    if (editing.value.pos.row === row && editing.value.pos.col === col) return
    commit()
  }
  selectRow(row, e)
  focusCell({ row, col })
}

function onKey(e: KeyboardEvent): void {
  if (editing.value || e.defaultPrevented) return
  const a = active.value
  if (!a) return
  const maxR = view.value.length - 1
  const maxC = cols.value.length - 1
  const ctrl = e.ctrlKey || e.metaKey
  let handled = true
  const move = (r: number, c: number) => {
    const pos = { row: Math.max(0, Math.min(maxR, r)), col: Math.max(0, Math.min(maxC, c)) }
    if (e.shiftKey) {
      rowAnchor ??= a.row
      selectRow(pos.row, e)
    } else if (!ctrl || !e.key.startsWith('Arrow')) {
      rowAnchor = pos.row
      selected.value = [pos.row]
    }
    focusCell(pos)
  }
  if (e.key === 'ArrowDown') move(a.row + 1, a.col)
  else if (e.key === 'ArrowUp') move(a.row - 1, a.col)
  else if (e.key === 'ArrowRight') move(a.row, a.col + 1)
  else if (e.key === 'ArrowLeft') move(a.row, a.col - 1)
  else if (e.key === 'Home') move(ctrl ? 0 : a.row, 0)
  else if (e.key === 'End') move(ctrl ? maxR : a.row, maxC)
  else if (e.key === 'PageDown') move(a.row + 20, a.col)
  else if (e.key === 'PageUp') move(a.row - 20, a.col)
  else if (e.key === 'Enter' || e.key === 'F2') startEdit(a)
  else if (ctrl && e.key === ' ') selectRow(a.row, e)
  else if (e.key === ' ') {
    const vr = view.value[a.row]
    const ci = cols.value[a.col]?.i
    if (vr && ci !== undefined) emit('openCell', vr.ref, props.columns[ci].name)
  } else if (e.key === 'Delete' && !props.readOnly) emit('deleteRows')
  else if (ctrl && e.key.toLowerCase() === 'c') {
    const vr = view.value[a.row]
    const ci = cols.value[a.col]?.i
    if (vr && ci !== undefined) {
      const v = cellState(vr, ci).value
      void navigator.clipboard.writeText(v === null ? '' : typeof v === 'object' ? editText(v) : String(v)).catch(() => {})
    }
  } else if (ctrl && e.key.toLowerCase() === 'a') {
    rowAnchor = a.row
    selected.value = view.value.map((_, i) => i)
  } else if (!ctrl && !e.altKey && e.key.length === 1) startEdit(a, e.key)
  else handled = false
  if (handled) { e.preventDefault(); e.stopPropagation() }
}

function editKey(e: KeyboardEvent): void {
  if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); commit(1) }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); cancelEdit() }
  else if (e.key === 'Tab') {
    e.preventDefault()
    const ed = editing.value!
    commit()
    focusCell({ row: ed.pos.row, col: Math.max(0, Math.min(cols.value.length - 1, ed.pos.col + (e.shiftKey ? -1 : 1))) })
  }
}

function headerClick(e: MouseEvent, name: string): void {
  emit('sort', name, e.shiftKey)
}
function headerKey(e: KeyboardEvent, name: string): void {
  if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); emit('sort', name, e.shiftKey) }
  else if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
    e.preventDefault()
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    emit('headerMenu', name, r.left, r.bottom)
  } else if (e.key === 'ArrowDown' && view.value.length) {
    e.preventDefault()
    const col = cols.value.findIndex((x) => x.c.name === name)
    rowAnchor = 0
    selected.value = [0]
    focusCell({ row: 0, col })
  }
}

/** Tab dibuka dari hasil cari kolom: sorot dan fokus kolom itu. */
watch(() => [props.focusColumn, props.columns.length] as const, ([fc]) => {
  if (!fc) return
  const c = cols.value.findIndex((x) => x.c.name === fc)
  if (c >= 0) {
    active.value = { row: 0, col: c }
    void nextTick(() => root.value?.querySelector(`[data-col="${c}"]`)?.scrollIntoView({ inline: 'center', block: 'nearest' }))
  }
}, { immediate: true })

watch(() => props.rows, () => { editing.value = null })
watch([() => props.rows, () => props.buffer.inserts.length], () => { rowAnchor = null })

function searchCells(names: string[]): SearchCell[] {
  const cells: SearchCell[] = []
  const included = new Set(names)
  view.value.forEach((vr, row) => {
    if (vr.deleted) return
    cols.value.forEach(({ c, i }, col) => {
      if (!included.has(c.name)) return
      const { value } = cellState(vr, i)
      if (value === null || (typeof value === 'object' && 'binary' in value)) return
      cells.push({ row, col, name: c.name, text: cellText(value), editable: canEdit(vr, i) && !needsViewer(value) })
    })
  })
  return cells
}

function replaceCells(cells: SearchCell[]) {
  for (const cell of cells) {
    const vr = view.value[cell.row]
    const column = cols.value[cell.col]
    if (vr && column && column.c.name === cell.name && canEdit(vr, column.i)) {
      emit('edit', vr.ref, cell.name, parseInput(cell.text, column.c))
    }
  }
}

defineExpose({
  searchCells, replaceCells,
  revealMatch: () => root.value?.querySelector('mark.current')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
  cellValue: (row: number, col: number) => view.value[row] ? cellState(view.value[row], col).value : undefined,
  focus: () => focusCell(active.value ?? { row: 0, col: 0 }),
  editAt: (pos: CellPos) => { focusCell(pos); startEdit(pos) },
  viewRow: (row: number) => view.value[row],
})
</script>

<template>
  <div ref="root" class="dg-wrap">
    <table class="dg" role="grid" aria-multiselectable="true" :aria-rowcount="view.length + 1" :aria-colcount="cols.length + 1" :aria-readonly="readOnly" @keydown="onKey">
      <thead>
        <tr role="row">
          <th class="rn" role="columnheader" scope="col"><span class="sr-only">Row number</span>#</th>
          <th
            v-for="(x, ci) in cols" :key="x.c.name" role="columnheader" scope="col" :data-col="ci" tabindex="0"
            :aria-sort="sortOf(x.c.name) ? (sortOf(x.c.name)!.dir === 'asc' ? 'ascending' : 'descending') : 'none'"
            :class="{ hl: focusColumn === x.c.name }" :title="`Sort by ${x.c.name} (Shift for more columns). Right-click for filters.`"
            @click="headerClick($event, x.c.name)" @keydown="headerKey($event, x.c.name)" @contextmenu.prevent="emit('headerMenu', x.c.name, $event.clientX, $event.clientY)"
          >
            <span class="nm">
              <span v-if="x.c.primaryKey" class="pk" title="Primary key">PK</span>{{ x.c.name }}
              <span v-if="sortOf(x.c.name)" class="so">{{ sortOf(x.c.name)!.dir === 'asc' ? '↑' : '↓' }}<sub v-if="sorts.length > 1">{{ sortOf(x.c.name)!.n }}</sub></span>
            </span>
            <span class="ty">{{ x.c.type }}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="(vr, ri) in view" :key="vr.ref.kind === 'insert' ? `n${vr.ref.id}` : `r${vr.ref.index}`" role="row" :aria-rowindex="ri + 2"
          :aria-selected="selected.includes(ri)" :class="{ sel: selected.includes(ri), new: vr.isNew, del: vr.deleted }"
        >
          <td class="rn" role="rowheader" @click="cellClick(ri, active?.col ?? 0, $event)">{{ vr.label }}<span v-if="vr.deleted" class="sr-only"> (marked for delete)</span><span v-if="vr.isNew" class="sr-only"> (new row)</span></td>
          <td
            v-for="(x, ci) in cols" :key="x.c.name" role="gridcell" :data-cell="`${ri}:${ci}`"
            :tabindex="active && active.row === ri && active.col === ci ? 0 : -1"
            :class="(() => { const s = cellState(vr, x.i); return { chg: s.changed, nul: s.value === null && !s.unset, unset: s.unset, r: alignRight(x.c.type, s.value), act: active?.row === ri && active?.col === ci, more: needsViewer(s.value), hl: focusColumn === x.c.name } })()"
            @click="cellClick(ri, ci, $event)" @dblclick="startEdit({ row: ri, col: ci })"
          >
            <input
              v-if="editing && editing.pos.row === ri && editing.pos.col === ci" v-model="editing.text" class="dg-edit" type="text" spellcheck="false"
              :aria-label="`Edit ${x.c.name}`" @keydown="editKey" @blur="commit()"
            />
            <template v-else>
              <template v-for="s in [cellState(vr, x.i)]" :key="0">
                <span v-if="s.changed" class="old">{{ cellText(s.old) }}</span>
                <span v-if="s.unset" class="def">{{ x.c.autoIncrement ? 'auto' : x.c.default !== null ? 'default' : 'NULL' }}</span>
                <span v-else-if="marks?.has(ri + ':' + ci)" :class="cellKind(s.value)">
                  <template v-for="(part, i) in marks.get(ri + ':' + ci)" :key="i"><mark v-if="part.hit" :class="{ current: part.current }">{{ part.text }}</mark><template v-else>{{ part.text }}</template></template>
                </span>
                <span v-else :class="cellKind(s.value)">{{ cellText(s.value) }}</span>
                <span v-if="s.changed" class="sr-only"> (changed)</span>
              </template>
            </template>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
mark { color: var(--text); background: color-mix(in srgb, var(--accent) 35%, transparent); border-radius: 2px; }
mark.current { outline: 2px solid var(--accent); outline-offset: 1px; }
.dg-wrap { flex: 1; min-height: 0; overflow: auto; }
.dg { border-collapse: separate; border-spacing: 0; font: 12px var(--font-mono); min-width: 100%; }
.dg th { position: sticky; top: 0; z-index: 2; text-align: left; font: 600 12px var(--font-sans); color: var(--text); padding: 5px 10px 4px; border-bottom: 1px solid var(--border-strong); border-right: 1px solid var(--border); white-space: nowrap; background: var(--surface); cursor: pointer; user-select: none; }
.dg th:focus-visible, .dg td:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.dg th .nm { display: flex; align-items: center; gap: 5px; }
.dg th .ty { display: block; font: 11px var(--font-mono); color: var(--faint); font-weight: 400; }
.dg th .pk { font: 600 9.5px var(--font-sans); color: var(--amber); border: 1px solid rgba(240, 198, 116, .45); border-radius: 3px; padding: 0 3px; line-height: 13px; }
.dg th .so { color: var(--accent); font-weight: 700; }
.dg th .so sub { font-size: 9px; }
.dg th.hl, .dg td.hl { box-shadow: inset 0 -2px 0 rgba(124, 199, 232, .5); }
/* Nomor baris menempel di kiri: latarnya harus selalu penuh, warna baris
   (genap, terpilih, baru, hapus) dilapis di atas --surface supaya isi kolom
   yang digulir ke samping tidak terlihat menembus. */
.dg .rn { position: sticky; left: 0; z-index: 1; width: 48px; min-width: 48px; text-align: right; color: var(--faint); cursor: pointer; }
.dg tbody tr td.rn, .dg thead tr th.rn { background: linear-gradient(var(--rn-tint, transparent), var(--rn-tint, transparent)) var(--surface) !important; }
.dg tbody tr:nth-child(even) { --rn-tint: rgba(255, 255, 255, .015); }
.dg tr.sel { --rn-tint: rgba(124, 199, 232, .09); }
.dg tr.new { --rn-tint: rgba(127, 214, 164, .08); }
.dg tr.del { --rn-tint: rgba(241, 154, 154, .08); }
.dg th.rn { z-index: 3; cursor: default; }
.dg td { padding: 0 10px; height: 26px; border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); white-space: nowrap; max-width: 360px; overflow: hidden; text-overflow: ellipsis; user-select: text; outline: none; }
.dg tbody tr:nth-child(even) td { background: rgba(255, 255, 255, .015); }
.dg td.r { text-align: right; font-variant-numeric: tabular-nums; }
.dg td.nul { color: var(--faint); font-style: italic; }
.dg td.unset .def { color: var(--faint); font-style: italic; }
.dg td.more .truncated, .dg td.more .binary { color: var(--muted); }
.dg td.act { box-shadow: inset 0 0 0 1px rgba(124, 199, 232, .6); }
.dg tr.sel td { background: rgba(124, 199, 232, .09); }
.dg td.chg { background: rgba(240, 198, 116, .13) !important; box-shadow: inset 0 0 0 1px rgba(240, 198, 116, .5); }
.dg td.chg .old { text-decoration: line-through; color: var(--faint); margin-right: 6px; }
.dg tr.new td { background: rgba(127, 214, 164, .08) !important; }
.dg tr.new td.rn { color: var(--green); }
.dg tr.del td { background: rgba(241, 154, 154, .08) !important; text-decoration: line-through; color: var(--muted); }
.dg-edit { width: 100%; min-width: 80px; height: 22px; border: 1px solid var(--accent); border-radius: 3px; background: var(--bg); color: var(--text); font: 12px var(--font-mono); padding: 0 4px; outline: none; }
</style>
