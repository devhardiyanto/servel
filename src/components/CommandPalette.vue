<script setup lang="ts">
// Palet perintah (Ctrl K). Dibangun dari state yang sama dengan layar lain.
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useConfig } from '@/composables/useConfig'
import { useServices } from '@/composables/useServices'
import { isActive, useProjectRuntime } from '@/composables/useProjectRuntime'
import { canRun, useProjectActions } from '@/composables/useProjectActions'
import { PROJECTS_PANEL, usePanelWidth } from '@/composables/usePanelWidth'
import UiIcon, { type IconName } from '@/components/ui/UiIcon.vue'
import FrameworkLogo from '@/components/ui/FrameworkLogo.vue'
import ServiceLogo from '@/components/ui/ServiceLogo.vue'
import { filterCommands, projectCommandMeta, type PaletteCommand } from '@/utils/palette'
import { dbOpenWindow } from '@/database/api'
import { groupIdOf, orderedProjects } from '@/utils/projectGroups'
import type { ViewName } from '@/types/navigation'
import { useArtisan } from '@/composables/useArtisan'
import { matchCommand } from '@/utils/artisan'
import type { Project } from '@/types/mise'

const props = defineProps<{ view?: ViewName | null }>()
const emit = defineEmits<{ go: [view: ViewName] }>()

const open = ref(false)
const query = ref('')
const active = ref(0)
const error = ref('')
const inputEl = ref<HTMLInputElement | null>(null)
const listEl = ref<HTMLElement | null>(null)
let lastFocus: HTMLElement | null = null

const { config } = useConfig()
const { definitions, uiState, selectedCount, runningCount, toggle, start, stop, stopAll } = useServices()
const projectRt = useProjectRuntime()
const actions = useProjectActions()
const panel = usePanelWidth('projects', PROJECTS_PANEL)

const VIEWS: { id: ViewName; label: string }[] = [
  { id: 'projects', label: 'Projects' },
  { id: 'services', label: 'Services' },
  { id: 'runtimes', label: 'Runtimes' },
  { id: 'logs', label: 'Logs' },
  { id: 'settings', label: 'Settings' },
]

