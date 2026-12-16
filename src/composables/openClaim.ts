// Satu Open per project untuk jendela utama dan tray (`site_open_claim` di Rust).
// Klaim hanya dilepas oleh pemiliknya, dan klaim yang gagal tidak dianggap berhasil.
import { invoke } from '@tauri-apps/api/core'

/** `here` = Open yang sama sedang berjalan di jendela ini; `elsewhere` = tray memegangnya. */
export type ClaimResult = { ok: true } | { ok: false; reason: 'here' | 'elsewhere' } | { ok: false; reason: 'error'; error: string }

/** Open yang klaimnya dipegang jendela ini. */
const claimed = new Set<string>()

export async function claimOpen(id: string): Promise<ClaimResult> {
  if (claimed.has(id)) return { ok: false, reason: 'here' }
  // Dicatat sebelum IPC menjawab supaya klik kedua di jendela ini langsung ditolak.
  claimed.add(id)
  try {
    if (await invoke<boolean>('site_open_claim', { id })) return { ok: true }
    claimed.delete(id)
    return { ok: false, reason: 'elsewhere' }
  } catch (e) {
    claimed.delete(id)
    return { ok: false, reason: 'error', error: String(e) }
  }
}

export function releaseOpen(id: string): void {
  if (!claimed.delete(id)) return
  void invoke('site_open_release', { id }).catch(() => undefined)
}

export function claimedIds(): string[] {
  return [...claimed]
}
