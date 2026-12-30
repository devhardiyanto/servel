import { describe, expect, it } from 'vitest'
import type { Column, Connection, TestResult } from './api'
import {
  cleanAdvanced, connectionUrl, filterTypes, groupConnections, groupNames, isRemote, matchesConnection, parseConnectionUrl, recentConnections, validateAdvanced, validateInput, blankInput,
} from './connections'
import { base64ToHex, cellText, formatBytes, needsViewer, parseInput, prettyJson, sameValue, nonFinite } from './cells'
import {
  addInsert, emptyBuffer, isDeleted, pendingValue, removeInsert, setCell, setInsertCell, summarize, summaryText, toChanges, toggleDelete,
} from './editBuffer'
import { formatOrderBy, formatWhere, parseOrderBy, parseWhere, toggleSort, withFilter } from './filterText'
import { clockTime, formatCountdown, isLocked, remainingMs, retryDelay, toMs } from './timing'
import { errorDetails, errorLine, errorView, stepRows } from './errors'
import { fileExtension, formatPage, pageRowIndices, toCsv, toInsert, toJson, toMarkdown, validDelimiter } from './exportText'

function conn(p: Partial<Connection> & { id: string; name: string }): Connection {
  return {
    kind: 'mysql', host: '127.0.0.1', port: 3306, user: 'root', database: 'app', hasPassword: false, production: false, color: null,
    group: null, tunnel: null, tls: 'off', source: 'saved', projectId: null, projectName: null, envFile: null, serverVersion: null, lastUsed: null, ...p,
  }
}

const col = (name: string, type = 'varchar(20)', pk = false): Column =>
  ({ name, type, nullable: true, primaryKey: pk, autoIncrement: pk, default: null, editable: true })

describe('filter Infinity dan NaN (CR-147-02)', () => {
  it('tanpa kutip angka, dengan kutip teks, dan keduanya bertahan bolak-balik', () => {
    const float = [
      { column: 'score', op: 'eq' as const, value: '-Infinity', float: true },
      { column: 'score', op: 'ne' as const, value: 'NaN', float: true },
      { column: 'score', op: 'in' as const, value: '["1.5",{"float":"-inf"},"Infinity"]' },
    ]
    const text = [{ column: 'score', op: 'eq' as const, value: 'Infinity' }, { column: 'score', op: 'ne' as const, value: 'NaN' }]
    expect(formatWhere(float)).toBe("score = -Infinity AND score != NaN AND score IN (1.5, -inf, 'Infinity')")
    expect(formatWhere(text)).toBe("score = 'Infinity' AND score != 'NaN'")
    for (const f of [float, text]) expect(parseWhere(formatWhere(f))).toEqual({ ok: true, value: f })
  })
  it('semua ejaan yang dikenali nonFinite bisa dibaca lagi dari WHERE (CR-147-05)', () => {
    for (const value of ['inf', 'Infinity', '+inf', '+Infinity', '+INF', '-inf', '-Infinity', 'nan', 'NaN']) {
      expect(nonFinite(value)).not.toBeNull()
      const filters = [
        { column: 'score', op: 'ge' as const, value, float: true },
        { column: 'other', op: 'in' as const, value: JSON.stringify([{ float: value }, '1']) },
      ]
      expect(parseWhere(formatWhere(filters))).toEqual({ ok: true, value: filters })
    }
  })
  it('angka negatif dan kata biasa tidak berubah', () => {
    expect(parseWhere('a = -1.5 AND b = open')).toEqual({ ok: true, value: [{ column: 'a', op: 'eq', value: '-1.5' }, { column: 'b', op: 'eq', value: 'open' }] })
    expect(parseWhere('a = -info').ok).toBe(false)
    expect(parseWhere('a = +info').ok).toBe(false)
  })
})