const commands = computed<PaletteCommand[]>(() => {
  const list: PaletteCommand[] = []

  const groups = config.value.groups ?? []
  for (const p of orderedProjects(config.value.projects, groups)) {
    if (!p.command || !p.path) continue
    const running = isActive(projectRt.stateOf(p.id))
    const { group, keywords: kw } = projectCommandMeta(p, groups)
    const kind = p.kind
    if (running) {
      if (p.port) {
        list.push({ id: `p-open-${p.id}`, label: `Open ${p.name}`, group: `localhost:${p.port}`, keywords: `${kw} browser`, kind, run: () => actions.open(p) })
      }
      list.push({ id: `p-restart-${p.id}`, label: `Restart ${p.name}`, group, keywords: kw, kind, run: () => projectRt.restart(p) })
      list.push({ id: `p-stop-${p.id}`, label: `Stop ${p.name}`, group, keywords: kw, kind, run: () => projectRt.stop(p.id) })
    } else {
      list.push({ id: `p-start-${p.id}`, label: `Start ${p.name}`, group, keywords: `${kw} run`, kind, run: () => projectRt.start(p) })
      if (p.port && canRun(p)) {
        // Start on open: nyalakan dulu, browser dibuka setelah port menjawab.
        list.push({ id: `p-open-${p.id}`, label: `Open ${p.name}`, group: `starts first · localhost:${p.port}`, keywords: `${kw} browser`, kind, run: () => actions.open(p) })
      }
    }
  }

  for (const g of groups) {
    const inGroup = config.value.projects.filter((p) => groupIdOf(p, groups) === g.id)
    if (inGroup.some((p) => canRun(p) && !isActive(projectRt.stateOf(p.id)))) {
      list.push({ id: `g-start-${g.id}`, label: `Start group ${g.name}`, group: 'Group', first: true, keywords: 'all projects run', run: () => actions.startGroup(g.id) })
    }
    if (inGroup.some((p) => isActive(projectRt.stateOf(p.id)))) {
      list.push({ id: `g-stop-${g.id}`, label: `Stop group ${g.name}`, group: 'Group', first: true, keywords: 'all projects', run: () => actions.stopGroup(g.id) })
    }
  }
  list.push({
    id: 'p-add',
    label: 'Add project…',
    group: 'Projects',
    keywords: 'new folder import create',
    run: () => {
      actions.adding.value = true
      emit('go', 'projects')
    },
  })
  list.push({
    id: 'g-new',
    label: 'New group',
    group: 'Projects',
    keywords: 'create group folder organize',
    run: () => {
      actions.renamingGroupId.value = null
      actions.draftGroup.value = { projectId: null }
      emit('go', 'projects')
    },
  })
  if (props.view === 'projects' && config.value.projects.length) {
    const hidden = panel.collapsed.value
    list.push({
      id: 'p-details',
      label: hidden ? 'Show project details' : 'Hide project details',
      group: 'Projects',
      keywords: 'panel detail close open toggle',
      run: () => { panel.collapsed.value = !hidden },
    })
  }

  if (selectedCount.value > 0) {
    list.push({ id: 's-start', label: 'Start selected services', group: 'Services', keywords: 'up all', run: async () => { await start() } })
  }
  if (runningCount.value > 0) {
    list.push({ id: 's-stop-all', label: 'Stop all services', group: 'Services', keywords: 'down', run: () => stopAll() })
  }
  for (const def of definitions.value) {
    const st = uiState.value[def.id]
    if (!st) continue
    const up = st.status === 'running' || st.status === 'starting'
    if (st.status === 'stopping') continue
    list.push({
      id: `s-${def.id}`,
      label: up ? `Stop ${def.name}` : `Start ${def.name}`,
      group: 'Service',
      service: def.id,
      keywords: `${def.id} ${up ? 'down off' : 'up on'}`,
      // Sama dengan switch di layar Services: start ikut memilih service,
      // stop ikut melepas pilihannya.
      run: () => {
        if (up) return st.selected ? toggle(def.id) : stop([def.id]).then(() => {})
        if (st.selected) return start([def.id]).then(() => {})
        return toggle(def.id)
      },
    })
  }

  list.push({ id: 'db-open', label: 'Open Kova Database', group: 'Database', keywords: 'sql mysql postgres sqlite tables connections', run: async () => { await dbOpenWindow() } })
  for (const p of config.value.projects) {
    if (!p.path) continue
    list.push({ id: `db-${p.id}`, label: `Open ${p.name} database`, group: 'Database', keywords: 'sql tables env kova database', kind: p.kind, run: async () => { await dbOpenWindow(`project:${p.id}`) } })
  }
  list.push({ id: 'artisan', label: 'Artisan…', group: 'Laravel', keywords: 'php artisan make migrate command', run: () => { query.value = 'artisan '; throw new Error('__keep_open') } })
  for (const v of VIEWS) {
    list.push({ id: `go-${v.id}`, label: `Go to ${v.label}`, group: 'Navigate', keywords: 'open show view', run: () => emit('go', v.id) })
  }
  return list
})

// ND1: `artisan …` menampilkan perintah Artisan project terpilih
const art = useArtisan()
const artisanMode = computed(() => /^artisan(\s|$)/i.test(query.value.trimStart()))
const artisanQuery = computed(() => query.value.trimStart().replace(/^artisan\s*/i, ''))
/** Project untuk Artisan: yang dipilih di Projects bila Laravel, lalu Laravel yang berjalan, lalu Laravel pertama. */
const artisanProject = computed<Project | null>(() => {
  const laravel = config.value.projects.filter((p) => !!p.path && /laravel/i.test(p.kind ?? ''))
  const sel = laravel.find((p) => p.id === actions.selectedProjectId.value)
  return sel ?? laravel.find((p) => isActive(projectRt.stateOf(p.id))) ?? laravel[0] ?? null
})
watch(artisanMode, (on) => {
  if (on && artisanProject.value) void art.load(artisanProject.value)
})
/** Ctrl Enter: jalankan perintah Artisan tanpa opsi. */
const runNow = ref(false)
const artisanResults = computed<PaletteCommand[]>(() => {
  const p = artisanProject.value
  if (!p) return []
  const list = art.lists.value[p.id] ?? []
  const q = artisanQuery.value
  const recent = q ? [] : art.recent(p.id).map((r) => list.find((c) => c.name === r.name)).filter((c): c is NonNullable<typeof c> => !!c)
  const rest = list.filter((c) => matchCommand(c, q) && !recent.includes(c))
  return [...recent, ...rest].slice(0, 60).map((c, i) => ({
    id: `artisan-${c.name}`,
    label: c.name,
    group: i < recent.length ? `Recent · ${c.description}` : c.description || 'Artisan',
    keywords: '',
    run: () => {
      art.target.value = { project: p, cmd: c, runNow: runNow.value && !c.arguments.some((a) => a.required) }
    },
  }))
})

