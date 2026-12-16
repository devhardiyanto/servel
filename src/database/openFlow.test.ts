import { describe, expect, it } from 'vitest'
import type { TreeNode } from './api'
import { defaultStep, findDefault } from './openFlow'

const node = (path: string[], kind: TreeNode['kind']): TreeNode => ({ path, name: path[path.length - 1], kind, detail: null, hasChildren: true })

describe('defaultStep', () => {
  const dbs = [node(['acme_shop'], 'database'), node(['analytics'], 'database'), node(['\u0001system'], 'group')]
  it('picks the connection database', () => expect(defaultStep(dbs, 0, 'analytics')?.name).toBe('analytics'))
  it('stops when several databases and none preferred', () => expect(defaultStep(dbs, 0, null)).toBeNull())
  it('picks the only database and never a group at the top', () => {
    expect(defaultStep([dbs[0], dbs[2]], 0, '')?.name).toBe('acme_shop')
    expect(defaultStep([dbs[2]], 0, null)).toBeNull()
  })
  it('prefers the Tables group, then public', () => {
    expect(defaultStep([node(['a', 'views'], 'group'), node(['a', 'Tables'], 'group')], 1, null)?.name).toBe('Tables')
    expect(defaultStep([node(['a', 'audit'], 'schema'), node(['a', 'public'], 'schema')], 1, null)?.name).toBe('public')
    expect(defaultStep([node(['a', 'audit'], 'schema'), node(['a', 'sales'], 'schema')], 1, null)).toBeNull()
  })
})

describe('findDefault', () => {
  const tree: Record<string, TreeNode[]> = {
    '': [node(['acme'], 'database')],
    acme: [node(['acme', 'public'], 'schema')],
    'acme/public': [node(['acme', 'public', 'tables'], 'group')],
    'acme/public/tables': [node(['acme', 'public', 'tables', 'orders'], 'table')],
  }
  it('walks a Postgres tree to Tables and opens the schema overview', async () => {
    const loaded: string[] = []
    const view = await findDefault(async (p) => { loaded.push(p.join('/')); return tree[p.join('/')] ?? null }, 'acme')
    expect(view.expand.map((p) => p.join('/'))).toEqual(['acme', 'acme/public', 'acme/public/tables'])
    expect(view.overview?.name).toBe('public')
    expect(loaded).toContain('acme/public/tables')
  })
  it('stops at a failed load', async () => {
    const view = await findDefault(async (p) => (p.length ? null : tree['']), null)
    expect(view.expand).toEqual([['acme']])
    expect(view.overview?.name).toBe('acme')
  })
})
