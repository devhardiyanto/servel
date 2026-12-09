// Fungsi murni Quick Open KE1 K2 (diuji di tests/quickModes.test.mjs).
// Tanpa import supaya bisa diuji langsung dengan Node.

export interface Prefix { prefix: string; label: string; insert: string }
/** Urutan sama dengan canvas WS-K2. */
export const PREFIXES: Prefix[] = [
  { prefix: '', label: 'Go to File', insert: '' },
  { prefix: '>', label: 'Show and Run Commands', insert: '>' },
  { prefix: '%', label: 'Search for Text', insert: '%' },
  { prefix: '@', label: 'Go to Symbol in Editor', insert: '@' },
  { prefix: ':', label: 'Go to Line', insert: ':' },
  { prefix: 'k', label: 'Kova actions', insert: 'k ' },
]

export type QuickMode = 'help' | 'empty' | 'text' | 'kova' | null
/** Mode dari teks Quick Open; `null` = ditangani EditorApp (file, `>`, `@`, `:`). */
export function quickMode(text: string): QuickMode {
  if (text === '') return 'empty'
  if (text === '?') return 'help'
  if (text.startsWith('%')) return 'text'
  // `k` lalu spasi: `kernel` tetap mencari file.
  if (/^k(\s|$)/.test(text) && text !== 'k') return 'kova'
  return null
}

/** Semua kata query harus ada di label (urutan bebas). */
export function matchWords(query: string, label: string): boolean {
  const l = label.toLowerCase()
  return query.toLowerCase().split(/\s+/).filter(Boolean).every((w) => l.includes(w))
}

/** Potong baris hasil search untuk label Quick Open. */
export function hitLabel(hit: { preview: string }, max = 90): string {
  const s = hit.preview.trim().replace(/\s+/g, ' ')
  return s.length > max ? `${s.slice(0, max - 1)}…` : s
}
