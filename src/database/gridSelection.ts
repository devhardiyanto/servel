export interface RowSelection {
  anchor: number | null
  rows: number[]
}

/** Titik awal rentang tetap sama walau ujungnya melewati atau kembali ke titik awal. */
export function selectGridRow(
  selection: RowSelection,
  row: number,
  modifiers: Pick<MouseEvent, 'shiftKey' | 'ctrlKey' | 'metaKey'>,
): RowSelection {
  const { anchor, rows } = selection
  if (modifiers.shiftKey && anchor !== null) {
    const start = Math.min(anchor, row)
    const length = Math.abs(anchor - row) + 1
    return { anchor, rows: Array.from({ length }, (_, i) => start + i) }
  }
  if (modifiers.ctrlKey || modifiers.metaKey) {
    const next = rows.includes(row) ? rows.filter((i) => i !== row) : [...rows, row]
    return { anchor: row, rows: next }
  }
  return { anchor: row, rows: [row] }
}
