<script setup lang="ts">
// Urutan diseret dengan pointer events: drag HTML5 tidak konsisten di WebView2 dan WebKitGTK.
import { computed, nextTick, ref, watch } from 'vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useProjectReorder } from '@/composables/useProjectReorder'
import { groupActionLabel } from '@/utils/groupActionLabel'
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import StatusDot from '@/components/ui/StatusDot.vue'
import FrameworkChip from '@/components/FrameworkChip.vue'
import { useConfig } from '@/composables/useConfig'
import { isActive, useProjectRuntime } from '@/composables/useProjectRuntime'
import { canRun, useProjectActions } from '@/composables/useProjectActions'
import { useToast } from '@/composables/useToast'
import { groupFolders, groupIdOf } from '@/utils/projectGroups'
import { baseName } from '@/utils/paths'
import { wslDistro, wslLinuxPath } from '@/utils/wsl'
import { editorSpike } from '@/editor/api'
import { useEditorEntry } from '@/composables/useEditorEntry'
import { useWorkspaceImport } from '@/composables/useWorkspaceImport'
import type { Project, ProjectGroup } from '@/types/mise'

const props = defineProps<{ selectedId?: string | null; query?: string; detailsOpen?: boolean }>()
const emit = defineEmits<{ select: [id: string]; 'clear-search': [] }>()

const { config, createGroup, renameGroup, deleteGroup, setGroupCollapsed, changeProjects } = useConfig()
const { stateOf, infoOf } = useProjectRuntime()
const actions = useProjectActions()
const entry = useEditorEntry()
const { pickFile } = useWorkspaceImport()
void entry.refresh()

/** W1/S5: grup dibuka sebagai workspace; bila jendelanya sudah ada, tombolnya Show window. */
const foldersOf = (s: Section) => groupFolders(s.group, s.total)
function groupWindowOpen(s: Section): boolean {
  return !!entry.workspaceWindow(foldersOf(s))
}
const toast = useToast()

/** Environment proses yang jalan, bila bukan Default. */
function envOf(id: string): string {
  const i = infoOf(id)
  return i && (i.state === 'running' || i.state === 'starting' || i.state === 'unresponsive') ? (i.envName ?? '') : ''
}

const all = computed<Project[]>(() => config.value.projects)
const groups = computed<ProjectGroup[]>(() => config.value.groups ?? [])
const hasGroups = computed(() => groups.value.length > 0)

const words = computed(() => (props.query ?? '').toLowerCase().split(/\s+/).filter(Boolean))
const searching = computed(() => words.value.length > 0)
function matches(p: Project): boolean {
  const g = groups.value.find((x) => x.id === groupIdOf(p, groups.value))?.name ?? ''
  const hay = `${p.name} ${p.path} ${p.kind ?? ''} ${p.port ?? ''} ${g}`.toLowerCase()
  return words.value.every((w) => hay.includes(w))
}
const matchCount = computed(() => all.value.filter(matches).length)

interface Section {
  /** '' = Ungrouped. */
  key: string
  group: ProjectGroup | null
  projects: Project[]
  total: Project[]
}

// Kelompok kosong tetap tampil (tempat menaruh project). Ungrouped tampil bila
// berisi, bila tidak ada kelompok, atau selama menyeret (supaya bisa dituju).
const sections = computed<Section[]>(() => {
  const gs = groups.value
  const out: Section[] = gs.map((g) => {
    const total = all.value.filter((p) => p.groupId === g.id)
    return { key: g.id, group: g, total, projects: searching.value ? total.filter(matches) : total }
  })
  const total = all.value.filter((p) => groupIdOf(p, gs) === null)
  if (total.length || gs.length === 0 || drag.value) out.push({ key: '', group: null, total, projects: searching.value ? total.filter(matches) : total })
  return searching.value ? out.filter((s) => s.projects.length > 0) : out
})

