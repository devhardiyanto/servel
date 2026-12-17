import { describe, expect, it } from 'vitest'
import { alignRight, displayText, groupDigits } from './cells'

describe('grid number display (KD-D1)', () => {
  it('groups thousands without rounding', () => {
    expect(groupDigits('1200.00')).toBe('1,200.00')
    expect(groupDigits('-1234567.125')).toBe('-1,234,567.125')
    expect(groupDigits('999')).toBe('999')
  })

  it('groups decimal and float columns only', () => {
    expect(displayText('1200.00', 'decimal(10,2)')).toBe('1,200.00')
    expect(displayText(1020.5, 'double')).toBe('1,020.5')
    expect(displayText('98765.4321', 'NUMERIC')).toBe('98,765.4321')
    expect(displayText(123456, 'bigint')).toBe('123456')
    expect(displayText('2026', 'varchar(20)')).toBe('2026')
  })

  it('keeps NULL and odd values as cell text', () => {
    expect(displayText(null, 'decimal(10,2)')).toBe('NULL')
    expect(displayText('NaN', 'float')).toBe('NaN')
    expect(displayText(1e21, 'double')).toBe('1e+21')
  })

  it('aligns NULL right in number columns', () => {
    expect(alignRight('bigint', null)).toBe(true)
    expect(alignRight('decimal(10,2)', '12.00')).toBe(true)
    expect(alignRight('tinyint(1)', null)).toBe(false)
    expect(alignRight('varchar(20)', null)).toBe(false)
  })
})
