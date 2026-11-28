// Fungsi murni untuk tab Dumps: filter daftar dump dan teks ringkas simpul
// pohon nilai (bentuk simpul dari src-tauri/src/dumps/tree.php).

export interface DumpNode {
  t: 'null' | 'bool' | 'int' | 'float' | 'string' | 'label' | 'array' | 'object' | 'resource'
  k?: string
  kt?: 'index' | 'key' | 'public' | 'protected' | 'private' | 'dynamic' | 'meta'
  v?: string
  c?: string
  n?: number
  len?: number
  cut?: number
  bin?: boolean
  ch?: DumpNode[]
  more?: number
  deep?: boolean
  id?: number
  ref?: number
}

export interface DumpLike {
  text: string
  file: string | null
  request: { method: string | null; uri: string | null } | null
  command: string | null
}

export type DumpKind = 'all' | 'request' | 'command'

/** Asal dump: request web, perintah CLI (queue, artisan), atau tidak diketahui. */
export function dumpKind(d: DumpLike): 'request' | 'command' | 'other' {
  if (d.request?.uri) return 'request'
  if (d.command) return 'command'
  return 'other'
}

/**
 * Saring dump menurut asal dan teks. Teks dicari (tanpa beda huruf besar) di
 * isi dump, file sumber, URL request, dan nama perintah.
 */
export function filterDumps<T extends DumpLike>(items: T[], kind: DumpKind, query: string): T[] {
  const q = query.trim().toLowerCase()
  return items.filter((d) => {
    if (kind !== 'all' && dumpKind(d) !== kind) return false
    if (!q) return true
    const hay = [d.text, d.file ?? '', d.request?.uri ?? '', d.request?.method ?? '', d.command ?? '']
    return hay.some((s) => s.toLowerCase().includes(q))
  })
}

/** Simpul yang punya anak untuk dibuka. */
export function isOpenable(n: DumpNode): boolean {
  return !!n.ch?.length || !!n.more || !!n.deep
}

/** Awalan kunci gaya CliDumper: `"id" =>`, `0 =>`, `+name:`, `#name:`, `-name:`. */
export function keyLabel(n: DumpNode): string {
  if (n.k === undefined) return ''
  switch (n.kt) {
    case 'index':
      return `${n.k} =>`
    case 'key':
      return `"${n.k}" =>`
    case 'protected':
      return `#${n.k}:`
    case 'private':
      return `-${n.k}:`
    case 'dynamic':
      return `+${n.k}:`
    case 'meta':
      return `${n.k}:`
    default:
      return `+${n.k}:`
  }
}

/** Kepala simpul: `array:3`, `App\User {#12`, nilai skalar. */
export function nodeHead(n: DumpNode): string {
  switch (n.t) {
    case 'null':
      return 'null'
    case 'string':
      return `"${n.v ?? ''}"`
    case 'array':
      return `array:${n.n ?? 0}`
    case 'object':
      return n.id ? `${n.c ?? 'object'} #${n.id}` : n.c ?? 'object'
    case 'resource':
      return `resource (${n.c ?? '?'})`
    default:
      return n.v ?? ''
  }
}

/** Catatan potongan: string panjang dan anggota yang tidak dikirim. */
export function nodeNote(n: DumpNode): string {
  const parts: string[] = []
  if (n.t === 'string' && n.cut) parts.push(`${n.len} chars, ${n.cut} not shown`)
  if (n.t !== 'string' && n.cut) parts.push(`${n.cut} more not sent by PHP`)
  if (n.more) parts.push(`${n.more} more not shown`)
  if (n.deep) parts.push('too deep to show, see the text view')
  return parts.join(' · ')
}
