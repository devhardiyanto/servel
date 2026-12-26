import { backupDrop, backupPut, errorText, type Backup } from './api'
import { createTaskQueue } from './taskQueue'

// Menulis dan menghapus cadangan satu file harus berurutan: tulis yang selesai
// setelah hapus akan menghidupkan lagi cadangan file yang sudah disimpan.
const queue = createTaskQueue<string>()
// Nama file cadangan tidak membedakan huruf besar (lihat `file_name` di backup.rs).
const keyOf = (path: string) => path.toLowerCase()
/** Cadangan yang ada di disk: kunci → path. */
const held = new Map<string, string>()

export interface BackupFailure { path: string; reason: string }

/** Cadangan ini sudah ada di disk, dari sesi sebelumnya. */
export function holdBackup(path: string): void {
  held.set(keyOf(path), path)
}

/**
 * `make` dipanggil saat gilirannya tiba; `null` berarti cadangan tidak lagi diperlukan.
 * Hasilnya kegagalan (disk penuh, tidak ada izin), atau `null` bila isinya aman.
 */
export function putBackup(path: string, make: () => Backup | null): Promise<BackupFailure | null> {
  return queue.run(keyOf(path), async () => {
    const b = make()
    if (!b) return null
    await backupPut(b)
    holdBackup(path)
    return null
  }).catch((e) => ({ path, reason: errorText(e) }))
}

export function dropBackup(path: string): Promise<void> {
  return queue.run(keyOf(path), async () => {
    await backupDrop(path)
    held.delete(keyOf(path))
  }).catch(() => {})
}

/**
 * Hapus cadangan yang tidak lagi milik file mana pun di `needed`: file dipindah, atau
 * di-undo sampai bersih. Dilewati bila ada yang belum termasuk `written`, yaitu yang baru
 * saja ditulis: cadangan di path lama bisa jadi satu-satunya salinan.
 */
export async function dropObsolete(needed: string[], written: Set<string>): Promise<void> {
  if (needed.some((p) => !written.has(p))) return
  const need = new Set(needed.map(keyOf))
  await Promise.all([...held].filter(([k]) => !need.has(k)).map(([, path]) => dropBackup(path)))
}
