<script setup lang="ts">
// Laravel log (canvas NC1): storage/logs/laravel.log dibaca dari belakang,
// entri yang sama dikelompokkan, frame milik project tampil dulu dan frame
// vendor diringkas. Klik frame membuka Kova Editor di baris itu.
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiButton from '@/components/ui/UiButton.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import UiInput from '@/components/ui/UiInput.vue'
import { openEditor } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { limitReason, linesReadText, sizeText, type LimitedBy } from '@/utils/laravelLogText'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project }>()
const toast = useToast()

interface Frame { index: number; call: string; file: string; line: number | null; vendor: boolean }
interface Entry {
  time: string
  channel: string
  level: string
  message: string
  exception: string | null
  file: string | null
  line: number | null
  frames: Frame[]
  raw: string
}
interface LogView {
  file: string | null; size: number; partial: boolean; entries: Entry[]; older: string[]; unsupported: string | null
  linesRead: number; limitedBy: LimitedBy; unreadable: string | null
}

const view = ref<LogView | null>(null)
const error = ref('')
const level = ref<'all' | 'error' | 'warning' | 'info'>('error')
const openKey = ref<string | null>(null)
const showVendor = ref(false)

/** UX-12: null = hari ini (diikuti); nama file = Older days. */
const day = ref<string | null>(null)
/** Daftar Older days terakhir dari tampilan hari ini. */
const olderDays = ref<string[]>([])
const loading = ref(false)
const text = ref('')
/** Mati = daftar tidak berubah selama dibaca. */
const follow = ref(true)
/** Clear view: entri sampai waktu ini disembunyikan; file log tidak diubah. */
const clearedAt = ref('')
async function load(): Promise<void> {
  const want = day.value
  loading.value = true
  try {
    const v = await invoke<LogView>('laravel_log', { projectId: props.project.id, day: want })
    if (want !== day.value) return
    view.value = v
    if (!want) olderDays.value = v.older
    error.value = ''
  } catch (e) {
    if (want === day.value) error.value = String(e)
  } finally {
    loading.value = false
  }
}
function pickDay(name: string | null): void {
  if (day.value === name) return
  day.value = name
  view.value = null
  openKey.value = null
  void load()
}
const dayTab = computed({
  get: () => (day.value ? 'older' : 'today'),
  set: (t: string) => pickDay(t === 'today' ? null : (olderDays.value[0] ?? null)),
})
watch(() => props.project.id, () => {
  view.value = null
  openKey.value = null
  day.value = null
  text.value = ''
  clearedAt.value = ''
  void load()
}, { immediate: true })
const timer = window.setInterval(() => { if (follow.value) void load() }, 3000)
onBeforeUnmount(() => window.clearInterval(timer))

const ERROR_LEVELS = ['EMERGENCY', 'ALERT', 'CRITICAL', 'ERROR']
const inView = computed(() => {
  const words = text.value.toLowerCase().split(/\s+/).filter(Boolean)
  return (view.value?.entries ?? []).filter((e) => {
    if (clearedAt.value && e.time <= clearedAt.value) return false
    if (!words.length) return true
    const hay = `${e.level} ${e.message} ${e.exception ?? ''} ${e.file ?? ''}`.toLowerCase()
    return words.every((w) => hay.includes(w))
  })
})
function clearView(): void {
  clearedAt.value = (view.value?.entries ?? []).reduce((t, e) => (e.time > t ? e.time : t), '')
}
async function copyShown(): Promise<void> {
  try {
    await navigator.clipboard.writeText(groups.value.map((g) => g.latest.raw).join('\n'))
    toast.show(`Copied ${groups.value.length} ${groups.value.length === 1 ? 'entry' : 'entries'}`)
  } catch {
    toast.error('Could not copy to the clipboard')
  }
}
function matches(e: Entry): boolean {
  if (level.value === 'all') return true
  if (level.value === 'error') return ERROR_LEVELS.includes(e.level)
  if (level.value === 'warning') return e.level === 'WARNING' || e.level === 'NOTICE'
  return e.level === 'INFO' || e.level === 'DEBUG'
}

