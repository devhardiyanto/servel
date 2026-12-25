// Warna sumber log menurut jenisnya: project biru, service ungu, Kova dan alat abu.
// Merah dan kuning hanya untuk error dan peringatan.

export type SourceKind = 'project' | 'service' | 'app'

const APP = new Set(['KOVA', 'ENV', 'UP', 'DOWN', 'DOCKER', 'WSLC', 'MISE', 'PHP', 'NODE', 'APP'])

/** Backend menulis id service dengan huruf besar; nama project ditulis apa adanya. */
export function sourceKind(src = ''): SourceKind {
  if (!src || APP.has(src)) return 'app'
  return /[A-Z]/.test(src) && src === src.toUpperCase() ? 'service' : 'project'
}

export function sourceColor(src?: string, level?: 'warn' | 'error'): string {
  if (level === 'error') return 'var(--red)'
  if (level === 'warn') return 'var(--amber)'
  return `var(--src-${sourceKind(src)})`
}
