import { useTemplateRef, computed, ref, watch, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { useSetupEngine } from './useSetupEngine'

export function useSetupMise({ status, platform, isWindows, check }: ReturnType<typeof useSetupEngine>) {
  // Langkah 2: mise
  // mise satu-satunya pengelola versi PHP/Node.
  const usesMise = computed<boolean>(() => !!status.value?.mise_installed)

  // mise belum ada: Windows dipasang satu klik lewat winget; macOS/Linux
  // diberi perintah resminya.
  const installingMise = ref(false)
  const miseInstallMsg = ref('')
  const miseInstallErr = ref('')
  /** "I'll install it myself": tampilkan perintahnya, lalu Check again / Skip. */
  const miseManual = ref(false)

  /** Output winget baris per baris saat berjalan. */
  const wingetLines = ref<string[]>([])
  const wingetProgress = ref('')
  const outEl = useTemplateRef<HTMLElement>('outEl')

  async function installMise(): Promise<void> {
    installingMise.value = true
    miseInstallErr.value = ''
    miseInstallMsg.value = ''
    wingetLines.value = []
    wingetProgress.value = ''
    const offLine = await listen<{ line: string; source?: string }>('cmd-output', (e) => {
      if (e.payload.source === 'MISE') wingetLines.value = [...wingetLines.value, e.payload.line].slice(-200)
    })
    const offProgress = await listen<{ text: string }>('mise-install-progress', (e) => {
      wingetProgress.value = e.payload.text
    })
    try {
      miseInstallMsg.value = await invoke<string>('mise_install_winget')
      await check()
    } catch (err) {
      miseInstallErr.value = String(err)
    } finally {
      offLine()
      offProgress()
      wingetProgress.value = ''
      installingMise.value = false
    }
  }

  const miseInstallCmd = computed<string>(() => {
    if (isWindows.value) return 'winget install jdx.mise'
    if (platform.value === 'macos') return 'brew install mise'
    return 'curl https://mise.run | sh'
  })

  /** Minta pasang · memasang · selesai · gagal · pasang sendiri. */
  const misePhase = computed<'ask' | 'running' | 'done' | 'failed' | 'manual'>(() => {
    if (usesMise.value) return 'done'
    if (installingMise.value) return 'running'
    if (miseInstallErr.value) return 'failed'
    if (!isWindows.value || miseManual.value) return 'manual'
    return 'ask'
  })
  const wingetMissing = computed<boolean>(() => /winget is not available/i.test(miseInstallErr.value))
  const miseTitle = computed<string>(() =>
    misePhase.value === 'done' ? 'mise is installed' : 'Install mise to manage PHP, Node, Go and Python',
  )
  const miseText = computed<string>(() => {
    if (misePhase.value === 'done') {
      const v = status.value?.mise_version
      return `${v ? `mise ${v}. ` : ''}Kova uses it for every runtime version.`
    }
    if (misePhase.value === 'manual') return `Run this in a terminal, then press Check again. You can also continue without it.`
    return 'Kova uses mise for versions. It is not installed yet.'
  })
  /** Baris log di kartu: perintah winget, output-nya, lalu hasil. */
  const miseLog = computed<{ x: string; cmd?: boolean }[]>(() => {
    if (misePhase.value === 'ask' || misePhase.value === 'manual') return []
    if (!installingMise.value && wingetLines.value.length === 0 && !miseInstallMsg.value) return []
    const [first, ...rest] = wingetLines.value
    const lines: { x: string; cmd?: boolean }[] = [{ x: `> ${first ?? miseInstallCmd.value}`, cmd: true }]
    lines.push(...rest.map((x) => ({ x })))
    if (miseInstallMsg.value) lines.push({ x: miseInstallMsg.value })
    return lines
  })

  watch(() => miseLog.value.length, () => nextTick(() => outEl.value?.scrollTo({ top: outEl.value.scrollHeight })))

  return {
    miseTitle, miseText, misePhase, miseInstallCmd, miseLog, wingetProgress,
    wingetMissing, miseInstallErr, installMise, miseManual,
  }
}