describe('groupConnections', () => {
  const list = [
    conn({ id: 'a', name: 'logs' }),
    conn({ id: 'b', name: 'acme-shop · staging', source: 'linked', projectId: 'shop', projectName: 'acme-shop', envFile: '.env.staging' }),
    conn({ id: 'c', name: 'acme-shop · Default', source: 'linked', projectId: 'shop', projectName: 'acme-shop', envFile: '.env' }),
    conn({ id: 'd', name: 'acme-api', source: 'linked', projectId: 'api', projectName: 'acme-api', envFile: '.env' }),
    conn({ id: 'e', name: 'Analytics', group: 'Saved' }),
    conn({ id: 'f', name: 'reporting', source: 'import' }),
    conn({ id: 'g', name: 'cache', group: 'Ops' }),
  ]
  it('puts project connections first, Default env before others', () => {
    const g = groupConnections(list)
    expect(g.map((x) => x.label)).toEqual(['acme-api', 'acme-shop', 'Saved', 'Imported'])
    expect(g[0].items.map((c) => c.id)).toEqual(['d'])
    expect(g[1].items.map((c) => c.id)).toEqual(['c', 'b'])
    expect(g[2].items.map((c) => c.name)).toEqual(['Analytics', 'cache', 'logs'])
    expect(g[2].hint).toBe('3')
    expect(groupConnections(list, 'folder').map(g => g.label)).toEqual(['Ops', 'Saved', 'Imported'])
    expect(groupConnections(list, 'type').map(g => g.label)).toEqual(['MySQL'])
  })
  it('skips empty groups', () => {
    expect(groupConnections([list[0]]).map((x) => x.id)).toEqual(['saved'])
    expect(groupConnections([])).toEqual([])
  })
  it('lists group names with Saved first', () => {
    expect(groupNames(list)).toEqual(['Saved', 'Ops'])
  })
  it('sorts recent by last use', () => {
    const r = recentConnections([conn({ id: 'x', name: 'x', lastUsed: 5 }), conn({ id: 'y', name: 'y', lastUsed: 9 }), conn({ id: 'z', name: 'z' })])
    expect(r.map((c) => c.id)).toEqual(['y', 'x'])
  })
  it('filters by name, host and project', () => {
    expect(matchesConnection(list[1], 'ACME')).toBe(true)
    expect(matchesConnection(list[0], 'acme')).toBe(false)
  })
  it('marks remote hosts and tunnels', () => {
    expect(isRemote(conn({ id: 'r', name: 'r', host: 'db.acme.internal' }))).toBe(true)
    expect(isRemote(conn({ id: 'r', name: 'r', host: 'localhost' }))).toBe(false)
    expect(isRemote(conn({ id: 'r', name: 'r', kind: 'sqlite', host: '' }))).toBe(false)
  })
})

describe('connection URLs and types', () => {
  it('parses a postgres URL with password', () => {
    expect(parseConnectionUrl('postgresql://readonly:p%40ss@pg.analytics.internal:5432/analytics?sslmode=require')).toEqual({
      kind: 'postgres', host: 'pg.analytics.internal', port: 5432, user: 'readonly', password: 'p@ss', database: 'analytics',
    })
  })
  it('parses mysql without port and sqlite paths', () => {
    expect(parseConnectionUrl('mysql://root@localhost/acme_shop')).toMatchObject({ kind: 'mysql', host: 'localhost', port: null, user: 'root', password: null })
    expect(parseConnectionUrl('sqlite:///home/dev/data/app.db')?.database).toBe('/home/dev/data/app.db')
    expect(parseConnectionUrl('sqlite://C:/Users/dev/app.db')?.database).toBe('C:/Users/dev/app.db')
  })
  it('rejects unknown text', () => {
    expect(parseConnectionUrl('hello')).toBeNull()
    expect(parseConnectionUrl('ftp://x')).toBeNull()
  })
  it('builds a URL without the password', () => {
    expect(connectionUrl({ kind: 'postgres', host: 'h', port: 5432, user: 'u', database: 'd' })).toBe('postgres://u@h:5432/d')
    expect(connectionUrl({ kind: 'sqlite', host: '', port: null, user: '', database: 'C:\\Users\\dev\\app.db' })).toBe('sqlite:///C:/Users/dev/app.db')
  })
  it('searches types across categories', () => {
    expect(filterTypes('keyValue', 'post').map((t) => t.id)).toEqual(['postgres'])
    expect(filterTypes('relational', '').every((t) => t.category === 'relational')).toBe(true)
  })
  it('validates the form', () => {
    const i = blankInput('mysql')
    expect(validateInput(i)).toMatch(/name/)
    expect(validateInput({ ...i, name: 'x' })).toBeNull()
    expect(validateInput({ ...i, name: 'x', port: 70000 })).toMatch(/Port/)
    expect(validateInput({ ...blankInput('sqlite'), name: 'x' })).toMatch(/file/)
    expect(validateInput({ ...i, name: 'x', tunnel: { kind: 'ssh', host: 'b', port: 22, user: 'deploy', auth: 'key', keyPath: null, hasSecret: false } })).toMatch(/key/)
  })
})

