import { describe, expect, it } from 'vitest'
import { fillUri, filterRoutes, middlewareList, routeUrl, shortAction, uriParams, type Route } from './laravelTools'

const r = (methods: string[], uri: string, action: string, middleware: string[], extra: Partial<Route> = {}): Route => ({
  methods, uri, name: null, domain: null, action, middleware, package: false, ...extra,
})

const routes: Route[] = [
  r(['GET'], '/invoices', 'App\\Http\\Controllers\\InvoiceController@index', ['web', 'auth'], { name: 'invoices.index' }),
  r(['POST'], '/invoices', 'App\\Http\\Controllers\\InvoiceController@store', ['web', 'auth']),
  r(['PATCH'], '/invoices/{invoice}', 'App\\Http\\Controllers\\InvoiceController@update', ['web', 'auth', 'team']),
  r(['GET'], '/login', 'Laravel\\Fortify\\Http\\Controllers\\AuthenticatedSessionController@create', ['web'], { package: true }),
]

describe('laravel tools', () => {
  it('filters by method, text, middleware and packages', () => {
    const base = { method: 'all' as const, text: '', middleware: '', hidePackages: false }
    expect(filterRoutes(routes, base)).toHaveLength(4)
    expect(filterRoutes(routes, { ...base, method: 'PUT' }).map((x) => x.uri)).toEqual(['/invoices/{invoice}'])
    expect(filterRoutes(routes, { ...base, text: 'invoices.index' })).toHaveLength(1)
    expect(filterRoutes(routes, { ...base, text: 'invoice store' })).toHaveLength(1)
    expect(filterRoutes(routes, { ...base, middleware: 'team' })).toHaveLength(1)
    expect(filterRoutes(routes, { ...base, hidePackages: true })).toHaveLength(3)
    expect(middlewareList(routes)).toEqual(['auth', 'team', 'web'])
  })

  it('shortens actions and fills URI parameters', () => {
    expect(shortAction('App\\Http\\Controllers\\Api\\InvoiceController@index')).toBe('Api\\InvoiceController@index')
    expect(uriParams('/invoices/{invoice}/lines/{line?}')).toEqual(['invoice', 'line?'])
    expect(fillUri('/invoices/{invoice}/lines/{line?}', { invoice: '1' })).toBe('/invoices/1/lines')
    expect(fillUri('/invoices/{invoice}', {})).toBeNull()
    expect(fillUri('/search/{q}', { q: 'a b' })).toBe('/search/a%20b')
    expect(fillUri('/{slug?}', {})).toBe('/')
    expect(routeUrl('/invoices/1', 8801, null)).toBe('http://localhost:8801/invoices/1')
    expect(routeUrl('/x', 8801, 'shop.test')).toBe('http://shop.test/x')
    expect(routeUrl('/x', 8801, '{tenant}.shop.test')).toBe('http://localhost:8801/x')
  })
})
