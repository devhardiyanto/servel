import { useToast } from '@/composables/useToast'
import { invoke } from '@tauri-apps/api/core'
import { computed, ref, onMounted } from 'vue'

export function useSystemIntegration() {
  // "Start Kova when you sign in": disimpan oleh OS, bukan di config.
  const autostartOn = ref(false)
  const autostartBusy = ref(false)
  const autostartError = ref('')
  async function toggleAutostart(): Promise<void> {
    autostartBusy.value = true
    autostartError.value = ''
    try {
      autostartOn.value = await invoke<boolean>('autostart_set', { enabled: !autostartOn.value })
    } catch (err) {
      autostartError.value = String(err)
    } finally {
      autostartBusy.value = false
    }
  }

  // Perintah terminal `kova` (macOS/Linux): disalin ke ~/.local/bin atas permintaan.
  interface CliStatus { supported: boolean; installed: boolean; outdated: boolean; path: string; onPath: boolean }
  const cli = ref<CliStatus | null>(null)
  const cliBusy = ref(false)
  const cliError = ref('')
  const cliDesc = computed(() => {
    const c = cli.value
    if (!c) return ''
    if (!c.installed) return `Copies the kova command to ${c.path}`
    if (c.outdated) return `Installed at ${c.path}, from an older Kova version`
    return `Installed at ${c.path}`
  })
  async function installCli(): Promise<void> {
    cliBusy.value = true
    cliError.value = ''
    try {
      cli.value = await invoke<CliStatus>('cli_install')
      useToast().show(`Installed the kova command at ${cli.value.path}`)
    } catch (err) {
      cliError.value = String(err)
    } finally {
      cliBusy.value = false
    }
  }

  // Windows: CLI dipasang installer; Reinstall menambah lagi folder-nya ke PATH user.
  interface WinCliStatus { binDir: string; filesPresent: boolean; onPath: boolean }
  const winCli = ref<WinCliStatus | null>(null)
  const winCliBusy = ref(false)
  const winCliError = ref('')
  const winCliDesc = computed(() => {
    const c = winCli.value
    if (!c) return 'Checking…'
    if (!c.filesPresent) return `The kova files are missing from ${c.binDir}. Run the Kova installer again.`
    if (!c.onPath) return `Not on your PATH. Add ${c.binDir} so new terminals find kova.`
    return `On your PATH from ${c.binDir}. Open a new terminal after a reinstall.`
  })
  async function reinstallWinCli(): Promise<void> {
    winCliBusy.value = true
    winCliError.value = ''
    try {
      winCli.value = await invoke<WinCliStatus>('cli_windows_reinstall')
      useToast().show('Added kova to your PATH. Open a new terminal to use it.')
    } catch (err) {
      winCliError.value = String(err)
    } finally {
      winCliBusy.value = false
    }
  }

  function checkWindowsCli() {
    invoke<WinCliStatus>('cli_windows_status').then((v) => (winCli.value = v)).catch(() => {})
  }

  onMounted(() => {
    invoke<CliStatus>('cli_status').then((v) => (cli.value = v)).catch(() => {})
    invoke<boolean>('autostart_get').then((v) => (autostartOn.value = v)).catch(() => {})
  })

  return {
    autostartOn, autostartBusy, autostartError, toggleAutostart,
    cli, cliBusy, cliError, cliDesc, installCli, checkWindowsCli,
    winCli, winCliBusy, winCliError, winCliDesc, reinstallWinCli,
  }
}
