<script setup lang="ts">
// Panel isi sel (KD-D3): nilai penuh dimuat dari backend untuk teks panjang
// dan biner. JSON dirapikan, Hex untuk biner. Apply menampung perubahan
// di grid seperti edit biasa (belum ditulis).
import JsonView from './JsonView.vue'
import { computed, ref, watch } from 'vue'
import Icon from './Icon.vue'
import { asDbError, dbCell, type CellValue, type Column, type DbError, type TableRef } from '../api'
import { base64ToHex, cellKind, editText, formatBytes, parseInput, prettyJson, textToBase64 } from '../cells'
import type { Key } from '../editBuffer'
import { copyText } from '../store'

const props = defineProps<{
  connId: string
  table: TableRef
  column: Column
  value: CellValue
  /** Primary key baris tersimpan; null untuk baris baru atau tabel tanpa PK. */
  rowKey: Key | null
  rowLabel: string
  editable: boolean
}>()
const emit = defineEmits<{ apply: [value: CellValue]; close: [] }>()

const full = ref<{ text: string | null; base64: string | null; length: number } | null>(null)
const loading = ref(false)
const error = ref<DbError | null>(null)
const mode = ref<'json' | 'text' | 'hex'>('text')
const draft = ref('')
const draftNull = ref(false)

const kind = computed(() => cellKind(props.value))
const isBinary = computed(() => kind.value === 'binary' || (full.value?.base64 != null && full.value.text == null))
const text = computed(() => (full.value ? full.value.text ?? '' : editText(props.value)))
const json = computed(() => prettyJson(text.value))
const canEdit = computed(() => props.editable && !isBinary.value && !loading.value && !error.value)

async function load(): Promise<void> {
  full.value = null
  error.value = null
  const k = kind.value
  if ((k === 'binary' || k === 'truncated') && props.rowKey) {
    loading.value = true
    try {
      full.value = await dbCell(props.connId, props.table, props.rowKey, props.column.name)
    } catch (e) {
      error.value = asDbError(e)
    } finally {
      loading.value = false
    }
  }
  draft.value = text.value
  draftNull.value = props.value === null
  mode.value = isBinary.value ? 'hex' : json.value ? 'json' : 'text'
}
watch(() => [props.value, props.column.name, props.rowKey], () => void load(), { immediate: true })

const hex = computed(() => {
  if (full.value?.base64) return base64ToHex(full.value.base64)
  return base64ToHex(textToBase64(draft.value))
})
const shown = computed(() => (mode.value === 'json' ? prettyJson(draft.value) ?? draft.value : draft.value))

function copy(): void {
  void copyText(mode.value === 'hex' ? hex.value : shown.value, 'Cell value copied.')
}
function apply(): void {
  emit('apply', draftNull.value ? null : parseInput(mode.value === 'json' ? (prettyJson(draft.value) ? JSON.stringify(JSON.parse(draft.value)) : draft.value) : draft.value, props.column, props.value))
}
</script>

<template>
  <aside class="cv" :aria-label="`Cell ${table.name}.${column.name}`">
    <div class="cv-h">
      <span class="t">Cell · {{ table.name }}.{{ column.name }} ({{ rowLabel }})</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-ib" aria-label="Close panel" title="Close (Esc)" @click="emit('close')"><Icon name="x" /></button>
    </div>
    <div class="cv-bar">
      <div class="kd-seg" role="radiogroup" aria-label="Format">
        <button type="button" role="radio" :aria-checked="mode === 'json'" :disabled="isBinary || !prettyJson(draft)" @click="mode = 'json'">JSON</button>
        <button type="button" role="radio" :aria-checked="mode === 'text'" :disabled="isBinary" @click="mode = 'text'">Text</button>
        <button type="button" role="radio" :aria-checked="mode === 'hex'" @click="mode = 'hex'">Hex</button>
      </div>
      <span class="kd-help">{{ column.type }}<template v-if="full"> · {{ formatBytes(full.length) }}</template></span>
    </div>
    <div class="cv-body">
      <p v-if="loading" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Loading the full value…</p>
      <p v-else-if="error" class="kd-res err">Couldn't load the full value: {{ error.message }}</p>
      <p v-else-if="!rowKey && (kind === 'binary' || kind === 'truncated')" class="kd-help">This table has no primary key, so Kova cannot load the full value of one cell.</p>
      <pre v-else-if="mode === 'hex'" class="kd-pre">{{ hex || '(empty)' }}</pre>
      <p v-else-if="draftNull" class="kd-help nul">NULL</p>
      <textarea
        v-else-if="canEdit && mode === 'text'" v-model="draft" class="cv-ta" spellcheck="false" :aria-label="`Value of ${column.name}`"
        @keydown.esc.stop="emit('close')" @keydown.ctrl.enter.prevent="apply"
      ></textarea>
      <JsonView v-else-if="mode === 'json'" class="kd-pre" :text="shown" empty="(empty string)" />
      <pre v-else class="kd-pre">{{ shown || '(empty string)' }}</pre>
    </div>
    <div class="cv-f">
      <button type="button" class="kd-btn sm" @click="copy"><Icon name="copy" />Copy</button>
      <button v-if="canEdit && column.nullable" type="button" class="kd-btn sm" @click="draftNull = !draftNull">{{ draftNull ? 'Edit value' : 'Set NULL' }}</button>
      <span class="kd-sp"></span>
      <button v-if="canEdit" type="button" class="kd-btn sm pri" title="Keep this value as a pending change (Ctrl Enter)" @click="apply">Apply</button>
      <span v-else-if="!editable" class="kd-help">Read-only</span>
    </div>
  </aside>
</template>

<style scoped>
.cv { width: 320px; flex: none; border-left: 1px solid var(--border); background: var(--surface); display: flex; flex-direction: column; min-height: 0; }
.cv-h { height: 34px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 12px; font-size: 12px; font-weight: 600; color: var(--muted); border-bottom: 1px solid var(--border); }
.cv-h .t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cv-bar { display: flex; align-items: center; gap: 8px; padding: 8px 12px; flex-wrap: wrap; }
.cv-body { flex: 1; min-height: 0; overflow: auto; padding: 0 12px; display: flex; flex-direction: column; }
.cv-body .kd-pre { padding: 8px 0; }
.cv-ta { flex: 1; min-height: 160px; width: 100%; resize: none; padding: 8px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); color: var(--text); font: 12px/1.55 var(--font-mono); }
.cv-ta:focus-visible { outline: 2px solid var(--accent); outline-offset: -1px; }
.nul { font-style: italic; }
.cv-f { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-top: 1px solid var(--border); }
@media (max-width: 900px) { .cv { width: 260px; } }
</style>
