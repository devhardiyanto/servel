// Waktu untuk kunci production (KD-X1) dan sambung ulang otomatis (KD-X2).
import type { LockState } from './api'

/** Backend boleh mengirim detik atau milidetik Unix; dibaca sebagai milidetik. */
export function toMs(t: number): number {
  return t < 1e12 ? t * 1000 : t
}

/** Sisa waktu izin tulis dalam milidetik; 0 bila terkunci atau sudah lewat. */
export function remainingMs(lock: LockState | null | undefined, now: number): number {
  if (!lock?.unlockedUntil) return 0
  return Math.max(0, toMs(lock.unlockedUntil) - now)
}

export function isUnlocked(lock: LockState | null | undefined, now: number): boolean {
  return !lock?.production || remainingMs(lock, now) > 0
}

/** Menulis ke koneksi ini harus dibuka dulu. */
export function isLocked(lock: LockState | null | undefined, now: number): boolean {
  return !!lock?.production && remainingMs(lock, now) <= 0
}

/** `4:59`, `59:00`, `1:00:00`. Dibulatkan ke atas supaya 0:00 berarti benar-benar habis. */
export function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  const ss = String(s).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`
}

/** Jam lokal `10:47` saat kunci kembali. */
export function clockTime(at: number): string {
  const d = new Date(at)
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
}

export const UNLOCK_MINUTES = [5, 15, 30, 60] as const

/** Jeda sebelum percobaan sambung ulang ke-n (mulai 1): 2, 4, 8, 15, 15 detik. */
export function retryDelay(attempt: number): number {
  return Math.min(15, 2 ** attempt) * 1000
}

export const MAX_RETRIES = 5
