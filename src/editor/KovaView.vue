<script setup lang="ts">
// View Kova di activity bar (KE1 K5): status dev server project folder ini
// (dan semua project di workspace), service profilnya, baris Logs terakhir,
// tombol Start/Stop/Restart/Open, dan Show in Kova ke jendela utama.
// Aksi memakai command yang sama dengan jendela utama (`site_start`, `site_stop`, ...).
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import StatusDot, { type DotState } from '@/components/ui/StatusDot.vue'
import type { Project } from '@/types/mise'
import { stateText, useKova } from './kovaStore'
import { baseName, samePath } from './paths'

const props = defineProps<{ roots: string[]; name: string }>()
const emit = defineEmits<{ tinker: [folder: string]; addToKova: [folder: string] }>()
const kova = useKova()
const LOG_LINES = 5

watch(() => props.roots, (r) => void kova.ensure(r), { immediate: true })

/** Folder jendela ini yang belum jadi project Kova. */
const outside = computed(() => props.roots.filter((f) => !kova.projects.value.some((p) => p.path && samePath(p.path, f))))

function dot(p: Project): DotState {
  const s = kova.stateOf(p)
  return s === 'running' || s === 'starting' || s === 'unresponsive' || s === 'exited' ? s : 'stopped'
}
function status(p: Project): string {
  return stateText(kova.stateOf(p), kova.runnable(p), kova.info(p)?.exitCode)
}
function active(p: Project): boolean {
  const s = kova.stateOf(p)
  return s === 'running' || s === 'starting' || s === 'unresponsive'
}
function isLaravel(p: Project): boolean {
  return (p.kind ?? '').toLowerCase() === 'laravel'
}
function command(p: Project): string {
  return (p.command ?? '').replace('{port}', String(p.port ?? ''))
}
/** Baris Logs terakhir: dari event selama jendela ini terbuka, atau baris terakhir sebelum proses berhenti. */
function lastLogs(p: Project): { line: string; level: 'error' | 'warn' | null }[] {
  const list = kova.logsOf(p)
  if (list.length) return list.slice(-LOG_LINES)
  const last = kova.info(p)?.lastLine
  return last ? [{ line: last, level: kova.stateOf(p) === 'exited' ? 'error' : null }] : []
}
const busyLabel: Record<string, string> = { start: 'Starting…', stop: 'Stopping…', restart: 'Restarting…', services: 'Starting services…' }

// Status dibaca ulang saat jendela kembali difokus (config bisa berubah di jendela utama).
function onFocus(): void { void kova.refresh() }
onMounted(() => window.addEventListener('focus', onFocus))
onBeforeUnmount(() => window.removeEventListener('focus', onFocus))

const root = ref<HTMLElement | null>(null)
defineExpose({ focus: () => root.value?.querySelector<HTMLElement>('button')?.focus() })
</script>

