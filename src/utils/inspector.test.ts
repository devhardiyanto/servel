import { describe, expect, it } from 'vitest'
import { batchMarks, curlCommand, eagerLoadHint, markQueries, queryMark, timeline, timelineNote, type InspectBatch, type InspectEvent } from './inspector'

const q = (sql: string, bindings: unknown[], ms: number, at = 10): InspectEvent => ({ type: 'query', sql, bindings, ms, at })

describe('markQueries', () => {
  it('separates slow, duplicate and N+1 queries', () => {
    const events: InspectEvent[] = [
      q('select * from `invoices` where `status` = ?', ['open'], 148),
      ...[1, 2, 3, 4].map((id) => q('select * from `customers` where `customers`.`id` = ? limit 1', [id], 2)),
      q('select count(*) as aggregate from `invoices`', [], 6),
      q('select count(*) as aggregate from `invoices`', [], 5),
    ]
    const m = markQueries(events, 100)
    expect(queryMark(m, events[0]).slow).toBe(true)
    expect(queryMark(m, events[1]).nPlusOne).toBe(4)
    expect(queryMark(m, events[5]).dup).toBe(2)
    expect(queryMark(m, events[1]).dup).toBe(0)
    expect(batchMarks({ events } as InspectBatch, 100)).toEqual({ slow: 1, dup: 2, nPlusOne: 4 })
  })
})

describe('eagerLoadHint', () => {
  it('guesses the relation from the table', () => {
    expect(eagerLoadHint('select * from `customers` where `customers`.`id` = ? limit 1')).toBe("with('customer')")
    expect(eagerLoadHint('select * from `categories` where `id` in (?, ?)')).toBe("with('category')")
    expect(eagerLoadHint('select * from `invoice_lines` where `invoice_id` = ?')).toBe("with('invoiceLines')")
    expect(eagerLoadHint('update invoices set sent_at = ?')).toBeNull()
  })
})

describe('timeline and curl', () => {
  const b: InspectBatch = {
    id: 'x', time: 0, ms: 240, status: 302, command: null, dropped: 0,
    request: { method: 'POST', uri: '/invoices/42/send', headers: { accept: 'text/html', host: 'localhost:8801' }, cookies: { acme_shop_session: 'a b' }, body: "note=it's" },
    events: [
      { type: 'route', at: 34, action: 'InvoiceController@send' },
      { type: 'mail', at: 170, ms: 120, subject: 'Invoice' },
    ],
  }
  it('starts with boot and ends with the response', () => {
    const t = timeline(b)
    expect(t[0]).toMatchObject({ kind: 'boot', ms: 34 })
    expect(t[2]).toMatchObject({ kind: 'mail', start: 50, ms: 120 })
    expect(t[t.length - 1]).toMatchObject({ kind: 'response', detail: '302' })
    expect(timelineNote(b)).toContain('Mail took half')
  })
  it('builds a curl command to the project port', () => {
    const c = curlCommand(b.request!, 8801)!
    expect(c.startsWith("curl -X POST 'http://localhost:8801/invoices/42/send'")).toBe(true)
    expect(c).toContain("-H 'accept: text/html'")
    expect(c).not.toContain("-H 'host:")
    expect(c).toContain("-b 'acme_shop_session=a b'")
    expect(c).toContain("--data-raw 'note=it'\\''s'")
  })
})
