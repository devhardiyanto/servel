import { backupDrop, backupPut, errorText, type Backup } from './api'
import { createTaskQueue } from './taskQueue'

// Menulis dan menghapus cadangan satu file harus berurutan: tulis yang selesai
// setelah hapus akan menghidupkan lagi cadangan file yang sudah disimpan.
const queue = createTaskQueue<string>()

export interface BackupFailure { path: string; reason: string }

/**
 * `make` dipanggil saat gilirannya tiba; `null` berarti cadangan tidak lagi diperlukan.
 * Hasilnya kegagalan (disk penuh, tidak ada izin), atau `null` bila isinya aman.
 */
export function putBackup(path: string, make: () => Backup | null): Promise<BackupFailure | null> {
  return queue.run(path, async () => {
    const b = make()
    if (b) await backupPut(b)
    return null
  }).catch((e) => ({ path, reason: errorText(e) }))
}

export function dropBackup(path: string): Promise<void> {
  return queue.run(path, () => backupDrop(path)).catch(() => {})
}
