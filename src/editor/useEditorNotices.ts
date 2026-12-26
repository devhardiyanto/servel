import { computed, ref, watch } from 'vue'
import { backupDrop } from './api'
import { logs, restartServer, status, type Server } from './lsp'
import type { Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'
import type { EditorSave } from './useEditorSave'
import type { NoticeAct } from './FileNotice.vue'

interface Callbacks {
  closeTab: (group: number, i: number) => Promise<void>
  showInLaravelLog: (tab: Tab) => Promise<void>
}

/** Kartu pesan di atas kode: aksi per file, server berhenti (E7), dan hasil hot exit (F9). */
export function useEditorNotices(model: EditorModel, persistence: EditorSave, callbacks: Callbacks) {
  const { current, allTabs, locate, panelOpen, panelTab, outputServer } = model
  const { save, saveAs, openCompare, closeCompare, useDisk } = persistence

  function act(t: Tab, name: NoticeAct): void {
    if (name === 'compare') void openCompare(t)
    else if (name === 'overwrite') void save(t, true)
    else if (name === 'disk') void useDisk(t)
    else if (name === 'keep') closeCompare(t)
    else if (name === 'save') void save(t)
    else if (name === 'saveAs') void saveAs(t)
    else if (name === 'logs') void callbacks.showInLaravelLog(t)
    else if (name === 'dismiss') t.banner = null
    else {
      const at = locate(t.path)
      if (at) void callbacks.closeTab(at.gi, at.i)
    }
  }

  // Server yang mati lalu langsung hidup lagi hanya tampil di status bar.
  const hidden = ref<Server | null>(null)
  const stopped = computed(() => {
    const server = current.value?.server
    const s = server ? status[server] : undefined
    if (!server || !s || s.state !== 'error' || hidden.value === server) return null
    const last = [...(logs[server] ?? [])].reverse().find((l) => l.trim() && !l.startsWith('[kova]'))
    const title = s.exit === undefined ? `${s.label} could not start` : `${s.label} stopped${s.exit === null ? '' : ` (exit ${s.exit})`}`
    const text = `${s.text.replace(/\.?$/, '.')} Completion and errors for ${current.value!.lang} are off until it runs.${last ? ` Last line: ${last.trim().slice(0, 200)}` : ''}`
    return { server, title, text }
  })
  watch(() => (current.value?.server ? status[current.value.server]?.state : null), (st) => { if (st === 'running') hidden.value = null })
  function restartStopped(): void {
    if (stopped.value) void restartServer(stopped.value.server)
  }
  function showStoppedLog(): void {
    if (!stopped.value) return
    outputServer.value = stopped.value.server
    panelTab.value = 'output'
    panelOpen.value = true
  }
  function hideStopped(): void {
    hidden.value = stopped.value?.server ?? null
  }

  const restored = computed(() => allTabs.value.filter((t) => t.dirty && t.restored))
  const discarding = ref(false)
  async function saveRestored(): Promise<void> {
    for (const t of [...restored.value]) await save(t)
  }
  function hideRestored(): void {
    for (const t of allTabs.value) t.restored = false
  }
  async function discardRestored(): Promise<void> {
    discarding.value = false
    for (const t of [...restored.value]) {
      await useDisk(t)
      // Gagal dibaca: file tetap di daftar dan cadangannya disimpan.
      if (!t.dirty) void backupDrop(t.path).catch(() => {})
    }
  }

  return {
    act, stopped, restartStopped, showStoppedLog, hideStopped, restored, saveRestored, hideRestored, discarding, discardRestored,
  }
}

export type EditorNotices = ReturnType<typeof useEditorNotices>