interface Group { key: string; latest: Entry; count: number }
/** Entri dengan pesan dan level yang sama digabung; terbaru di atas. */
const groups = computed<Group[]>(() => {
  const map = new Map<string, Group>()
  for (const e of inView.value) {
    if (!matches(e)) continue
    const key = `${e.level}|${e.message}`
    const g = map.get(key)
    if (g) {
      g.count++
      g.latest = e
    } else map.set(key, { key, latest: e, count: 1 })
  }
  return [...map.values()].sort((a, b) => (a.latest.time < b.latest.time ? 1 : -1))
})
const levelOptions = computed(() => {
  const all = inView.value
  const n = (f: (e: Entry) => boolean) => all.filter(f).length
  return [
    { value: 'error', label: `Error ${n((e) => ERROR_LEVELS.includes(e.level))}` },
    { value: 'warning', label: `Warning ${n((e) => e.level === 'WARNING' || e.level === 'NOTICE')}` },
    { value: 'info', label: `Info ${n((e) => e.level === 'INFO' || e.level === 'DEBUG')}` },
    { value: 'all', label: 'All' },
  ]
})

function relative(file: string): string {
  const base = props.project.path.replace(/\\/g, '/').replace(/\/$/, '')
  const f = file.replace(/\\/g, '/')
  return f.toLowerCase().startsWith(base.toLowerCase() + '/') ? f.slice(base.length + 1) : f
}

/** Ringkasan untuk baris info editor: `ErrorException: pesan`. */
function noteOf(e: Entry): string {
  const cls = e.exception?.split('\\').pop()
  return cls ? `${cls}: ${e.message}` : e.message
}

async function openFrame(file: string, line: number | null, e?: Entry): Promise<void> {
  if (!file) return
  try {
    await openEditor(props.project.path, file, line, 'laravel-log', e ? noteOf(e) : null)
  } catch (e) {
    toast.error(`Could not open ${relative(file)}: ${String(e)}`)
  }
}

async function copyTrace(e: Entry): Promise<void> {
  try {
    await navigator.clipboard.writeText(e.raw)
    toast.show('Copied the log entry')
  } catch {
    toast.error('Could not copy to the clipboard')
  }
}

// Keadaan NC4: log belum ada, file harian, file besar.
const sep = computed(() => (props.project.path.includes('\\') && !props.project.path.includes('/') ? '\\' : '/'))
const logsDir = computed(() => [props.project.path.replace(/[\\/]$/, ''), 'storage', 'logs'].join(sep.value))
const fileName = computed(() => view.value?.file?.split(/[\\/]/).pop() ?? '')
/** LOG_CHANNEL=daily: nama file memuat tanggal. */
const daily = computed(() => /^laravel-\d{4}-\d{2}-\d{2}\.log$/.test(fileName.value))

/** Folder storage/logs (atau folder project bila belum ada) di file manager. */
async function openLogsFolder(): Promise<void> {
  try {
    await invoke('project_open_in', { target: 'folder', path: logsDir.value, projectId: props.project.id })
  } catch {
    await invoke('project_open_in', { target: 'folder', path: props.project.path, projectId: props.project.id }).catch((e) =>
      toast.error(`Could not open the folder: ${String(e)}`),
    )
  }
}
/** File log utuh (atau hari sebelumnya) di Kova Editor. */
async function openLogFile(path: string): Promise<void> {
  try {
    await openEditor(props.project.path, path)
  } catch (e) {
    toast.error(`Could not open ${path.split(/[\\/]/).pop()}: ${String(e)}`)
  }
}

const levelTone = (l: string) => (ERROR_LEVELS.includes(l) ? 'err' : l === 'WARNING' || l === 'NOTICE' ? 'warn' : 'info')
</script>

