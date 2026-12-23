// Platform yang dibangun release.yml: node scripts/release-matrix.mjs [target]
import { pathToFileURL } from 'node:url'

export const platforms = [
  { os: 'windows-latest', 'rust-target': 'x86_64-pc-windows-msvc' },
  { os: 'macos-latest', 'rust-target': 'aarch64-apple-darwin' },
  // Mesin Intel, bukan macos-latest (arm64): tiap rilis cukup satu mesin arm64,
  // yang sering habis (22 Desember 2026, v3.39.15 dan v3.39.16). Versi macOS
  // sama dengan macos-latest agar SDK-nya sama.
  { os: 'macos-26-intel', 'rust-target': 'x86_64-apple-darwin' },
  // Linux dibangun di runner tertua yang masih didukung: AppImage membawa
  // library dari runner, jadi glibc runner = glibc minimum pengguna
  // (22.04 = glibc 2.35). ubuntu-latest (26.04) butuh 2.43.
  { os: 'ubuntu-22.04', 'rust-target': 'x86_64-unknown-linux-gnu' },
]

/** `all` untuk rilis biasa; satu target untuk melengkapi draft yang sudah ada. */
export function matrix(target = 'all') {
  const include = target === 'all' ? platforms : platforms.filter((p) => p['rust-target'] === target)
  if (!include.length) throw new Error(`Unknown target: ${target}`)
  return { include }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(JSON.stringify(matrix(process.argv[2])))
}