function iconOf(cmd: PaletteCommand): IconName {
  const verb = cmd.label.split(' ')[0]
  if (cmd.id.startsWith('db-')) return 'database'
  if (artisanMode.value || cmd.id === 'artisan') return 'terminal'
  const by: Record<string, IconName> = { Start: 'play', Stop: 'stop', Restart: 'restart', Open: 'external', Add: 'plus', New: 'folder-plus' }
  return by[verb] ?? 'chevron'
}
/** Kata yang dicari ditebalkan di label. */
function parts(label: string): { t: string; m: boolean }[] {
  const words = (artisanMode.value ? artisanQuery.value : query.value).split(/\s+/).filter(Boolean).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
  if (!words.length) return [{ t: label, m: false }]
  return label.split(new RegExp(`(${words.join('|')})`, 'ig')).map((t, i) => ({ t, m: i % 2 === 1 })).filter((x) => x.t)
}

const results = computed(() => (artisanMode.value ? artisanResults.value : filterCommands(commands.value, query.value)))

watch(query, () => { active.value = 0 })
watch(results, (r) => { if (active.value >= r.length) active.value = Math.max(0, r.length - 1) })

function show(): void {
  lastFocus = document.activeElement as HTMLElement | null
  query.value = ''
  active.value = 0
  error.value = ''
  open.value = true
  void nextTick(() => inputEl.value?.focus())
}

function hide(): void {
  open.value = false
  lastFocus?.focus?.()
}

async function run(cmd: PaletteCommand | undefined): Promise<void> {
  if (!cmd) return
  try {
    await cmd.run()
    hide()
  } catch (err) {
    // "Artisan…" hanya mengganti isi kotak; palet tetap terbuka.
    if (String(err).includes('__keep_open')) return
    error.value = String(err)
  }
}

function move(delta: number): void {
  const n = results.value.length
  if (n === 0) return
  active.value = (active.value + delta + n) % n
  void nextTick(() => listEl.value?.querySelector('.cp-item--on')?.scrollIntoView({ block: 'nearest' }))
}

function onGlobalKey(e: KeyboardEvent): void {
  if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    if (open.value) hide()
    else show()
  }
}

function onKey(e: KeyboardEvent): void {
  if (e.key === 'ArrowDown') { e.preventDefault(); move(1) }
  else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1) }
  else if (e.key === 'Enter') { e.preventDefault(); runNow.value = e.ctrlKey || e.metaKey; void run(results.value[active.value]) }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); hide() }
  else if (e.key === 'Tab') { e.preventDefault() }
}

onMounted(() => document.addEventListener('keydown', onGlobalKey))
onUnmounted(() => document.removeEventListener('keydown', onGlobalKey))

defineExpose({ show })
</script>

