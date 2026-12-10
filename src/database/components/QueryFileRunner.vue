<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { asDbError, dbQueryCancel, dbQueryFileRun, dbTree, type QueryFileProgress, type QueryFileResult } from '../api'
import { isBrowsable } from '../connections'
import { chooseSqlFile, openSqlFile } from '../queryFiles'
import { activeTab, connById, copyText, currentConn, db, withWriteLock } from '../store'
import Modal from './Modal.vue'

const props = defineProps<{ visible: boolean }>()
const emit = defineEmits<{ close: []; inspect: [] }>()
const chooseButton = ref<HTMLButtonElement>()
watch(() => props.visible, (value) => { if (value) void nextTick(() => chooseButton.value?.focus()) })
const connId = ref(currentConn()?.id ?? '')
const connected = computed(() => connById(connId.value))
const targets = computed(() => db.connections.filter((c) => isBrowsable(c.kind)))
const database = ref(activeTab().queryDatabase ?? '')
const databases = ref<string[]>([])
const path = ref('')
const stopOnError = ref(true)
const from = ref(1)
const busy = ref(false)
const stopping = ref(false)
const done = ref<QueryFileResult>()
const logs = ref<QueryFileProgress[]>([])
const last = ref<QueryFileProgress>()
const firstFailure = ref<QueryFileProgress>()
const key = ref('')
const error = ref('')
const targetError = ref('')
const targetsLoading = ref(false)

watch(connId, async (id) => {
  databases.value = []
  targetError.value = ''
  if (!id || !targets.value.some((c) => c.id === id)) { connId.value = ''; return }
  targetsLoading.value = true
  try {
    const options = (await dbTree(id, [])).map((entry) => entry.name)
    if (connId.value !== id) return
    databases.value = options
    const defaultDb = connById(id)?.database ?? ''
    if (!options.includes(database.value)) database.value = options.includes(defaultDb) ? defaultDb : options[0] ?? ''
  } catch (e) { if (connId.value === id) targetError.value = asDbError(e).message }
  finally { if (connId.value === id) targetsLoading.value = false }
}, { immediate: true })

async function choose(): Promise<void> {
  try {
    const file = await chooseSqlFile()
    if (!file) return
    path.value = file
    done.value = undefined
    firstFailure.value = undefined
    logs.value = []
    from.value = 1
  } catch (e) { error.value = asDbError(e).message }
}

async function run(start: number): Promise<void> {
  if (!path.value || !connected.value || busy.value || !Number.isSafeInteger(start) || start < 1) return
  const target = connected.value
  const name = database.value
  const file = path.value
  error.value = ''
  key.value = crypto.randomUUID()
  busy.value = true
  stopping.value = false
  done.value = undefined
  last.value = undefined
  firstFailure.value = undefined
  logs.value = []
  from.value = start
  try {
    const result = await withWriteLock(target.id, () => {
      if (stopping.value) return Promise.reject(new Error('Run canceled.'))
      return dbQueryFileRun(key.value, target.id, name, file, start, stopOnError.value, (entry) => {
        last.value = entry
        if (!entry.ok && !firstFailure.value) firstFailure.value = entry
        logs.value.push(entry)
        if (logs.value.length > 250) logs.value.splice(0, logs.value.length - 250)
      })
    })
    if (result) done.value = result
  } catch (e) { const failure = asDbError(e); error.value = failure.detail || failure.message }
  finally { busy.value = false; key.value = '' }
}

async function stop(): Promise<void> {
  if (!busy.value || stopping.value) return
  stopping.value = true
  try { await dbQueryCancel(key.value) }
  catch (e) { stopping.value = false; error.value = asDbError(e).message }
}

async function openLine(line: number): Promise<void> {
  if (await openSqlFile(path.value, line, connId.value, database.value)) emit('inspect')
}

const resumeAt = computed(() => done.value?.stopped || error.value ?
  (firstFailure.value?.index ?? done.value?.next ?? (last.value ? last.value.index + 1 : from.value)) : null)

