import { computed, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'
import { useProjectActions } from '@/composables/useProjectActions'
import { wslDistro } from '@/utils/wsl'
import { invoke } from '@tauri-apps/api/core'
import { openLocalhost } from './openLocalhost'
import { useConfig } from '@/composables/useConfig'
import { useLogs } from '@/composables/useLogs'
import { useServices } from '@/composables/useServices'
import { useEngineStatus } from '@/composables/useEngineStatus'
import { lastStepIndex } from '@/utils/buildPhase'
import { useToast } from '@/composables/useToast'
import { useProjectRuntime, isActive } from '@/composables/useProjectRuntime'
import type { Project, ToolCurrent } from '@/types/mise'

export function useProjectOverview(p: Ref<Project>) {
  const { config, updateProject } = useConfig()
  const { lines } = useLogs()
  const services = useServices()
  const toast = useToast()
  const runtime = useProjectRuntime()
  const actions = useProjectActions()
  const state = computed(() => runtime.stateOf(p.value.id))
  const info = computed(() => runtime.infoOf(p.value.id))
  const error = computed(() => actions.errors.value[p.value.id] ?? '')
  /** Start ditolak karena port dipakai program lain: port itu. */
  const busyPort = computed(() => {
    const m = /\bport (\d+) is used by another program/.exec(error.value)
    return m ? Number(m[1]) : null
  })
  const portSuggestion = ref<number | null>(null)
  watch(busyPort, async (port) => {
    portSuggestion.value = null
    if (!port) return
    try {
      const r = await invoke<{ suggestion: number | null }>('project_port_check', { port, taken: actions.takenPorts(p.value.id) })
      portSuggestion.value = r.suggestion
    } catch {
      portSuggestion.value = null
    }
  }, { immediate: true })
  /** Port yang dicetak app, bila berbeda dari port project. */
  const printedPort = computed(() => {
    const n = info.value?.printedPort ?? null
    return n && n !== p.value.port ? n : null
  })
  async function usePort(port: number | null, kind: 'moved' | 'printed' = 'moved'): Promise<void> {
    if (!port) return
    const { id, port: from = 0 } = p.value
    actions.setError(id, '')
    try {
      await updateProject(id, { port })
    } catch (e) {
      toast.error(`Could not save the port: ${String(e)}`)
      return
    }
    actions.portNotes.value = { ...actions.portNotes.value, [id]: { kind, from, to: port } }
    const updated = config.value.projects.find((x) => x.id === p.value.id)
    if (updated) await (isActive(state.value) ? actions.restart(updated) : actions.start(updated))
  }
  async function openPrinted(): Promise<void> {
    const port = printedPort.value
    if (!port) return
    const error = await openLocalhost(port, () => printedPort.value === port && isActive(state.value))
    if (error) toast.error(error)
  }
  const lastStep = computed(() => lastStepIndex(projectLines.value))
  const inBuild = computed(
    () => p.value.runMode === 'dockerfile' && lastStep.value >= 0 && /^\$ \S+ build /.test(projectLines.value[lastStep.value].text),
  )
  /** "step 3 of 4" dari baris build `[3/4]` (Docker BuildKit dan WSLC sama). */
  const buildStep = computed(() => {
    if (!inBuild.value) return ''
    for (let i = projectLines.value.length - 1; i > lastStep.value; i--) {
      const m = /\[(\d+)\/(\d+)\]/.exec(projectLines.value[i].text)
      if (m) return `step ${m[1]} of ${m[2]}`
    }
    return ''
  })
  const buildFailed = computed(() => state.value === 'exited' && inBuild.value)
  const building = computed(() => state.value === 'starting' && inBuild.value)
  /** Keluaran build, tampil di atas Overview selama membangun dan setelah gagal. */
  const buildLines = computed(() => (building.value || buildFailed.value ? projectLines.value.slice(lastStep.value).slice(-200) : []))
  const buildProgress = computed(() => {
    const m = /^step (\d+) of (\d+)$/.exec(buildStep.value)
    return m ? { value: Number(m[1]), max: Number(m[2]) } : null
  })

  const statusLine = computed(
    () =>
      (state.value === 'starting' && inBuild.value ? `building image${buildStep.value ? ` · ${buildStep.value}` : ''}` : actions.stateLabel(p.value)) +
      (state.value === 'running' ? ` · :${p.value.port}` : '') +
      (isActive(state.value) && info.value?.envName ? ` · ${info.value.envName}` : ''),
  )
  /** Distro WSL tempat command dijalankan; `null` = Windows/OS ini. */
  const runsInWsl = computed(() => (p.value.wsl && (p.value.runMode ?? 'command') === 'command' ? wslDistro(p.value.path) : null))
  /** Run with: Dockerfile / Compose → "Container · kova/<nama>". */
  const containerLabel = computed(() => {
    const base = p.value.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40) || 'project'
    // Sama dengan instance_slug di sites/container.rs: slug + 8 karakter id.
    const short = p.value.id.replace(/[^a-zA-Z0-9]/g, '').slice(0, 8).toLowerCase()
    const slug = short ? `${base}-${short}` : base
    if (p.value.runMode === 'dockerfile') return `Container · kova/${slug} (${p.value.container?.dockerfile || 'Dockerfile'})`
    if (p.value.runMode === 'compose') return `Compose · ${p.value.container?.composeFile || 'compose.yaml'} (project kova-${slug})`
    return ''
  })
  /** Canvas K7: container project compose dan statusnya, diperbarui selama berjalan. */
  const composeContainers = ref<{ service: string; state: string; ports: number[] }[]>([])
  let composeTimer: ReturnType<typeof setInterval> | undefined
  async function loadCompose(): Promise<void> {
    if (p.value.runMode !== 'compose' || !isActive(state.value)) {
      composeContainers.value = []
      return
    }
    composeContainers.value = await invoke<{ service: string; state: string; ports: number[] }[]>('project_compose_ps', { projectId: p.value.id }).catch(() => [])
  }
  watch(
    () => [p.value.runMode, state.value] as const,
    () => {
      clearInterval(composeTimer)
      void loadCompose()
      if (p.value.runMode === 'compose' && isActive(state.value)) composeTimer = setInterval(() => void loadCompose(), 5000)
    },
    { immediate: true },
  )
  onBeforeUnmount(() => clearInterval(composeTimer))

  /** Canvas K3: bagaimana container menjangkau service Kova. */
  const { engine } = useEngineStatus()
  const containerNetwork = computed(() =>
    engine.value === 'wslc'
      ? 'Ports on this PC (WSL containers has no shared network). Environment values are passed with -e.'
      : p.value.container?.joinServices === false
        ? 'Own network; services through their ports on this PC. Environment values are passed with -e.'
        : 'servel_default · services by name, e.g. servel_mysql:3306. Environment values are passed with -e.',
  )
  const tools = ref<ToolCurrent[] | null>(null)
  async function loadTools(): Promise<void> {
    if (!p.value.path) {
      tools.value = []
      return
    }
    try {
      tools.value = runsInWsl.value
        ? await invoke<ToolCurrent[]>('wsl_project_tools', { path: p.value.path })
        : await invoke<ToolCurrent[]>('mise_project_tools', { path: p.value.path })
    } catch {
      tools.value = []
    }
  }
  onMounted(loadTools)
  watch(() => [p.value.path, p.value.wsl], loadTools)

  const profile = computed(() =>
    p.value.profileId ? config.value.profiles.find((x) => x.id === p.value.profileId) : undefined,
  )
  const profileServices = computed(() =>
    (profile.value?.serviceIds ?? []).map((id) => ({
      id,
      name: services.definitions.value.find((d) => d.id === id)?.name ?? id,
      state: services.uiState.value[id]?.status === 'running' ? ('running' as const) : ('stopped' as const),
    })),
  )

  async function toggleRestartOnCrash(): Promise<void> {
    try {
      await useConfig().updateProject(p.value.id, { restartOnCrash: p.value.restartOnCrash === false ? null : false })
    } catch (e) {
      toast.error(`Could not save: ${String(e)}`)
    }
  }

  /** Start on open: langkah sebelum browser dibuka (canvas NA3). */
  const openingNow = computed(() => actions.opening.value[p.value.id] ?? null)
  const nowTick = ref(Date.now())
  let tickTimer: number | undefined
  watch(openingNow, (o) => {
    window.clearInterval(tickTimer)
    if (o) tickTimer = window.setInterval(() => (nowTick.value = Date.now()), 1000)
  })
  onBeforeUnmount(() => window.clearInterval(tickTimer))
  const openingSeconds = computed(() =>
    openingNow.value ? Math.max(0, Math.round((nowTick.value - openingNow.value.since) / 1000)) : 0,
  )
  type StepState = 'done' | 'now' | 'todo'
  const openSteps = computed<{ label: string; detail: string; state: StepState }[]>(() => {
    const s = state.value
    const servicesNeeded = p.value.startServices && profileServices.value.length > 0
    const steps: { label: string; detail: string; state: StepState }[] = []
    if (servicesNeeded) {
      for (const x of profileServices.value) {
        const port = services.definitions.value.find((d) => d.id === x.id)?.ports[0]?.host
        const up = x.state === 'running'
        steps.push({ label: up ? `${x.name} is running` : `Starting ${x.name}`, detail: port ? `port ${port}` : '', state: up ? 'done' : 'now' })
      }
    }
    const serverStarted = s === 'starting' || s === 'running'
    steps.push({
      label: `Starting ${p.value.command?.trim() || 'the project'}`,
      detail: isContainerModeProject.value ? 'Container' : 'Dev server',
      state: s === 'running' ? 'done' : serverStarted ? 'done' : 'now',
    })
    steps.push({
      label: `Waiting for localhost:${p.value.port} to answer`,
      detail: s === 'running' ? 'Answered' : `${openingSeconds.value} s`,
      state: s === 'running' ? 'done' : serverStarted ? 'now' : 'todo',
    })
    steps.push({
      label: openingNow.value?.browse === false ? 'Ready to paste the copied URL' : 'Open in browser',
      detail: 'Only after the port answers',
      state: 'todo',
    })
    return steps
  })
  const isContainerModeProject = computed(() => p.value.runMode === 'dockerfile' || p.value.runMode === 'compose')

  const projectLines = computed(() => lines.value.filter((l) => l.src === p.value.name))
  const recent = computed(() => projectLines.value.slice(-12))
  const last500 = computed(() => projectLines.value.slice(-500))

  // Canvas K3: waktu build dan ukuran image setelah build selesai. Nilainya dari
  // engine (`image list`); yang tidak dilaporkan engine ditulis apa adanya.
  interface ImageInfo { image: string; engine: string; created: string | null; createdSince: string | null; sizeBytes: number | null }
  const imageInfo = ref<ImageInfo | null>(null)
  const imageError = ref('')
  let imageSeq = 0
  async function loadImage(): Promise<void> {
    const seq = ++imageSeq
    if (p.value.runMode !== 'dockerfile' || inBuild.value) return
    try {
      const r = await invoke<ImageInfo>('project_image_info', { projectId: p.value.id })
      if (seq !== imageSeq) return
      imageInfo.value = r
      imageError.value = ''
    } catch (err) {
      if (seq !== imageSeq) return
      imageInfo.value = null
      imageError.value = String(err)
    }
  }
  watch(() => [p.value.id, p.value.runMode, state.value, inBuild.value] as const, () => void loadImage(), { immediate: true })
  /** "38 s" dari baris "Image built in 38 s" yang dicetak skrip run setelah build. */
  const buildDuration = computed(() => {
    for (let i = projectLines.value.length - 1; i >= 0; i--) {
      const m = /^Image built in (\d+) s$/.exec(projectLines.value[i].text.trim())
      if (m) return `${m[1]} s`
    }
    return ''
  })
  function imageSize(bytes: number): string {
    if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`
    if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(bytes >= 1e8 ? 0 : 1)} MB`
    return `${Math.max(1, Math.round(bytes / 1e3))} kB`
  }
  function builtAt(created: string): string {
    const d = new Date()
    const pad = (n: number) => String(n).padStart(2, '0')
    const today = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
    return created.startsWith(today) ? created.slice(11) : created
  }
  const engineName = computed(() => (engine.value === 'wslc' ? 'wslc' : 'Docker'))
  const imageLine = computed(() => {
    const i = imageInfo.value
    if (!i) {
      if (!imageError.value) return 'Checking…'
      return /does not list/.test(imageError.value) ? 'Not built yet. Start builds it.' : `${engineName.value} did not report the image: ${imageError.value}`
    }
    const who = i.engine || engineName.value
    const when = i.created ? `built ${builtAt(i.created)}` : i.createdSince ? `built ${i.createdSince}` : `build time not reported by ${who}`
    const took = buildDuration.value ? ` in ${buildDuration.value}` : ''
    const size = i.sizeBytes ? imageSize(i.sizeBytes) : `size not reported by ${who}`
    return `${when}${took} · ${size}`
  })

  const TOOL_LABEL: Record<string, string> = { php: 'PHP', node: 'Node', go: 'Go', python: 'Python' }
  function toolLabel(t: ToolCurrent): string {
    return TOOL_LABEL[t.tool] ?? t.tool
  }

  function sourceLabel(t: ToolCurrent): string {
    if (t.scope === 'global') return 'global'
    return t.source?.split(/[\\/]/).pop() ?? ''
  }

  return {
    busyPort, portSuggestion, printedPort, usePort, openPrinted, buildFailed, building, buildLines, buildProgress, buildStep, statusLine,
    runsInWsl, containerLabel, composeContainers, containerNetwork, tools, profile, profileServices,
    toggleRestartOnCrash, openingNow, openSteps, recent, last500, imageInfo, imageLine, inBuild,
    sourceLabel, toolLabel,
  }
}
