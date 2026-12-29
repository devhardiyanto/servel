import { describe, expect, it } from 'vitest'
import { alignRight, cellKind, cellText, displayText, editText, groupDigits, needsViewer, nonFinite, parseInput, sameValue } from './cells'
import type { CellValue, Column } from './api'
import { emptyBuffer, keyId, rowKey, setCell, toChanges } from './editBuffer'
import { formatPage, hasPartialValues } from './exportText'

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

describe('Infinity dan NaN', () => {
  const inf: CellValue = { float: 'Infinity' }
  const double = { type: 'double' }
  it('berbeda dari NULL dan dari teks yang sama', () => {
    const all: CellValue[] = [null, inf, { float: '-Infinity' }, { float: 'NaN' }, 1.5, 'Infinity', 'NaN']
    expect(all.map((v) => displayText(v, 'double'))).toEqual(['NULL', 'Infinity', '-Infinity', 'NaN', '1.5', 'Infinity', 'NaN'])
    expect(all.map(cellKind)).toEqual(['null', 'number', 'number', 'number', 'number', 'text', 'text'])
    all.forEach((a, i) => all.forEach((b, j) => expect(sameValue(a, b)).toBe(i === j)))
    expect(cellText(inf)).toBe('Infinity')
    expect(needsViewer(inf)).toBe(false)
    expect(alignRight('', inf)).toBe(true)
  })
  it('teks yang diketik menjadi float hanya di kolom angka pecahan', () => {
    expect(['inf', '+Infinity', '-INF', 'nan', '-nan', 'info', ''].map(nonFinite)).toEqual(['Infinity', 'Infinity', '-Infinity', 'NaN', null, null, null])
    expect(parseInput('-inf', double)).toEqual({ float: '-Infinity' })
    expect(parseInput('Infinity', { type: 'numeric(10,2)' })).toEqual(inf)
    expect(parseInput('Infinity', { type: 'text' })).toBe('Infinity')
  })
  it('angka di luar jangkauan tidak diam-diam menjadi NULL', () => {
    expect(parseInput('1e999', double)).toBe('1e999')
    expect(parseInput('1e300', double)).toBe(1e300)
  })
  it('membuka lalu menutup editor tanpa mengubah teks tidak mengubah jenisnya', () => {
    expect(parseInput(editText(inf), { type: 'text' }, inf)).toBe(inf)
    expect(parseInput('Infinity', double, 'Infinity')).toBe('Infinity')
    expect(parseInput('', double, null)).toBe('')
  })
  it('menjadi primary key sendiri di edit buffer', () => {
    const col = (name: string, primaryKey: boolean): Column => ({ name, type: 'double', nullable: true, primaryKey, autoIncrement: false, default: null, editable: true })
    const cols = [col('id', true), col('v', false)]
    const buf = emptyBuffer()
    setCell(buf, cols, [inf, 1], 'v', { float: 'NaN' })
    expect(toChanges(buf)).toEqual([{ op: 'update', key: { id: inf }, values: { v: { float: 'NaN' } } }])
    expect(new Set([inf, null, 'Infinity'].map((v) => keyId(rowKey(cols, [v, 1])!))).size).toBe(3)
    setCell(buf, cols, [inf, 1], 'v', 1)
    expect(toChanges(buf)).toEqual([])
  })
  it('ikut disalin di semua format', () => {
    const cols = ['a', 'b'].map((name) => ({ name, type: 'double', nullable: true, primaryKey: false, autoIncrement: false, default: null, editable: true }))
    const rows: CellValue[][] = [[inf, { float: '-Infinity' }]]
    expect(formatPage('csv', 't', cols, rows, 'postgres')).toBe('a,b\r\nInfinity,-Infinity')
    expect(JSON.parse(formatPage('json', 't', cols, rows, 'postgres'))).toEqual([{ a: 'Infinity', b: '-Infinity' }])
    expect(formatPage('markdown', 't', cols, rows, 'postgres')).toContain('| Infinity | -Infinity |')
    expect(formatPage('insert', 't', cols, rows, 'postgres')).toContain(`VALUES ('Infinity', '-Infinity')`)
    expect(formatPage('insert', 't', cols, rows, 'sqlite')).toContain('VALUES (9e999, -9e999)')
    expect(hasPartialValues(rows)).toBe(false)
  })
})
