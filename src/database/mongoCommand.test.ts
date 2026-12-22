import { describe, expect, it } from 'vitest'
import { extendedText, mongoCommand, mongoRange } from './mongoCommand'

const q = { filter: '', sort: '', projection: '', offset: 0, limit: 50 }

describe('MongoDB footer', () => {
  it('writes the matching shell command', () => {
    expect(mongoCommand('errors', { ...q, filter: '{ "status": {\n "$gte": 500 } }', sort: '{ "ts": -1 }' })).toBe('db.errors.find({ "status": { "$gte": 500 } }).sort({ "ts": -1 }).limit(50)')
    expect(mongoCommand('job-runs', { ...q, filter: '{}', projection: '{ "_id": 1 }', offset: 50 })).toBe('db.getCollection("job-runs").find({}, { "_id": 1 }).skip(50).limit(50)')
    expect(mongoCommand('errors', q)).toBe('db.errors.find().limit(50)')
  })
  it('unwraps simple Extended JSON values', () => {
    expect(extendedText({ $oid: '6750a1c2' })).toBe('6750a1c2')
    expect(extendedText({ $date: { $numberLong: '12' } })).toBe('12')
    expect(extendedText({ a: { $oid: 'x' } })).toBe('{"a":{"$oid":"x"}}')
    expect(extendedText(null)).toBe('null')
  })
  it('shows the range with a total only when it is known', () => {
    const documents = Array.from({ length: 50 }, () => '{}')
    expect(mongoRange({ ...q, offset: 1000 }, { documents, hasMore: true, total: 1204, ms: 1 })).toBe('1,001–1,050 of 1,204')
    expect(mongoRange(q, { documents, hasMore: true, total: null, ms: 1 })).toBe('1–50')
    expect(mongoRange(q, { documents: [], hasMore: false, total: 0, ms: 1 })).toBe('0 documents')
  })
})
