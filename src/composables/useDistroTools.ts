import { invoke } from '@tauri-apps/api/core'
import { useRuntimeLocation } from '@/composables/useRuntimeLocation'
import { useToast } from '@/composables/useToast'
import { computed, ref, watch, type Ref } from 'vue'

export function useDistroTools(actionError: Ref<string>, load: () => Promise<void>) {
  const toast = useToast()
  // Lokasi (Flow L1–L4): '' = PC ini, selain itu nama distro WSL.
  const distros = ref<string[]>([])
  const { loc, distroMise } = useRuntimeLocation()
  const distroArg = computed(() => loc.value || null)
  const installingMise = ref(false)
  const locOptions = computed(() => [{ value: '', label: 'Windows' }, ...distros.value.map((d) => ({ value: d, label: `WSL · ${d}` }))])
  async function checkDistroMise(): Promise<void> {
    distroMise.value = undefined
    const d = loc.value
    if (!d) return
    let v: string | null
    try {
      v = await invoke<string | null>('wsl_mise_version', { distro: d })
    } catch {
      v = null
    }
    // Jawaban distro yang sudah tidak dipilih tidak boleh menimpa yang baru.
    if (loc.value !== d) return
    distroMise.value = v
    pathTools.value = []
    pathVersions.value = []
    // Canvas L2: tanpa mise, tunjukkan versi yang sudah ada di PATH distro.
    if (v === null) {
      const found = await invoke<{ tool: string; version: string }[]>('wsl_path_tools', { distro: d }).catch(() => [])
      if (loc.value === d) pathTools.value = found
    } else {
      // Canvas L3: dengan mise, versi di PATH yang bukan milik mise (mis. apt) tetap tampil.
      const found = await invoke<PathTool[]>('wsl_path_versions', { distro: d }).catch(() => [])
      if (loc.value === d) pathVersions.value = found
    }
  }
  const pathTools = ref<{ tool: string; version: string }[]>([])
  interface PathTool { tool: string; version: string; path: string; package: string | null }
  const pathVersions = ref<PathTool[]>([])

  async function copyMiseCommand(): Promise<void> {
    try {
      await navigator.clipboard.writeText('curl https://mise.run | sh')
      toast.show(`Copied. Run it in ${loc.value}, then come back and Kova picks it up.`)
    } catch {
      toast.show('Could not copy. Type curl https://mise.run | sh in the distro.', { tone: 'info' })
    }
  }
  // Canvas L8: bantu menemukan php.ini milik PHP di distro.
  async function copyPhpIni(): Promise<void> {
    try {
      await navigator.clipboard.writeText('php --ini')
      toast.show('Copied php --ini. Run it in the distro to see which php.ini PHP reads.')
    } catch {
      toast.show('Could not copy. Type php --ini in the distro.', { tone: 'info' })
    }
  }
  async function openPhpIniFolder(): Promise<void> {
    const d = loc.value
    try {
      const dir = await invoke<string>('wsl_php_ini_dir', { distro: d })
      await invoke('project_open_in', { target: 'folder', path: `\\\\wsl.localhost\\${d}${dir.replace(/\//g, '\\')}` })
    } catch (err) {
      toast.error(String(err))
    }
  }
  async function installMiseInDistro(): Promise<void> {
    installingMise.value = true
    actionError.value = ''
    try {
      await invoke('wsl_mise_install', { distro: loc.value })
      toast.show(`mise is installed in ${loc.value}`)
      await checkDistroMise()
      await load()
    } catch (err) {
      actionError.value = String(err)
    } finally {
      installingMise.value = false
    }
  }
  watch(loc, async () => {
    await checkDistroMise()
    if (!loc.value || distroMise.value) void load()
  })

  return {
    distros, loc, distroMise, distroArg, installingMise, locOptions, checkDistroMise, pathTools,
    pathVersions, copyMiseCommand, copyPhpIni, openPhpIniFolder, installMiseInDistro,
  }
}
