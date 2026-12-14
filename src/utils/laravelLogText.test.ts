import { expect, it } from 'vitest'
import { limitReason, linesReadText } from './laravelLogText'

it('Lines read membedakan file utuh dan dipotong', () => {
  expect(linesReadText(5000, 18 * 1024 * 1024, 'lines')).toBe('Latest 5,000 · 18.0 MB file')
  expect(linesReadText(122, 4096, null)).toBe('122 of 122')
  expect(linesReadText(800, 3 * 1024 * 1024, 'bytes')).toBe('Latest 800 · 3.0 MB file')
})

it('alasan pemotongan per batas', () => {
  expect(limitReason(null, 10)).toBe('')
  expect(limitReason('lines', 500)).toContain('5,000 lines')
  expect(limitReason('bytes', 500)).toContain('2 MiB')
  expect(limitReason('entries', 500)).toContain('latest 500 entries')
})
