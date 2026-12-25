<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { asDbError, dbQueryCancel, dbQueryFileInfo, dbQueryFileOpen, dbQueryFileRun, dbTree, type QueryFileInfo, type QueryFileProgress, type QueryFileResult } from '../api'
import { colorCss, isBrowsable } from '../connections'
import { duration, failedLines, fileSummary, logRows, runSummary, type SnippetLine } from '../runLog'
import Icon from './Icon.vue'
import SqlCode from './SqlCode.vue'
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
const info = ref<QueryFileInfo | null>(null)
const snippet = ref<SnippetLine[]>([])
const started = ref(0)
const elapsed = ref(0)
const rows = computed(() => logRows(logs.value))
const total = computed(() => info.value?.statements ?? null)
const summary = computed(() => done.value ? runSummary(done.value, info.value, firstFailure.value, started.value, elapsed.value) : null)
const skipped = computed(() => done.value?.stopped && total.value !== null && last.value ? total.value - last.value.index : 0)
const summaryBox = ref<HTMLElement>()
watch([summary, snippet], () => { void nextTick(() => summaryBox.value?.scrollIntoView({ block: 'nearest' })) })
const failedAt = computed(() => busy.value ? null : firstFailure.value?.line ?? null)

// Jumlah statement tergantung cara mesin memecah SQL, jadi dihitung per koneksi.
watch([path, connId], async ([file, id]) => {
  info.value = null
  if (!file || !id) return
  const value = await dbQueryFileInfo(id, file).catch(() => null)
  if (path.value === file && connId.value === id) info.value = value
})
watch(failedAt, async (line) => {
  snippet.value = []
  if (line === null) return
  const data = await dbQueryFileOpen(path.value, line).catch(() => null)
  if (data && failedAt.value === line) snippet.value = failedLines(data.text, data.firstLine, line)
})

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
  started.value = start
  const clock = performance.now()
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
  finally { elapsed.value = Math.round(performance.now() - clock); busy.value = false; key.value = '' }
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
  <Modal title="Run SQL file" width="780px" @close="busy ? stop() : emit('close')">
    <div class="kd-dbody dq-file">
      <div class="kd-f">
        <label for="dq-file-path">File</label>
        <div class="kd-row">
          <input id="dq-file-path" class="kd-input mono" :value="path" placeholder="Choose a .sql file" readonly>
          <button type="button" ref="chooseButton" class="kd-btn" :disabled="busy" @click="choose"><Icon name="file" />Choose file</button>
        </div>
        <span class="kd-help" role="status">{{ info ? fileSummary(info) : path ? '' : 'Kova runs the statements one by one and shows the line of each result.' }}</span>
      </div>
      <div class="dq-file-target">
        <span class="kd-help">Run on</span>
        <span class="bd-pick"><span v-if="connected" class="kd-sw" :style="{ background: colorCss(connected.color, connected.id) }" aria-hidden="true"></span>
          <select v-model="connId" aria-label="Connection" :disabled="busy">
            <option value="">Choose a connection</option>
            <option v-for="c in targets" :key="c.id" :value="c.id">{{ c.name }}</option>
          </select></span>
        <span class="bd-pick"><select v-model="database" aria-label="Database" :disabled="busy || !databases.length">
          <option v-if="!databases.length" value="">{{ targetsLoading ? 'Loading…' : 'Default database' }}</option>
          <option v-for="name in databases" :key="name">{{ name }}</option>
        </select></span>
        <label class="dq-file-from">From statement <input v-model.number="from" class="kd-input" type="number" min="1" step="1" :disabled="busy"></label>
        <span class="kd-sp"></span>
        <button id="dq-file-stop" type="button" role="switch" class="kd-tog" :aria-checked="stopOnError" :disabled="busy" @click="stopOnError = !stopOnError"></button>
        <label for="dq-file-stop">Stop on first error</label>
      </div>
      <div v-if="targetError || error" class="dq-notice" role="alert">{{ targetError || error }}</div>
      <div v-if="busy || last" class="dq-file-progress" :class="{ bad: firstFailure }">
        <progress :value="total === null ? (busy ? undefined : 1) : last?.index ?? 0" :max="total ?? 1" aria-label="Statements run"></progress>
        <span role="status">{{ stopping ? 'Stopping…' : `${(last?.index ?? 0).toLocaleString('en-US')}${total === null ? '' : ` of ${total.toLocaleString('en-US')}`}` }}</span>
      </div>
      <ol v-if="rows.length" class="dq-file-log" aria-label="Statement log">
        <li v-for="row in rows" :key="row.first.index" :class="{ bad: !row.ok }">
          <Icon :name="row.ok ? 'check' : 'error'" />
          <b>#{{ row.first.index }}{{ row.count > 1 ? `–${row.last.index}` : '' }}</b>
          <span class="kd-help">{{ row.count > 1 ? `lines ${row.first.line}–${row.last.line}` : `line ${row.first.line}` }}</span>
          <code :title="row.first.sql">{{ row.first.sql }}{{ row.count > 1 ? ' …' : '' }}</code>
          <span class="res">{{ !row.ok ? 'failed' : `ok · ${row.count > 1 ? `${row.count} statements · ` : row.first.rows === null ? '' : `${row.first.rows.toLocaleString('en-US')} row${row.first.rows === 1 ? '' : 's'} · `}${duration(row.ms)}` }}</span>
        </li>
        <li v-if="skipped > 0" class="skip">
          <span aria-hidden="true">–</span><b>#{{ last!.index + 1 }}{{ skipped > 1 ? `–${total}` : '' }}</b><span></span>
          <code>{{ skipped }} statement{{ skipped === 1 ? '' : 's' }} not run</code><span class="res">skipped</span>
        </li>
      </ol>
      <div v-if="!busy && firstFailure" class="dq-file-fail">
        <div v-if="snippet.length" class="code" role="group" aria-label="Failing statement">
          <div v-for="line in snippet" :key="line.no" :class="{ bad: line.bad }"><span class="no">{{ line.no }}</span><SqlCode :sql="line.text || ' '" :label="`Line ${line.no}`" :focusable="false" /></div>
        </div>
        <p role="alert"><Icon name="error" />Line {{ firstFailure.line }} · {{ firstFailure.error }}</p>
      </div>
      <div v-if="summary" ref="summaryBox" class="dq-file-sum" :class="{ bad: summary.failed }" role="status">
        <Icon :name="summary.failed ? 'warn' : 'check'" /><span><b>{{ summary.title }}</b><span class="kd-help">{{ summary.detail }}</span></span>
      </div>
    </div>
    <template #foot>
      <button class="kd-btn" type="button" :disabled="!logs.length" @click="copyLog"><Icon name="copy" />Copy log</button>
      <span class="kd-sp"></span>
      <button v-if="busy" class="kd-btn danger" type="button" :disabled="stopping" @click="stop">Stop</button>
      <template v-else>
        <button class="kd-btn quiet" type="button" @click="emit('close')">Close</button>
        <button v-if="resumeAt !== null && !targetError" class="kd-btn" type="button" @click="run(resumeAt)"><Icon name="play" />Run again from #{{ resumeAt }}</button>
        <button v-if="firstFailure" class="kd-btn pri" type="button" @click="openLine(firstFailure.line)"><Icon name="code" />Open line {{ firstFailure.line }} in editor</button>
        <button v-else class="kd-btn pri" type="button" :disabled="!path || !connected || !!targetError || targetsLoading || !from" @click="run(from)">Run</button>
      </template>
    </template>
  </Modal>
</template>
