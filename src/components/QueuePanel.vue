<script setup lang="ts">
// Tab Queue: data hanya berubah dari klik; aksi massal dan Forget dikonfirmasi.
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import ArtisanFailure from '@/components/ArtisanFailure.vue'
import { useServices } from '@/composables/useServices'
import { failureCause } from '@/utils/failureCause'
import { useToast } from '@/composables/useToast'
import {
  baseName, clock,
  type FailedJob, type QueueResult, type RunResult, type ScheduleResult, type Task,
} from '@/utils/laravelTools'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ laravelLog: []; env: []; failed: [count: number] }>()
const toast = useToast()

const queue = ref<QueueResult | null>(null)
const schedule = ref<ScheduleResult | null>(null)
const loadingQueue = ref(false)
const loadingSchedule = ref(false)
const error = ref('')
/** Id job yang sedang diproses, atau 'all'. */
const busyJob = ref('')
const forgetting = ref<FailedJob | null>(null)
const retryAllOpen = ref(false)
const running = ref('')
const runResult = ref<{ task: Task; result: RunResult } | null>(null)
const keepSync = ref(false)

async function loadQueue(): Promise<void> {
  loadingQueue.value = true
  try {
    queue.value = await invoke<QueueResult>('laravel_queue_failed', { projectId: props.project.id })
  } catch (e) {
    error.value = String(e)
  } finally {
    loadingQueue.value = false
  }
}
async function loadSchedule(): Promise<void> {
  loadingSchedule.value = true
  try {
    schedule.value = await invoke<ScheduleResult>('laravel_schedule_list', { projectId: props.project.id })
  } catch (e) {
    error.value = String(e)
  } finally {
    loadingSchedule.value = false
  }
}
function loadAll(): void {
  error.value = ''
  void loadQueue()
  void loadSchedule()
}

watch(() => [props.project.id, props.project.path], () => {
  queue.value = null
  schedule.value = null
  runResult.value = null
  keepSync.value = false
  loadAll()
}, { immediate: true })

const connection = computed(() => queue.value?.connection.name ?? null)
const isSync = computed(() => connection.value === 'sync')
const jobs = computed(() => queue.value?.jobs ?? [])
watch(() => jobs.value.length, (n) => emit('failed', n))
const services = useServices()
const cause = computed(() => failureCause(jobs.value, services.definitions.value))
const causeUp = computed(() => !!cause.value && services.uiState.value[cause.value.service.id]?.status === 'running')
/** Pesan boot sama di kedua perintah: tampilkan sekali. */
const scheduleFailure = computed(() => {
  const s = schedule.value?.failure
  if (!s) return null
  return queue.value?.failure?.message === s.message ? null : s
})

async function retry(job: FailedJob | null): Promise<void> {
  busyJob.value = job ? job.id : 'all'
  retryAllOpen.value = false
  try {
    const msg = await invoke<string>('laravel_queue_retry', { projectId: props.project.id, id: job?.id ?? null, all: !job })
    toast.show(msg)
    await loadQueue()
  } catch (e) {
    toast.error(`Retry failed: ${String(e)}`)
  } finally {
    busyJob.value = ''
  }
}

async function forget(): Promise<void> {
  const job = forgetting.value
  if (!job) return
  busyJob.value = job.id
  forgetting.value = null
  try {
    const msg = await invoke<string>('laravel_queue_forget', { projectId: props.project.id, id: job.id })
    toast.show(msg)
    await loadQueue()
  } catch (e) {
    toast.error(`Forget failed: ${String(e)}`)
  } finally {
    busyJob.value = ''
  }
}

async function runTask(t: Task): Promise<void> {
  if (!t.name) return
  running.value = t.name
  runResult.value = null
  try {
    const result = await invoke<RunResult>('laravel_schedule_run', { projectId: props.project.id, name: t.name })
    runResult.value = { task: t, result }
  } catch (e) {
    toast.error(`Could not run ${t.command}: ${String(e)}`)
  } finally {
    running.value = ''
  }
}

