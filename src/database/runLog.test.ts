import { describe, expect, it } from 'vitest'
import { failedLines, fileSummary, logRows, runSummary } from './runLog'
import type { QueryFileProgress } from './api'

const entry = (index: number, ok = true): QueryFileProgress => ({ index, line: index * 2, sql: `S${index}`, ok, error: ok ? null : 'bad', ms: 100, rows: 1 })

describe('run SQL file log', () => {
  it('folds early statements and keeps the ones before a failure', () => {
    const rows = logRows([...Array.from({ length: 12 }, (_, i) => entry(i + 1)), entry(13, false)])
    expect(rows.map((r) => [r.first.index, r.last.index, r.ok])).toEqual([[1, 8, true], [9, 9, true], [10, 10, true], [11, 11, true], [12, 12, true], [13, 13, false]])
    expect(rows[0]).toMatchObject({ count: 8, ms: 800 })
    expect(logRows([entry(1), entry(2), entry(3), entry(4), entry(5)])).toHaveLength(5)
  })

  it('describes the file and the result', () => {
    const info = { bytes: 6349, lines: 61, statements: 17 }
    expect(fileSummary(info)).toBe('17 statements · 61 lines · 6.2 KB')
    expect(fileSummary({ bytes: 80 * 1024 ** 2, lines: null, statements: null })).toBe('80.0 MB')
    const stopped = runSummary({ ran: 13, failed: 1, next: 14, stopped: true }, info, { ...entry(13, false), line: 48 }, 1, 1400)
    expect(stopped.title).toBe('Stopped at statement 13 of 17 (line 48)')
    expect(stopped.detail).toBe('12 ran, 1 failed, 4 skipped in 1.4 s. Statements 1 to 12 stay applied unless the file runs its own transaction.')
    expect(runSummary({ ran: 5, failed: 0, next: 18, stopped: false }, info, undefined, 13, 40)).toMatchObject({ title: 'Finished', detail: '5 ran, 0 failed in 40 ms.', failed: false })
  })

  it('shows the lines around the failure, also in a partial file', () => {
    expect(failedLines('a\nb\nc\nd\ne\nf', 1, 4)).toEqual([{ no: 2, text: 'b', bad: false }, { no: 3, text: 'c', bad: false }, { no: 4, text: 'd', bad: true }, { no: 5, text: 'e', bad: false }])
    expect(failedLines('x\ny', 100, 100)[0]).toEqual({ no: 100, text: 'x', bad: true })
  })
})
