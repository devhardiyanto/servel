import { backupDrop, backupPut, type Backup } from './api'
import { createTaskQueue } from './taskQueue'

// Menulis dan menghapus cadangan satu file harus berurutan: tulis yang selesai
// setelah hapus akan menghidupkan lagi cadangan file yang sudah disimpan.
const queue = createTaskQueue<string>()

/** `make` dipanggil saat gilirannya tiba; `null` berarti cadangan tidak lagi diperlukan. */
export function putBackup(path: string, make: () => Backup | null): Promise<void> {
  return queue.run(path, async () => {
    const b = make()
    if (b) await backupPut(b)
  }).catch(() => {})
}

export function dropBackup(path: string): Promise<void> {
  return queue.run(path, () => backupDrop(path)).catch(() => {})
}