function failedTime(s: string): string {
  // `2026-12-09 11:02:03` jadi `12-09 11:02`; format lain apa adanya.
  const m = /^\d{4}-(\d{2}-\d{2}) (\d{2}:\d{2})/.exec(s)
  return m ? `${m[1]} ${m[2]}` : s
}
</script>

<template>
  <div class="qp">
    <UiBanner v-if="queue?.unsupported" tone="info" title="Queue tools are not available for this project">{{ queue.unsupported }}</UiBanner>

    <template v-else>
      <ArtisanFailure v-if="queue?.failure" :failure="queue.failure" :folder="project.path" :busy="loadingQueue" @retry="loadAll" @laravel-log="emit('laravelLog')" />

      <!-- Jobs -->
      <section v-else class="qp-section" aria-labelledby="qp-jobs">
        <div class="qp-head">
          <h3 id="qp-jobs" class="qp-title">Failed jobs<template v-if="jobs.length"> ({{ jobs.length }})</template></h3>
          <span v-if="connection" class="qp-dim">QUEUE_CONNECTION={{ connection }}<template v-if="queue?.connection.source"> · from {{ queue.connection.source === 'environment' ? 'Environment' : queue.connection.source }}</template></span>
          <span class="qp-grow"></span>
          <UiButton v-if="jobs.length > 1" :loading="busyJob === 'all'" :disabled="!!busyJob" @click="retryAllOpen = true">Retry all failed</UiButton>
          <UiButton variant="quiet" :loading="loadingQueue" @click="loadQueue">Refresh</UiButton>
        </div>

        <!-- N-D5: queue sync -->
        <UiBanner v-if="isSync && !keepSync" tone="warn" title="QUEUE_CONNECTION=sync">
          Jobs run inside the request, so nothing waits in a queue and failures show as request errors in Inspector.
          Schedule still lists tasks; Run now works with any driver.
          <div class="qp-row qp-row--top">
            <UiButton @click="emit('env')">Change it in Environment</UiButton>
            <UiButton variant="quiet" @click="keepSync = true">Keep sync</UiButton>
          </div>
        </UiBanner>

        <div v-if="loadingQueue && !queue" class="qp-card" role="status" aria-live="polite">
          <p class="qp-strong"><span class="qp-spin" aria-hidden="true"></span>Running php artisan queue:failed in {{ project.name }}</p>
        </div>
        <template v-else-if="queue">
          <EmptyState v-if="!jobs.length" title="No failed jobs" icon="layers">
            Jobs that throw after their last try land here with the exception, so you can retry them.
          </EmptyState>
          <UiBanner v-if="cause" tone="warn" :title="`${cause.count} ${cause.count === 1 ? 'failure points' : 'failures point'} at port ${cause.port}`">
            {{ cause.service.name }} uses that port and is {{ causeUp ? 'running now, so retrying can work' : 'not running. Start it, then retry the jobs' }}.
            <template #actions>
              <UiButton v-if="!causeUp" variant="accent" @click="services.start([cause.service.id])">Start {{ cause.service.name }}</UiButton>
              <UiButton v-else-if="jobs.length > 1" @click="retryAllOpen = true">Retry all failed</UiButton>
            </template>
          </UiBanner>
          <div v-if="jobs.length" class="qp-wrap">
            <table class="qp-table qp-table--jobs">
              <caption class="qp-sr">Failed jobs of {{ project.name }}</caption>
              <thead>
                <tr>
                  <th scope="col">Job</th>
                  <th scope="col">Queue</th>
                  <th scope="col">Failed</th>
                  <th scope="col">Exception</th>
                  <th scope="col"><span class="qp-sr">Actions</span></th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="j in jobs" :key="j.id">
                  <td class="qp-mono" :title="j.job">{{ j.job }}</td>
                  <td class="qp-mono qp-faint">{{ j.connection ? `${j.connection}@` : '' }}{{ j.queue }}</td>
                  <td class="qp-mono qp-faint qp-nowrap" :title="j.failedAt">{{ failedTime(j.failedAt) }}</td>
                  <td class="qp-exc">{{ j.exception ?? '' }}</td>
                  <td class="qp-acts">
                    <UiButton size="sm" :loading="busyJob === j.id" :disabled="!!busyJob" :aria-label="`Retry ${baseName(j.job)} ${j.id}`" @click="retry(j)">Retry</UiButton>
                    <UiButton size="sm" variant="quiet" :disabled="!!busyJob" :aria-label="`Forget ${baseName(j.job)} ${j.id}`" @click="forgetting = j">Forget</UiButton>
                  </td>
                </tr>
              </tbody>
            </table>
            <p v-if="!queue.exceptions" class="qp-dim">This Laravel version does not print exceptions in queue:failed. The Laravel log has them.</p>
          </div>
          <p class="qp-dim">From php artisan queue:failed · {{ clock(queue.loadedAt) }}. Pending jobs are not listed yet.</p>
        </template>
      </section>

      <!-- Schedule -->
      <section class="qp-section" aria-labelledby="qp-schedule">
        <div class="qp-head">
          <h3 id="qp-schedule" class="qp-title">Schedule</h3>
          <span class="qp-dim">php artisan schedule:list</span>
          <span class="qp-grow"></span>
          <UiButton variant="quiet" :loading="loadingSchedule" @click="loadSchedule">Refresh</UiButton>
        </div>
        <UiBanner v-if="schedule?.unsupported" tone="info" title="Schedule is not available">{{ schedule.unsupported }}</UiBanner>
        <ArtisanFailure v-else-if="scheduleFailure" :failure="scheduleFailure" :folder="project.path" :busy="loadingSchedule" @retry="loadSchedule" @laravel-log="emit('laravelLog')" />
        <div v-else-if="loadingSchedule && !schedule" class="qp-card" role="status" aria-live="polite">
          <p class="qp-strong"><span class="qp-spin" aria-hidden="true"></span>Running php artisan schedule:list in {{ project.name }}</p>
        </div>
        <template v-else-if="schedule && !schedule.failure">
          <EmptyState v-if="!schedule.tasks.length" title="No scheduled tasks" icon="lines">
            Tasks defined in routes/console.php or the console kernel show up here with their next run.
          </EmptyState>
          <div v-else class="qp-wrap">
            <table class="qp-table">
              <caption class="qp-sr">Scheduled tasks of {{ project.name }}</caption>
              <thead>
                <tr>
                  <th scope="col">Command</th>
                  <th scope="col">When</th>
                  <th scope="col">Next run</th>
                  <th scope="col"><span class="qp-sr">Actions</span></th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(t, i) in schedule.tasks" :key="`${i}-${t.command}`">
                  <td class="qp-mono">{{ t.command }}</td>
                  <td class="qp-mono qp-faint qp-nowrap">{{ t.expression }}</td>
                  <td class="qp-faint">{{ t.nextDue ?? '' }}</td>
                  <td class="qp-acts">
                    <UiButton
                      size="sm"
                      :loading="running === t.name"
                      :disabled="!t.name || !!running"
                      :title="t.name ? undefined : 'A closure without a description cannot be picked by name. Add ->description() to run it from here.'"
                      :aria-label="`Run ${t.command} now`"
                      @click="runTask(t)"
                    >Run now</UiButton>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <div v-if="runResult" class="qp-card" role="status" aria-live="polite">
            <p class="qp-strong" :class="runResult.result.ok ? 'qp-ok' : 'qp-warn'">{{ runResult.task.command }}: {{ runResult.result.message }}</p>
            <pre v-if="runResult.result.output" class="qp-out">{{ runResult.result.output }}</pre>
          </div>
          <p class="qp-dim">Next run comes from Laravel. Run now runs the task once, right away, with its real side effects.</p>
        </template>
      </section>
    </template>
    <p v-if="error" class="qp-err" role="alert">{{ error }}</p>

    <UiModal :open="retryAllOpen" title="Retry all failed jobs?" size="sm" @close="retryAllOpen = false">
      <p class="qp-modal">Kova runs <code>php artisan queue:retry all</code>. All {{ jobs.length }} failed jobs go back to their queues and run again, including their side effects (emails, payments).</p>
      <template #footer>
        <UiButton size="md" data-autofocus @click="retryAllOpen = false">Cancel</UiButton>
        <UiButton variant="accent" size="md" @click="retry(null)">Retry {{ jobs.length }} jobs</UiButton>
      </template>
    </UiModal>
    <UiModal :open="!!forgetting" title="Forget this failed job?" size="sm" danger @close="forgetting = null">
      <p class="qp-modal">
        Kova runs <code>php artisan queue:forget {{ forgetting?.id }}</code>. {{ forgetting ? baseName(forgetting.job) : '' }} is removed from the failed jobs table and cannot be retried later.
      </p>
      <template #footer>
        <UiButton size="md" data-autofocus @click="forgetting = null">Cancel</UiButton>
        <UiButton variant="danger" size="md" @click="forget">Forget job</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped>
