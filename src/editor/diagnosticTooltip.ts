import type { Extension } from '@codemirror/state'
import type { EditorView } from '@codemirror/view'
import { linter, type Diagnostic } from '@codemirror/lint'
import { problems } from './lspDiagnostics'

const LABEL: Record<Diagnostic['severity'], string> = { error: 'Error', warning: 'Warning', info: 'Info', hint: 'Hint' }

/** Nama server dan kode; klien LSP tidak membawanya ke CodeMirror. */
function originOf(message: string): string[] {
  for (const f of problems.values()) {
    const d = f.diags.find((x) => x.message === message)
    if (d) return [d.source ?? '', d.code === undefined ? '' : String(d.code)].filter(Boolean)
  }
  return []
}

function node(tag: string, cls: string, text = ''): HTMLElement {
  const el = document.createElement(tag)
  el.className = cls
  el.textContent = text
  return el
}

function render(view: EditorView, d: Diagnostic, canFix: () => boolean, fix: () => void): HTMLElement {
  const box = node('div', 'ke-dg')
  box.append(node('div', 'ke-dg-m', d.message), node('div', 'ke-dg-s', [LABEL[d.severity], ...originOf(d.message)].join(' · ')))
  if (canFix()) {
    const b = node('button', 'ke-btn ke-dg-b', 'Quick fix…') as HTMLButtonElement
    b.type = 'button'
    b.append(node('kbd', '', 'Ctrl .'))
    b.onclick = () => {
      view.dispatch({ selection: { anchor: d.from } })
      view.focus()
      fix()
    }
    box.append(b)
  }
  return box
}

/** Kotak masalah saat kursor di atas garis bawah (WS-E1). */
export function diagnosticTooltip(canFix: () => boolean, fix: () => void): Extension {
  return linter(null, {
    tooltipFilter: (list) => list.map((d) => ({ ...d, renderMessage: (view: EditorView) => render(view, d, canFix, fix) })),
  })
}
