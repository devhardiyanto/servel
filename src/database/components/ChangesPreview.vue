<script setup lang="ts">
// Preview SQL sebelum Save (KD-D2): statement persis dari backend, dijalankan
// dalam satu transaksi. Production terkunci: dialog unlock dulu, lalu ulang.
import { computed, onMounted, ref } from 'vue'
import Modal from './Modal.vue'
import SqlCode from './SqlCode.vue'
import { asDbError, dbApplyChanges, dbPreviewChanges, type ApplyResult, type Change, type Column, type DbError, type TableRef } from '../api'
import { changesLabel } from '../editBuffer'
import { copyText, withWriteLock } from '../store'

const props = defineProps<{ connId: string; table: TableRef; changes: Change[]; columns: Column[]; previewOnly: boolean }>()
const emit = defineEmits<{ close: []; applied: [result: ApplyResult] }>()

const sql = ref<string[] | null>(null)
const loadError = ref<DbError | null>(null)
const applying = ref(false)
const applyError = ref<DbError | null>(null)
const n = computed(() => props.changes.length)
const pk = computed(() => props.columns.filter((c) => c.primaryKey).map((c) => c.name).join(', '))
const text = computed(() => (sql.value ?? []).map((s) => s.trim().replace(/;?$/, ';')).join('\n'))

onMounted(async () => {
  try {
    sql.value = await dbPreviewChanges(props.connId, props.table, props.changes)
  } catch (e) {
    loadError.value = asDbError(e)
  }
})

async function apply(): Promise<void> {
  applying.value = true
  applyError.value = null
  try {
    const r = await withWriteLock(props.connId, () => dbApplyChanges(props.connId, props.table, props.changes))
    if (r) emit('applied', r)
  } catch (e) {
    applyError.value = asDbError(e)
  } finally {
    applying.value = false
  }
}
</script>

<template>
  <Modal :title="previewOnly ? `SQL for ${changesLabel(n)} to ${table.name}` : `Save ${changesLabel(n)} to ${table.name}?`" @close="emit('close')">
    <div class="kd-dbody cp">
      <p v-if="!sql && !loadError" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Building the SQL…</p>
      <p v-else-if="loadError" class="kd-res err" role="alert">Kova couldn't build the SQL: {{ loadError.message }}</p>
      <SqlCode v-else class="kd-pre cp-sql" :sql="text" label="SQL to run" />
      <p class="kd-help">Runs in one transaction. Rows are matched by primary key {{ pk }}. If one statement fails, none are kept.</p>
      <div v-if="applyError" class="cp-err" role="alert">
        <b>Nothing was saved.</b>
        <span class="kd-mono">{{ applyError.message }}</span>
        <span v-if="applyError.detail" class="kd-help kd-mono">{{ applyError.detail }}</span>
      </div>
    </div>
    <template #foot>
      <button type="button" class="kd-btn" :disabled="!sql" @click="copyText(text, 'SQL copied.')">Copy SQL</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Back to grid</button>
      <button type="button" class="kd-btn pri" data-autofocus :disabled="!sql || applying" @click="apply">
        <span v-if="applying" class="kd-spin" aria-hidden="true"></span>Save {{ changesLabel(n) }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.cp-sql { border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); max-height: 360px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; }
.cp-sql:focus-visible { outline: 2px solid var(--accent); outline-offset: -1px; }
.cp-err { display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1px solid color-mix(in srgb, var(--red) 40%, transparent); border-radius: var(--radius-sm); background: color-mix(in srgb, var(--red) 7%, transparent); color: var(--red); font-size: 12.5px; user-select: text; }
</style>
