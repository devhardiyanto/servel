import { useRuntimeLocation } from '@/composables/useRuntimeLocation'
import { useLogs } from '@/composables/useLogs'
import { useRuntimeInstall, freshKey, type RuntimeTool } from '@/composables/useRuntimeInstall'
import { computed, ref, watch, type Ref } from 'vue'

export function useToolInstallActions(
  tool: Ref<RuntimeTool>,
  actionError: Ref<string>,
  extFocus: Ref<string | null>,
  refresh: (tool: string, location: string, global: boolean) => void,
) {
  const { loc } = useRuntimeLocation()
  const distroArg = computed(() => loc.value || null)
  const { lines } = useLogs()
  const rtInstall = useRuntimeInstall()
  const isFresh = (version: string): boolean => rtInstall.fresh.value.has(freshKey(tool.value, version, distroArg.value))
  // The job lives in useRuntimeInstall, so it survives leaving this page.
  const newVersion = ref('')
  const installing = computed(() => rtInstall.current.value)
  const installLine = computed(() => {
    if (!installing.value) return ''
    const l = [...lines.value].reverse().find((x) => x.src === 'MISE')
    return l?.text ?? ''
  })

  async function install(version = newVersion.value.trim()): Promise<void> {
    if (!version || installing.value) return
    actionError.value = ''
    const r = await rtInstall.install(tool.value, version, distroArg.value)
    if (r?.ok && newVersion.value.trim() === version) newVersion.value = ''
  }

  /** Install terakhir yang gagal, untuk Retry di banner (canvas E2). */
  const failedInstall = ref<{ tool: string; version: string; distro: string } | null>(null)
  const canRetryInstall = computed(() => {
    const f = failedInstall.value
    return !!f && !!actionError.value && f.tool === tool.value && f.distro === loc.value
  })
  function retryInstall(): void {
    const f = failedInstall.value
    if (!f) return
    actionError.value = ''
    failedInstall.value = null
    void install(f.version)
  }

  // Reload when an install finishes, including one that ended while this page
  // was closed (onMounted loads anyway in that case).
  watch(rtInstall.lastResult, (r) => {
    if (!r) return
    if (!r.ok && !r.cancelled) {
      actionError.value = r.error
      failedInstall.value = { tool: r.tool, version: r.version, distro: r.distro ?? '' }
    }
    refresh(r.tool, r.distro ?? '', r.madeGlobal)
    if (r.ok && r.tool === 'php') {
      const v = [...rtInstall.fresh.value].filter((k) => k.startsWith('php@')).pop()?.slice(4)
      if (v) extFocus.value = v
    }
  })

  async function cancelInstall(): Promise<void> {
    await rtInstall.cancel()
  }

  return {
    isFresh, newVersion, installing, installLine, install,
    failedInstall, canRetryInstall, retryInstall, cancelInstall,
  }
}
