import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useConfig } from '@/composables/useConfig'
import type { Project } from '@/types/mise'
import type { Profile, ProfileStatus } from '@/utils/profile'

export function useProfileRecorder(
  props: { project: Project; running: boolean; armRequest: boolean },
  onArmHandled: () => void,
) {
  const { updateProject } = useConfig()

  const status = ref<ProfileStatus | null>(null)
  const error = ref('')
  const installing = ref(false)
  const installError = ref('')
  const installNote = ref('')
  const arming = ref(false)
  const pathFilter = ref('')
  const skipAssets = ref(true)
  const profile = ref<Profile | null>(null)
  const selectedRun = ref('')
  const loadingRun = ref(false)
  const now = ref(Date.now())
  /** Id rekaman saat tombol Record ditekan; rekaman lebih baru dibuka otomatis. */
  let armedFrom: string | null = null
  /** Sudah armed dan menunggu file rekaman (request bisa sedang berjalan). */
  const waiting = ref(false)
  /** Path filter rekaman yang kedaluwarsa (kosong = semua halaman). */
  const timedOut = ref<string | null>(null)

  const ready = computed(() => !!status.value && !status.value.unsupported && status.value.xhprof !== 'missing' && status.value.on && status.value.active && props.running)
  const missing = computed(() => status.value?.xhprof === 'missing')

  async function load(probe = true): Promise<void> {
    try {
      const s = await invoke<ProfileStatus>('profile_status', { projectId: props.project.id, probePhp: probe })
      if (!probe && status.value) {
        // Pemeriksaan ringan: pertahankan hasil probe PHP sebelumnya.
        s.phpVersion = status.value.phpVersion
        s.build = status.value.build
        s.xhprof = status.value.xhprof
        s.xhprofVersion = status.value.xhprofVersion
        s.error = status.value.error
      }
      status.value = s
      error.value = ''
      if (s.timedOut != null) {
        timedOut.value = s.timedOut
        waiting.value = false
        armedFrom = null
      }
      const newest = s.runs[0]?.id
      if (armedFrom !== null && newest && newest !== armedFrom) {
        armedFrom = null
        waiting.value = false
        await openRun(newest)
      } else if (!selectedRun.value && newest) {
        await openRun(newest)
      } else if (selectedRun.value && !s.runs.some((r) => r.id === selectedRun.value)) {
        selectedRun.value = ''
        profile.value = null
        if (newest) await openRun(newest)
      }
    } catch (e) {
      error.value = String(e)
    }
  }

  async function openRun(id: string): Promise<void> {
    selectedRun.value = id
    loadingRun.value = true
    try {
      profile.value = await invoke<Profile>('profile_get', { projectId: props.project.id, id })
    } catch (e) {
      profile.value = null
      error.value = String(e)
    } finally {
      loadingRun.value = false
    }
  }

  async function install(): Promise<void> {
    installing.value = true
    installError.value = ''
    installNote.value = ''
    try {
      installNote.value = await invoke<string>('profile_install', { projectId: props.project.id })
      await load()
    } catch (e) {
      installError.value = String(e)
    } finally {
      installing.value = false
    }
  }

  const changedWhileRunning = ref(false)
  async function toggleOn(): Promise<void> {
    error.value = ''
    try {
      await updateProject(props.project.id, { profiler: !props.project.profiler })
      changedWhileRunning.value = props.running
      await load(false)
    } catch (e) {
      error.value = `Could not save: ${String(e)}`
    }
  }

  async function arm(): Promise<void> {
    if (!ready.value) return
    arming.value = true
    error.value = ''
    try {
      armedFrom = status.value?.runs[0]?.id ?? ''
      timedOut.value = null
      waiting.value = true
      await invoke('profile_arm', { projectId: props.project.id, path: pathFilter.value, skipAssets: skipAssets.value })
      await load(false)
    } catch (e) {
      armedFrom = null
      waiting.value = false
      error.value = String(e)
    } finally {
      arming.value = false
    }
  }

  async function cancel(): Promise<void> {
    armedFrom = null
    waiting.value = false
    await invoke('profile_cancel', { projectId: props.project.id }).catch((e) => { error.value = String(e) })
    await load(false)
  }

  async function discard(): Promise<void> {
    if (!selectedRun.value) return
    const id = selectedRun.value
    try {
      await invoke('profile_delete', { projectId: props.project.id, id })
      selectedRun.value = ''
      profile.value = null
      await load(false)
    } catch (e) {
      error.value = String(e)
    }
  }

  // Saat armed atau menunggu hasil: periksa rekaman baru tiap 1,5 detik
  // (tanpa menjalankan php).
  let timer: ReturnType<typeof setInterval> | null = null
  watch(() => !!status.value?.armed || waiting.value, (armed) => {
    if (timer) clearInterval(timer)
    timer = null
    if (armed) {
      timer = setInterval(() => {
        now.value = Date.now()
        void load(false)
      }, 1500)
    }
  })
  onBeforeUnmount(() => { if (timer) clearInterval(timer) })

  watch(() => [props.project.id, props.project.path, props.project.wsl, props.project.runMode], () => {
    profile.value = null
    selectedRun.value = ''
    installError.value = ''
    installNote.value = ''
    changedWhileRunning.value = false
    armedFrom = null
    waiting.value = false
    timedOut.value = null
    void load().then(consumeArmRequest)
  }, { immediate: true })
  watch(() => props.running, (r) => {
    if (!r) changedWhileRunning.value = false
    void load(false)
  })
  // Tombol Profile next request di Inspector › Requests: rekam bila siap; bila
  // belum, panel ini sudah menjelaskan langkah yang kurang.
  function consumeArmRequest(): void {
    if (!props.armRequest) return
    onArmHandled()
    if (ready.value && !status.value?.armed) void arm()
  }
  watch(() => props.armRequest, (r) => { if (r && status.value) consumeArmRequest() })

  return {
    status, error, installing, installError, installNote, arming, pathFilter, skipAssets,
    profile, selectedRun, loadingRun, now, waiting, timedOut, ready, missing, changedWhileRunning,
    load, openRun, install, toggleOn, arm, cancel, discard,
  }
}