<template>
  <div ref="root" class="kv" role="region" aria-label="Kova">
    <div class="kv-sh">
      <span class="t">Kova · {{ name }}</span>
      <span class="sp"></span>
      <button type="button" class="kv-icon" aria-label="Refresh status" title="Refresh status" @click="kova.refresh()">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.5v3h-3"/></svg>
      </button>
    </div>
    <div class="kv-body">
      <p v-if="kova.error.value" class="kv-err" role="alert">{{ kova.error.value }}</p>
      <p v-if="!kova.loaded.value" class="kv-msg">Reading project status…</p>

      <section v-for="p in kova.projects.value" :key="p.id" class="kv-proj" :aria-label="`${p.name}, ${status(p)}`">
        <h3 v-if="kova.projects.value.length > 1" class="kv-pn">{{ p.name }}</h3>

        <div class="kv-sec">Dev server</div>
        <div class="kv-row">
          <StatusDot :state="dot(p)" :label="status(p)" />
          <span v-if="p.port" class="kv-port">:{{ p.port }}</span>
        </div>
        <p v-if="command(p)" class="kv-cmd" :title="command(p)">{{ command(p) }}</p>
        <p v-else class="kv-msg">No dev server command. Set one in Kova (Project settings).</p>
        <div class="kv-acts">
          <template v-if="kova.busy[p.id]"><span class="kv-msg" role="status">{{ busyLabel[kova.busy[p.id]] }}</span></template>
          <template v-else-if="active(p)">
            <button type="button" class="ke-btn" :aria-label="`Restart ${p.name}`" @click="kova.restart(p)">Restart</button>
            <button type="button" class="ke-btn" :aria-label="`Stop ${p.name}`" @click="kova.stop(p)">Stop</button>
            <button type="button" class="ke-btn" :aria-label="`Open localhost:${p.port} in the browser`" @click="kova.openLocalhost(p)">Open</button>
          </template>
          <button v-else type="button" class="ke-btn pri" :disabled="!kova.runnable(p)" :aria-label="`Start ${p.name}`" @click="kova.start(p)">Start {{ p.name }}</button>
        </div>
        <p v-if="!active(p) && kova.runnable(p) && !kova.busy[p.id]" class="kv-msg">Dumps and Mail stay empty until the project runs.</p>

        <div class="kv-sec">
          Services<span v-if="kova.profileName(p)" class="kv-faint"> · {{ kova.profileName(p) }}</span>
        </div>
        <ul v-if="kova.servicesOf(p).length" class="kv-list">
          <li v-for="s in kova.servicesOf(p)" :key="s.id" class="kv-row">
            <StatusDot :state="!kova.svcKnown.value ? 'stopped' : s.running ? 'running' : 'stopped'" :label="s.name" />
            <span class="kv-port">{{ !kova.svcKnown.value ? 'unknown' : s.running ? (s.port ? `:${s.port}` : 'running') : 'stopped' }}</span>
          </li>
        </ul>
        <p v-else class="kv-msg">This project's profile has no services.</p>
        <p v-if="!kova.svcKnown.value && kova.servicesOf(p).length" class="kv-msg">The container engine did not answer, so service status is unknown.</p>
        <div v-if="kova.servicesOf(p).length" class="kv-acts">
          <button
            v-if="kova.svcKnown.value && kova.servicesOf(p).some((s) => !s.running)" type="button" class="ke-btn" :disabled="!!kova.busy[p.id]"
            :aria-label="`Start the services of ${p.name}`" @click="kova.startServices(p)"
          >Start services</button>
          <button type="button" class="ke-btn" aria-label="Show Services in Kova" @click="kova.showInKova('services', p)">Open Services</button>
        </div>

        <div class="kv-sec">Logs</div>
        <ul v-if="lastLogs(p).length" class="kv-logs" :aria-label="`Last log lines of ${p.name}`">
          <li v-for="(l, i) in lastLogs(p)" :key="i" :class="l.level ?? ''" :title="l.line">{{ l.line }}</li>
        </ul>
        <p v-else class="kv-msg">No output since this window opened.</p>
        <div class="kv-acts">
          <button type="button" class="ke-btn" :aria-label="`Open the Logs of ${p.name} in Kova`" @click="kova.showInKova('logs', p)">Open Logs</button>
          <button v-if="isLaravel(p)" type="button" class="ke-btn" :aria-label="`Open Tinker for ${p.name}`" @click="emit('tinker', p.path)">Tinker</button>
          <button type="button" class="ke-btn" :aria-label="`Show ${p.name} in Kova`" @click="kova.showInKova('projects', p)">Show in Kova</button>
        </div>
      </section>

      <section v-if="kova.loaded.value && outside.length" class="kv-proj">
        <div class="kv-sec">Not in Kova</div>
        <div v-for="f in outside" :key="f" class="kv-row out">
          <span class="kv-cmd" :title="f">{{ baseName(f) }}</span>
          <button type="button" class="ke-btn" :aria-label="`Add ${baseName(f)} to Kova`" @click="emit('addToKova', f)">Add to Kova</button>
        </div>
        <p class="kv-msg">Status, services and Logs show for folders that are Kova projects.</p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.kv { display: flex; flex-direction: column; height: 100%; min-height: 0; }
.kv-sh { height: 34px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.kv-sh .t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.kv-sh .sp { flex: 1; }
.kv-icon { width: 24px; height: 22px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.kv-icon:hover { background: var(--surface2); color: var(--text); }
.kv-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kv-body { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
.kv-proj + .kv-proj { border-top: 1px solid var(--border); margin-top: 6px; }
.kv-pn { margin: 8px 14px 0; font-size: 13px; font-weight: 600; }
.kv-sec { height: 24px; display: flex; align-items: center; margin-top: 6px; padding: 0 14px; font-size: 12px; font-weight: 600; color: var(--text); }
.kv-faint { color: var(--muted); font-weight: 400; }
.kv-row { display: flex; align-items: center; gap: 8px; min-height: 22px; padding: 0 14px; font-size: 13px; }
.kv-row.out { justify-content: space-between; }
.kv-port { margin-left: auto; color: var(--muted); font: 12px var(--font-mono); }
.kv-cmd { margin: 0; padding: 0 14px; color: var(--muted); font: 12px var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.kv-row .kv-cmd { padding: 0; }
.kv-acts { display: flex; flex-wrap: wrap; gap: 6px; padding: 6px 14px 2px; }
.kv-list { list-style: none; margin: 0; padding: 0; }
.kv-msg { margin: 4px 14px; color: var(--muted); font-size: 12px; }
.kv-err { margin: 6px 14px; color: var(--red); font-size: 12px; }
.kv-logs { list-style: none; margin: 0 14px; padding: 4px 6px; border-radius: 4px; background: var(--bg); font: 11.5px/17px var(--font-mono); color: var(--muted); }
.kv-logs li { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.kv-logs li.error { color: var(--red); }
.kv-logs li.warn { color: var(--amber); }
</style>