.qp { display: flex; flex-direction: column; gap: var(--space-4); min-width: 0; }
.qp-section { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.qp-head { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; }
.qp-title { margin: 0; font-size: var(--text-sm); font-weight: 600; }
.qp-grow { flex: 1; }
.qp-row { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; }
.qp-row--top { margin-top: var(--space-2); }
.qp-card { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; }
.qp-strong { margin: 0; font-weight: 500; display: flex; gap: var(--space-2); align-items: center; overflow-wrap: anywhere; }
.qp-ok { color: var(--green); }
.qp-warn { color: var(--amber); }
.qp-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.qp-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.qp-spin { width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: qp-rot 0.8s linear infinite; }
@keyframes qp-rot { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .qp-spin { animation: none; } }
.qp-wrap { overflow-x: auto; display: flex; flex-direction: column; gap: var(--space-1); }
.qp-table { width: 100%; border-collapse: collapse; font-size: var(--text-xs); }
.qp-table th, .qp-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: middle; }
.qp-table th { color: var(--muted); font-weight: 500; white-space: nowrap; }
.qp-mono { font-family: var(--font-mono); overflow-wrap: anywhere; }
.qp-faint { color: var(--muted); }
.qp-nowrap { white-space: nowrap; }
.qp-exc { color: var(--red); overflow-wrap: anywhere; min-width: 130px; }
.qp-acts { white-space: nowrap; text-align: right !important; }
.qp-acts :deep(.ui-btn + .ui-btn) { margin-left: 8px; }
.qp-table--jobs td:first-child { min-width: 170px; }
.qp-table--jobs td:nth-child(2) { white-space: nowrap; }
/* Panel sempit: tiap job menjadi satu blok, supaya nama utuh dan tombolnya terlihat. */
@container pd (max-width: 640px) {
  .qp-table--jobs thead { display: none; }
  .qp-table--jobs, .qp-table--jobs tbody { display: block; }
  .qp-table--jobs tr { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 12px; padding: 8px 0; border-bottom: 1px solid var(--border); }
  .qp-table--jobs td { padding: 0; border: 0; min-width: 0; }
  .qp-table--jobs td:first-child, .qp-table--jobs .qp-exc { flex: 1 1 100%; }
  .qp-table--jobs .qp-acts { margin-left: auto; padding-top: 4px; }
}
.qp-out { margin: 0; max-height: 220px; overflow: auto; font-family: var(--font-mono); font-size: var(--text-xs); white-space: pre-wrap; overflow-wrap: anywhere; }
.qp-modal { margin: 0; font-size: var(--text-sm); }
.qp-modal code { font-family: var(--font-mono); font-size: var(--text-xs); }
.qp-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
</style>
