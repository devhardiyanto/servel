import { describe, expect, it } from 'vitest'
import { jsonTokens, shellValues } from './jsonTokens'

const join = (t: { text: string }[]): string => t.map((x) => x.text).join('')

describe('jsonTokens', () => {
  it('memberi jenis pada key, string, angka, boolean dan null', () => {
    const text = '{\n  "id": 42,\n  "name": "a \\"b\\"",\n  "ok": true,\n  "x": null,\n  "n": -1.5e3\n}'
    const t = jsonTokens(text)
    expect(join(t)).toBe(text)
    expect(t.filter((x) => x.kind === 'key').map((x) => x.text)).toEqual(['"id"', '"name"', '"ok"', '"x"', '"n"'])
    expect(t.find((x) => x.kind === 'string')?.text).toBe('"a \\"b\\""')
    expect(t.filter((x) => x.kind === 'number').map((x) => x.text)).toEqual(['42', '-1.5e3'])
    expect(t.find((x) => x.kind === 'literal')?.text).toBe('true')
    expect(t.find((x) => x.kind === 'null')?.text).toBe('null')
  })

  it('string di dalam array bukan key', () => {
    const t = jsonTokens('["a", "b"]')
    expect(t.filter((x) => x.kind === 'string')).toHaveLength(2)
    expect(t.some((x) => x.kind === 'key')).toBe(false)
  })

  it('teks bukan JSON tetap utuh', () => {
    const text = 'ObjectId(abc) tanpa kutip'
    expect(join(jsonTokens(text))).toBe(text)
  })
})

describe('shell values', () => {
  it('unwraps Extended JSON types but leaves strings and other objects alone', () => {
    const doc = { _id: { $oid: '6750a1c2' }, ts: { $date: '2026-12-04T10:31:07Z' }, n: { $numberLong: '12' }, text: '{ "$oid": "x" }', o: { $oid: 'a', b: 1 } }
    const out = shellValues(JSON.stringify(doc, null, 2))
    expect(out).toContain('"_id": ObjectId("6750a1c2")')
    expect(out).toContain('"ts": ISODate("2026-12-04T10:31:07Z")')
    expect(out).toContain('"n": 12')
    expect(out).toContain(JSON.stringify(doc.text))
    expect(join(jsonTokens(out))).toBe(out)
  })
})
