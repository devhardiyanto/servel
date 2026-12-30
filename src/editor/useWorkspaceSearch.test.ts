import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createRenderer, defineComponent, h, nextTick, type PropType } from 'vue'
import type { SearchHit, SearchMsg, SearchQuery } from './api'

const calls = vi.hoisted(() => [] as { query: unknown; send: (m: unknown) => void }[])
vi.mock('./api', () => ({
  searchWorkspace: (query: unknown, send: (m: unknown) => void) => { calls.push({ query, send }); return Promise.resolve(1) },
  cancelSearch: () => Promise.resolve(),
}))
import { HITS_PAGE, useWorkspaceSearch, type FileRes } from './useWorkspaceSearch'

const hit = (line: number): SearchHit => ({ line, ranges: [[0, 3]], found: ['foo'], replaced: ['bar'], preview: 'foo', offset: 0 })
const last = () => calls[calls.length - 1] as { query: SearchQuery; send: (m: SearchMsg) => void }
function answer(files: Record<string, number>): void {
  let matches = 0
  for (const [file, n] of Object.entries(files)) {
    matches += n
    last().send({ file, hits: Array.from({ length: n }, (_, i) => hit(i)) })
  }
  last().send({ done: true, files: Object.keys(files).length, matches, truncated: false, cancelled: false })
}
async function searched(files: Record<string, number>) {
  const s = useWorkspaceSearch({ roots: () => ['/p'], rel: (p) => p.slice(3) })
  s.q.pattern = 'foo'
  s.q.replace = 'bar'
  s.replaceOn.value = true
  await nextTick()
  vi.advanceTimersByTime(300)
  answer(files)
  return s
}

beforeEach(() => { vi.useFakeTimers(); calls.length = 0 })
afterEach(() => { vi.useRealTimers() })

describe('Replace all (CR-145-01)', () => {
  it('tidak bisa dibuka selama pencarian menunggu atau berjalan', async () => {
    const s = await searched({ '/p/a': 1 })
    expect(s.ready.value).toBe(true)
    s.q.ignored = true
    await nextTick()
    expect(s.ready.value).toBe(false)
    s.askReplace()
    expect(s.confirm.value).toBeNull()
    vi.advanceTimersByTime(300)
    s.askReplace()
    expect(s.confirm.value).toBeNull()
    answer({ '/p/a': 1, '/p/vendor/b': 1 })
    s.askReplace()
    expect(s.confirm.value?.files.map((f) => f.path)).toEqual(['/p/a', '/p/vendor/b'])
  })
  it('menulis persis yang dikonfirmasi walau hasil berganti', async () => {
    const s = await searched({ '/p/a': 2 })
    s.askReplace()
    s.run()
    answer({ '/p/a': 2, '/p/vendor/b': 5 })
    expect(s.results.value).toHaveLength(2)
    expect(s.confirm.value).toMatchObject({ matches: 2, files: [{ path: '/p/a' }] })
  })
  it('hasil dari query lama tidak bisa dipakai setelah Esc', async () => {
    const s = await searched({ '/p/a': 1 })
    s.q.replace = 'baz'
    await nextTick()
    s.stop()
    s.askReplace()
    expect(s.confirm.value).toBeNull()
  })
})

describe('daftar hasil (CR-145-03)', () => {
  // Komponen anak sungguhan: prop dengan referensi yang sama tidak digambar ulang.
  function mount(s: Awaited<ReturnType<typeof searched>>): () => string {
    const Child = defineComponent({
      props: { results: { type: Array as PropType<FileRes[]>, required: true } },
      setup: (p) => () => h('x', p.results.map((f) => `${f.rel}:${f.open ? 'open' : 'closed'}:${f.skip ? 'skip' : [...f.off].join(',')}`).join(' ')),
    })
    type N = { text: string; kids: N[] }
    const node = (text = ''): N => ({ text, kids: [] })
    const { render } = createRenderer<N, N>({
      createElement: () => node(), createText: node, createComment: () => node(), setText: (n, t) => { n.text = t }, setElementText: (n, t) => { n.text = t },
      insert: (n, p) => { p.kids.push(n) }, remove: () => {}, parentNode: () => null, nextSibling: () => null, patchProp: () => {},
    })
    const root = node()
    render(h(defineComponent({ setup: () => () => h(Child, { results: s.results.value }) })), root)
    return () => root.kids[0].text
  }
  it('melipat file dan mencentang langsung terlihat', async () => {
    const s = await searched({ '/p/a': 3 })
    const text = mount(s)
    expect(text()).toBe('a:open:')
    s.toggleFile(s.results.value[0])
    await nextTick()
    expect(text()).toBe('a:closed:')
    s.setHit(s.results.value[0], 1, false)
    await nextTick()
    expect(text()).toBe('a:closed:1')
    s.setFile(s.results.value[0], false)
    await nextTick()
    expect(text()).toBe('a:closed:skip')
  })
  it('mencentang satu baris di file yang dilewati hanya mengikutkan baris itu', async () => {
    const s = await searched({ '/p/a': 3 })
    s.setFile(s.results.value[0], false)
    s.setHit(s.results.value[0], 2, true)
    s.askReplace()
    expect(s.confirm.value?.files[0].edits.map((e) => e.line)).toEqual([2])
    s.setHit(s.results.value[0], 2, false)
    expect(s.results.value[0].skip).toBe(true)
  })
  it('hanya file yang diubah yang menjadi objek baru', async () => {
    const s = await searched({ '/p/a': 1, '/p/b': 1 })
    const before = s.results.value
    s.toggleFile(before[0])
    expect(s.results.value[0]).not.toBe(before[0])
    expect(s.results.value[1]).toBe(before[1])
  })
})