describe('cells', () => {
  it('formats values for the grid', () => {
    expect(cellText(null)).toBe('NULL')
    expect(cellText(true)).toBe('true')
    expect(cellText({ binary: 2048 })).toBe('binary · 2 KB')
    expect(cellText({ truncated: 'abc', length: 9000 })).toBe('abc…')
    expect(cellText('a\nb')).toBe('a↵b')
  })
  it('knows which cells need the viewer', () => {
    expect(needsViewer({ binary: 1 })).toBe(true)
    expect(needsViewer('short')).toBe(false)
    expect(needsViewer('two\nlines')).toBe(true)
  })
  it('parses input by column type', () => {
    expect(parseInput('18', { type: 'bigint' })).toBe(18)
    expect(parseInput('99999999999999999999', { type: 'bigint' })).toBe('99999999999999999999')
    expect(parseInput('120.00', { type: 'decimal(10,2)' })).toBe('120.00')
    expect(parseInput('1.5', { type: 'double' })).toBe(1.5)
    expect(parseInput('true', { type: 'boolean' })).toBe(true)
    expect(parseInput('1', { type: 'tinyint(1)' })).toBe(1)
    expect(parseInput('open', { type: 'enum' })).toBe('open')
    expect(parseInput('', { type: 'int' })).toBe('')
  })
  it('compares values loosely by text', () => {
    expect(sameValue(18, '18')).toBe(true)
    expect(sameValue(null, '')).toBe(false)
    expect(sameValue({ binary: 1 }, { binary: 1 })).toBe(true)
  })
  it('pretty prints JSON and hex', () => {
    expect(prettyJson('{"a":1}')).toBe('{\n  "a": 1\n}')
    expect(prettyJson('plain')).toBeNull()
    expect(base64ToHex(btoa('AB'))).toBe('00000000  41 42' + ' '.repeat(42) + '  AB')
    expect(formatBytes(1536)).toBe('1.5 KB')
  })
})

describe('edit buffer', () => {
  const cols = [col('id', 'bigint', true), col('status'), col('customer_id', 'bigint')]
  const rows = [[57, 'open', null], [41, 'paid', 7], [28, 'void', 12]]

  it('turns edits into changes in insert, update, delete order', () => {
    const b = emptyBuffer()
    setCell(b, cols, rows[0], 'customer_id', 18)
    setCell(b, cols, rows[1], 'status', 'open')
    toggleDelete(b, cols, rows[2])
    const ins = addInsert(b)
    setInsertCell(b, ins.id, 'status', 'open')
    expect(toChanges(b)).toEqual([
      { op: 'insert', values: { status: 'open' } },
      { op: 'update', key: { id: 57 }, values: { customer_id: 18 } },
      { op: 'update', key: { id: 41 }, values: { status: 'open' } },
      { op: 'delete', key: { id: 28 } },
    ])
    expect(summaryText(summarize(b))).toBe('1 insert · 2 updates · 1 delete')
    expect(summarize(b).total).toBe(4)
  })
  it('drops an edit that returns to the original value', () => {
    const b = emptyBuffer()
    setCell(b, cols, rows[1], 'status', 'open')
    expect(pendingValue(b, cols, rows[1], 'status')).toBe('open')
    setCell(b, cols, rows[1], 'status', 'paid')
    expect(pendingValue(b, cols, rows[1], 'status')).toBeUndefined()
    expect(summarize(b).total).toBe(0)
  })
  it('lets a delete win over an update of the same row', () => {
    const b = emptyBuffer()
    setCell(b, cols, rows[0], 'status', 'x')
    toggleDelete(b, cols, rows[0])
    expect(isDeleted(b, cols, rows[0])).toBe(true)
    expect(toChanges(b)).toEqual([{ op: 'delete', key: { id: 57 } }])
    toggleDelete(b, cols, rows[0])
    expect(toChanges(b)).toEqual([{ op: 'update', key: { id: 57 }, values: { status: 'x' } }])
  })
  it('ignores tables without a primary key', () => {
    const b = emptyBuffer()
    setCell(b, [col('a'), col('b')], ['1', '2'], 'a', '3')
    expect(toChanges(b)).toEqual([])
  })
  it('removes a new row', () => {
    const b = emptyBuffer()
    const i = addInsert(b)
    removeInsert(b, i.id)
    expect(summarize(b).total).toBe(0)
  })
})

