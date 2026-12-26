<script setup lang="ts">
// Form Artisan dari signature perintah; pratinjau perintah selalu tampil sebelum Run.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import UiDrawer from '@/components/ui/UiDrawer.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { useArtisan } from '@/composables/useArtisan'
import { useToast } from '@/composables/useToast'
import { editorSpike, openEditor } from '@/editor/api'
import { buildArgs, emptyValues, missingArgs, preview, type FormValues } from '@/utils/artisan'

const art = useArtisan()
const toast = useToast()
const t = art.target

const values = ref<FormValues>({ args: {}, opts: {} })
watch(t, async (x) => {
  values.value = x ? emptyValues(x.cmd) : { args: {}, opts: {} }
  output.value = []
  result.value = null
  runError.value = ''
  // Ctrl Enter di palet: jalankan langsung bila tidak ada argumen wajib.
  if (x?.runNow) {
    await nextTick()
    void run()
  }
})
const args = computed(() => (t.value ? buildArgs(t.value.cmd, values.value) : []))
const missing = computed(() => (t.value ? missingArgs(t.value.cmd, values.value) : []))
const flags = computed(() => t.value?.cmd.options.filter((o) => !o.acceptValue) ?? [])
const valued = computed(() => t.value?.cmd.options.filter((o) => o.acceptValue) ?? [])

const running = ref(false)
const output = ref<{ line: string; err: boolean }[]>([])
const result = ref<{ code: number | null; ms: number; files: string[] } | null>(null)
const runError = ref('')
let job = ''
let off: UnlistenFn | null = null
void listen<{ job: string; line: string; err: boolean }>('artisan-output', (e) => {
  if (e.payload.job !== job) return
  output.value.push({ line: e.payload.line, err: e.payload.err })
  if (output.value.length > 2000) output.value.splice(0, output.value.length - 2000)
}).then((u) => (off = u))
onBeforeUnmount(() => off?.())

async function run(): Promise<void> {
  const x = t.value
  if (!x || missing.value.length || running.value) return
  job = crypto.randomUUID()
  output.value = []
  result.value = null
  runError.value = ''
  running.value = true
  try {
    result.value = await invoke('artisan_run', { projectId: x.project.id, args: args.value, job })
    art.remember(x.project.id, x.cmd.name, result.value?.code ?? null)
  } catch (e) {
    runError.value = String(e)
  } finally {
    running.value = false
  }
}

async function copyCommand(): Promise<void> {
  try { await navigator.clipboard.writeText(preview(args.value)); toast.show('Command copied') } catch { toast.error('Could not copy to the clipboard') }
}

async function copyOutput(): Promise<void> {
  const text = [`$ ${preview(args.value)}`, ...output.value.map((o) => o.line)].join('\n')
  try { await navigator.clipboard.writeText(text); toast.show('Output copied') } catch { toast.error('Could not copy to the clipboard') }
}

async function openFile(rel: string): Promise<void> {
  const x = t.value
  if (!x) return
  const full = `${x.project.path.replace(/[\\/]+$/, '')}/${rel}`
  try {
    if (editorSpike.value) await openEditor(x.project.path, full, null)
    else await invoke('dumps_open_source', { projectPath: x.project.path, file: full, line: null })
  } catch (e) {
    toast.error(`Could not open ${rel}: ${String(e)}`)
  }
}

function fileLabel(rel: string): string {
  const base = rel.split(/[\\/]/).pop() ?? rel
  return base.replace(/^\d{4}_\d{2}_\d{2}_\d{6}_/, '').replace(/\.php$/, (m) => (rel.includes('migrations') ? '' : m))
}

function close(): void {
  if (running.value) return
  t.value = null
}
</script>