function copyLog(): void {
  void copyText(logs.value.map((entry) =>
    `#${entry.index} · Line ${entry.line} · ${entry.ok ? 'OK' : entry.error} · ${entry.ms} ms\n${entry.sql}`).join('\n\n'), 'Copied SQL file log.')
}

onBeforeUnmount(() => { if (busy.value) void stop() })
</script>

<template>
  <Modal title="Run SQL file" width="880px" @close="busy ? stop() : emit('close')">
    <div class="kd-dbody dq-file">
      <div class="kd-f">
        <label for="dq-file-path">File</label>
        <div class="kd-row">
          <input id="dq-file-path" class="kd-input mono" :value="path" placeholder="Choose a .sql file" readonly>
          <button type="button" ref="chooseButton" class="kd-btn" :disabled="busy" @click="choose">Choose file</button>
        </div>
      </div>
      <div class="dq-file-target">
        <div class="kd-f"><label for="dq-file-connection">Connection</label>
          <select id="dq-file-connection" v-model="connId" class="kd-input" :disabled="busy">
            <option value="">Choose a connection</option>
            <option v-for="c in targets" :key="c.id" :value="c.id">{{ c.name }}</option>
          </select>
        </div>
        <div class="kd-f"><label for="dq-file-database">Database</label>
          <select id="dq-file-database" v-model="database" class="kd-input" :disabled="busy || !databases.length">
            <option v-if="!databases.length" value="">Default database</option>
            <option v-for="name in databases" :key="name">{{ name }}</option>
          </select>
        </div>
        <div class="kd-f"><label for="dq-file-from">Start at statement</label>
          <input id="dq-file-from" v-model.number="from" class="kd-input" type="number" min="1" step="1" :disabled="busy">
        </div>
      </div>
      <label class="dq-check"><input v-model="stopOnError" type="checkbox" :disabled="busy"> Stop on first error</label>
      <div v-if="targetError || error" class="dq-notice" role="alert">{{ targetError || error }}</div>
      <div v-if="busy" class="dq-summary" role="status">{{ stopping ? 'Stopping…' : last ? `Processed statement #${last.index}` : targetsLoading ? 'Loading database…' : 'Reading SQL file…' }}</div>
      <div v-else-if="done" class="dq-summary" role="status">
        {{ done.stopped ? 'Stopped' : 'Finished' }} · {{ done.ran - done.failed }} succeeded · {{ done.failed }} failed
      </div>
      <div v-else class="dq-summary">Choose a SQL file and its destination.</div>
      <ol v-if="logs.length" class="dq-file-log" aria-label="Statement log">
        <li v-for="entry in logs" :key="entry.index" :class="{ 'dq-file-error': !entry.ok }">
          <div><strong>#{{ entry.index }} · Line {{ entry.line }}</strong> · {{ entry.ok ? 'OK' : 'Failed' }} · {{ entry.ms }} ms
            <span v-if="entry.rows !== null"> · {{ entry.rows }} rows</span></div>
          <code>{{ entry.sql }}</code>
          <div v-if="entry.error">{{ entry.error }}</div>
          <button v-if="!entry.ok && !busy" type="button" class="kd-btn quiet sm" @click="openLine(entry.line)">Open line {{ entry.line }} in editor</button>
        </li>
      </ol>
    </div>
    <template #foot>
      <button class="kd-btn quiet" type="button" :disabled="!logs.length" @click="copyLog">Copy log</button>
      <span class="kd-sp"></span>
      <button v-if="busy" class="kd-btn danger" type="button" :disabled="stopping" @click="stop">Stop</button>
      <template v-else>
        <button class="kd-btn quiet" type="button" @click="emit('close')">Close</button>
        <button v-if="resumeAt !== null && !targetError" class="kd-btn" type="button" @click="run(resumeAt)">Run again from #{{ resumeAt }}</button>
        <button class="kd-btn pri" type="button" :disabled="!path || !connected || !!targetError || targetsLoading || !from" @click="run(from)">Run</button>
      </template>
    </template>
  </Modal>
</template>
