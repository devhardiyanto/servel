import type { RedisKey } from './api'

export interface RedisBranch {
  path: string
  name: string
  keys: RedisKey[]
  groups: Map<string, RedisBranch>
  count: number
}

export function groupRedisKeys(keys: Iterable<RedisKey>): RedisBranch {
  const root: RedisBranch = { path: '', name: '', keys: [], groups: new Map(), count: 0 }
  for (const key of keys) {
    const parts = key.name.split(':')
    let current = root
    root.count++
    // Keep arbitrarily deep keys usable without deep recursive rendering.
    for (const part of parts.slice(0, Math.min(parts.length - 1, 16))) {
      let branch = current.groups.get(part)
      if (!branch) {
        branch = { path: current.path + part + ':', name: part || '(empty)', keys: [], groups: new Map(), count: 0 }
        current.groups.set(part, branch)
      }
      branch.count++
      current = branch
    }
    current.keys.push(key)
  }
  return root
}