describe('WHERE and ORDER BY text', () => {
  it('parses conditions joined with AND', () => {
    const r = parseWhere("status = 'open' and amount >= 10 AND deleted_at IS NULL AND `due at` IS NOT NULL")
    expect(r).toEqual({ ok: true, value: [
      { column: 'status', op: 'eq', value: 'open' },
      { column: 'amount', op: 'ge', value: '10' },
      { column: 'deleted_at', op: 'null', value: null },
      { column: 'due at', op: 'notNull', value: null },
    ] })
  })
  it('maps LIKE patterns and IN lists', () => {
    expect(parseWhere("name LIKE '%ab%' AND code LIKE 'INV%' AND mail LIKE '%.test'")).toEqual({ ok: true, value: [
      { column: 'name', op: 'contains', value: 'ab' },
      { column: 'code', op: 'starts', value: 'INV' },
      { column: 'mail', op: 'ends', value: '.test' },
    ] })
    expect(parseWhere("id IN (1, 2, 'it''s')")).toEqual({ ok: true, value: [{ column: 'id', op: 'in', value: '["1","2","it\'s"]' }] })
  })
  it('membaca kembali filter NOT LIKE dengan karakter wildcard literal', () => {
    const filters = [{ column: 'status', op: 'notContains' as const, value: "50%_off" }]
    const text = formatWhere(filters)
    expect(text).toContain('NOT LIKE')
    expect(parseWhere(text)).toEqual({ ok: true, value: filters })
  })

  it('explains what it cannot read', () => {
    const or = parseWhere("a = 1 OR b = 2")
    expect(or.ok).toBe(false)
    if (!or.ok) expect(or.error).toMatch(/OR/)
    expect(parseWhere("a = 'x").ok).toBe(false)
    expect(parseWhere('a 1').ok).toBe(false)
    expect(parseWhere("a LIKE 'x_y'").ok).toBe(false)
    expect(parseWhere('a = 1 AND').ok).toBe(false)
  })
  it('writes filters back as text that parses to the same filters', () => {
    const f = [
      { column: 'status', op: 'ne' as const, value: "it's" },
      { column: 'n', op: 'lt' as const, value: '5' },
      { column: 'x', op: 'contains' as const, value: 'a' },
      { column: 'id', op: 'in' as const, value: '["1","b"]' },
    ]
    const text = formatWhere(f)
    expect(text).toBe("status != 'it''s' AND n < 5 AND x LIKE '%a%' AND id IN (1, 'b')")
    expect(parseWhere(text)).toEqual({ ok: true, value: f })
  })
  it('replaces the filter of the same column', () => {
    expect(withFilter([{ column: 'a', op: 'eq', value: '1' }], { column: 'a', op: 'null', value: null })).toEqual([{ column: 'a', op: 'null', value: null }])
  })
  it('parses and formats ORDER BY', () => {
    expect(parseOrderBy('due_at DESC, `id` asc')).toEqual({ ok: true, value: [{ column: 'due_at', desc: true }, { column: 'id', desc: false }] })
    expect(parseOrderBy('a b c').ok).toBe(false)
    expect(formatOrderBy([{ column: 'due_at', desc: true }, { column: 'my col', desc: false }])).toBe('due_at DESC, `my col`')
  })
  it('cycles sort on header click, with shift for several columns', () => {
    let s = toggleSort([], 'a', false)
    expect(s).toEqual([{ column: 'a', desc: false }])
    s = toggleSort(s, 'a', false)
    expect(s).toEqual([{ column: 'a', desc: true }])
    s = toggleSort(s, 'b', true)
    expect(s).toEqual([{ column: 'a', desc: true }, { column: 'b', desc: false }])
    s = toggleSort(s, 'a', true)
    expect(s).toEqual([{ column: 'b', desc: false }])
    expect(toggleSort(s, 'c', false)).toEqual([{ column: 'c', desc: false }])
  })
})

