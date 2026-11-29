// Fungsi murni fitur AR, AS, AV, AT (dumps, inspector, mail, new project).
import { describe, expect, it } from 'vitest'
import { filterDumps, keyLabel, nodeHead, nodeNote, isOpenable, type DumpNode } from './dumps'
import { repeatedQueries, summarize, summaryLine, formatBinding, type InspectBatch } from './inspector'
import { formatAddress, formatAddresses, formatSize, safeSrcdoc } from './mail'
import { TEMPLATES, templateInfo } from './newProject'

describe('dumps', () => {
  const items = [
    { text: 'array:1 ["id" => 42]', file: '/home/dev/shop/routes/web.php', request: { method: 'GET', uri: '/users' }, command: null },
    { text: '"queued"', file: null, request: null, command: 'artisan queue:work' },
    { text: 'null', file: null, request: null, command: null },
  ]

  it('filters by origin and text', () => {
    expect(filterDumps(items, 'all', '')).toHaveLength(3)
    expect(filterDumps(items, 'request', '')).toEqual([items[0]])
    expect(filterDumps(items, 'command', '')).toEqual([items[1]])
    expect(filterDumps(items, 'all', 'WEB.PHP')).toEqual([items[0]])
    expect(filterDumps(items, 'all', 'queue')).toEqual([items[1]])
    expect(filterDumps(items, 'command', 'users')).toEqual([])
  })

  it('labels keys like CliDumper', () => {
    const n = (kt: DumpNode['kt'], k = 'name'): DumpNode => ({ t: 'null', k, kt })
    expect(keyLabel(n('index', '0'))).toBe('0 =>')
    expect(keyLabel(n('key', 'id'))).toBe('"id" =>')
    expect(keyLabel(n('public'))).toBe('+name:')
    expect(keyLabel(n('protected'))).toBe('#name:')
    expect(keyLabel(n('private'))).toBe('-name:')
    expect(keyLabel({ t: 'int', v: '1' })).toBe('')
  })

  it('describes nodes and what was cut', () => {
    expect(nodeHead({ t: 'array', n: 3 })).toBe('array:3')
    expect(nodeHead({ t: 'object', c: 'App\\User', id: 12 })).toBe('App\\User #12')
    expect(nodeHead({ t: 'string', v: 'Ana' })).toBe('"Ana"')
    expect(nodeNote({ t: 'string', v: 'x', len: 60, cut: 40 })).toBe('60 chars, 40 not shown')
    expect(nodeNote({ t: 'array', n: 9, more: 2, deep: true })).toContain('2 more not shown')
    expect(isOpenable({ t: 'array', n: 0, ch: [] })).toBe(false)
    expect(isOpenable({ t: 'array', n: 1, deep: true })).toBe(true)
  })
})

describe('inspector', () => {
  const batch: InspectBatch = {
    id: 'a1',
    time: 1,
    ms: 40,
    request: { method: 'GET', uri: '/posts' },
    command: null,
    status: 200,
    dropped: 0,
    events: [
      ...[1, 2, 3].map((i) => ({ type: 'query' as const, at: i, sql: 'select * from users where id = ?', bindings: [i], ms: 1.25 })),
      { type: 'query', at: 5, sql: 'select * from posts', bindings: [], ms: 2 },
      { type: 'log', at: 6, level: 'warning', message: 'slow' },
    ],
  }

  it('flags repeated queries as possible N+1', () => {
    const r = repeatedQueries(batch.events)
    expect([...r.entries()]).toEqual([['select * from users where id = ?', 3]])
    expect(repeatedQueries(batch.events, 4).size).toBe(0)
  })

  it('summarizes a request', () => {
    const s = summarize(batch)
    expect(s).toMatchObject({ title: 'GET /posts', queries: 4, queryMs: 5.75, nPlusOne: 1, logs: 1, failed: false })
    expect(summaryLine(s)).toBe('4 queries (5.75 ms) · 1 possible N+1 · 1 log')
    expect(summarize({ ...batch, status: 500 }).failed).toBe(true)
    expect(summarize({ ...batch, request: { job: 'App\\Jobs\\SendInvoice' } }).title).toBe('App\\Jobs\\SendInvoice')
    expect(summaryLine(summarize({ ...batch, events: [] }))).toBe('Nothing recorded')
  })

  it('formats bindings', () => {
    expect(formatBinding('ana')).toBe("'ana'")
    expect(formatBinding(null)).toBe('null')
    expect(formatBinding(3)).toBe('3')
  })
})

describe('mail', () => {
  it('formats addresses and sizes', () => {
    expect(formatAddress({ Name: 'Ana', Address: 'ana@example.com' })).toBe('Ana <ana@example.com>')
    expect(formatAddress({ Name: '', Address: 'ana@example.com' })).toBe('ana@example.com')
    expect(formatAddresses([{ Address: 'a@example.com' }, { Address: 'b@example.com' }])).toBe('a@example.com, b@example.com')
    expect(formatSize(512)).toBe('512 B')
    expect(formatSize(1536)).toBe('1.5 KB')
    expect(formatSize(3 * 1024 * 1024)).toBe('3.0 MB')
  })

  it('wraps message HTML with a CSP that blocks remote content', () => {
    const doc = safeSrcdoc('<p>Hi</p><img src="https://tracker.example.com/x.gif">')
    expect(doc.indexOf('Content-Security-Policy')).toBeLessThan(doc.indexOf('<p>Hi</p>'))
    expect(doc).toContain("default-src 'none'")
    expect(doc).toContain('img-src data:')
    expect(doc).not.toContain('script-src')
  })
})

describe('new project templates', () => {
  it('previews the official commands', () => {
    expect(TEMPLATES.map((t) => t.id)).toEqual(['laravel', 'vue', 'nuxt', 'go', 'python'])
    expect(templateInfo('vue').preview('docs-site', false)[0]).toBe('npm create --yes vite@latest docs-site -- --template vue-ts --no-interactive')
    expect(templateInfo('go').preview('Billing-Worker', false)[0]).toBe('go mod init billing-worker')
    expect(templateInfo('python').preview('api', true)[0]).toBe('uv init api --app --no-workspace')
    expect(templateInfo('python').preview('api', false)).toContain('python -m venv .venv')
  })
})
