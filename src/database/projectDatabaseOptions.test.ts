import { describe, expect, it } from 'vitest'
import { connectionMenu, sectionOptions, tableOptions } from './projectDatabaseOptions'

describe('projectDatabaseOptions', () => {
  it('menu koneksi: Edit hanya bila ada koneksi, aksi nonaktif saat sibuk', () => {
    expect(connectionMenu(false, false).map((i) => i.id)).toEqual(['env', 'manual', 'environment'])
    const busy = connectionMenu(true, true)
    expect(busy.map((i) => i.id)).toEqual(['edit', 'env', 'manual', 'environment'])
    expect(busy.filter((i) => i.disabled).map((i) => i.id)).toEqual(['edit', 'env', 'manual'])
  })

  it('Structure nonaktif tanpa tabel, Explain hanya dengan rencana', () => {
    expect(sectionOptions(false, false).find((o) => o.value === 'structure')?.disabled).toBe(true)
    expect(sectionOptions(true, true).map((o) => o.value)).toEqual(['data', 'query', 'structure', 'plan'])
  })

  it('tabel lebih dulu, view diberi akhiran', () => {
    const t = (name: string, kind: 'table' | 'view') => ({ database: 'acme_shop', schema: null, name, kind })
    expect(tableOptions([t('v_sales', 'view'), t('orders', 'table')]).map((o) => o.label)).toEqual(['orders', 'v_sales (view)'])
  })
})