describe('timing', () => {
  const now = 1_700_000_000_000
  it('counts down the unlock window', () => {
    const lock = { production: true, unlockedUntil: now + 299_500 }
    expect(formatCountdown(remainingMs(lock, now))).toBe('5:00')
    expect(formatCountdown(59_001)).toBe('1:00')
    expect(formatCountdown(3_600_000)).toBe('1:00:00')
    expect(formatCountdown(-5)).toBe('0:00')
    expect(isLocked(lock, now)).toBe(false)
    expect(isLocked(lock, now + 300_000)).toBe(true)
    expect(isLocked({ production: false, unlockedUntil: null }, now)).toBe(false)
  })
  it('reads seconds or milliseconds', () => {
    expect(toMs(1_700_000_000)).toBe(1_700_000_000_000)
    expect(toMs(now)).toBe(now)
  })
  it('formats the clock and retry delays', () => {
    expect(clockTime(new Date(2026, 0, 1, 9, 5).getTime())).toBe('09:05')
    expect([1, 2, 3, 4, 5].map(retryDelay)).toEqual([2000, 4000, 8000, 15000, 15000])
  })
})

describe('errors', () => {
  const labels = { tunnel: 'SSH', connect: 'Connect', auth: 'Log in', query: 'Query' }
  it('kegagalan DNS menghentikan tes sebelum TCP dan login', () => {
    const result: TestResult = {
      ok: false, serverVersion: null, steps: [{ step: 'dns', ok: false, ms: 45 }],
      error: { kind: 'network', step: 'dns', message: 'Host not found', detail: null },
    }
    expect(stepRows(result, labels, false).map(s => [s.step, s.state])).toEqual([
      ['dns', 'err'], ['connect', 'no'], ['auth', 'no'], ['query', 'no'],
    ])
  })
  it('marks failed and untried steps', () => {
    const r: TestResult = {
      ok: false, serverVersion: null,
      steps: [{ step: 'tunnel', ok: true, ms: 140 }, { step: 'connect', ok: false, ms: 5000 }],
      error: { kind: 'timeout', message: 'timed out after 5 s', detail: null, step: 'connect' },
    }
    expect(stepRows(r, labels, true).map((s) => [s.step, s.state, s.note])).toEqual([
      ['tunnel', 'ok', '140 ms'], ['connect', 'err', 'timed out after 5 s'], ['auth', 'no', 'not tried'], ['query', 'no', 'not tried'],
    ])
  })
  it('hides the tunnel step without a tunnel and lists passing steps', () => {
    const r: TestResult = { ok: true, serverVersion: 'MySQL 8.4', steps: [{ step: 'connect', ok: true, ms: 3 }, { step: 'auth', ok: true, ms: 4 }, { step: 'query', ok: true, ms: 1 }], error: null }
    expect(stepRows(r, labels, false).map((s) => s.state)).toEqual(['ok', 'ok', 'ok'])
  })
  it('picks an action per error kind', () => {
    const e = (kind: 'auth' | 'network' | 'tunnel' | 'locked' | 'keyring') => errorView({ kind, message: '', detail: null, step: null }, 'analytics').primary
    expect([e('auth'), e('network'), e('tunnel'), e('locked'), e('keyring')]).toEqual(['editConnection', 'retry', 'tunnelSettings', 'unlock', 'editConnection'])
    expect(errorDetails({ kind: 'auth', message: 'denied', detail: 'ERROR 1045', step: 'auth' }, 'Connect to x')).toBe('Connect to x\nKind: auth\nMessage: denied\nStep: auth\nDetail: ERROR 1045')
  })
})

