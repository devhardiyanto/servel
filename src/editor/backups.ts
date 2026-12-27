import { backupDrop, backupPut, errorText, type Backup } from './api'
import { pathKey } from './paths'
import { createTaskQueue } from './taskQueue'

// Menulis dan menghapus cadangan satu file harus berurutan: tulis yang selesai
// setelah hapus akan menghidupkan lagi cadangan file yang sudah disimpan.
const queue = createTaskQueue<string>()
/** Cadangan yang ada di disk: `pathKey` (sama dengan `file_name` di backup.rs) → path. */
const held = new Map<string, string>()

/** `stale`: yang gagal adalah menghapus cadangan usang; isinya akan muncul lagi saat dibuka. */
export interface BackupFailure { path: string; reason: string; stale?: boolean }

/** Tulis dan hapus yang masih berjalan, termasuk dari cadangan berkala. */
export const backupsBusy = queue.anyBusy
export const backupsIdle = queue.allIdle

/** Cadangan ini sudah ada di disk, dari sesi sebelumnya. */
export function holdBackup(path: string): void {
  held.set(pathKey(path), path)
}

/**
 * `make` dipanggil saat gilirannya tiba; `null` berarti cadangan tidak lagi diperlukan.
 * Hasilnya kegagalan (disk penuh, tidak ada izin), atau `null` bila isinya aman.
 */
export function putBackup(path: string, make: () => Backup | null): Promise<BackupFailure | null> {
  return queue.run(pathKey(path), async () => {
    const b = make()
    if (!b) return null
    await backupPut(b)
    holdBackup(path)
    return null
  }).catch((e) => ({ path, reason: errorText(e) }))
}

/** Yang gagal dihapus tetap tercatat, sehingga `dropObsolete` berikutnya mencoba lagi. */
export function dropBackup(path: string): Promise<BackupFailure | null> {
  return queue.run(pathKey(path), async () => {
    await backupDrop(path)
    held.delete(pathKey(path))
    return null
  }).catch((e) => ({ path, reason: errorText(e), stale: true }))
}

/**
 * Hapus cadangan yang tidak lagi milik file mana pun di `needed`: file dipindah, atau
 * di-undo sampai bersih. Dilewati bila ada yang belum termasuk `written`, yaitu yang baru
 * saja ditulis: cadangan di path lama bisa jadi satu-satunya salinan.
 */
export async function dropObsolete(needed: string[], written: Set<string>): Promise<BackupFailure[]> {
  if (needed.some((p) => !written.has(p))) return []
  const need = new Set(needed.map(pathKey))
  const done = await Promise.all([...held].filter(([k]) => !need.has(k)).map(([, path]) => dropBackup(path)))
  return done.filter((x) => x !== null)
}
