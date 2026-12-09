import { describe, expect, it } from 'vitest'
import { flameDepth, formatUs, layoutFlame, relPath, secondsLeft, share, shortName, sortFunctions, type ProfileFunc } from './profile'

const f = (name: string, calls: number, incl: number, excl: number, own = false): ProfileFunc => ({ name, calls, incl, excl, file: null, line: null, own })

describe('profile utils', () => {
  it('formats microseconds', () => {
    expect(formatUs(690_000)).toBe('690 ms')
    expect(formatUs(4_200)).toBe('4.2 ms')
    expect(formatUs(400)).toBe('0.40 ms')
    expect(formatUs(1_250_000)).toBe('1.3 s')
    expect(formatUs(0)).toBe('0 ms')
  })

  it('computes share of total', () => {
    expect(share(261, 690)).toBe(38)
    expect(share(5, 0)).toBe(0)
    expect(share(900, 600)).toBe(100)
  })

  it('sorts and filters functions', () => {
    const list = [f('main()', 1, 690, 4), f('PDOStatement::execute', 27, 261, 261), f('App\\Http\\Controllers\\InvoiceController::index', 1, 471, 3, true)]
    expect(sortFunctions(list, 'incl').map((x) => x.calls)).toEqual([1, 1, 27])
    expect(sortFunctions(list, 'excl')[0].name).toBe('PDOStatement::execute')
    expect(sortFunctions(list, 'calls')[0].calls).toBe(27)
    expect(sortFunctions(list, 'incl', 'invoice').length).toBe(1)
    expect(sortFunctions(list, 'incl', '', true).map((x) => x.name)).toEqual(['App\\Http\\Controllers\\InvoiceController::index'])
    // Tidak mengubah array asal.
    expect(list[0].name).toBe('main()')
  })

  it('shortens names for flame boxes', () => {
    expect(shortName('Illuminate\\Database\\Connection::select')).toBe('Connection::select')
    expect(shortName('main()')).toBe('main()')
    expect(shortName('App\\helper')).toBe('helper')
  })

  it('lays out flame rects in pixels and drops tiny ones', () => {
    const p = { total: 1000, names: ['main()', 'a', 'b'], flame: [{ n: 0, d: 0, x: 0, w: 1000 }, { n: 1, d: 1, x: 0, w: 600 }, { n: 2, d: 1, x: 600, w: 1 }] }
    const r = layoutFlame(p, 500)
    expect(r.map((x) => [x.name, x.x, x.w])).toEqual([['main()', 0, 500], ['a', 0, 300]])
    expect(flameDepth(r)).toBe(2)
    expect(layoutFlame({ total: 0, names: [], flame: [] }, 500)).toEqual([])
  })

  it('makes paths relative to the project', () => {
    expect(relPath('C:\\dev\\acme-shop\\app\\X.php', 'C:\\dev\\Acme-Shop\\')).toBe('app\\X.php')
    expect(relPath('/srv/acme-shop-2/app/X.php', '/srv/acme-shop')).toBe('/srv/acme-shop-2/app/X.php')
    expect(relPath('/srv/x.php', '')).toBe('/srv/x.php')
  })

  it('counts armed seconds left', () => {
    expect(secondsLeft({ id: '1', path: '', skipAssets: true, expires: 1000 }, 900_000)).toBe(100)
    expect(secondsLeft({ id: '1', path: '', skipAssets: true, expires: 1000 }, 2_000_000)).toBe(0)
  })
})
