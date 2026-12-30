import { computed, reactive, ref, shallowRef, watch } from 'vue'
import { searchWorkspace, cancelSearch, type SearchHit, type SearchMsg } from './api'
import type { LineEdit } from './edits'
import { rootFor } from './paths'
import { searchError } from './searchText'

/** `shown`: jumlah baris yang digambar; `off`: indeks baris yang tidak ikut Replace; `skip`: seluruh file tidak ikut. */
export interface FileRes { path: string; rel: string; root: string; hits: SearchHit[]; shown: number; open: boolean; off: Set<number>; skip: boolean }
export interface ReplaceFile { path: string; edits: LineEdit[] }
/** `unseen`: kecocokan yang ikut tetapi belum terlihat: file atau folder dilipat, setelah Show more, atau di luar potongan baris. */
export interface ReplacePlan { files: ReplaceFile[]; matches: number; unseen: number }

/** Kecocokan yang tidak utuh di potongan baris (`PREVIEW` di search.rs). */
export function cutOff(h: SearchHit): number {
  return h.ranges.filter(([, e]) => e - h.offset > h.preview.length).length
}

/** Baris yang digambar per file; sisanya lewat Show more. */
export const HITS_PAGE = 200
/** Batas baris per file dari Rust (`MAX_PER_FILE`); sisanya tidak dibaca. */
export const FILE_LINES_MAX = 1000

interface Host {
  roots: () => string[]
  rel: (path: string) => string
}

const DEBOUNCE_MS = 300
/** Hasil dikumpulkan sebentar supaya daftar tidak digambar ulang per file. */
const FLUSH_MS = 60

