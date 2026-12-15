// `window.open` tidak membuka browser sistem di webview Tauri; pakai plugin opener,
// `window.open` hanya cadangan di browser biasa.
import { openUrl } from '@tauri-apps/plugin-opener'

export async function openExternal(url: string): Promise<void> {
  try {
    await openUrl(url)
  } catch {
    window.open(url, '_blank', 'noopener')
  }
}
