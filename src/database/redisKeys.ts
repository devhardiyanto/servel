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

export const redisKinds = ['string', 'hash', 'list', 'set', 'zset', 'stream']

/** Label pendek di pohon key: `STR`, `HASH`, `ZSET`. */
export const kindBadge = (kind: string) => kind === 'string' ? 'STR' : kind.toUpperCase()

const UNITS: Record<string, string> = { hash: 'field', list: 'item', set: 'member', zset: 'member', stream: 'entry' }
export function valueSummary(kind: string, length: number, bytes: number | null): string {
  const unit = UNITS[kind]
  const plural = unit === 'entry' ? 'entries' : `${unit}s`
  const size = bytes === null ? '' : bytes < 1024 ? `${bytes} B` : bytes < 1024 ** 2 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 ** 2).toFixed(1)} MB`
  const count = unit ? `${length.toLocaleString('en-US')} ${length === 1 ? unit : plural}` : `${length.toLocaleString('en-US')} characters`
  return size ? `${count} · ${size}` : count
}

/** Balasan seperti redis-cli. Teks status (OK, PONG) tidak bisa dibedakan dari string, jadi hanya itu yang tanpa kutip. */
export function replyText(value: unknown, indent = ''): string {
  if (value === null || value === undefined) return '(nil)'
  if (typeof value === 'number') return Number.isInteger(value) ? `(integer) ${value}` : String(value)
  if (typeof value === 'boolean') return `(${value})`
  if (typeof value === 'string') return value === 'OK' || value === 'PONG' ? value : JSON.stringify(value)
  if (!Array.isArray(value)) return JSON.stringify(value)
  if (!value.length) return '(empty array)'
  const width = String(value.length).length
  return value.map((item, i) => {
    const label = `${String(i + 1).padStart(width)}) `
    return (i ? indent : '') + label + replyText(item, indent + ' '.repeat(label.length))
  }).join('\n')
}

/** Baris tabel yang cocok dengan filter, dengan nomor aslinya. */
export function matchingRows(rows: unknown[], filter: string): { no: number; row: unknown }[] {
  const q = filter.trim().toLowerCase()
  return rows.map((row, i) => ({ no: i + 1, row })).filter(({ row }) => !q || (typeof row === 'string' ? row : JSON.stringify(row)).toLowerCase().includes(q))
}