<template>
  <UiDrawer :open="!!t" :title="t ? `artisan ${t.cmd.name}` : ''" wide @close="close">
    <template v-if="t">
      <p class="am-dim">{{ t.cmd.description }} · runs in {{ t.project.name }}</p>
      <form class="am-form" @submit.prevent="run">
        <label v-for="a in t.cmd.arguments" :key="a.name" class="am-field">
          <span class="am-label">{{ a.name }} <span class="am-dim">({{ a.required ? 'argument, required' : 'argument, optional' }}{{ a.array ? ', several separated by spaces' : '' }})</span></span>
          <input v-model="values.args[a.name]" type="text" :required="a.required" :aria-describedby="`am-a-${a.name}`" autocomplete="off" spellcheck="false" />
          <span :id="`am-a-${a.name}`" class="am-dim">{{ a.description }}</span>
        </label>
        <fieldset v-if="flags.length" class="am-opts">
          <legend class="am-label">Options</legend>
          <label v-for="o in flags" :key="o.name" class="am-check" :title="o.description">
            <input v-model="values.opts[o.name]" type="checkbox" />
            <span><code v-if="o.shortcut">-{{ o.shortcut }}</code> <code>--{{ o.name }}</code></span>
          </label>
        </fieldset>
        <label v-for="o in valued" :key="o.name" class="am-field">
          <span class="am-label"><code>--{{ o.name }}</code> <span class="am-dim">({{ o.valueRequired ? 'value' : 'optional value' }})</span></span>
          <input v-model="values.opts[o.name] as string" type="text" autocomplete="off" spellcheck="false" :aria-label="`--${o.name}: ${o.description}`" />
        </label>
        <div class="am-prev"><code class="am-preview" aria-live="polite">{{ preview(args) }}</code><UiButton @click="copyCommand">Copy</UiButton></div>
        <p v-if="missing.length" class="am-dim">Fill in {{ missing.join(', ') }} to run.</p>
      </form>

      <section v-if="running || result || runError || output.length" class="am-out" aria-label="Output">
        <div class="am-out-h">
          <b>Output</b>
          <span v-if="running" class="am-dim">running…</span>
          <span v-else-if="result" class="am-dim" :class="{ 'am-bad': result.code !== 0 }">exit {{ result.code ?? '?' }} · {{ (result.ms / 1000).toFixed(1) }} s</span>
          <span class="am-sp"></span>
          <UiButton v-if="output.length" size="sm" variant="quiet" @click="copyOutput">Copy</UiButton>
        </div>
        <pre class="am-log" tabindex="0"><span class="am-cmd">$ {{ preview(args) }}</span>
<span v-for="(o, i) in output" :key="i" :class="{ 'am-bad': o.err }">{{ o.line }}
</span></pre>
        <p v-if="runError" class="am-bad" role="alert">{{ runError }}</p>
        <p v-if="result?.files.length" class="am-files">
          <span class="am-dim">Open in Kova Editor:</span>
          <UiButton v-for="f in result.files" :key="f" :title="f" @click="openFile(f)">{{ fileLabel(f) }}</UiButton>
        </p>
      </section>
    </template>
    <template #footer>
      <UiButton size="md" :disabled="running" @click="close">{{ result ? 'Close' : 'Cancel' }}</UiButton>
      <UiButton size="md" variant="accent" :loading="running" :disabled="!!missing.length" @click="run">{{ result ? 'Run again' : 'Run' }}</UiButton>
    </template>
  </UiDrawer>
</template>

<style scoped>
.am-dim { color: var(--muted); font-size: var(--text-xs); margin: 0; }
.am-form { display: flex; flex-direction: column; gap: var(--space-2); margin-top: var(--space-2); }
.am-field { display: flex; flex-direction: column; gap: 2px; font-size: var(--text-sm); }
.am-field input { padding: 5px 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--bg-sunken); color: var(--text); font: inherit; font-family: var(--font-mono); }
.am-label { font-size: var(--text-xs); color: var(--text); }
.am-opts { border: 0; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 6px 14px; }
.am-check { display: inline-flex; gap: 6px; align-items: center; font-size: var(--text-xs); }
.am-check code, .am-label code { font-family: var(--font-mono); }
.am-prev { display: flex; align-items: flex-start; gap: var(--space-2); }
.am-preview { flex: 1; min-width: 0; display: block; padding: 6px 8px; border-radius: var(--radius-xs); background: var(--bg-sunken); font-family: var(--font-mono); font-size: var(--text-xs); overflow-wrap: anywhere; }
.am-out { margin-top: var(--space-3); display: flex; flex-direction: column; gap: 6px; }
.am-out-h { display: flex; align-items: center; gap: var(--space-2); font-size: var(--text-sm); }
.am-sp { flex: 1; }
.am-log { margin: 0; max-height: 220px; overflow: auto; padding: 8px; border: 1px solid var(--border); border-radius: var(--radius-xs); font-family: var(--font-mono); font-size: var(--text-xs); white-space: pre-wrap; }
.am-cmd { color: var(--muted); }
.am-bad { color: var(--red); }
.am-files { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: baseline; margin: 0; }
</style>
