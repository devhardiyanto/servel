// Quick Open (KE1 K2): prefix `%` (cari teks di workspace dengan mesin search
// yang sama dengan side bar Search), `k ` (aksi Kova: start/stop/restart
// project, Logs, service, Tinker), dan daftar prefix saat kotak kosong atau `?`.
// Prefix `>`, `@`, `:` tetap ditangani EditorApp.
import { computed, ref, watch, type Ref } from 'vue'
import type { PickItem } from './QuickPick.vue'
import { cancelSearch, searchWorkspace } from './api'
import { stateText, useKova } from './kovaStore'
import { PREFIXES, hitLabel, matchWords, quickMode } from './quickModes'

export { PREFIXES, quickMode }

export interface QuickHost {
  openQuick: (prefix: string) => void
  openFile: (path: string, line: number, col: number) => void
  rel: (path: string) => string
  roots: () => string[]
  /** Daftar saat kotak kosong (file yang terbuka). */
  recent: () => PickItem[]
  openTinker: (folder: string) => void
  /** Side bar Search dengan query ini (semua hasil). */
  showSearch: (query: string) => void
  showKovaView: () => void
}

const TEXT_LIMIT = 200

export function useQuickExtras(text: Ref<string>, open: Ref<boolean>, host: QuickHost) {
  const kova = useKova()
  const hits = ref<PickItem[]>([])
  const searching = ref(false)
  const searchError = ref('')
  const truncated = ref(false)
  let seq = 0
  let timer = 0

  function runSearch(q: string): void {
    const my = ++seq
    hits.value = []
    truncated.value = false
    searchError.value = ''
    if (q.length < 2) { searching.value = false; return }
    searching.value = true
    const found: PickItem[] = []
    searchWorkspace(
      { pattern: q, regex: false, caseSensitive: false, wholeWord: false, include: '', exclude: '', replace: null },
      (m) => {
        if (my !== seq) return
        if ('file' in m) {
          for (const h of m.hits) {
            if (found.length >= TEXT_LIMIT) { truncated.value = true; break }
            const col = (h.ranges[0]?.[0] ?? 0) + 1
            found.push({ label: hitLabel(h), detail: `${host.rel(m.file)}:${h.line + 1}`, id: `${m.file}:${h.line}`, run: () => host.openFile(m.file, h.line + 1, col) })
          }
          hits.value = [...found]
        } else if ('done' in m) {
          searching.value = false
          truncated.value ||= m.truncated
        } else {
          searching.value = false
          searchError.value = m.error
        }
      },
    ).catch((e) => { if (my === seq) { searching.value = false; searchError.value = String(e) } })
  }

  watch([text, open], () => {
    window.clearTimeout(timer)
    if (!open.value || quickMode(text.value) !== 'text') {
      if (searching.value) { seq++; searching.value = false; void cancelSearch().catch(() => undefined) }
      return
    }
    const q = text.value.slice(1).trim()
    timer = window.setTimeout(() => runSearch(q), 200)
  })
  watch([text, open], () => { if (open.value && quickMode(text.value) === 'kova') void kova.ensure(host.roots()) })

  function prefixItems(): PickItem[] {
    return PREFIXES.map((p) => ({ label: p.label, keys: p.prefix || 'file name', kind: 'Prefix', id: `prefix:${p.prefix}`, run: () => host.openQuick(p.insert) }))
  }

  function kovaItems(): PickItem[] {
    const out: PickItem[] = []
    const list = kova.projects.value
    const many = list.length > 1
    for (const p of list) {
      const st = kova.stateOf(p)
      const on = st === 'running' || st === 'starting' || st === 'unresponsive'
      const detail = `${p.name} · ${stateText(st, kova.runnable(p), kova.info(p)?.exitCode)}`
      const add = (label: string, run: () => void) => out.push({ label: many ? `${label} (${p.name})` : label, detail, kind: 'Kova', id: `${p.id}:${label}`, run })
      if (on) {
        add('Restart dev server', () => void kova.restart(p))
        add('Stop dev server', () => void kova.stop(p))
        add(`Open localhost:${p.port}`, () => void kova.openLocalhost(p))
      } else if (kova.runnable(p)) {
        add('Start dev server', () => void kova.start(p))
      }
      if (kova.servicesOf(p).length) add('Start services', () => void kova.startServices(p))
      add('Open Logs', () => void kova.showInKova('logs', p))
      add('Open Services', () => void kova.showInKova('services', p))
      add('Show in Kova', () => void kova.showInKova('projects', p))
      if ((p.kind ?? '').toLowerCase() === 'laravel') add('New Tinker scratch', () => host.openTinker(p.path))
    }
    out.push({ label: 'Show Kova view', detail: 'Project status, services and Logs in the side bar', kind: 'Kova', id: 'kova:view', run: host.showKovaView })
    out.push({ label: 'Show main window', kind: 'Kova', id: 'kova:main', run: () => void kova.showInKova('projects', null) })
    return out
  }

  /** Daftar untuk mode ini, atau `null` bila EditorApp yang menangani. */
  const items = computed<PickItem[] | null>(() => {
    const t = text.value
    switch (quickMode(t)) {
      case 'help': return prefixItems()
      case 'empty': return [...prefixItems(), ...host.recent()]
      case 'text': {
        if (!truncated.value) return hits.value
        const q = t.slice(1).trim()
        return [...hits.value, { label: `Showing the first ${hits.value.length} matches. Open Search for all of them`, kind: 'Search', id: 'search:all', run: () => host.showSearch(q) }]
      }
      case 'kova': {
        const q = t.slice(1).trim()
        return kovaItems().filter((it) => matchWords(q, `${it.label} ${it.detail ?? ''}`))
      }
      default: return null
    }
  })

  const empty = computed<string | null>(() => {
    const t = text.value
    const mode = quickMode(t)
    if (mode === 'text') {
      const q = t.slice(1).trim()
      if (q.length < 2) return 'Type at least 2 characters after % to search the text of every file.'
      if (searchError.value) return `Search failed: ${searchError.value}`
      return searching.value ? `Searching for "${q}"…` : `No text matches "${q}".`
    }
    if (mode === 'kova') {
      if (!kova.loaded.value) return 'Reading Kova projects…'
      return kova.projects.value.length ? 'No Kova action matches.' : 'This folder is not a Kova project. Add it to Kova to start it from here.'
    }
    return null
  })

  return { items, empty, searching }
}
