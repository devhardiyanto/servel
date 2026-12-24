// Ringkasan log Run SQL file (KD-Q5): statement sukses yang jauh dari
// kegagalan digabung menjadi satu baris, sisanya tampil satu per satu.
import type { QueryFileInfo, QueryFileProgress, QueryFileResult } from './api'

export interface LogRow { first: QueryFileProgress; last: QueryFileProgress; count: number; ms: number; ok: boolean }

/** Baris sukses yang tetap tampil sendiri di akhir setiap rangkaian. */
const TAIL = 4

export function logRows(entries: QueryFileProgress[]): LogRow[] {
  const rows: LogRow[] = []
  const single = (e: QueryFileProgress) => rows.push({ first: e, last: e, count: 1, ms: e.ms, ok: e.ok })
  let run: QueryFileProgress[] = []
  const flush = () => {
    const folded = run.slice(0, Math.max(0, run.length - TAIL))
    if (folded.length > 1) {
      rows.push({ first: folded[0], last: folded[folded.length - 1], count: folded.length, ms: folded.reduce((n, e) => n + e.ms, 0), ok: true })
      run.slice(folded.length).forEach(single)
    } else run.forEach(single)
    run = []
  }
  for (const entry of entries) {
    if (entry.ok) run.push(entry)
    else { flush(); single(entry) }
  }
  flush()
  return rows
}

export const duration = (ms: number) => ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`

const plural = (n: number, word: string) => `${n.toLocaleString('en-US')} ${word}${n === 1 ? '' : 's'}`

export function fileSummary(info: QueryFileInfo): string {
  const size = info.bytes < 1024 ? `${info.bytes} B` : info.bytes < 1024 ** 2 ? `${(info.bytes / 1024).toFixed(1)} KB` : `${(info.bytes / 1024 ** 2).toFixed(1)} MB`
  return [info.statements !== null && plural(info.statements, 'statement'), info.lines !== null && plural(info.lines, 'line'), size].filter(Boolean).join(' · ')
}

export interface RunSummary { title: string; detail: string; failed: boolean }

export function runSummary(done: QueryFileResult, info: QueryFileInfo | null, failure: QueryFileProgress | undefined, from: number, ms: number): RunSummary {
  const total = info?.statements ?? null
  const last = from + done.ran - 1
  const skipped = done.stopped && total !== null ? Math.max(0, total - last) : 0
  const counts = [`${(done.ran - done.failed).toLocaleString('en-US')} ran`, `${done.failed.toLocaleString('en-US')} failed`,
    ...(skipped ? [`${skipped.toLocaleString('en-US')} skipped`] : [])].join(', ')
  const applied = done.stopped && done.ran > done.failed
    ? done.failed && failure && failure.index > from
      ? ` Statements ${from} to ${failure.index - 1} stay applied unless the file runs its own transaction.`
      : ' Statements that ran stay applied unless the file runs its own transaction.'
    : ''
  const title = !done.stopped ? (done.failed ? 'Finished with errors' : 'Finished')
    : failure ? `Stopped at statement ${failure.index}${total !== null ? ` of ${total}` : ''} (line ${failure.line})` : `Stopped after statement ${last}`
  return { title, detail: `${counts} in ${duration(ms)}.${applied}`, failed: done.failed > 0 }
}

export interface SnippetLine { no: number; text: string; bad: boolean }

/** Dua baris sebelum dan satu sesudah awal statement yang gagal. */
export function failedLines(text: string, firstLine: number, line: number): SnippetLine[] {
  const lines = text.split(/\r?\n/)
  const at = line - firstLine
  return lines.slice(Math.max(0, at - 2), at + 2).map((value, i) => ({ no: Math.max(0, at - 2) + i + firstLine, text: value.slice(0, 300), bad: false }))
    .map((row) => ({ ...row, bad: row.no === line }))
}
