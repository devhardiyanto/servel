import { ref, computed, watch } from 'vue'
import { useLogFocus, type LogFocus } from '@/composables/useLogFocus'
import { useLogs } from '@/composables/useLogs'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import { useProjectActions } from '@/composables/useProjectActions'
import { useProjectRuntime } from '@/composables/useProjectRuntime'
import { useServices } from '@/composables/useServices'
import { partOf as linePart } from '@/utils/logParts'

export function useLogFilters() {
  const logs = useLogs()
  const { lines } = logs
  const services = useServices()
  const projectNames = computed(() => useConfig().config.value.projects.map((p) => p.name))

  /**
   * Tab sumber dibangun dari data: service yang terdaftar (termasuk custom)
   * memakai id-nya dalam huruf besar sebagai sumber log, mise memakai MISE,
   * dan pesan Kova sendiri (KOVA, ENV, PHP) masuk ke tab Kova.
   */
  interface SourceTab { value: string; label: string; match: (src: string) => boolean }
  const KOVA_SRC = new Set(['KOVA', 'ENV', 'PHP'])

  /** Project Laravel dengan folder: punya storage/logs/laravel.log. */
  const laravelProjects = computed(() =>
    useConfig().config.value.projects.filter((p) => /laravel/i.test(p.kind ?? '') && !!p.path),
  )

  const sourceTabs = computed<SourceTab[]>(() => {
    const names = new Set(projectNames.value)
    const present = new Set(lines.value.map((l) => l.src))
    const out: SourceTab[] = [
      { value: 'all', label: 'All', match: () => true },
      { value: 'projects', label: 'Projects', match: (src) => names.has(src) },
    ]
    for (const d of services.definitions.value) {
      const src = d.id.toUpperCase()
      // Service yang tidak dipilih dan belum menulis log tidak perlu tab.
      if (!present.has(src) && !services.uiState.value[d.id]?.selected && activeTab.value !== `svc:${d.id}`) continue
      out.push({ value: `svc:${d.id}`, label: d.name, match: (s) => s === src })
    }
    if (present.has('MISE')) out.push({ value: 'mise', label: 'mise', match: (s) => s === 'MISE' })
    // Laravel log (canvas NC1): file log project, bukan baris di buffer Logs.
    if (laravelProjects.value.length) out.push({ value: 'laravel', label: 'Laravel log', match: () => false })
    out.push({ value: 'kova', label: 'Kova', match: (s) => KOVA_SRC.has(s) })
    return out
  })

  const laravelName = ref('')
  const laravelProject = computed(
    () => laravelProjects.value.find((p) => p.name === laravelName.value) ?? laravelProjects.value[0] ?? null,
  )
  const onLaravel = computed(() => activeTab.value === 'laravel')

  const activeTab = ref('all')
  const activeSource = computed(() => sourceTabs.value.find((t) => t.value === activeTab.value) ?? sourceTabs.value[0])
  // Tab yang hilang (service dihapus) kembali ke All.
  watch(sourceTabs, (tabs) => {
    if (!tabs.some((t) => t.value === activeTab.value)) activeTab.value = 'all'
  })
  const autoScroll = ref(true)
  // Filter di tab Projects: satu project saja, atau semua ('').
  const projectFilter = ref('')
  const toast = useToast()
  const projectActions = useProjectActions()
  const projectRuntime = useProjectRuntime()
  /** Project yang sedang difilter, untuk Open project dan state berhenti. */
  const focusedProject = computed(() =>
    activeTab.value === 'projects' && projectFilter.value
      ? useConfig().config.value.projects.find((p) => p.name === projectFilter.value) ?? null
      : null,
  )
  const focusedInfo = computed(() => (focusedProject.value ? projectRuntime.infoOf(focusedProject.value.id) : null))
  const focusedState = computed(() => (focusedProject.value ? projectRuntime.stateOf(focusedProject.value.id) : 'stopped'))

  async function copyView(): Promise<void> {
    const text = filteredLines.value.map((l) => `${l.ts} [${l.src}] ${l.text}`).join('\n')
    try {
      await navigator.clipboard.writeText(text)
      toast.show(`Copied ${filteredLines.value.length} line${filteredLines.value.length === 1 ? '' : 's'}`)
    } catch {
      toast.show('Could not copy. Select the lines and press Ctrl+C.', { tone: 'info' })
    }
  }
  const problemsOnly = ref(false)


  function isProblem(l: { level?: string }): boolean {
    return l.level === 'error' || l.level === 'warn'
  }

  /** Chip per project: nama + jumlah baris error, supaya terlihat siapa yang bermasalah. */
  const projectChips = computed(() =>
    useConfig()
      .config.value.projects.map((p) => ({
        name: p.name,
        runnable: !!p.command,
        total: lines.value.filter((l) => l.src === p.name).length,
        state: projectRuntime.stateOf(p.id),
        errors: lines.value.filter((l) => l.src === p.name && l.level === 'error').length,
      }))
      // Project tanpa perintah tidak pernah punya output; jangan jadi chip kosong.
      .filter((c) => c.runnable || c.total > 0),
  )

  // Project yang difilter dihapus/diganti nama → kembali ke semua.
  watch(projectNames, (names) => {
    if (projectFilter.value && !names.includes(projectFilter.value)) projectFilter.value = ''
  })

  // Bila satu project punya ≥ 2 prefiks `[nama]`, tampil sebagai chip kedua
  // supaya satu proses bisa dilihat sendiri (lihat utils/logParts.ts).
  /** Project dengan proses tambahan: baris tanpa prefiks berasal dari dev server. */
  const withProcesses = computed(
    () => new Set(useConfig().config.value.projects.filter((p) => p.processes?.length).map((p) => p.name)),
  )
  function partOf(text: string, src = ''): string {
    return linePart(text, withProcesses.value.has(src))
  }
  const scopedProject = computed(() => {
    if (activeTab.value !== 'projects') return ''
    if (projectFilter.value) return projectFilter.value
    return projectChips.value.length === 1 ? projectChips.value[0].name : ''
  })
  const partFilter = ref('')
  const partChips = computed(() => {
    const name = scopedProject.value
    if (!name) return []
    const counts = new Map<string, { total: number; errors: number }>()
    for (const l of lines.value) {
      if (l.src !== name) continue
      const part = partOf(l.text, l.src)
      if (!part) continue
      const c = counts.get(part) ?? { total: 0, errors: 0 }
      c.total++
      if (l.level === 'error') c.errors++
      counts.set(part, c)
    }
    return counts.size >= 2 ? [...counts].map(([part, c]) => ({ part, ...c })) : []
  })
  watch(scopedProject, () => (partFilter.value = ''))
  watch(partChips, (chips) => {
    if (partFilter.value && !chips.some((c) => c.part === partFilter.value)) partFilter.value = ''
  })

  const tabLines = computed(() => {
    if (activeTab.value === 'all') return lines.value
    // Output dev server memakai nama project sebagai sumber.
    if (activeTab.value === 'projects') {
      if (scopedProject.value && partFilter.value) {
        return lines.value.filter((l) => l.src === scopedProject.value && partOf(l.text, l.src) === partFilter.value)
      }
      if (projectFilter.value) return lines.value.filter((l) => l.src === projectFilter.value)
      const names = new Set(projectNames.value)
      return lines.value.filter((l) => names.has(l.src))
    }
    const match = activeSource.value.match
    return lines.value.filter((l) => match(l.src))
  })

  /** Yang dihapus Clear: sumber yang sedang dilihat, bukan seluruh log. */
  const clearTarget = computed<{ label: string; match: (src: string) => boolean }>(() => {
    if (activeTab.value === 'projects' && projectFilter.value) {
      const name = projectFilter.value
      return { label: name, match: (src) => src === name }
    }
    if (activeTab.value === 'all') return { label: 'all', match: () => true }
    return { label: activeSource.value.label, match: activeSource.value.match }
  })

  /** Sumber yang sudah dibersihkan: layar kosongnya berbeda dari yang belum pernah berisi. */
  const clearedSources = ref(new Set<string>())
  const wasCleared = computed(() => clearedSources.value.has(clearTarget.value.label) || clearedSources.value.has('all'))
  function clearView(): void {
    const target = clearTarget.value
    const snap = logs.removeWhere((l) => target.match(l.src))
    const removed = snap.removed.length
    if (removed === 0) return
    clearedSources.value = new Set(clearedSources.value).add(target.label)
    const what = target.label === 'all' ? 'all logs' : `${target.label} logs`
    toast.show(`Cleared ${what} (${removed.toLocaleString()} line${removed === 1 ? '' : 's'})`, {
      action: {
        label: 'Undo',
        run: () => {
          if (!logs.restore(snap)) toast.show('Only the latest Clear can be undone.', { tone: 'info' })
        },
      },
      timed: true,
    })
  }

  // Filter teks: tiap kata harus ada di teks atau sumber baris.
  const textFilter = ref('')
  const filterWords = computed(() => textFilter.value.toLowerCase().split(/\s+/).filter(Boolean))

  const filteredLines = computed(() => {
    let out = problemsOnly.value ? tabLines.value.filter(isProblem) : tabLines.value
    const words = filterWords.value
    if (words.length > 0) {
      out = out.filter((l) => {
        const hay = `${l.src} ${l.text}`.toLowerCase()
        return words.every((w) => hay.includes(w))
      })
    }
    return out
  })

  // Kata filter disorot di teks baris.
  interface Seg { t: string; m: boolean }
  function segments(text: string): Seg[] {
    const words = filterWords.value
    if (!words.length) return [{ t: text, m: false }]
    const lower = text.toLowerCase()
    const marks = new Array<boolean>(text.length).fill(false)
    for (const w of words) {
      let i = lower.indexOf(w)
      while (i !== -1) {
        for (let k = i; k < i + w.length; k++) marks[k] = true
        i = lower.indexOf(w, i + w.length)
      }
    }
    const out: Seg[] = []
    for (let i = 0; i < text.length; i++) {
      const last = out[out.length - 1]
      if (last && last.m === marks[i]) last.t += text[i]
      else out.push({ t: text[i], m: marks[i] })
    }
    return out.length ? out : [{ t: text, m: false }]
  }

  const errorCount = computed(
    () => filteredLines.value.filter((l) => l.level === 'error').length,
  )

  /** Dibuka dari "View log" (output project) atau "Show in Laravel log" (editor). */
  function applyFocus(wanted: LogFocus | null): void {
    if (!wanted) return
    if (wanted.source === 'service') {
      if (!services.definitions.value.some((d) => d.id === wanted.name)) return
      activeTab.value = `svc:${wanted.name}`
      textFilter.value = ''
      problemsOnly.value = false
      autoScroll.value = true
      return
    }
    if (!projectNames.value.includes(wanted.name)) return
    if (wanted.source === 'laravel' && laravelProjects.value.some((p) => p.name === wanted.name)) {
      activeTab.value = 'laravel'
      laravelName.value = wanted.name
      return
    }
    activeTab.value = 'projects'
    projectFilter.value = wanted.name
  }
  const logFocus = useLogFocus()
  // Layar Logs sudah terbuka saat permintaan datang.
  watch(logFocus.pending, (f) => {
    if (f) applyFocus(logFocus.take())
  })

  async function exportLogs(): Promise<void> {
    const content = filteredLines.value
      .map((l) => `${l.ts} [${l.src}] ${l.text}`)
      .join('\n')

    triggerDownload(content, 'kova-logs.txt')
    toast.show('Saved kova-logs.txt to Downloads')
  }

  function triggerDownload(text: string, filename: string): void {
    const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = filename
    a.click()
    URL.revokeObjectURL(url)
  }
  applyFocus(logFocus.take())
  return {
    lines, activeTab, sourceTabs, laravelProjects, laravelName, laravelProject, onLaravel,
    projectFilter, projectActions, focusedProject, focusedInfo, focusedState, projectChips,
    scopedProject, partFilter, partChips, problemsOnly, textFilter, filterWords, filteredLines,
    tabLines, clearTarget, wasCleared, clearView, copyView, segments, errorCount, exportLogs, autoScroll,
  }
}