/** Search workspace beserta pilihan Replace. Hasil datang bertahap dari Rust. */
export function useWorkspaceSearch(host: Host) {
  const q = reactive({ pattern: '', replace: '', include: '', exclude: '', regex: false, caseSensitive: false, wholeWord: false, ignored: false })
  /** Pratinjau dan centang Replace: setelah kotak Replace dipakai (kosong berarti menghapus). */
  const replaceOn = ref(false)
  // Diganti utuh setiap berubah: SearchResults menerimanya sebagai prop, dan
  // referensi yang sama tidak digambar ulang walau isinya diubah.
  const results = shallowRef<FileRes[]>([])
  const state = ref<'idle' | 'searching' | 'done' | 'error'>('idle')
  /** Folder workspace yang dilipat. */
  const closedRoots = shallowRef<ReadonlySet<string>>(new Set())
  const summary = ref('')
  const error = ref('')
  /** Query berubah dan hasilnya belum dicari ulang. */
  const stale = ref(false)
  /** Rencana yang sedang dikonfirmasi; tidak ikut berubah bila hasil berganti. */
  const confirm = shallowRef<ReplacePlan | null>(null)
  let runId = 0
  let timer: ReturnType<typeof setTimeout> | null = null

  const total = computed(() => results.value.reduce((n, f) => n + f.hits.reduce((m, h) => m + h.ranges.length, 0), 0))
  /** Hasil di layar sesuai dengan query, jadi boleh dipakai untuk Replace. */
  const ready = computed(() => state.value === 'done' && !stale.value)

  function clearTimer(): void {
    if (timer !== null) clearTimeout(timer)
    timer = null
  }

  function run(): void {
    clearTimer()
    const id = ++runId
    stale.value = false
    results.value = []
    error.value = ''
    summary.value = ''
    if (!q.pattern) {
      state.value = 'idle'
      void cancelSearch().catch(() => {})
      return
    }
    state.value = 'searching'
    const incoming: FileRes[] = []
    let flush: ReturnType<typeof setTimeout> | null = null
    const push = () => {
      flush = null
      if (id !== runId || !incoming.length) return
      results.value = [...results.value, ...incoming.splice(0)].sort((a, b) => a.rel.localeCompare(b.rel))
    }
    const onMsg = (m: SearchMsg) => {
      if (id !== runId) return
      if ('file' in m) {
        incoming.push({ path: m.file, rel: host.rel(m.file), root: rootFor(host.roots(), m.file) ?? '', hits: m.hits, shown: HITS_PAGE, open: true, off: new Set(), skip: false })
        flush ??= setTimeout(push, FLUSH_MS)
      } else if ('done' in m) {
        push()
        if (m.cancelled) return
        state.value = 'done'
        if (results.value.length > 50 || m.matches > 2000) results.value = results.value.map((f) => ({ ...f, open: false }))
        summary.value = m.matches
          ? `${m.matches} result${m.matches === 1 ? '' : 's'} in ${m.files} file${m.files === 1 ? '' : 's'}${m.truncated ? '. Showing the first 20,000; narrow the search.' : ''}`
          : ''
      } else {
        state.value = 'error'
        error.value = searchError(m.error)
      }
    }
    void searchWorkspace({ ...q, replace: replaceOn.value ? q.replace : null }, onMsg).catch((e) => {
      if (id !== runId) return
      state.value = 'error'
      error.value = String(e)
    })
  }

  function schedule(): void {
    clearTimer()
    stale.value = true
    timer = setTimeout(run, DEBOUNCE_MS)
  }
  watch(() => [q.pattern, q.include, q.exclude, q.regex, q.caseSensitive, q.wholeWord, q.ignored], schedule)
  watch(() => [q.replace, replaceOn.value], () => { if (q.pattern) schedule() })

  /** Esc: batalkan pencarian yang menunggu dan yang berjalan; hasil yang sudah ada tetap tampil. */
  function stop(): void {
    const waiting = timer !== null
    if (!waiting && state.value !== 'searching') return
    if (!q.pattern) {
      run()
      return
    }
    clearTimer()
    if (state.value === 'searching') {
      runId++
      void cancelSearch().catch(() => {})
    }
    state.value = 'done'
    error.value = ''
    summary.value = waiting ? 'Stopped. Press Enter to search again.' : `Stopped. ${total.value} result${total.value === 1 ? '' : 's'} so far.`
  }

  function patch(f: FileRes, change: Partial<FileRes>): void {
    results.value = results.value.map((x) => (x === f ? { ...x, ...change } : x))
  }
  function setFile(f: FileRes, on: boolean): void {
    patch(f, { skip: !on, off: new Set() })
  }
  function setHit(f: FileRes, i: number, on: boolean): void {
    // Dari file yang dilewati, hanya baris yang dicentang yang ikut.
    const off = f.skip ? new Set(f.hits.keys()) : new Set(f.off)
    if (on) off.delete(i)
    else off.add(i)
    patch(f, { off, skip: off.size === f.hits.length })
  }
  function showMore(f: FileRes): void {
    patch(f, { shown: f.shown + HITS_PAGE })
  }
  function toggleFile(f: FileRes): void {
    patch(f, { open: !f.open })
  }
  function toggleRoot(root: string): void {
    const next = new Set(closedRoots.value)
    if (!next.delete(root)) next.add(root)
    closedRoots.value = next
  }
  const folded = computed(() => closedRoots.value.size > 0 || results.value.some((f) => !f.open))
  function expandAll(): void {
    closedRoots.value = new Set()
    results.value = results.value.map((f) => (f.open ? f : { ...f, open: true }))
  }
  function dismissFile(f: FileRes): void {
    results.value = results.value.filter((x) => x !== f)
  }

  /** Yang akan ditulis bila Replace dijalankan sekarang. */
  const plan = computed<ReplacePlan>(() => {
    const out: ReplacePlan = { files: [], matches: 0, unseen: 0 }
    for (const f of results.value) {
      if (f.skip) continue
      const visible = f.open && !closedRoots.value.has(f.root)
      const edits: LineEdit[] = []
      f.hits.forEach((h, i) => {
        if (f.off.has(i) || !h.replaced) return
        h.ranges.forEach(([s, e], k) => edits.push({ line: h.line, from: s, to: e, found: h.found[k], text: h.replaced![k] }))
        out.unseen += visible && i < f.shown ? cutOff(h) : h.ranges.length
      })
      if (edits.length) out.files.push({ path: f.path, edits })
      out.matches += edits.length
    }
    return out
  })
  const canReplace = computed(() => ready.value && plan.value.matches > 0)
  /** Simpan persis yang akan ditulis, supaya angka di dialog dan hasilnya sama. */
  function askReplace(): void {
    if (canReplace.value) confirm.value = plan.value
  }
  function dispose(): void {
    clearTimer()
    runId++
  }

  return {
    q, replaceOn, results, state, summary, error, total, ready, plan, canReplace, confirm, run, stop, setFile, setHit, showMore, toggleFile, closedRoots, toggleRoot, folded, expandAll, dismissFile, askReplace, dispose,
  }
}