<template>
  <section class="ll" aria-label="Laravel log">
    <p v-if="view?.unsupported" class="ll-dim">{{ view.unsupported }}</p>
    <div v-else-if="olderDays.length || day" class="ll-bar">
      <UiSegmented v-model="dayTab" :options="[{ value: 'today', label: 'Today' }, { value: 'older', label: 'Older days' }]" label="Log file" />
      <UiInput v-if="day" :model-value="day" as="select" label="Day" :options="olderDays.map((o) => ({ value: o, label: o }))" @update:model-value="pickDay(String($event))" />
    </div>
    <UiBanner v-if="error || view?.unreadable" tone="err" title="Unable to read log">
      {{ view?.unreadable || error }}
      <template #actions><UiButton variant="accent" :loading="loading" @click="load">Retry</UiButton></template>
    </UiBanner>
    <template v-else-if="view && !view.unsupported">
      <EmptyState v-if="!view.file" :title="`${project.name} hasn't written a log yet`" icon="lines">
        storage/logs/laravel.log appears after the first warning or error. Kova starts following it as soon as it exists.
        <template #actions><UiButton size="md" @click="openLogsFolder">Open storage/logs</UiButton></template>
      </EmptyState>
      <template v-else>
        <div class="ll-bar">
          <UiInput v-model="text" class="ll-search" type="search" placeholder="Filter text" aria-label="Filter log entries by text" @keydown.esc="text = ''" />
          <UiSegmented v-model="level" :options="levelOptions" label="Level" />
          <span class="ll-tools">
            <label v-if="!day" class="ll-follow" title="Keep reading new entries. Turn it off to hold the list still."><UiToggle size="sm" label="Follow" :on="follow" @click="follow = !follow; follow && load()" /><span aria-hidden="true">Follow</span></label>
            <UiButton :disabled="!groups.length" @click="copyShown">Copy</UiButton>
            <UiButton v-if="!day" variant="quiet" :disabled="!inView.length" title="Hides the entries shown now. The file is not changed." @click="clearView">Clear view</UiButton>
          </span>
        </div>
        <p class="ll-dim">{{ relative(view.file) }} · {{ sizeText(view.size) }}</p>
        <p class="ll-dim">Lines read: {{ linesReadText(view.linesRead, view.size, view.limitedBy) }}<template v-if="view.limitedBy">. {{ limitReason(view.limitedBy, view.entries.length) }}
          <button type="button" class="ll-link" @click="openLogFile(view.file!)">Open in Kova Editor</button></template></p>
        <p v-if="daily && !day" class="ll-dim">LOG_CHANNEL=daily: Kova follows the newest file, {{ fileName }}, and switches at midnight.</p>
        <p v-if="!groups.length" class="ll-dim">{{ clearedAt && !inView.length ? 'View cleared. New entries appear here.' : text.trim() && !inView.length ? `Nothing matches "${text.trim()}".` : view.entries.length ? 'Nothing at this level.' : day ? 'No log entries in this file.' : (daily ? 'Today\'s file is empty so far.' : 'No log entries yet. Waiting for the first entry.') }}</p>
        <div v-if="!view.entries.length && !day"><UiButton @click="openLogsFolder">Open storage/logs</UiButton></div>
        <ul v-if="groups.length" class="ll-list">
          <li v-for="g in groups" :key="g.key" class="ll-item" :class="{ 'll-item--open': openKey === g.key }">
            <button type="button" class="ll-head" :aria-expanded="openKey === g.key" @click="openKey = openKey === g.key ? null : g.key; showVendor = false">
              <span class="ll-time">{{ g.latest.time.slice(11) }}</span>
              <span class="ll-lvl" :class="`ll-lvl--${levelTone(g.latest.level)}`">{{ g.latest.level }}</span>
              <span class="ll-msg">{{ g.latest.message }}</span>
              <span v-if="g.count > 1" class="ll-count" :aria-label="`${g.count} times`">×{{ g.count }}</span>
            </button>
            <div v-if="openKey === g.key" class="ll-body">
              <p v-if="g.latest.exception" class="ll-dim">
                {{ g.latest.exception }}<template v-if="g.latest.file"> in
                  <button type="button" class="ll-link" @click="openFrame(g.latest.file!, g.latest.line, g.latest)">{{ relative(g.latest.file) }}:{{ g.latest.line }}</button></template>
              </p>
              <ol v-if="g.latest.frames.length" class="ll-frames">
                <li v-for="f in g.latest.frames.filter((x) => showVendor || !x.vendor)" :key="f.index" class="ll-frame" :class="{ 'll-frame--vendor': f.vendor }">
                  <span class="ll-fn">#{{ f.index }}</span>
                  <span class="ll-call">{{ f.call }}</span>
                  <button v-if="f.file" type="button" class="ll-link" @click="openFrame(f.file, f.line, g.latest)">{{ relative(f.file) }}{{ f.line ? `:${f.line}` : '' }}</button>
                </li>
              </ol>
              <div class="ll-actions">
                <UiButton v-if="g.latest.frames.some((x) => x.vendor)" size="sm" variant="quiet" @click="showVendor = !showVendor">
                  {{ showVendor ? 'Hide framework frames' : `Show ${g.latest.frames.filter((x) => x.vendor).length} framework frames` }}
                </UiButton>
                <UiButton size="sm" variant="quiet" @click="copyTrace(g.latest)">Copy trace</UiButton>
              </div>
            </div>
          </li>
        </ul>
      </template>
    </template>
    <div v-else class="ll-load" role="status" aria-busy="true">
      <span class="ll-dim">Reading the end of {{ project.name }}'s Laravel log…</span>
      <SkeletonBox v-for="n in 4" :key="n" width="100%" height="28px" />
    </div>
  </section>
