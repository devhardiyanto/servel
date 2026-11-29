// Bagian (proses) sebuah baris log project untuk chip kedua di Logs.
// `composer run dev` / `concurrently` memberi prefiks `[server]`, `[queue]`,
// `[vite]` pada tiap baris; proses tambahan Kova juga menulis `[nama]`.

const PART_PREFIX = /^\[([A-Za-z0-9_.:-]{1,24})\](?:\s|$)/

/**
 * Nama bagian dari prefiks `[nama]` di awal baris. Baris tanpa prefiks dari
 * project yang punya proses tambahan (`withProcesses` = true) berasal dari
 * dev server, jadi `server`; selain itu kosong.
 */
export function partOf(text: string, withProcesses: boolean): string {
  return PART_PREFIX.exec(text)?.[1] ?? (withProcesses ? 'server' : '')
}
