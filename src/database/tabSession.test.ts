import { describe, expect, it, vi } from 'vitest'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))
import { readTabs, saveTabs } from './tabSession'
import type { Tab } from './store'

const table = { database: 'acme_shop', schema: null, name: 'invoices', kind: 'table' as const }
const tab = (over: Partial<Tab>): Tab => ({ id: 't:a', kind: 'table', title: 'invoices', connId: 'a', table, ...over })

describe('last tabs', () => {
  it('keeps addresses only, without previews or unsaved SQL', () => {
    const saved = saveTabs([tab({}), tab({ id: 'p', preview: true }), tab({ id: 'q1', kind: 'query', queryText: 'SELECT secret' }),
      tab({ id: 'q2', kind: 'query', queryPath: '/home/dev/a.sql', queryText: 'SELECT secret', queryDatabase: 'acme_shop' })], 't:a')
    expect(saved.tabs.map((t) => t.id)).toEqual(['t:a', 'q2'])
    expect(JSON.stringify(saved)).not.toContain('secret')
  })
  it('skips removed connections and damaged data', () => {
    const raw = JSON.stringify(saveTabs([tab({}), tab({ id: 't:b', connId: 'b' }), tab({ id: 's', kind: 'settings', connId: null })], 's'))
    expect(readTabs(raw, (id) => id === 'a')).toMatchObject({ active: 's', tabs: [{ id: 't:a' }, { id: 's' }] })
    expect(readTabs('{', () => true).tabs).toEqual([])
    expect(readTabs(null, () => true).tabs).toEqual([])
    expect(readTabs('{"active":"x","tabs":[{"kind":"table","id":"t","title":"x","connId":"a"}]}', () => true).tabs).toEqual([])
  })
})