/** Ungrouped bukan kelompok di config, jadi keadaan lipatnya disimpan di jendela ini. */
const ungroupedClosed = ref(localStorage.getItem('kova-ungrouped-closed') === '1')
function toggleSection(s: Section): void {
  if (s.group) return setGroupCollapsed(s.group.id, !s.group.collapsed)
  ungroupedClosed.value = !ungroupedClosed.value
  localStorage.setItem('kova-ungrouped-closed', ungroupedClosed.value ? '1' : '0')
}
function expanded(s: Section): boolean {
  return searching.value || !(s.group ? s.group.collapsed : hasGroups.value && ungroupedClosed.value)
}
function targets(s: Section, action: 'Start' | 'Stop'): Project[] {
  return s.total.filter((p) => {
    const active = isActive(stateOf(p.id))
    return action === 'Stop' ? active : canRun(p) && !active
  })
}
function actionLabel(s: Section, action: 'Start' | 'Stop'): string {
  return groupActionLabel(action, targets(s, action), searching.value ? s.projects : null)
}
// Sama dengan tray: yang sedang start belum dihitung "running".
function upIn(s: Section): number {
  return s.total.filter((p) => ['running', 'unresponsive'].includes(stateOf(p.id))).length
}
function metaOf(s: Section): string {
  if (s.group?.source) return `Workspace · ${baseName(s.group.source)} · ${foldersOf(s).length} folders`
  if (!s.total.length) return 'empty'
  const r = upIn(s)
  return `${s.total.length}${s.group || r ? ` · ${r} running` : ''}`
}
function canStartAll(s: Section): boolean {
  return targets(s, 'Start').length > 0
}

function groupMenu(s: Section): MenuItem[] {
  return [
    { id: 'rename', label: 'Rename', icon: 'edit' },
    { id: 'stop', label: actionLabel(s, 'Stop'), icon: 'stop', disabled: targets(s, 'Stop').length === 0 },
    ...(s.group?.source ? [{ id: 'unlink', label: `Stop using ${baseName(s.group.source)}`, icon: 'close', hint: 'the file stays' } as MenuItem] : []),
    { id: 'delete', label: 'Delete group', icon: 'trash', separator: true, danger: true, hint: s.total.length ? 'projects move to Ungrouped' : undefined },
  ]
}
async function onGroupMenu(s: Section, id: string): Promise<void> {
  const g = s.group
  if (!g) return
  if (id === 'rename') startRename(g)
  else if (id === 'stop') actions.stopGroup(g.id)
  else if (id === 'unlink') await changeProjects((projects, all) => ({ projects, groups: all.map((x) => (x.id === g.id ? { ...x, source: null } : x)) }))
  else if (id === 'delete') {
    await deleteGroup(g.id)
    toast.show(s.total.length ? `Deleted ${g.name}. Its projects are in Ungrouped.` : `Deleted ${g.name}.`)
  }
}

// Nama kelompok (baru atau diubah)
const nameInput = ref<HTMLInputElement[] | HTMLInputElement | null>(null)
const nameDraft = ref('')
function focusName(): void {
  void nextTick(() => {
    const el = Array.isArray(nameInput.value) ? nameInput.value[0] : nameInput.value
    el?.focus()
    el?.select()
  })
}
/** Dipanggil layar Projects (tombol New group, palet perintah). */
function startNewGroup(projectId: string | null = null): void {
  actions.renamingGroupId.value = null
  actions.draftGroup.value = { projectId }
}
function startRename(g: ProjectGroup): void {
  actions.draftGroup.value = null
  nameDraft.value = g.name
  actions.renamingGroupId.value = g.id
  focusName()
}
// Draft bisa juga dibuka dari menu ⋯ panel detail atau palet perintah.
const draftOpen = computed(() => actions.draftGroup.value !== null)
watch(
  () => actions.draftGroup.value,
  (d) => {
    if (!d) return
    nameDraft.value = ''
    focusName()
  },
  { immediate: true },
)
let saving = false
async function commitName(): Promise<void> {
  if (saving) return
  const name = nameDraft.value.trim()
  const draft = actions.draftGroup.value
  const renaming = actions.renamingGroupId.value
  if (draft) {
    actions.draftGroup.value = null
    if (!name) return
    saving = true
    try {
      const g = await createGroup(name, draft.projectId ?? undefined)
      if (draft.projectId) {
        const p = all.value.find((x) => x.id === draft.projectId)
        if (p) toast.show(`Moved ${p.name} to ${g.name}`)
      }
    } finally {
      saving = false
    }
  } else if (renaming) {
    actions.renamingGroupId.value = null
    if (name) await renameGroup(renaming, name)
  }
}
function cancelName(): void {
  actions.draftGroup.value = null
  actions.renamingGroupId.value = null
}

const { drag, onGripDown, onGripUp, onGripMove, endDrag, dropBefore, onGripKey } = useProjectReorder(all, actions)

/** Panah atas/bawah memindah fokus antar kartu; Enter membuka detail. */
function focusCard(e: KeyboardEvent, delta: number): void {
  const cards = Array.from(document.querySelectorAll<HTMLElement>('.pl-card'))
  cards[cards.indexOf(e.currentTarget as HTMLElement) + delta]?.focus()
}

