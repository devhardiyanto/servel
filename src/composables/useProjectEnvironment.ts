import { computed, nextTick, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import type { Project } from '@/types/mise'
import { useProjectActions } from '@/composables/useProjectActions'
import { parseDotenv, serializeDotenv, mergeRows, summarize, type SkippedLine } from '@/utils/dotenv'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import { useUnsavedGuard, type UnsavedSource } from '@/composables/useUnsavedGuard'
import { useProjectRuntime, isActive } from '@/composables/useProjectRuntime'

// Draf dan guard hidup selama panel project terbuka, termasuk saat berganti tab.
export function useProjectEnvironment(p: Ref<Project>) {
  const { config, updateProject } = useConfig()
  const toast = useToast()
  const runtime = useProjectRuntime()
  const actions = useProjectActions()
  const tab = actions.detailTab
  const state = computed(() => runtime.stateOf(p.value.id))
  const info = computed(() => runtime.infoOf(p.value.id))
  // Default + environment lain. Environment lain hanya menyimpan nilai yang
  // berbeda; baris Default tampil dengan nilai Default sebagai placeholder, dan
  // baru disimpan bila diisi.
  interface Row { k: string; v: string; ph?: string; inh?: boolean }
  const rows = ref<Row[]>([])
  const envError = ref('')
  const envSaving = ref(false)

  // "Edit as .env" dan paste banyak baris sekaligus.
  const textMode = ref(false)
  const envText = ref('')
  const pasteNote = ref<{ title: string; skipped: SkippedLine[] } | null>(null)

  const envs = computed(() => p.value.envs ?? [])
  /** Environment yang dipakai saat start ('' = Default). Nama usang = Default. */
  const activeName = computed(() => {
    const n = p.value.activeEnv ?? ''
    return envs.value.some((e) => e.name === n) ? n : ''
  })
  /** "Default + 2 changes": an environment only stores what differs from Default. */
  const activeChanges = computed(() => {
    const n = Object.keys(envs.value.find((e) => e.name === activeName.value)?.vars ?? {}).length
    return `Default + ${n} ${n === 1 ? 'change' : 'changes'}`
  })
  const envOptions = computed(() => [
    { value: '', label: 'Default' },
    ...envs.value.map((e) => ({ value: e.name, label: e.name })),
  ])
  /** Environment proses yang sedang jalan ('' = Default), dari status backend. */
  const runningEnv = computed(() => info.value?.envName ?? '')
  const restartToApply = computed(() => isActive(state.value) && runningEnv.value !== activeName.value)

  function savedMap(name: string): Record<string, string> {
    if (!name) return { ...(p.value.env ?? {}) }
    return { ...(envs.value.find((e) => e.name === name)?.vars ?? {}) }
  }

  function buildRows(name: string, overrides: Record<string, string>): Row[] {
    if (!name) return Object.entries(overrides).map(([k, v]) => ({ k, v }))
    const defaults = p.value.env ?? {}
    const inherited: Row[] = Object.entries(defaults).map(([k, dv]) => ({ k, v: overrides[k] ?? '', ph: dv, inh: true }))
    const added: Row[] = Object.entries(overrides).filter(([k]) => !(k in defaults)).map(([k, v]) => ({ k, v }))
    // What this environment changes goes first: overrides of Default, then its
    // own variables, then the Default rows it leaves alone. Sorted only when the
    // rows are built, so a row does not jump while the user types in it.
    return [...inherited.filter((r) => r.v !== ''), ...added, ...inherited.filter((r) => r.v === '')]
  }

  // Search shows once the list is long enough to need it.
  const ENV_SEARCH_MIN = 10
  const envSearch = ref('')
  const envHelpOpen = ref(false)
  const showEnvSearch = computed(() => !textMode.value && rows.value.length > ENV_SEARCH_MIN)
  /** Rows with their index in `rows`. New rows without a name always show. */
  const visibleRows = computed(() => {
    const q = showEnvSearch.value ? envSearch.value.trim().toLowerCase() : ''
    const all = rows.value.map((r, i) => ({ r, i }))
    if (!q) return all
    return all.filter(({ r }) => r.k.trim() === '' || r.k.toLowerCase().includes(q) || r.v.toLowerCase().includes(q))
  })

  /**
   * Di environment bernama, baris dibagi dua kelompok: yang diatur environment
   * ini (override + variabel sendiri) lalu baris Default yang tidak diubah.
   * Batasnya dihitung saat baris dibangun, supaya baris tidak pindah kelompok
   * saat diketik.
   */
  const defaultStart = ref(0)
  function setRows(next: Row[]): void {
    rows.value = next
    const at = next.findIndex((r) => r.inh && r.v === '')
    defaultStart.value = at === -1 ? next.length : at
  }
  const showGroups = computed(() => !!activeName.value && !textMode.value && !(showEnvSearch.value && envSearch.value.trim()))
  async function addRow(): Promise<void> {
    let at = rows.value.length
    if (activeName.value) {
      at = defaultStart.value
      rows.value.splice(at, 0, { k: '', v: '' })
      defaultStart.value++
    } else {
      rows.value.push({ k: '', v: '' })
    }
    // Baris baru bisa berada jauh di atas tombol: bawa fokus ke sana.
    await nextTick()
    const el = document.querySelector<HTMLInputElement>(`#pd-panel [aria-label="Name of variable ${at + 1}"]`)
    el?.focus()
    el?.scrollIntoView({ block: 'center' })
  }

  /** Baris yang benar-benar disimpan: di environment lain, baris Default kosong = tidak di-override. */
  function effectiveRows(src: Row[]): Row[] {
    return src.filter((r) => !(r.inh && r.v === '') && (r.k.trim() !== '' || r.v !== ''))
  }

  function resetRows(): void {
    setRows(buildRows(activeName.value, savedMap(activeName.value)))
    if (textMode.value) envText.value = serializeDotenv(effectiveRows(rows.value))
    envError.value = ''
  }
  // Dua sumber terpisah: satu getter berisi array dianggap berubah setiap kali
  // config disimpan, lalu membuang isian dan catatan yang sedang tampil.
  watch(
    [() => p.value.id, activeName],
    () => {
      textMode.value = false
      pasteNote.value = null
      envSearch.value = ''
      resetRows()
    },
    { immediate: true },
  )

  function noteFor(title: string, skipped: SkippedLine[]): void {
    pasteNote.value = { title, skipped }
  }
  const pasteDetail = computed(() =>
    pasteNote.value?.skipped.map((s) => `Line ${s.line}: ${s.text} (${s.reason})`).join('\n') || undefined,
  )

  function rowsFromText(): Row[] {
    const r = parseDotenv(envText.value)
    const saved = savedMap(activeName.value)
    const added = r.entries.filter((e) => !(e.k in saved)).length
    const replaced = r.entries.filter((e) => e.k in saved && saved[e.k] !== e.v).length
    if (r.skipped.length) noteFor(summarize(added, replaced, r.skipped.length), r.skipped)
    return buildRows(activeName.value, Object.fromEntries(r.entries.map((e) => [e.k, e.v])))
  }

  function toText(): void {
    envText.value = serializeDotenv(effectiveRows(rows.value))
    textMode.value = true
    pasteNote.value = null
  }
  function toRows(): void {
    pasteNote.value = null
    setRows(rowsFromText())
    textMode.value = false
  }

  /**
   * Paste ke kolom nama (atau nilai, bila teksnya banyak baris): teks
   * `KEY=VALUE` dipecah menjadi baris. Nama yang sudah ada diganti nilainya.
   */
  function onPaste(e: ClipboardEvent, i: number, field: 'k' | 'v'): void {
    const t = e.clipboardData?.getData('text') ?? ''
    const multi = /\r?\n/.test(t.trim())
    if (field === 'v' ? !multi : !multi && !t.includes('=')) return
    const r = parseDotenv(t)
    if (r.entries.length === 0 && r.skipped.length === 0) return
    e.preventDefault()
    const m = mergeRows(rows.value, r.entries, i)
    setRows(m.rows.length ? (m.rows as Row[]) : [{ k: '', v: '' }])
    noteFor(summarize(m.added, m.replaced, r.skipped.length), r.skipped)
  }

  function removeRow(i: number): void {
    const r = rows.value[i]
    if (r.inh) r.v = '' // kembali ke nilai Default
    else {
      rows.value.splice(i, 1)
      if (i < defaultStart.value) defaultStart.value--
    }
  }

  function mapOf(src: Row[]): Record<string, string> {
    return Object.fromEntries(effectiveRows(src).map((r) => [r.k.trim(), r.v]))
  }
  function sameMap(a: Record<string, string>, b: Record<string, string>): boolean {
    const ka = Object.keys(a)
    return ka.length === Object.keys(b).length && ka.every((k) => b[k] === a[k])
  }
  const changeCount = computed(() => {
    const now = editedMap.value
    const saved = savedMap(activeName.value)
    return new Set([...Object.keys(now), ...Object.keys(saved)].filter((k) => now[k] !== saved[k])).size
  })
  const editedMap = computed(() => {
    const src = textMode.value
      ? buildRows(activeName.value, Object.fromEntries(parseDotenv(envText.value).entries.map((e) => [e.k, e.v])))
      : rows.value
    return mapOf(src)
  })
  const envDirty = computed(() => !sameMap(editedMap.value, savedMap(activeName.value)))

  function validateEnv(): Record<string, string> | null {
    const env: Record<string, string> = {}
    for (const [i, r] of rows.value.entries()) {
      const k = r.k.trim()
      if (r.inh && r.v === '') continue
      if (k === '' && r.v === '') continue
      if (!/^[^\s=]+$/.test(k)) {
        envError.value = `Row ${i + 1}: "${k || '(empty)'}" is not a valid variable name.`
        return null
      }
      if (k.toUpperCase() === 'PORT') {
        envError.value = `Row ${i + 1}: set the port in Project settings, not here.`
        return null
      }
      if (k in env) {
        envError.value = `Row ${i + 1}: ${k} is listed twice.`
        return null
      }
      env[k] = r.v
    }
    envError.value = ''
    return env
  }

  async function saveEnv(thenRestart: boolean): Promise<boolean> {
    if (textMode.value) setRows(rowsFromText())
    const vars = validateEnv()
    if (!vars) {
      tab.value = 'env'
      return false
    }
    envSaving.value = true
    try {
      const name = activeName.value
      if (!name) await updateProject(p.value.id, { env: vars })
      else await updateProject(p.value.id, { envs: envs.value.map((e) => (e.name === name ? { name, vars } : e)) })
      resetRows()
      const fresh = config.value.projects.find((x) => x.id === p.value.id)
      if (thenRestart && fresh) {
        await (isActive(state.value) ? actions.restart(fresh) : actions.start(fresh))
        tab.value = 'overview'
      } else {
        toast.show(`${name || 'Default'} saved. It applies the next time the project starts.`)
      }
      return true
    } catch (err) {
      envError.value = `Could not save: ${String(err)}`
      tab.value = 'env'
      return false
    } finally {
      envSaving.value = false
    }
  }

  // Perubahan yang belum disimpan ikut dijaga saat pindah project, menutup
  // panel, pindah layar, atau ganti environment.
  const guard = useUnsavedGuard()
  const guardSource: UnsavedSource = {
    get label() {
      return activeName.value || 'Default'
    },
    get owner() {
      return p.value.name
    },
    get changes() {
      return changeCount.value
    },
    save: () => saveEnv(false),
    discard: () => {
      textMode.value = false
      pasteNote.value = null
      resetRows()
    },
  }
  watch(envDirty, (dirty) => guard.setSource(dirty ? guardSource : null), { immediate: true })
  onBeforeUnmount(() => {
    if (guard.source.value === guardSource) guard.setSource(null)
  })

  async function selectEnv(name: string): Promise<void> {
    if (name === activeName.value) return
    if (!(await guard.confirmLeave())) return
    await updateProject(p.value.id, { activeEnv: name || null })
  }

  const ENV_NAME = /^[A-Za-z0-9_-]{1,40}$/
  const newEnvOpen = ref(false)
  const newEnvName = ref('')
  const newEnvCopy = ref('')
  const newEnvError = computed(() => {
    const n = newEnvName.value.trim()
    if (!n) return ''
    if (!ENV_NAME.test(n)) return 'Use letters, numbers, - and _ (up to 40).'
    if (n.toLowerCase() === 'default' || envs.value.some((e) => e.name.toLowerCase() === n.toLowerCase())) return `${n} already exists.`
    return ''
  })
  function openNewEnv(): void {
    newEnvName.value = ''
    newEnvCopy.value = ''
    newEnvOpen.value = true
  }
  async function createEnv(): Promise<void> {
    const name = newEnvName.value.trim()
    if (!name || newEnvError.value) return
    const vars = newEnvCopy.value ? savedMap(newEnvCopy.value) : {}
    await updateProject(p.value.id, { envs: [...envs.value, { name, vars }], activeEnv: name })
    newEnvOpen.value = false
    toast.show(`Created ${name}. Default's variables still apply; set only what changes.`)
  }

  const deleteEnvOpen = ref(false)
  async function deleteEnv(): Promise<void> {
    const name = activeName.value
    if (!name) return
    await updateProject(p.value.id, { envs: envs.value.filter((e) => e.name !== name), activeEnv: null })
    deleteEnvOpen.value = false
    toast.show(`Deleted ${name}. ${p.value.name} uses Default now.`)
  }

  const defaultCount = computed(() => Object.keys(p.value.env ?? {}).length)
  /** Canvas I10: Terminal here membawa Environment aktif dan versi mise project. */
  const terminalTitle = computed(
    () => `Terminal here, with ${activeName.value || 'Default'} from the Environment tab and this project's mise versions`,
  )

  return {
    activeName, envOptions, envDirty, selectEnv, openNewEnv, textMode, toRows, toText, restartToApply, runningEnv,
    envHelpOpen, showEnvSearch, envSearch, envSaving, saveEnv, pasteNote, pasteDetail, envText, visibleRows,
    rows, showGroups, defaultStart, onPaste, removeRow, addRow, envError, deleteEnvOpen, newEnvOpen, newEnvName,
    newEnvError, createEnv, newEnvCopy, envs, deleteEnv,
    activeChanges, defaultCount, terminalTitle,
  }
}
