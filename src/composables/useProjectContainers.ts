import { computed, ref, watch, onBeforeUnmount, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { containerPort } from '@/utils/ports'
import { useEngineStatus } from '@/composables/useEngineStatus'
import { useServices } from '@/composables/useServices'
import type { RunMode } from '@/types/mise'

export function useProjectContainers(form: Readonly<Ref<{ path: string; port: string }>>) {
  // Run with (Flow K): Command, Dockerfile, atau Compose.
  const runMode = ref<RunMode>('command')
  const cform = ref({ dockerfile: '', containerPort: '', joinServices: true, composeFile: '', skip: [] as string[], composeService: '' })
  interface ComposePort { service: string; host: number | null; followsProjectPort: boolean; container: number }
  const cinfo = ref<{ dockerfile: boolean; composeFile: string | null; composeServices: string[]; composePorts: ComposePort[]; exposePort: number | null } | null>(null)
  /** File container yang ada di folder (canvas K1: "Found in the folder"). */
  const foundFiles = computed(() => [cinfo.value?.dockerfile ? 'Dockerfile' : '', cinfo.value?.composeFile ?? ''].filter(Boolean))
  // Pindah ke Dockerfile dengan port kosong: isi dari EXPOSE.
  watch([runMode, cinfo], () => {
    if (runMode.value === 'dockerfile' && !cform.value.containerPort && cinfo.value?.exposePort) {
      cform.value.containerPort = String(cinfo.value.exposePort)
    }
  })
  const { engine } = useEngineStatus()
  const svc = useServices()
  const runModes = [
    { value: 'command', label: 'Command' },
    { value: 'dockerfile', label: 'Dockerfile' },
    { value: 'compose', label: 'Compose' },
  ]
  /** Service compose yang namanya sama dengan service Kova: tawarkan pakai milik Kova. */
  const overlapping = computed(() => (cinfo.value?.composeServices ?? []).filter((n) => svc.definitions.value.some((d) => d.id === n || d.name.toLowerCase() === n.toLowerCase())))
  async function loadContainerInfo(): Promise<void> {
    cinfo.value = null
    if (!form.value.path) return
    try {
      cinfo.value = await invoke('project_container_info', { path: form.value.path, composeFile: cform.value.composeFile.trim() || null })
    } catch {
      cinfo.value = null
    }
  }
  watch(() => form.value.path, loadContainerInfo)
  let composeFileTimer: ReturnType<typeof setTimeout> | undefined
  onBeforeUnmount(() => clearTimeout(composeFileTimer))
  watch(() => cform.value.composeFile, () => {
    clearTimeout(composeFileTimer)
    composeFileTimer = setTimeout(() => void loadContainerInfo(), 300)
  })

  // Canvas K6: service compose yang menjawab di port project.
  const answerOptions = computed(() => {
    const names = cinfo.value?.composeServices ?? []
    const list = cform.value.composeService && !names.includes(cform.value.composeService) ? [cform.value.composeService, ...names] : names
    return [{ value: '', label: 'Not chosen' }, ...list.map((n) => ({ value: n, label: n }))]
  })
  const answerPorts = computed(() => (cinfo.value?.composePorts ?? []).filter((x) => x.service === cform.value.composeService))
  // Belum dipilih: usulkan service yang sudah memetakan port project, lalu yang punya port.
  watch([runMode, cinfo], () => {
    if (runMode.value !== 'compose' || cform.value.composeService || !cinfo.value) return
    const ports = cinfo.value.composePorts
    const port = Number(form.value.port)
    const pick = ports.find((x) => x.followsProjectPort || (port > 0 && x.host === port)) ?? ports.find((x) => x.host !== null)
    if (pick) cform.value.composeService = pick.service
  })
  /** Kalimat di bawah pilihan: port mana yang dipakai dan siapa yang memetakannya. */
  const answerNote = computed(() => {
    const svc = cform.value.composeService
    const port = form.value.port.trim() || 'the project port'
    const file = cform.value.composeFile.trim() || cinfo.value?.composeFile || 'the compose file'
    if (!svc) return `Kova only checks that something answers on ${port}.`
    const own = answerPorts.value.find((x) => x.followsProjectPort || (x.host !== null && String(x.host) === form.value.port.trim()))
    if (own?.followsProjectPort) return `${file} publishes \${PORT} for ${svc}; Kova sets PORT to ${port}.`
    if (own) return `${file} already publishes ${port} for ${svc}; Kova adds nothing.`
    const cport = containerPort(cform.value.containerPort) || answerPorts.value[0]?.container || port
    return `Kova adds 127.0.0.1:${port} to ${svc}:${cport} when it starts compose.`
  })

  return {
    runMode, runModes, cform, cinfo, foundFiles, engine, overlapping, loadContainerInfo,
    answerOptions, answerPorts, answerNote,
  }
}
