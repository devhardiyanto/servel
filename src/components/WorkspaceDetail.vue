<script setup lang="ts">
// Panel detail grup di Projects (canvas W1): sumber, dev server, language server, dan
// memori. Memori jendela editor tidak ada karena WebView memakainya bersama Kova.
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import StatusDot from '@/components/ui/StatusDot.vue'
import AppliedSettingsModal from '@/components/AppliedSettingsModal.vue'
import { editorSpike, workspaceStatus, type WorkspaceStatus } from '@/editor/api'
import { useConfig } from '@/composables/useConfig'
import { useEditorEntry } from '@/composables/useEditorEntry'
import { canRun, useProjectActions } from '@/composables/useProjectActions'
import { isActive, useProjectRuntime } from '@/composables/useProjectRuntime'
import type { ProjectGroup } from '@/types/mise'
import { formatMb } from '@/utils/formatMb'
import { baseName } from '@/utils/paths'
import { groupFolders } from '@/utils/projectGroups'

const props = defineProps<{ group: ProjectGroup }>()
const { config } = useConfig()
const { stateOf } = useProjectRuntime()
const actions = useProjectActions()
const entry = useEditorEntry()

const members = computed(() => config.value.projects.filter((p) => p.groupId === props.group.id))
const folders = computed(() => groupFolders(props.group, members.value))
const runnable = computed(() => members.value.filter(canRun))
const running = computed(() => members.value.filter((p) => isActive(stateOf(p.id))).length)

const status = ref<WorkspaceStatus | null>(null)
const showApplied = ref(false)
let timer = 0
/** Putaran terakhir yang berhak menulis hasil dan menjadwalkan berikutnya. */
let round = 0
async function poll(): Promise<void> {
  const mine = ++round
  window.clearTimeout(timer)
  const next = document.hidden ? status.value : await workspaceStatus(folders.value, members.value.map((p) => p.id)).catch(() => null)
  if (mine !== round) return
  status.value = next
  timer = window.setTimeout(() => void poll(), 5000)
}
onMounted(() => void poll())
onBeforeUnmount(() => { round++; window.clearTimeout(timer) })

const memory = computed(() => {
  const s = status.value
  const parts = s ? [{ label: 'Language servers', mb: s.languageServersMb, tone: 'lsp' }, { label: 'Dev servers', mb: s.devServersMb, tone: 'dev' }] : []
  return { total: parts.reduce((n, p) => n + p.mb, 0), parts: parts.filter((p) => p.mb > 0) }
})
async function open(): Promise<void> {
  await entry.openGroup(props.group, folders.value)
  void poll()
}
</script>

<template>
  <div class="wd">
    <header class="wd-head">
      <h2 class="wd-name">{{ group.name }}</h2>
      <p class="wd-sub">{{ group.source ? `Workspace from ${baseName(group.source)}` : `Group with ${members.length} project${members.length === 1 ? '' : 's'}` }}</p>
      <div class="wd-acts">
        <UiButton v-if="editorSpike && folders.length" variant="accent" @click="open"><UiIcon name="external" />{{ status?.open ? 'Show window' : 'Open in Kova Editor' }}</UiButton>
        <UiButton v-if="runnable.length > running" @click="actions.startGroup(group.id)"><UiIcon name="play" />Start</UiButton>
        <UiButton v-if="running" @click="actions.stopGroup(group.id)"><UiIcon name="stop" />Stop</UiButton>
      </div>
    </header>
    <dl class="wd-grid">
      <template v-if="group.source"><dt>Source</dt><dd class="wd-mono">{{ group.source }}</dd></template>
      <template v-if="editorSpike"><dt>Editor</dt><dd>{{ status?.open ? `Open in one window, ${folders.length} folders` : `Not open · ${folders.length} folder${folders.length === 1 ? '' : 's'}` }}</dd></template>
      <dt>Running</dt><dd>{{ running }} of {{ runnable.length }} dev servers</dd>
      <template v-if="group.editorFolders?.length"><dt>Editor only</dt><dd>{{ group.editorFolders.map(baseName).join(', ') }}</dd></template>
    </dl>
    <p v-if="status?.open" class="wd-card wd-ls">
      <StatusDot :state="status.languageServers ? 'running' : 'stopped'" />
      <span><template v-if="status.languageServers">Language servers: <b>{{ status.languageServers }} running</b></template><template v-else>No language server is running. They start when you open a file they handle.</template></span>
    </p>
    <section v-if="memory.total" class="wd-card" aria-label="Memory">
      <h3 class="wd-mh">Memory<span class="wd-mono">{{ formatMb(memory.total) }}</span></h3>
      <div class="wd-bar" aria-hidden="true"><span v-for="m in memory.parts" :key="m.tone" :class="`wd-${m.tone}`" :style="{ flexGrow: m.mb }"></span></div>
      <ul class="wd-legend"><li v-for="m in memory.parts" :key="m.tone"><i :class="`wd-${m.tone}`" aria-hidden="true"></i>{{ m.label }} {{ formatMb(m.mb) }}</li></ul>
      <p class="wd-note">The editor window shares its memory with Kova, so it is counted in the status bar.</p>
    </section>
    <p v-if="group.source" class="wd-note">
      Settings from {{ baseName(group.source) }} are used by the editor. Your repos and the file stay unchanged.
      <button type="button" class="wd-link" @click="showApplied = true">What was applied</button>
    </p>
    <AppliedSettingsModal v-if="group.source" v-model="showApplied" :source="group.source" />
  </div>
</template>

<style scoped>
.wd { display: flex; flex-direction: column; gap: var(--space-4); padding: var(--space-4); overflow-y: auto; }
.wd-name { margin: 0; font-size: var(--text-lg); font-weight: 600; overflow-wrap: anywhere; }
.wd-sub { margin: 4px 0 0; color: var(--muted); font-size: var(--text-xs); }
.wd-acts { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-3); }
.wd-grid { margin: 0; display: grid; grid-template-columns: 92px minmax(0, 1fr); gap: 10px var(--space-3); font-size: var(--text-sm); }
.wd-grid dt { color: var(--muted); }
.wd-grid dd { margin: 0; overflow-wrap: anywhere; }
.wd-mono { font: 400 var(--text-xs) var(--font-mono); }
.wd-card { margin: 0; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); font-size: var(--text-sm); }
.wd-ls { display: flex; align-items: baseline; gap: 8px; }
.wd-mh { margin: 0 0 8px; display: flex; justify-content: space-between; align-items: baseline; font-size: var(--text-sm); font-weight: 500; }
.wd-bar { display: flex; height: 6px; gap: 1px; border-radius: 3px; overflow: hidden; }
.wd-bar span { flex: 1 1 0; }
.wd-bar .wd-lsp, .wd-legend .wd-lsp { background: var(--accent); }
.wd-bar .wd-dev, .wd-legend .wd-dev { background: var(--green); }
.wd-legend { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-wrap: wrap; gap: 4px 12px; color: var(--muted); font-size: var(--text-xs); }
.wd-legend i { display: inline-block; width: 8px; height: 8px; margin-right: 6px; border-radius: 2px; }
.wd-note { margin: 0; color: var(--muted); font-size: var(--text-xs); line-height: 1.5; }
.wd-card .wd-note { margin-top: 8px; }
.wd-link { padding: 0; border: 0; border-radius: var(--radius-xs); background: none; color: var(--accent); font: inherit; cursor: pointer; }
.wd-link:hover { text-decoration: underline; }
.wd-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
