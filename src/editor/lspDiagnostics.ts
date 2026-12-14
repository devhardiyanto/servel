import { shallowReactive } from 'vue'
import type { Text } from '@codemirror/state'
import type { EditorView } from '@codemirror/view'
import type { Server } from './lspProtocol'
import { setDiagnostics, type Diagnostic } from '@codemirror/lint'

// ---------- diagnostics (panel Problems)
export interface LspDiag {
  range: { start: { line: number; character: number }; end: { line: number; character: number } }
  severity?: number
  message: string
  source?: string
  code?: string | number
}
export interface FileDiags { uri: string; path: string; server: Server; version: number | null; diags: LspDiag[] }
/** Diagnostics terakhir per URI dari semua server (reaktif untuk Problems). */
export const problems = shallowReactive(new Map<string, FileDiags>())

function toSeverity(sev: number | undefined): Diagnostic['severity'] {
  return sev === 2 ? 'warning' : sev === 3 ? 'info' : sev === 4 ? 'hint' : 'error'
}
function lineOffset(doc: Text, p: { line: number; character: number }): number {
  if (p.line + 1 > doc.lines) return doc.length
  const l = doc.line(p.line + 1)
  return Math.min(l.to, l.from + p.character)
}
/** Diagnostics tersimpan ke view (saat tab tampil lagi). */
export function showStored(uri: string, view: EditorView): void {
  const d = problems.get(uri)
  if (!d) return
  const doc = view.state.doc
  view.dispatch(setDiagnostics(view.state, d.diags.map((x) => ({
    from: lineOffset(doc, x.range.start), to: lineOffset(doc, x.range.end), severity: toSeverity(x.severity), message: x.message,
  }))))
}
