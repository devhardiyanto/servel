<script setup lang="ts">
// WS-F7: isi di disk (kiri) dan isi tab (kanan), hanya baca.
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { EditorState, type Extension } from '@codemirror/state'
import { EditorView, lineNumbers } from '@codemirror/view'
import { MergeView } from '@codemirror/merge'
import { kovaHighlight, kovaTheme } from './theme'
import { langFor } from './languages'
import type { Compare } from './editorTypes'

const props = defineProps<{ name: string; disk: Compare; mine: string }>()
const host = ref<HTMLElement | null>(null)
let merge: MergeView | null = null
let gone = false

const at = new Date(props.disk.mtime).toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', hour12: false })
const mergeTheme = EditorView.theme({
  '&.cm-merge-a .cm-changedLine': { backgroundColor: 'color-mix(in srgb, var(--red) 14%, transparent)' },
  '&.cm-merge-b .cm-changedLine': { backgroundColor: 'color-mix(in srgb, var(--green) 14%, transparent)' },
  '&.cm-merge-a .cm-changedText': { background: 'color-mix(in srgb, var(--red) 32%, transparent)' },
  '&.cm-merge-b .cm-changedText': { background: 'color-mix(in srgb, var(--green) 32%, transparent)' },
  '&.cm-merge-a .cm-changedLineGutter': { background: 'var(--red)' },
  '&.cm-merge-b .cm-changedLineGutter': { background: 'var(--green)' },
  '&.cm-editor .cm-collapsedLines': { background: 'var(--surface2)', color: 'var(--muted)', fontFamily: 'var(--font-sans)', fontSize: '12px' },
}, { dark: true })

onMounted(async () => {
  let lang: Extension = []
  try { lang = (await langFor(props.name)?.load()) ?? [] } catch { /* tanpa pewarnaan */ }
  if (gone || !host.value) return
  const ext = (label: string): Extension => [
    lineNumbers(), kovaTheme, kovaHighlight, mergeTheme, lang, EditorState.readOnly.of(true), EditorView.editable.of(false),
    EditorView.contentAttributes.of({ 'aria-label': label, tabindex: '0' }),
  ]
  merge = new MergeView({
    a: { doc: props.disk.text, extensions: ext(`${props.name} on disk`) },
    b: { doc: props.mine, extensions: ext(`Your changes to ${props.name}`) },
    parent: host.value, collapseUnchanged: { margin: 3, minSize: 6 },
  })
  merge.b.contentDOM.focus()
})
onBeforeUnmount(() => { gone = true; merge?.destroy() })
</script>

<template>
  <section class="kc" :aria-label="`Compare ${name} with the version on disk`">
    <div class="kc-h"><span>On disk · {{ at }}</span><span>Your changes · not saved</span></div>
    <div ref="host" class="kc-b"></div>
  </section>
</template>

<style scoped>
.kc { flex: 1; min-height: 0; display: flex; flex-direction: column; border-top: 1px solid var(--border); }
.kc-h { flex: none; display: grid; grid-template-columns: 1fr 1fr; border-bottom: 1px solid var(--border); background: var(--surface); color: var(--muted); font-size: 12px; }
.kc-h span { padding: 5px 12px; }
.kc-h span + span { border-left: 1px solid var(--border); }
.kc-b { flex: 1; min-height: 0; overflow: auto; }
.kc-b :deep(.cm-mergeViewEditor + .cm-mergeViewEditor) { border-left: 1px solid var(--border); }
</style>