async function howDetection(): Promise<void> {
  const url = 'https://github.com/devhardiyanto/servel#projects'
  try {
    await openUrl(url)
  } catch {
    window.open(url, '_blank', 'noopener')
  }
}

defineExpose({ startNewGroup })
</script>

<template>
  <EmptyState v-if="all.length === 0 && !hasGroups && !draftOpen" title="No projects yet" icon="folder">
    Add a project folder. Kova detects Laravel, Django, Nuxt, Vite, React, Next, Hono, Express, Go and more, then runs it on a fixed localhost port.
    <template #actions>
      <UiButton variant="primary" size="md" @click="actions.adding.value = true">Add project</UiButton>
      <UiButton size="md" @click="actions.creating.value = true">New project</UiButton>
      <UiButton v-if="editorSpike" size="md" title="Open any folder in Kova Editor; it is not added to Projects" @click="entry.openFolder()">Open folder…</UiButton>
      <UiButton v-if="editorSpike" size="md" @click="pickFile()">Import .code-workspace…</UiButton>
      <UiButton variant="quiet" size="md" @click="howDetection">How detection works</UiButton>
    </template>
  </EmptyState>

  <EmptyState v-else-if="searching && matchCount === 0" title="No project matches" icon="search">
    Nothing matches "{{ query }}".
    <template #actions>
      <UiButton size="md" @click="emit('clear-search')">Clear search</UiButton>
    </template>
  </EmptyState>

  <div v-else ref="wrap" class="pl-wrap" :class="{ 'pl-wrap--drag': drag?.active }">
    <section
      v-for="s in sections"
      :key="s.key || '~ungrouped'"
      class="pl-sec"
      :class="{ 'pl-sec--last': !s.group }"
      :data-sec="s.key"
      :aria-label="hasGroups ? (s.group?.name ?? 'Ungrouped') : undefined"
    >
      <header v-if="hasGroups" class="pl-gh" :class="{ 'pl-gh--ws': !!s.group?.source }">
        <button
          type="button"
          class="pl-caret"
          :aria-expanded="expanded(s)"
          :aria-controls="`pl-g-${s.key}`"
          :aria-label="`${expanded(s) ? 'Collapse' : 'Expand'} ${s.group?.name ?? 'Ungrouped'}`"
          :disabled="searching"
          @click="toggleSection(s)"
        >
          <svg viewBox="0 0 16 16" aria-hidden="true" :class="{ 'pl-caret--open': expanded(s) }"><path d="M6 4l4 4-4 4" /></svg>
        </button>
        <input
          v-if="s.group && actions.renamingGroupId.value === s.group.id"
          ref="nameInput"
          v-model="nameDraft"
          class="pl-gname-in"
          :aria-label="`Rename ${s.group.name}`"
          maxlength="60"
          @keydown.enter.prevent="commitName"
          @keydown.esc.prevent.stop="cancelName"
          @blur="commitName"
        />
        <div v-else class="pl-ghead">
        <h2 class="pl-gname">
          <button
            v-if="s.group" type="button" class="pl-gsel" :class="{ on: detailsOpen && selectedId === `group:${s.group.id}` }"
            :aria-pressed="detailsOpen && selectedId === `group:${s.group.id}` ? 'true' : 'false'" :title="`Show ${s.group.name} details`" @click="emit('select', `group:${s.group.id}`)"
          >{{ s.group.name }}</button>
          <template v-else>Ungrouped</template>
        </h2>
        <span class="pl-gmeta" :title="s.group?.source ?? undefined">{{ metaOf(s) }}</span>
        </div>
        <span class="pl-sp"></span>
        <UiButton v-if="s.group && canStartAll(s)" variant="quiet" :aria-label="`${actionLabel(s, 'Start')} in ${s.group.name}`" @click="actions.startGroup(s.group.id)"><UiIcon name="play" />{{ actionLabel(s, 'Start') }}</UiButton>
        <UiButton
          v-if="editorSpike && s.group && foldersOf(s).length"
          variant="quiet"
          :aria-label="`${groupWindowOpen(s) ? 'Show the Kova Editor window for' : 'Open in Kova Editor as a workspace:'} ${s.group.name}`"
          :title="groupWindowOpen(s) ? 'The workspace is already open; bring its window to the front' : `Open the ${foldersOf(s).length} folders in one Kova Editor window`"
          @click="entry.openGroup(s.group, foldersOf(s))"
        >{{ groupWindowOpen(s) ? 'Show window' : 'Open' }}</UiButton>
        <UiMenu v-if="s.group" :items="groupMenu(s)" :label="`Actions for group ${s.group.name}`" @select="onGroupMenu(s, $event)" />
      </header>

      <ul v-if="expanded(s)" :id="`pl-g-${s.key}`" class="pl" :aria-label="hasGroups ? `Projects in ${s.group?.name ?? 'Ungrouped'}` : 'Projects'">
        <li v-for="f in searching ? [] : s.group?.editorFolders ?? []" :key="f" class="pl-extra">
          <UiIcon name="folder" />
          <span class="pl-main"><span class="pl-name">{{ baseName(f) }}</span><span class="pl-path" :title="f">{{ f }}</span></span>
          <span class="pl-state">Editor only</span>
        </li>
        <template v-for="p in s.projects" :key="p.id">
          <li v-if="dropBefore(s.key, p.id)" class="pl-drop" aria-hidden="true"></li>
          <li
            class="pl-li"
            :data-id="p.id"
            :class="{ 'pl-li--drag': drag?.active && drag.id === p.id }"
            :style="drag?.active && drag.id === p.id ? { transform: `translateY(${drag.dy}px)` } : undefined"
          >
            <button
              type="button"
              class="pl-grip"
              :data-grip="p.id"
              :aria-label="`Reorder ${p.name}. Alt+Up or Alt+Down to move`"
              @pointerdown="onGripDown($event, p)"
              @pointermove="onGripMove"
              @pointerup="onGripUp"
              @pointercancel="endDrag"
              @keydown="onGripKey($event, p)"
            >
              <svg viewBox="0 0 16 28" aria-hidden="true"><circle cx="5.5" cy="9" r="1.3" /><circle cx="10.5" cy="9" r="1.3" /><circle cx="5.5" cy="14" r="1.3" /><circle cx="10.5" cy="14" r="1.3" /><circle cx="5.5" cy="19" r="1.3" /><circle cx="10.5" cy="19" r="1.3" /></svg>
            </button>
            <button
              type="button"
              class="pl-card"
              :class="{ 'pl-card--sel': selectedId === p.id && detailsOpen }"
              :aria-pressed="selectedId === p.id && detailsOpen ? 'true' : 'false'"
              @keydown.down.exact.prevent="focusCard($event, 1)"
              @keydown.up.exact.prevent="focusCard($event, -1)"
              @click="emit('select', p.id)"
            >
              <StatusDot class="pl-dot" :state="actions.dotOf(p)" />
              <span class="pl-main">
                <span class="pl-name" :title="p.name">{{ p.name }}</span>
                <span v-if="p.wsl && wslDistro(p.path)" class="pl-path" :title="p.path"><span class="pl-wsl">WSL · {{ wslDistro(p.path) }}</span>{{ wslLinuxPath(p.path) }}</span>
                <span v-else class="pl-path" :title="p.path || undefined">{{ p.path || 'Folder not chosen yet' }}</span>
              </span>
              <FrameworkChip v-if="p.kind" :kind="p.kind" />
              <span v-else></span>
              <span class="pl-port">{{ (p.port ?? 0) > 0 ? `:${p.port}` : '' }}<template v-if="envOf(p.id)"> · {{ envOf(p.id) }}</template></span>
              <span class="pl-state" :class="`pl-state--${actions.dotOf(p)}`">{{ actions.stateLabel(p) }}</span>
            </button>
          </li>
        </template>
        <li v-if="dropBefore(s.key, null)" class="pl-drop" aria-hidden="true"></li>
        <li v-if="!s.total.length && s.group && !s.group.editorFolders?.length" class="pl-hint">Drag projects here, or use ⋯ → Move to group.</li>
      </ul>
    </section>

    <section v-if="draftOpen" class="pl-sec" aria-label="New group">
      <header class="pl-gh">
        <span class="pl-caret pl-caret--none" aria-hidden="true"></span>
        <input
          ref="nameInput"
          v-model="nameDraft"
          class="pl-gname-in"
          aria-label="New group name"
          placeholder="Group name"
          maxlength="60"
          @keydown.enter.prevent="commitName"
          @keydown.esc.prevent.stop="cancelName"
          @blur="commitName"
        />
        <span class="pl-gmeta">Enter to save · Esc to cancel</span>
      </header>
      <ul class="pl"><li class="pl-hint">Drag projects here, or use ⋯ → Move to group.</li></ul>
    </section>
  </div>
</template>

<style scoped src="./ProjectsPanel.css"></style>
