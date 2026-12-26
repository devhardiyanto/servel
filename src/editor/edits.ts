// Posisi LSP dan kolom search dalam unit UTF-16, sama dengan indeks string JS.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export interface Pos { line: number; character: number }
export interface TextEdit { range: { start: Pos; end: Pos }; newText: string }
/** Satu kecocokan search yang akan diganti. */
export interface LineEdit { line: number; from: number; to: number; found: string; text: string }

export function lineStarts(text: string): number[] {
  const out = [0]
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) out.push(i + 1)
  return out
}

export function offsetAt(starts: number[], text: string, p: Pos): number {
  if (p.line >= starts.length) return text.length
  const lineEnd = p.line + 1 < starts.length ? starts[p.line + 1] - 1 : text.length
  return Math.min(starts[Math.max(0, p.line)] + Math.max(0, p.character), lineEnd)
}

/** Edit sebagai offset [from, to) di teks, urut dari belakang. */
export function toOffsets(text: string, edits: TextEdit[]): { from: number; to: number; insert: string }[] {
  const starts = lineStarts(text)
  return edits
    .map((e) => ({ from: offsetAt(starts, text, e.range.start), to: offsetAt(starts, text, e.range.end), insert: e.newText.replace(/\r\n/g, '\n') }))
    .sort((a, b) => b.from - a.from || b.to - a.to)
}

export function applyTextEdits(text: string, edits: TextEdit[]): string {
  let out = text
  for (const e of toOffsets(text, edits)) out = out.slice(0, e.from) + e.insert + out.slice(e.to)
  return out
}

/** Replace dari search: kecocokan yang teksnya sudah berubah dilewati. */
export function lineEditsToTextEdits(text: string, list: LineEdit[]): { edits: TextEdit[]; skipped: number } {
  const starts = lineStarts(text)
  const edits: TextEdit[] = []
  let skipped = 0
  for (const e of list) {
    if (e.line >= starts.length) { skipped++; continue }
    const from = starts[e.line] + e.from
    if (text.slice(from, starts[e.line] + e.to) !== e.found) { skipped++; continue }
    edits.push({ range: { start: { line: e.line, character: e.from }, end: { line: e.line, character: e.to } }, newText: e.text })
  }
  return { edits, skipped }
}

/** Pratinjau per baris yang tersentuh: baris lama dan baris baru. */
export function previewLines(text: string, edits: TextEdit[]): { line: number; before: string; after: string }[] {
  const lines = text.split('\n')
  const byLine = new Map<number, TextEdit[]>()
  for (const e of edits) {
    const l = e.range.start.line
    if (!byLine.has(l)) byLine.set(l, [])
    byLine.get(l)!.push(e)
  }
  return [...byLine.keys()].sort((a, b) => a - b).map((l) => {
    const before = lines[l] ?? ''
    // Edit lintas baris: tampilkan hasil sampai akhir baris pertama saja.
    const local = byLine.get(l)!.map((e) => ({
      range: { start: { line: 0, character: e.range.start.character }, end: { line: 0, character: e.range.end.line === l ? e.range.end.character : before.length } },
      newText: e.newText,
    }))
    return { line: l, before, after: applyTextEdits(before, local).split('\n')[0] }
  })
}

/** Potong awal baris yang sama supaya bagian yang berubah terlihat di kotak sempit. */
export function trimCommon(before: string, after: string, keep = 24): { before: string; after: string } {
  const a = before.trimStart()
  const b = after.trimStart()
  let n = 0
  while (n < a.length && n < b.length && a[n] === b[n]) n++
  const cut = n - keep
  if (cut <= 1) return { before: a, after: b }
  return { before: `…${a.slice(cut)}`, after: `…${b.slice(cut)}` }
}

/** WorkspaceEdit LSP → edit per URI. Operasi file (create/rename/delete)
 * belum didukung dan dihitung di `skipped`. */
export function workspaceEditFiles(edit: unknown): { files: { uri: string; edits: TextEdit[] }[]; skipped: number } {
  const byUri = new Map<string, TextEdit[]>()
  let skipped = 0
  const add = (uri: string, list: unknown) => {
    if (!Array.isArray(list)) return
    const cur = byUri.get(uri) ?? []
    for (const e of list as TextEdit[]) if (e && e.range && typeof e.newText === 'string') cur.push({ range: e.range, newText: e.newText })
    byUri.set(uri, cur)
  }
  const w = (edit ?? {}) as { changes?: Record<string, unknown>; documentChanges?: unknown[] }
  if (Array.isArray(w.documentChanges)) {
    for (const dc of w.documentChanges as Record<string, unknown>[]) {
      const doc = dc?.textDocument as { uri?: string } | undefined
      if (doc?.uri) add(doc.uri, dc.edits)
      else skipped++
    }
  } else if (w.changes && typeof w.changes === 'object') {
    for (const [uri, list] of Object.entries(w.changes)) add(uri, list)
  }
  return { files: [...byUri].filter(([, e]) => e.length).map(([uri, edits]) => ({ uri, edits })), skipped }
}

/** Satu perubahan minimal (awalan dan akhiran yang sama dibiarkan), supaya
 * kursor dan undo tetap wajar saat isi file diganti hasil formatter. */
export function minimalChange(a: string, b: string): { from: number; to: number; insert: string } | null {
  if (a === b) return null
  let s = 0
  const n = Math.min(a.length, b.length)
  while (s < n && a.charCodeAt(s) === b.charCodeAt(s)) s++
  let e = 0
  while (e < n - s && a.charCodeAt(a.length - 1 - e) === b.charCodeAt(b.length - 1 - e)) e++
  return { from: s, to: a.length - e, insert: b.slice(s, b.length - e) }
}
