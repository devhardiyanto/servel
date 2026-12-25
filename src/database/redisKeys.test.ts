import { describe, expect, it } from 'vitest'
import { groupRedisKeys, matchingRows, replyText, valueSummary } from './redisKeys'

describe('kelompok kunci Redis', () => {
  it('menghitung cabang bertingkat dan mempertahankan kunci dengan prefiks yang sama', () => {
    const keys = [
      { token: '1', name: 'user:18:profile', kind: 'hash' },
      { token: '2', name: 'user:18', kind: 'string' },
      { token: '3', name: ':session:', kind: 'set' },
      { token: '4', name: 'status', kind: 'string' },
    ]
    const tree = groupRedisKeys(keys)
    expect(tree.count).toBe(4)
    expect(tree.keys).toEqual([keys[3]])
    const user = tree.groups.get('user')!
    expect(user.count).toBe(2)
    expect(user.keys).toEqual([keys[1]])
    expect(user.groups.get('18')?.keys).toEqual([keys[0]])
    expect(tree.groups.get('')?.groups.get('session')?.keys).toEqual([keys[2]])
  })
})

describe('value view', () => {
  it('prints replies like redis-cli', () => {
    expect(replyText(3542)).toBe('(integer) 3542')
    expect(replyText(null)).toBe('(nil)')
    expect(replyText('OK')).toBe('OK')
    expect(replyText(['name', ['a', 1]])).toBe('1) "name"\n2) 1) "a"\n   2) (integer) 1')
  })
  it('summarizes size and keeps original row numbers when filtering', () => {
    expect(valueSummary('hash', 5, 412)).toBe('5 fields · 412 B')
    expect(valueSummary('stream', 1, 2048)).toBe('1 entry · 2.0 KB')
    expect(valueSummary('string', 1200, null)).toBe('1,200 characters')
    expect(matchingRows([['name', 'x'], ['Plan', 'team']], 'plan')).toEqual([{ no: 2, row: ['Plan', 'team'] }])
  })
})
