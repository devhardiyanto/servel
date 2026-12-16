import { describe, expect, it } from 'vitest'
import { formatBytes, formatDetail } from './treeFormat'

describe('formatDetail', () => {
  it('groups large counts and keeps the estimate mark', () => {
    expect(formatDetail('~1284')).toBe('~1,284')
    expect(formatDetail('5031')).toBe('5,031')
    expect(formatDetail('~1234567')).toBe('~1,234,567')
    expect(formatDetail('~1284 rows')).toBe('~1,284')
    expect(formatDetail('~1 row')).toBe('~1')
  })
  it('leaves small numbers and text alone', () => {
    expect(formatDetail('~212')).toBe('~212')
    expect(formatDetail('varchar(255)')).toBe('varchar(255)')
    expect(formatDetail(null)).toBe('')
  })
})

describe('formatBytes', () => {
  it('uses binary units like the overview artboard', () => {
    expect(formatBytes(65536)).toBe('64 KB')
    expect(formatBytes(1258291)).toBe('1.2 MB')
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(null)).toBe('')
  })
})
