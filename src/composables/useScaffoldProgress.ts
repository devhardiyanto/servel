import { useTemplateRef, ref, nextTick, onBeforeUnmount } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

/** Satu pasang listener selama satu job. */
export function useScaffoldProgress() {
  const output = ref<{ line: string; kind: string }[]>([])
  const step = ref<{ index: number; total: number; label: string } | null>(null)
  const logEl = useTemplateRef<HTMLElement>('logEl')
  let offOut: UnlistenFn | undefined
  let offStep: UnlistenFn | undefined

  function stopListening() {
    offOut?.()
    offStep?.()
    offOut = offStep = undefined
  }

  async function scrollToEnd() {
    await nextTick()
    logEl.value?.scrollTo({ top: logEl.value.scrollHeight })
  }

  async function listenJob(id: string) {
    stopListening()
    output.value = []
    step.value = null
    offOut = await listen<{ job: string; line: string; kind: string }>('scaffold://output', ({ payload }) => {
      if (payload.job !== id) return
      output.value.push({ line: payload.line, kind: payload.kind })
      if (output.value.length > 2000) output.value.splice(0, output.value.length - 2000)
      if (logEl.value) void scrollToEnd()
    })
    offStep = await listen<{ job: string; index: number; total: number; label: string }>('scaffold://step', ({ payload }) => {
      if (payload.job === id) step.value = payload
    })
  }

  onBeforeUnmount(stopListening)
  return { output, step, listenJob, stopListening }
}
