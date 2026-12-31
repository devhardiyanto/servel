// Workspace jendela ini dan setting-nya (W1/W10). File asalnya bisa berganti selagi
// jendela terbuka, jadi hanya jawaban dari permintaan terakhir yang dipakai.
import { ref } from 'vue'
import { appliedSettings, editorWorkspace, errorText, type AppliedSettings } from './api'
import { applyWindowOverrides, type EditorSettings } from './settings'
import type { EditorModel } from './useEditorModel'

export function useEditorSource({ wsName, multi, rootName, toast }: Pick<EditorModel, 'wsName' | 'multi' | 'rootName' | 'toast'>) {
  const applied = ref<AppliedSettings | null>(null)
  let settingsRound = 0
  let workspaceRound = 0

  async function loadApplied(): Promise<void> {
    const mine = ++settingsRound
    let next: AppliedSettings | null = null
    let failed = ''
    try { next = await appliedSettings() } catch (e) { failed = errorText(e) }
    if (mine !== settingsRound) return
    applied.value = next
    // Gagal: setting file sebelumnya tidak boleh tertinggal.
    applyWindowOverrides((next?.overrides ?? {}) as Partial<EditorSettings>)
    if (failed) toast(`Couldn't read the workspace settings, so Settings › Editor applies: ${failed}`)
  }

  /** Nama dan setting menurut keadaan jendela sekarang. */
  async function refreshWorkspace(): Promise<void> {
    const mine = ++workspaceRound
    // Setting yang sedang dimuat milik keadaan sebelumnya: jawabannya tidak dipakai lagi.
    settingsRound++
    const ws = await editorWorkspace().catch(() => null)
    if (mine !== workspaceRound) return
    wsName.value = ws && !ws.single ? ws.name : ''
    document.title = multi.value ? `${rootName.value} (Workspace) · Kova Editor` : `${rootName.value} · Kova Editor`
    await loadApplied()
  }

  return { applied, loadApplied, refreshWorkspace }
}
