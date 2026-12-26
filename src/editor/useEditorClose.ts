import { shallowRef } from 'vue'
import type { BackupFailure } from './backups'
import { baseName } from './paths'
import type { EditorModel } from './useEditorModel'
import type { EditorSave } from './useEditorSave'
import type { EditorSession } from './useEditorSession'

export type CloseChoice = 'save' | 'retry' | 'discard' | 'cancel'
interface CloseProblem { files: string[]; reason: string; resolve: (choice: CloseChoice) => void }

/**
 * Hot exit: menutup jendela tidak bertanya, karena isi yang belum disimpan ada di
 * cadangan. Bila cadangannya gagal ditulis, pengguna yang memutuskan.
 */
export function useEditorClose(model: EditorModel, session: EditorSession, persistence: EditorSave) {
  const problem = shallowRef<CloseProblem | null>(null)
  let checking = false

  function ask(bad: BackupFailure[]): Promise<CloseChoice> {
    return new Promise((resolve) => {
      problem.value = { files: bad.map((b) => baseName(b.path)), reason: bad[0].reason, resolve }
    })
  }
  function choose(choice: CloseChoice): void {
    const p = problem.value
    problem.value = null
    p?.resolve(choice)
  }
  /** Semua yang menentukan isi folder cadangan, berurutan. */
  const snapshot = (): unknown[] => model.allTabs.value.filter((t) => t.dirty)
    .flatMap((t) => [t, t.path, model.docOf(t).doc, t.eol, t.bom, t.encoding, t.mtime])
  const same = (a: unknown[], b: unknown[]) => a.length === b.length && a.every((x, i) => x === b[i])

  /** `false`: jendela tetap terbuka. Permintaan kedua selama yang pertama belum selesai diabaikan. */
  async function mayClose(): Promise<boolean> {
    if (checking) return false
    checking = true
    try {
      for (;;) {
        const before = snapshot()
        const bad = await session.writeBackups()
        // Diketik, di-undo, atau dipindah selama cadangan ditulis: hasilnya sudah usang.
        if (!same(before, snapshot())) continue
        if (!bad.length) return true
        const choice = await ask(bad)
        if (choice === 'cancel') return false
        if (choice === 'discard') return true
        if (choice === 'save') await persistence.saveAll()
      }
    } finally {
      checking = false
    }
  }

  return { problem, choose, mayClose }
}

export type EditorClose = ReturnType<typeof useEditorClose>