<template>
  <div v-if="open" class="cp-overlay" @mousedown.self="hide">
    <div class="cp" role="dialog" aria-modal="true" aria-label="Command palette" @keydown="onKey">
      <div class="cp-search"><UiIcon name="search" :size="16" /><input
        ref="inputEl"
        v-model="query"
        class="cp-input"
        type="text"
        placeholder="Type a command, project or service"
        spellcheck="false"
        autocomplete="off"
        role="combobox"
        aria-expanded="true"
        aria-controls="cp-list"
        :aria-activedescendant="results.length ? `cp-opt-${active}` : undefined"
      /><span v-if="artisanMode && artisanProject" class="cp-proj">{{ artisanProject.name }}</span></div>
      <ul id="cp-list" ref="listEl" class="cp-list" role="listbox" aria-label="Commands">
        <li
          v-for="(cmd, i) in results"
          :id="`cp-opt-${i}`"
          :key="cmd.id"
          class="cp-item"
          :class="{ 'cp-item--on': i === active, 'cp-item--art': artisanMode }"
          role="option"
          :aria-selected="i === active"
          @mousemove="active = i"
          @click="run(cmd)"
        >
          <span class="cp-label"><UiIcon class="cp-act" :name="iconOf(cmd)" /><FrameworkLogo v-if="cmd.kind" class="cp-logo" :kind="cmd.kind" :size="13" /><ServiceLogo v-else-if="cmd.service" class="cp-logo" :id="cmd.service" :size="13" /><template v-for="(x, k) in parts(cmd.label)" :key="k"><b v-if="x.m">{{ x.t }}</b><template v-else>{{ x.t }}</template></template></span>
          <span class="cp-group">{{ cmd.group }}</span>
        </li>
        <template v-if="artisanMode && results.length === 0">
          <li v-if="!artisanProject" class="cp-empty">No Laravel project in Kova. Add one to run Artisan commands here.</li>
          <li v-else-if="art.loading.value === artisanProject.id" class="cp-empty" role="status">
            Running php artisan list --format=json in {{ artisanProject.name }}. First time per project only; Kova reuses the list until composer.lock changes.
          </li>
          <li v-else-if="art.errors.value[artisanProject.id]" class="cp-empty cp-empty--err">
            {{ artisanProject.name }} didn't boot, so Artisan has no commands: {{ art.errors.value[artisanProject.id].replace(/^boot: /, '') }}. Check Logs › Laravel log.
          </li>
          <li v-else class="cp-empty">No Artisan command matches "{{ artisanQuery }}" in {{ artisanProject.name }}.</li>
        </template>
        <li v-else-if="results.length === 0" class="cp-empty">No command matches "{{ query }}".</li>
      </ul>
      <p v-if="error" class="cp-error" role="alert">{{ error }}</p>
      <p v-if="artisanMode && artisanProject" class="cp-ctx">Artisan in {{ artisanProject.name }} · from php artisan list, cached until composer.lock changes</p>
      <div class="cp-foot">
        <span><kbd>↑</kbd><kbd>↓</kbd> move</span>
        <span><kbd>Enter</kbd> {{ artisanMode ? 'open form' : 'run' }}</span>
        <span v-if="artisanMode"><kbd>Ctrl</kbd><kbd>Enter</kbd> run without options</span>
        <span><kbd>Esc</kbd> close</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.cp-overlay {
  position: fixed;
  inset: 0;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 12vh;
  background: rgba(0, 0, 0, 0.45);
  z-index: 60;
}
.cp {
  width: min(560px, calc(100vw - 32px));
  display: flex;
  flex-direction: column;
  background: var(--surface);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-md);
  overflow: hidden;
}
.cp-proj { flex: none; padding: 2px 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); font-size: var(--text-xs); color: var(--text); }
.cp-item--art .cp-label { flex: none; max-width: 50%; font-family: var(--font-mono); }
.cp-item--art .cp-group { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-sans); color: var(--muted); }
.cp-search { display: flex; align-items: center; gap: var(--space-3); padding: 0 var(--space-4); border-bottom: 1px solid var(--border); color: var(--muted); }
.cp-act { margin-right: 10px; vertical-align: -2px; color: var(--muted); }
.cp-label b { font-weight: 600; color: var(--text); }
.cp-input {
  flex: 1;
  min-width: 0;
  padding: var(--space-4) 0;
  background: transparent;
  border: 0;
  color: var(--text);
  font-family: var(--font-sans);
  font-size: var(--text-md);
  outline: none;
}
.cp-input::placeholder { color: var(--faint); }
.cp-list {
  list-style: none;
  margin: 0;
  padding: var(--space-2);
  max-height: 46vh;
  overflow-y: auto;
}
.cp-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  font-size: var(--text-sm);
  color: var(--muted);
  cursor: pointer;
}
.cp-item--on { background: var(--surface2); color: var(--text); }
.cp-label { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cp-logo { margin-right: 8px; vertical-align: -2px; }
.cp-group { flex-shrink: 0; font-family: var(--font-mono); font-size: var(--text-xs); color: var(--faint); }
.cp-empty { padding: var(--space-4) var(--space-3); font-size: var(--text-sm); color: var(--faint); }
.cp-error { margin: 0; padding: var(--space-2) var(--space-4); font-size: var(--text-xs); color: var(--red); }
.cp-foot {
  display: flex;
  gap: var(--space-4);
  padding: var(--space-2) var(--space-4);
  border-top: 1px solid var(--border);
  font-size: var(--text-xs);
  color: var(--faint);
}
.cp-foot kbd {
  display: inline-block;
  margin-right: 4px;
  padding: 0 5px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-xs);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--muted);
}
.cp-empty--err { color: var(--red); }
.cp-ctx { margin: 0; padding: var(--space-1) var(--space-4); font-size: var(--text-xs); color: var(--faint); border-top: 1px solid var(--border); }
</style>