describe('Esc (CR-145-04)', () => {
  it('membatalkan pencarian yang masih menunggu', async () => {
    const s = await searched({ '/p/a': 1 })
    const n = calls.length
    s.q.pattern = 'food'
    await nextTick()
    s.stop()
    vi.advanceTimersByTime(1000)
    expect(calls).toHaveLength(n)
    expect(s.results.value).toHaveLength(1)
    expect(s.summary.value).toContain('Press Enter')
  })
  it('menghentikan pencarian yang berjalan dan mengabaikan hasil yang terlambat', async () => {
    const s = await searched({ '/p/a': 1 })
    s.run()
    const late = last()
    s.stop()
    late.send({ file: '/p/b', hits: [hit(0)] })
    vi.advanceTimersByTime(1000)
    expect(s.state.value).toBe('done')
    expect(s.results.value).toHaveLength(0)
  })
  it('tidak melakukan apa pun saat tidak ada pencarian', async () => {
    const s = await searched({ '/p/a': 1 })
    const text = s.summary.value
    s.stop()
    expect(s.summary.value).toBe(text)
    expect(s.ready.value).toBe(true)
  })
})

describe('jumlah yang dipilih (CR-145-05)', () => {
  it('Replace all mati bila semua centang dilepas, dan hidup lagi saat satu dicentang', async () => {
    const s = await searched({ '/p/a': 2, '/p/b': 1 })
    expect(s.plan.value.matches).toBe(3)
    for (const f of s.results.value) s.setFile(f, false)
    expect(s.plan.value.matches).toBe(0)
    expect(s.canReplace.value).toBe(false)
    s.askReplace()
    expect(s.confirm.value).toBeNull()
    s.setHit(s.results.value[0], 1, true)
    expect(s.canReplace.value).toBe(true)
    expect(s.plan.value.matches).toBe(1)
  })
  it('melepas centang baris satu per satu juga sampai nol', async () => {
    const s = await searched({ '/p/a': 2 })
    s.setHit(s.results.value[0], 0, false)
    s.setHit(s.results.value[0], 1, false)
    expect(s.canReplace.value).toBe(false)
  })
})

describe('baris yang belum tampil (CR-145-06)', () => {
  it('rencana menyebut yang belum tampil sampai semuanya dibuka', async () => {
    const s = await searched({ '/p/a': 201 })
    expect(s.results.value[0].shown).toBe(HITS_PAGE)
    s.askReplace()
    expect(s.confirm.value).toMatchObject({ matches: 201, unseen: 1 })
    s.showMore(s.results.value[0])
    expect(s.results.value[0].shown).toBeGreaterThanOrEqual(201)
    s.askReplace()
    expect(s.confirm.value).toMatchObject({ matches: 201, unseen: 0 })
  })
  it('baris setelah batas tampil bisa dikecualikan', async () => {
    const s = await searched({ '/p/a': 201 })
    s.showMore(s.results.value[0])
    s.setHit(s.results.value[0], 200, false)
    s.askReplace()
    expect(s.confirm.value?.matches).toBe(200)
    expect(s.confirm.value?.files[0].edits.some((e) => e.line === 200)).toBe(false)
  })
  it('yang tidak dicentang tidak dihitung sebagai belum tampil', async () => {
    const s = await searched({ '/p/a': 300 })
    s.setFile(s.results.value[0], false)
    s.setHit(s.results.value[0], 0, true)
    expect(s.plan.value).toMatchObject({ matches: 1, unseen: 0 })
  })
})

describe('kecocokan yang tidak terlihat (CR-145-07, CR-145-08)', () => {
  it('file yang dilipat dihitung sampai Expand all', async () => {
    const s = await searched({ '/p/a': 2, '/p/b': 3 })
    s.toggleFile(s.results.value[1])
    expect(s.plan.value).toMatchObject({ matches: 5, unseen: 3 })
    expect(s.folded.value).toBe(true)
    s.expandAll()
    expect(s.plan.value).toMatchObject({ matches: 5, unseen: 0 })
    expect(s.folded.value).toBe(false)
  })
  it('folder workspace yang dilipat juga dihitung', async () => {
    const s = await searched({ '/p/a': 2 })
    s.toggleRoot('/p')
    expect(s.plan.value.unseen).toBe(2)
    s.expandAll()
    expect(s.plan.value.unseen).toBe(0)
  })
  it('hasil besar yang terlipat sendiri disebut semuanya', async () => {
    const s = await searched(Object.fromEntries(Array.from({ length: 51 }, (_, i) => [`/p/${i}`, 1])))
    s.askReplace()
    expect(s.confirm.value).toMatchObject({ matches: 51, unseen: 51 })
  })
  it('kecocokan di luar potongan baris panjang dihitung, termasuk yang terpotong', async () => {
    const s = await searched({})
    s.run()
    const long: SearchHit = { line: 0, ranges: [[60, 63], [258, 261], [259, 262], [900, 903]], found: ['foo', 'foo', 'foo', 'foo'], replaced: ['b', 'b', 'b', 'b'], preview: 'x'.repeat(240), offset: 20 }
    last().send({ file: '/p/min.js', hits: [long] })
    last().send({ done: true, files: 1, matches: 4, truncated: false, cancelled: false })
    // Potongan berakhir di kolom 260.
    expect(s.plan.value).toMatchObject({ matches: 4, unseen: 3 })
    s.setHit(s.results.value[0], 0, false)
    expect(s.plan.value).toMatchObject({ matches: 0, unseen: 0 })
  })
})
