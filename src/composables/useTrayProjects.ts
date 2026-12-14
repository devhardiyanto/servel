import { computed, ref, type Ref } from 'vue'
import type { DotState } from '@/components/ui/StatusDot.vue'
import { canRun } from '@/composables/useProjectActions'
import { invoke } from '@tauri-apps/api/core'
import { groupIdOf, orderedProjects } from '@/utils/projectGroups'
import { useConfig } from '@/composables/useConfig'
import { useProjectRuntime } from '@/composables/useProjectRuntime'
import type { Project } from '@/types/mise'

export function useTrayProjects(error: Ref<string>, hide: () => Promise<void>) {
  const { config } = useConfig()
  const { runtime, stateOf } = useProjectRuntime()
  /**
   * Start on open (canvas NA3): project yang sedang dinyalakan untuk Open.
   * Penantiannya di Rust (`site_open`), bukan di sini: popup ini disembunyikan
   * saat kehilangan fokus dan timer di webview tersembunyi bisa diperlambat.
   */
  const opening = ref<string[]>([])
  /** UX-11: project yang gagal dibuka dari tray; "Show in Kova" membukanya di jendela utama. */
  const failedId = ref<string | null>(null)
  interface Row {
    project: Project
    dot: DotState
    hint: string
    /** Teks lengkap untuk pembaca layar: nama, status, kelompok, aksi. */
    label: string
    disabled: boolean
    /** Id kelompok yang ada; null = Ungrouped. */
    groupId: string | null
    groupName: string
  }

  const groups = computed(() => config.value.groups ?? [])

  const allRows = computed<Row[]>(() =>
    orderedProjects(config.value.projects, groups.value).map((p) => {
      const info = runtime.value[p.id]
      const st = stateOf(p.id)
      const groupId = groupIdOf(p, groups.value)
      const groupName = groups.value.find((g) => g.id === groupId)?.name ?? ''
      const row = (dot: DotState, hint: string, state: string, action: string, disabled: boolean): Row => ({
        project: p,
        dot,
        hint,
        label: `${p.name}, ${state}${groupName ? `, ${groupName}` : ''}${action ? `. ${action}` : ''}`,
        disabled,
        groupId,
        groupName,
      })
      // Environment yang dipakai, bila bukan Default.
      const env = info?.envName ? ` · ${info.envName}` : ''
      // Start on open: klik lagi membatalkan (dev server yang baru dinyalakan berhenti).
      if (opening.value.includes(p.id)) return row('starting', 'opening… · Cancel', `starting, opens localhost:${p.port} when it answers`, 'Cancel', false)
      if (st === 'running') return row('running', `:${p.port}${env}`, `running${env ? ` with ${info?.envName}` : ''}`, `Open localhost:${p.port}`, false)
      if (st === 'unresponsive') return row('unresponsive', 'not answering', 'not answering', 'Waiting for the server to answer', true)
      if (st === 'starting') return row('starting', 'starting…', 'starting', '', true)
      if (!canRun(p)) return row('stopped', 'not set up', 'not set up yet', '', true)
      if (st === 'exited') {
        const code = info?.exitCode !== null && info?.exitCode !== undefined ? ` (${info.exitCode})` : ''
        return row('exited', `exited${code} · Open`, `exited${code}`, `Start and open localhost:${p.port}`, false)
      }
      return row('stopped', 'Open', 'stopped', `Start and open localhost:${p.port}`, false)
    }),
  )

  // Daftar project tidak memanjangkan popup tanpa batas. Project aktif
  // (berjalan, memulai, tidak menjawab, keluar dengan error) naik ke atas;
  // sisanya mengikuti urutan kelompok dan project di Kova. Tertutup =
  // PROJECT_LIMIT baris pertama; "Show all" membuka daftar lengkap per kelompok
  // di kotak bergulir beserta kolom pencarian.
  const PROJECT_LIMIT = 5
  const ACTIVE: DotState[] = ['running', 'unresponsive', 'starting', 'exited']
  const showAll = ref(false)
  const filter = ref('')
  const sortedRows = computed(() => {
    const active = allRows.value.filter((r) => ACTIVE.includes(r.dot))
    return [...active, ...allRows.value.filter((r) => !ACTIVE.includes(r.dot))]
  })
  const activeCount = computed(() => allRows.value.filter((r) => r.dot === 'running' || r.dot === 'unresponsive').length)
  const overflow = computed(() => sortedRows.value.length > PROJECT_LIMIT)
  const showFilter = computed(() => showAll.value && overflow.value)
  const grouped = computed(() => groups.value.length > 0)
  const rows = computed<Row[]>(() => {
    if (!showAll.value) return sortedRows.value.slice(0, PROJECT_LIMIT)
    // Daftar lengkap dengan kelompok: urut per kelompok, bukan aktif dulu.
    const base = grouped.value ? allRows.value : sortedRows.value
    const q = filter.value.trim().toLowerCase()
    return q ? base.filter((r) => r.project.name.toLowerCase().includes(q) || r.groupName.toLowerCase().includes(q)) : base
  })

  interface Block { key: string; name: string; meta: string; rows: Row[] }
  /** Daftar lengkap dipecah per kelompok (semua terbuka di tray); tanpa kelompok, satu blok tanpa judul. */
  const blocks = computed<Block[]>(() => {
    if (!showAll.value || !grouped.value) return [{ key: '', name: '', meta: '', rows: rows.value }]
    const keys = [...groups.value.map((g) => g.id), null]
    return keys
      .map((id) => {
        const inGroup = allRows.value.filter((r) => r.groupId === id)
        const running = inGroup.filter((r) => r.dot === 'running' || r.dot === 'unresponsive').length
        const name = id ? (groups.value.find((g) => g.id === id)?.name ?? '') : 'Ungrouped'
        return {
          key: id ?? '~ungrouped',
          name,
          meta: `${inGroup.length}${running ? ` · ${running} running` : ''}`,
          rows: rows.value.filter((r) => r.groupId === id),
        }
      })
      .filter((b) => b.rows.length > 0)
  })
  const hiddenCount = computed(() => sortedRows.value.length - PROJECT_LIMIT)
  function toggleShowAll(): void {
    showAll.value = !showAll.value
    filter.value = ''
  }


  async function onProject(r: Row): Promise<void> {
    error.value = ''
    failedId.value = null
    const p = r.project
    if (opening.value.includes(p.id)) {
      await invoke('site_open_cancel', { id: p.id }).catch((e) => (error.value = String(e)))
      return
    }
    // Ditandai langsung; event `site-opening-changed` menyusul dari Rust.
    opening.value = [...opening.value, p.id]
    try {
      if (await invoke<boolean>('site_open', { project: p })) await hide()
    } catch (e) {
      error.value = `${p.name} wasn't opened. ${String(e)}`
      failedId.value = p.id
    } finally {
      opening.value = await invoke<string[]>('sites_opening').catch(() => opening.value.filter((id) => id !== p.id))
    }
  }


  return {
    showAll, filter, allRows, blocks, showFilter, rows, activeCount, overflow, hiddenCount, toggleShowAll,
    opening, onProject, failedId,
    /** Jendela utama ditampilkan (juga bila tersembunyi) dengan project dan hasil Open yang sama. */
    async showInKova(): Promise<void> {
      const id = failedId.value
      if (!id) return
      error.value = ''
      failedId.value = null
      await invoke('app_show_project', { projectId: id }).catch((e) => (error.value = String(e)))
    },
  }
}
