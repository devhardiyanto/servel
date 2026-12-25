// UX-12: ringkasan "Lines read" dan alasan pemotongan Laravel log.
export type LimitedBy = 'lines' | 'bytes' | 'entries' | null

export function sizeText(bytes: number): string {
  if (!bytes) return '0 KB'
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${Math.max(1, Math.round(bytes / 1024))} KB`
}

const n = (x: number) => x.toLocaleString('en-US')

/** Nilai baris "Lines read". */
export function linesReadText(lines: number, size: number, limitedBy: LimitedBy): string {
  if (limitedBy === 'lines' || limitedBy === 'bytes') return `Latest ${n(lines)} · ${sizeText(size)} file`
  return `${n(lines)} of ${n(lines)}`
}

/** Kalimat alasan pemotongan; kosong bila file dibaca utuh. */
export function limitReason(limitedBy: LimitedBy, entries: number): string {
  if (limitedBy === 'lines') return 'Kova reads the latest 5,000 lines and never loads the whole file.'
  if (limitedBy === 'bytes') return 'Kova reads the last 2 MiB of this file, so long entries mean fewer lines.'
  if (limitedBy === 'entries') return `Showing the latest ${n(entries)} entries. Older entries are in the full file.`
  return ''
}
