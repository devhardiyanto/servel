import { describe, expect, it } from 'vitest'
import { WELCOME, type Tab } from './databaseState'
import { pinTab, placeTab } from './tabPlacement'

const table = (name: string, preview = false): Tab => ({ id: 't:' + name, kind: 'table', title: name, connId: 'c1', preview: preview || undefined })
const any = () => true

describe('placeTab', () => {
  it('replaces a lone Welcome tab', () => {
    const r = placeTab([WELCOME], table('orders'), any)
    expect(r.tabs.map((t) => t.id)).toEqual(['t:orders'])
    expect(r.replaced).toBe('welcome')
  })

  it('keeps Welcome when other tabs are open', () => {
    const r = placeTab([WELCOME, table('a')], table('b'), any)
    expect(r.tabs.map((t) => t.id)).toEqual(['welcome', 't:a', 't:b'])
  })

  it('swaps the preview tab in place', () => {
    const r = placeTab([table('a'), table('b', true), table('c')], table('d', true), any)
    expect(r.tabs.map((t) => t.id)).toEqual(['t:a', 't:d', 't:c'])
    expect(r.replaced).toBe('t:b')
    expect(r.active).toBe('t:d')
  })

  it('keeps a preview tab that has unsaved work', () => {
    const r = placeTab([table('a', true)], table('b', true), (id) => id !== 't:a')
    expect(r.tabs.map((t) => t.id)).toEqual(['t:a', 't:b'])
    expect(r.replaced).toBeUndefined()
  })

  it('pins a preview tab opened again without preview', () => {
    const r = placeTab([table('a', true)], table('a'), any)
    expect(r.tabs[0].preview).toBeUndefined()
  })

  it('does not turn a pinned tab into a preview', () => {
    const r = placeTab([table('a')], table('a', true), any)
    expect(r.tabs[0].preview).toBeUndefined()
    expect(r.tabs).toHaveLength(1)
  })

  it('opens a pinned tab next to an existing preview', () => {
    const r = placeTab([table('a', true)], table('b'), any)
    expect(r.tabs.map((t) => [t.id, !!t.preview])).toEqual([['t:a', true], ['t:b', false]])
  })
})

describe('pinTab', () => {
  it('clears the preview flag once', () => {
    const tabs = [table('a', true)]
    expect(pinTab(tabs, 't:a')).toBe(true)
    expect(pinTab(tabs, 't:a')).toBe(false)
    expect(tabs[0].preview).toBeUndefined()
  })
})
