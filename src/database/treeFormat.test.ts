import { describe, expect, it } from 'vitest'
import { formatDetail } from './treeFormat'

describe('formatDetail', () => {
  it('groups large counts and keeps the estimate mark', () => {
    expect(formatDetail('~1284')).toBe('~1,284')
    expect(formatDetail('5031')).toBe('5,031')
    expect(formatDetail('~1234567')).toBe('~1,234,567')
  })
  it('leaves small numbers and text alone', () => {
    expect(formatDetail('~212')).toBe('~212')
    expect(formatDetail('varchar(255)')).toBe('varchar(255)')
    expect(formatDetail(null)).toBe('')
  })
})