</template>

<style scoped>
.ll { display: flex; flex-direction: column; gap: var(--space-2); }
.ll-bar { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; justify-content: space-between; }
.ll-dim { margin: 0; color: var(--muted); font-size: var(--text-xs); }
.ll-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--border); border-radius: var(--radius-md); overflow: hidden; }
.ll-item + .ll-item { border-top: 1px solid var(--border); }
.ll-head { width: 100%; display: flex; gap: var(--space-2); align-items: baseline; padding: 6px 10px; background: none; border: 0; color: inherit; text-align: left; cursor: pointer; font-size: var(--text-sm); }
.ll-head:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
.ll-time { font-family: var(--font-mono); font-size: var(--text-xs); color: var(--muted); flex: none; }
.ll-lvl { font-family: var(--font-mono); font-size: var(--text-xs); font-weight: 600; flex: none; }
.ll-lvl--err { color: var(--red); }
.ll-lvl--warn { color: var(--amber); }
.ll-lvl--info { color: var(--muted); }
.ll-item:has(> .ll-head .ll-lvl--err) { background: color-mix(in srgb, var(--red) 8%, transparent); }
.ll-lvl--err ~ .ll-msg { color: color-mix(in srgb, var(--red) 80%, var(--text)); }
.ll-msg { font: 400 var(--text-xs) var(--font-mono); overflow-wrap: anywhere; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ll-item--open .ll-msg { white-space: normal; }
.ll-count { flex: none; font-size: var(--text-xs); color: var(--muted); }
.ll-body { padding: 4px 10px 10px 10px; display: flex; flex-direction: column; gap: 6px; }
.ll-frames { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; font-size: var(--text-xs); }
.ll-frame { display: flex; flex-wrap: wrap; gap: 2px 8px; align-items: center; min-height: 28px; padding: 2px 6px; border-radius: var(--radius-xs); }
.ll-frame:first-child { background: color-mix(in srgb, var(--accent) 9%, transparent); }
.ll-frame .ll-link { margin-left: auto; }
.ll-frame--vendor { color: var(--muted); }
.ll-fn { font-family: var(--font-mono); color: var(--muted); }
.ll-call { font-family: var(--font-mono); word-break: break-all; }
.ll-link { background: none; border: 0; padding: 0; color: var(--accent); font-family: var(--font-mono); font-size: var(--text-xs); cursor: pointer; text-decoration: underline; text-underline-offset: 2px; word-break: break-all; text-align: left; }
.ll-actions { display: flex; gap: var(--space-2); }
.ll-search { flex: 1 1 160px; min-width: 120px; }
.ll-tools { display: inline-flex; align-items: center; gap: var(--space-2); }
.ll-follow { display: inline-flex; align-items: center; gap: 6px; font-size: var(--text-xs); color: var(--muted); }
.ll-load { display: flex; flex-direction: column; gap: var(--space-2); }
</style>
