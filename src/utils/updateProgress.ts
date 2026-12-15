// Teks progres update untuk popover dan status bar. Fungsi murni supaya mudah diuji.
import type { UpdatePhase } from '@/composables/useUpdateCheck'

export function mb(bytes: number): string {
  return (bytes / 1_048_576).toFixed(1)
}

/** "5.8 of 14.8 MB", atau "5.8 MB" bila ukuran total belum diketahui. */
export function sizeText(downloaded: number, total: number | null): string {
  return total ? `${mb(downloaded)} of ${mb(total)} MB` : `${mb(downloaded)} MB`
}

/** Label pendek di status bar saat popover disembunyikan. Kosong = tidak tampil. */
export function statusLabel(phase: UpdatePhase, percent: number | null): string {
  if (phase === 'downloading') return percent === null ? 'Downloading update' : `Downloading update · ${percent}%`
  if (phase === 'ready') return 'Update ready to install'
  if (phase === 'error') return 'Update failed'
  if (phase === 'available') return 'Update available'
  return ''
}

/** Kalimat untuk pembaca layar; hanya berganti saat fase berganti, bukan tiap persen. */
export function announceText(phase: UpdatePhase, version: string): string {
  if (phase === 'available') return `Kova ${version} is available.`
  if (phase === 'downloading') return `Downloading Kova ${version}.`
  if (phase === 'ready') return `Kova ${version} is ready to install.`
  if (phase === 'error') return 'The update failed.'
  return ''
}
