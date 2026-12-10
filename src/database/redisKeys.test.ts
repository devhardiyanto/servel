import { describe, expect, it } from 'vitest'
import { groupRedisKeys } from './redisKeys'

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
