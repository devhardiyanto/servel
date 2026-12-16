// Pemeriksaan New project: folder tujuan (`scaffold_check`) dan runtime
// (`scaffold_runtimes`). Respons milik input lama diabaikan: penghitung per
// permintaan, karena debounce saja tidak menjamin urutan jawaban.
import { ref, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { TemplateId } from '@/utils/newProject'

export interface Runtimes { tool: string; mise: boolean; installed: string[]; uv: boolean }

export interface NewProjectInput {
  template: Ref<TemplateId>
  name: Ref<string>
  parent: Ref<string>
  version: Ref<string>
  /** Tool template bila daftar runtime gagal dibaca. */
  fallbackTool: () => string
}

export function useNewProjectChecks(input: NewProjectInput, delayMs = 200) {
  const target = ref('')
  const nameError = ref('')
  const runtimes = ref<Runtimes | null>(null)
  let checkSeq = 0
  let runtimeSeq = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  async function loadRuntimes(): Promise<void> {
    const seq = ++runtimeSeq
    runtimes.value = null
    input.version.value = ''
    let result: Runtimes
    try {
      result = await invoke<Runtimes>('scaffold_runtimes', { template: input.template.value })
    } catch {
      result = { tool: input.fallbackTool(), mise: false, installed: [], uv: false }
    }
    if (seq === runtimeSeq) runtimes.value = result
  }

  function scheduleCheck(): void {
    clearTimeout(timer)
    const seq = ++checkSeq
    target.value = ''
    nameError.value = ''
    const name = input.name.value.trim()
    if (!name || !input.parent.value) return
    const args = { template: input.template.value, parent: input.parent.value, name }
    timer = setTimeout(async () => {
      try {
        const folder = await invoke<string>('scaffold_check', args)
        if (seq === checkSeq) target.value = folder
      } catch (e) {
        if (seq === checkSeq) nameError.value = String(e)
      }
    }, delayMs)
  }

  /** Dialog ditutup: timer berhenti dan jawaban yang masih di jalan diabaikan. */
  function dispose(): void {
    clearTimeout(timer)
    checkSeq++
    runtimeSeq++
  }

  return { target, nameError, runtimes, loadRuntimes, scheduleCheck, dispose }
}
