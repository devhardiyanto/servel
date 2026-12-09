<script setup lang="ts">
// Import koneksi dari DBeaver atau Navicat (KD-C5). Kova mencari file di
// lokasi bawaan; bila tidak ada, pengguna memilih file sendiri.
import { computed, onMounted, ref } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import Modal from './Modal.vue'
import { asDbError, dbImportApply, dbImportScan, type DbError, type ImportCandidate } from '../api'
import { colorCss, kindLabel } from '../connections'
import { db, loadConnections, toast } from '../store'

const emit = defineEmits<{ close: [] }>()
type Source = 'dbeaver' | 'navicat'
const source = ref<Source>('dbeaver')
const path = ref<string | null>(null)
const loading = ref(false)
const error = ref<DbError | null>(null)
const list = ref<ImportCandidate[]>([])
const checked = ref<boolean[]>([])
const applying = ref(false)

const LABEL: Record<Source, string> = { dbeaver: 'DBeaver', navicat: 'Navicat' }
const count = computed(() => checked.value.filter(Boolean).length)

async function scan(): Promise<void> {
  loading.value = true
  error.value = null
  list.value = []
  try {
    list.value = await dbImportScan(source.value, path.value)
    checked.value = list.value.map((c) => !c.duplicateOf && !c.unsupported)
  } catch (e) {
    error.value = asDbError(e)
  } finally {
    loading.value = false
  }
}

function pickSource(s: Source): void {
  if (source.value === s) return
  source.value = s
  path.value = null
  void scan()
}

async function chooseFile(): Promise<void> {
  const p = await openDialog({
    title: `Choose ${LABEL[source.value]} connections file`, multiple: false, directory: false,
    filters: source.value === 'dbeaver' ? [{ name: 'DBeaver data sources', extensions: ['json'] }] : [{ name: 'Navicat connections', extensions: ['ncx'] }],
  })
  if (typeof p === 'string') {
    path.value = p
    await scan()
  }
}

function duplicateName(id: string | null): string {
  return db.connections.find((c) => c.id === id)?.name ?? 'an existing connection'
}

async function apply(): Promise<void> {
  const picked = list.value.filter((_, i) => checked.value[i])
  if (!picked.length) return
  applying.value = true
  try {
    const added = await dbImportApply(picked)
    await loadConnections()
    toast(`Imported ${added.length} connection${added.length === 1 ? '' : 's'} into the Imported group. Test each one before you rely on it.`)
    emit('close')
  } catch (e) {
    error.value = asDbError(e)
  } finally {
    applying.value = false
  }
}

onMounted(scan)
</script>

<template>
  <Modal title="Import connections" width="640px" @close="emit('close')">
    <div class="kd-dbody">
      <div class="kd-row">
        <div class="kd-seg" role="radiogroup" aria-label="Source">
          <button v-for="s in (['dbeaver', 'navicat'] as const)" :key="s" type="button" role="radio" :aria-checked="source === s" @click="pickSource(s)">{{ LABEL[s] }}</button>
        </div>
        <span class="kd-sp"></span>
        <button type="button" class="kd-btn sm" @click="chooseFile">Choose file…</button>
      </div>

      <p v-if="loading" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Looking for {{ LABEL[source] }} connections…</p>
      <div v-else-if="error" class="im-msg" role="alert">
        <b>{{ path ? `Couldn't read ${path}` : `Kova found no ${LABEL[source]} settings in the default location` }}</b>
        <span class="kd-help">{{ error.message }}</span>
        <span class="kd-help">If {{ LABEL[source] }} keeps its settings somewhere else, choose the file.</span>
      </div>
      <div v-else-if="!list.length" class="im-msg">
        <b>No connections found</b>
        <span class="kd-help">{{ path ? `${path} has no connections Kova can read.` : `${LABEL[source]} has no saved connections in the default location.` }}</span>
      </div>
      <template v-else>
        <p class="kd-help">{{ path ? `From ${path}` : `Found ${list.length} connection${list.length === 1 ? '' : 's'} in the default ${LABEL[source]} location.` }}</p>
        <div class="kd-card im-list">
          <label v-for="(c, i) in list" :key="i" class="kd-hl-row" :class="{ off: c.unsupported }" :title="c.unsupported ?? undefined">
            <input v-model="checked[i]" type="checkbox" :disabled="!!c.unsupported" />
            <span class="kd-sw" :style="{ background: colorCss(c.input.color, c.input.name) }" aria-hidden="true"></span>
            <b class="nm">{{ c.input.name }}</b>
            <span class="kd-sp"></span>
            <span class="kd-faint loc">{{ c.unsupported ?? (c.duplicateOf ? `already in Kova as ${duplicateName(c.duplicateOf)}` : `${kindLabel(c.input.kind)} · ${c.input.kind === 'sqlite' ? c.input.database : c.input.host}`) }}</span>
            <span v-if="c.input.tunnel" class="kd-tag warn">SSH</span>
            <span v-if="c.duplicateOf || c.unsupported" class="kd-tag">skip</span>
          </label>
        </div>
        <p class="kd-help">Passwords found in the file move to the system keyring. Connections without one ask for it the first time they open. Imported connections go to the Imported group.</p>
      </template>
    </div>
    <template #foot>
      <span class="kd-help">{{ list.length ? `${count} of ${list.length} selected` : '' }}</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn pri" :disabled="!count || applying" @click="apply">
        Import {{ count }} connection{{ count === 1 ? '' : 's' }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.im-msg { display: flex; flex-direction: column; gap: 4px; padding: 12px; border: 1px solid var(--border); border-radius: var(--radius-sm); }
.im-list { max-height: 320px; overflow: auto; }
.im-list .kd-hl-row { cursor: pointer; }
.im-list .kd-hl-row.off { color: var(--faint); cursor: default; }
.im-list input { accent-color: var(--accent); }
.im-list .nm { font-weight: 500; white-space: nowrap; }
.im-list .loc { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
</style>
