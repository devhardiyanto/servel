import { computed, ref, shallowRef, watch, type Ref } from 'vue'
import { dbStructure, type Column, type ExportFormat, type SchemaColumn, type TableRef } from './api'
import { exportedColumns, insertProblems, type ColumnScope } from './exportColumns'

interface Source {
  connId: string
  table: TableRef
  columns: Column[]
  hidden?: string[]
  /** Hasil query, bukan tabel. */
  resultKey?: string
}

/** Pilihan kolom di dialog Export, dipakai sama untuk file dan clipboard (KD-D4). */
export function useExportColumns(source: Source, format: Ref<ExportFormat>) {
  const names = computed(() => source.columns.map((c) => c.name))
  const hidden = computed(() => (source.hidden ?? []).filter((n) => names.value.includes(n)))
  const scope = ref<ColumnScope>(hidden.value.length ? 'visible' : 'all')
  const custom = ref<ReadonlySet<number>>(new Set(exportedColumns(names.value, hidden.value, 'visible', new Set())))

  const picked = computed(() => exportedColumns(names.value, hidden.value, scope.value, custom.value))
  const pickedNames = computed(() => picked.value.map((i) => names.value[i]))
  const pickedHidden = computed(() => hidden.value.filter((n) => pickedNames.value.includes(n)))

  function toggle(i: number, on: boolean): void {
    const next = new Set(custom.value)
    if (on) next.add(i)
    else next.delete(i)
    custom.value = next
  }

  // Default dan generated hanya ada di struktur tabel, dan hanya INSERT yang memerlukannya.
  const structure = shallowRef<SchemaColumn[] | null>(null)
  watch(format, async (f) => {
    if (f !== 'insert' || source.resultKey || source.table.kind === 'view' || structure.value) return
    structure.value = await dbStructure(source.connId, source.table).then((s) => s.columns, () => null)
  }, { immediate: true })
  const problems = computed(() => (format.value === 'insert' && structure.value ? insertProblems(structure.value, pickedNames.value) : null))

  return { names, hidden, scope, custom, picked, pickedNames, pickedHidden, toggle, problems }
}

export type ExportColumns = ReturnType<typeof useExportColumns>
