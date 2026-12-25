// Memastikan .exe Windows memesan stack main thread yang cukup. Bawaan linker
// (1 MB) membuat Kova mati saat Kova Database menyambung (v3.39.16, v3.39.17).
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

export const MIN_STACK = 8 * 1024 * 1024

/** SizeOfStackReserve dari header PE32+. */
export function stackReserve(exe) {
  const pe = exe.readUInt32LE(0x3c)
  if (exe.toString('latin1', pe, pe + 4) !== 'PE\0\0') throw new Error('not a PE file')
  const optional = pe + 24
  if (exe.readUInt16LE(optional) !== 0x20b) throw new Error('not a 64-bit PE file')
  return Number(exe.readBigUInt64LE(optional + 72))
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const path = process.argv[2]
  if (!path) throw new Error('usage: node scripts/check-stack.mjs <file.exe>')
  const size = stackReserve(readFileSync(path))
  console.log(`${path}: main thread stack ${size} bytes`)
  if (size < MIN_STACK) {
    console.error(`expected at least ${MIN_STACK}; see src-tauri/build.rs`)
    process.exit(1)
  }
}