describe('export text', () => {
  const cols = [col('id', 'int', true), col('note')]
  const rows = [[1, 'a,b'], [2, null], [3, 'say "hi"']]
  it('writes CSV with quoting', () => {
    expect(toCsv(cols, rows)).toBe('id,note\r\n1,"a,b"\r\n2,\r\n3,"say ""hi"""')
  })
  it('writes JSON and INSERT', () => {
    expect(JSON.parse(toJson(cols, rows))[1]).toEqual({ id: 2, note: null })
    expect(toInsert('notes', cols, [[1, "it's"]], 'postgres')).toBe(`INSERT INTO "notes" ("id", "note") VALUES (1, 'it''s');`)
  })
})

describe('export Markdown and selected rows (KD-D4)', () => {
  const cols = [{ name: 'id' }, { name: 'note' }] as never[]
  it('writes a Markdown table like the backend', () => {
    expect(toMarkdown(cols, [[1, 'a|b\nc'], [2, null]])).toBe('| id | note |\n| --- | --- |\n| 1 | a\\|b<br>c |\n| 2 | NULL |')
  })
  it('maps grid rows to page rows', () => {
    expect(pageRowIndices([3, 0, 1], 1)).toEqual([0, 2])
    expect(pageRowIndices([2, 0], 0)).toEqual([0, 2])
  })
  it('names file extensions', () => {
    expect(fileExtension('markdown')).toBe('md')
    expect(fileExtension('xlsx')).toBe('xlsx')
    expect(fileExtension('insert')).toBe('sql')
  })
})

describe('connection options and CSV options (v3.39.15)', () => {
  it('drops empty options and options another engine does not have', () => {
    const a = { timeoutSecs: 60, charset: 'utf8', initSql: ' SET a = 1; ' }
    expect(cleanAdvanced(a, 'mysql')).toEqual({ timeoutSecs: 60, charset: 'utf8', initSql: 'SET a = 1;' })
    expect(cleanAdvanced(a, 'postgres')).toEqual({ timeoutSecs: 60, charset: null, initSql: 'SET a = 1;' })
    expect(cleanAdvanced({ timeoutSecs: null, charset: 'utf8', initSql: 'x' }, 'redis')).toBeNull()
    expect(cleanAdvanced({ timeoutSecs: null, charset: '', initSql: ' ' }, 'mysql')).toBeNull()
    const ms = { timeoutSecs: null, charset: null, initSql: null, trustCertificate: true, windowsAuth: true }
    expect(cleanAdvanced(ms, 'mssql')).toEqual(ms)
    expect(cleanAdvanced(ms, 'mysql')).toBeNull()
    expect(cleanAdvanced({ ...ms, trustCertificate: false, windowsAuth: false }, 'mssql')).toBeNull()
    expect(validateAdvanced({ timeoutSecs: 301, charset: null, initSql: null })).toContain('1 to 300')
    expect(validateAdvanced(null)).toBeNull()
  })
  it('copies CSV with the chosen delimiter, header and NULL text', () => {
    const csv = { delimiter: ';', header: false, nullAs: '\\N' }
    expect(formatPage('csv', 't', [col('a'), col('b')], [['x;y', null]], 'mysql', csv)).toBe('"x;y";\\N')
    expect([',', '\t', '|'].every(validDelimiter)).toBe(true)
    expect(['', '"', '\n', ',,'].some(validDelimiter)).toBe(false)
  })
  it('points a query error at the line in the editor', () => {
    expect(errorLine("... near 'x' at line 3", 10)).toBe(12)
    expect(errorLine('column i.totl does not exist', 10)).toBe(10)
  })
})
