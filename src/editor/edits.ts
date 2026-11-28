// Menerapkan edit ke teks: TextEdit LSP (rename, code action, format) dan
// Replace dari search. Posisi LSP dan kolom search dalam unit UTF-16, sama
// dengan indeks string JS. Teks memakai `\n` (akhir baris sudah dinormalkan).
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
