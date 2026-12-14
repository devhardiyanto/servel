import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'

export function unavailable(port: number | undefined): string {
  return `Readiness check failed. localhost:${port} is not answering. Check the command and port, then retry.`
}

/** Status Running bisa tertinggal setelah server berhenti menjawab. */
export async function openLocalhost(port: number | undefined, current: () => boolean): Promise<string | null> {
  if (!port) return 'Setup check failed. Choose a port in Project settings.'
  try {
    const ready = await invoke<boolean>('site_port_ready', { port })
    // Cancel atau perubahan status selama pengecekan tidak boleh membuka browser.
    if (!current()) return null
    if (!ready) return unavailable(port)
  } catch (e) {
    return `Readiness check failed. ${String(e)}`
  }

  try {
    await openUrl(`http://localhost:${port}`)
    return null
  } catch (e) {
    return `Browser launch failed. Check your default browser and retry. ${String(e)}`
  }
}
