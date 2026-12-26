<script setup lang="ts">
import UiTabs from '@/components/ui/UiTabs.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import LaravelLogPanel from '@/components/LaravelLogPanel.vue'
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue'
import { useLogCopy } from '@/composables/useLogCopy'
import { sourceColor } from '@/utils/logColors'
import { useSourceLabel } from '@/composables/useSourceLabel'
import StatusDot from '@/components/ui/StatusDot.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import LogPathLink from '@/editor/LogPathLink.vue'
import { tabPanelAttrs } from '@/utils/tabs'

import { useLogFilters } from '@/composables/useLogFilters'

const {
  lines, activeTab, sourceTabs, laravelProjects, laravelName, laravelProject, onLaravel,
  projectFilter, projectActions, focusedProject, focusedInfo, focusedState, projectChips,
  scopedProject, partFilter, partChips, problemsOnly, textFilter, filterWords, filteredLines,
  tabLines, clearTarget, wasCleared, clearView, copyView, segments, errorCount, exportLogs, autoScroll,
} = useLogFilters()
const sourceLabel = useSourceLabel()
const logAreaRef = ref<HTMLElement | null>(null)

const filterEl = ref<InstanceType<typeof UiInput> | null>(null)
// Hanya baris terbaru yang dirender (buffer bisa sampai 4000 baris);
// "Show older lines" menambah jatah. Jatah kembali ke awal saat tab atau
// filter berubah.
const RENDER_STEP = 1000
const renderLimit = ref(RENDER_STEP)
watch([activeTab, projectFilter, problemsOnly, textFilter], () => (renderLimit.value = RENDER_STEP))
const hiddenCount = computed(() => Math.max(0, filteredLines.value.length - renderLimit.value))
const visibleLines = computed(() => (hiddenCount.value ? filteredLines.value.slice(hiddenCount.value) : filteredLines.value))

function showOlder(): void {
  const area = logAreaRef.value
  const before = area ? area.scrollHeight - area.scrollTop : 0
  renderLimit.value += RENDER_STEP
  // Pertahankan posisi baca: baris yang tadi terlihat tetap di tempatnya.
  void nextTick(() => {
    if (area) area.scrollTop = area.scrollHeight - before
  })
}

// Ctrl F memfokuskan filter (cari bawaan webview dimatikan di webviewGuards).
function handleFindKey(e: KeyboardEvent): void {
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
    e.preventDefault()
    filterEl.value?.focus()
    filterEl.value?.select()
  }
}

let areaObserver: ResizeObserver | null = null

/** Scroll ke atas mematikan Follow; kembali ke dasar menyalakannya lagi. */
let programmaticScroll = false
function onAreaScroll(): void {
  const el = logAreaRef.value
  if (!el || programmaticScroll) return
  const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 24
  if (autoScroll.value !== atBottom) autoScroll.value = atBottom
}

function scrollToBottom(): void {
  if (logAreaRef.value) {
    programmaticScroll = true
    logAreaRef.value.scrollTop = logAreaRef.value.scrollHeight
    requestAnimationFrame(() => (programmaticScroll = false))
  }
}

const { handleKeydown, handleCopy, focusContainer } = useLogCopy(logAreaRef, filteredLines)

onMounted(async () => {
  document.addEventListener('keydown', handleFindKey)
  document.addEventListener('keydown', handleKeydown)
  logAreaRef.value?.addEventListener('copy', handleCopy)
  await nextTick()
  scrollToBottom()
  // Area log mengecil saat banner update muncul atau jendela diperkecil:
  // tetap tampilkan baris terbaru bila auto-scroll aktif.
  if (logAreaRef.value) {
    areaObserver = new ResizeObserver(() => {
      if (autoScroll.value) scrollToBottom()
    })
    areaObserver.observe(logAreaRef.value)
  }
})

onUnmounted(() => {
  areaObserver?.disconnect()
  document.removeEventListener('keydown', handleFindKey)
  document.removeEventListener('keydown', handleKeydown)
  logAreaRef.value?.removeEventListener('copy', handleCopy)
})

watch(
  () => [lines.value.length, activeTab.value, projectFilter.value, problemsOnly.value, textFilter.value],
  async () => {
    if (autoScroll.value) {
      await nextTick()
      scrollToBottom()
    }
  },
)

</script>

<template>
  <div class="view view-logs-viewer">
    <header class="lv-header">
      <div class="lv-header__left">
        <h1 class="lv-title">Logs</h1>
      </div>
      <UiTabs
        class="lv-tabs"
        label="Log source"
        id-base="lv"
        :model-value="activeTab"
        :tabs="sourceTabs.map((t) => ({ value: t.value, label: t.label }))"
        @update:model-value="activeTab = $event"
      />
      <div v-if="activeTab === 'projects' && projectChips.length > 1" class="lv-chips">
        <button
          class="lv-chip"
          :class="{ 'lv-chip--active': projectFilter === '' }"
          :aria-pressed="projectFilter === ''"
          @click="projectFilter = ''"
        >
          All projects
        </button>
        <button
          v-for="c in projectChips"
          :key="c.name"
          class="lv-chip"
          :class="{ 'lv-chip--active': projectFilter === c.name }"
          :aria-pressed="projectFilter === c.name"
          @click="projectFilter = c.name"
        >
          <StatusDot :state="c.state" />{{ c.name }}<span v-if="c.errors > 0" class="lv-chip__err">{{ c.errors }}</span>
        </button>
      </div>

      <!-- Laravel log: satu project Laravel dipilih lewat chip. -->
      <div v-if="onLaravel && laravelProjects.length > 1" class="lv-chips" role="group" aria-label="Laravel projects">
        <button
          v-for="p in laravelProjects"
          :key="p.id"
          class="lv-chip"
          :class="{ 'lv-chip--active': laravelProject?.id === p.id }"
          :aria-pressed="laravelProject?.id === p.id"
          @click="laravelName = p.name"
        >
          <StatusDot :state="projectActions.dotOf(p)" />{{ p.name }}
        </button>
      </div>
      <div class="lv-header__right">
        <template v-if="!onLaravel">
        <div class="lv-search">
        <UiIcon name="search" class="lv-search__i" />
        <UiInput
          ref="filterEl"
          v-model="textFilter"
          type="search"
          width="260px"
          placeholder="Filter lines"
          aria-label="Filter log lines by text"
          @keydown.esc="textFilter = ''"
        />
        </div>
        <!-- Level sebagai pilihan, bukan tombol tekan. -->
        <UiSegmented
          label="Log level"
          :model-value="problemsOnly ? 'problems' : 'all'"
          :options="[{ value: 'all', label: 'All' }, { value: 'problems', label: 'Errors & warnings' }]"
          @update:model-value="problemsOnly = $event === 'problems'"
        />
        <span class="lv-sp"></span>
        <UiButton v-if="focusedProject" @click="projectActions.openProject(focusedProject)">Open project</UiButton>
        <label class="lv-follow" title="Keep the newest line in view. Scrolling up turns it off.">
          <UiToggle size="sm" label="Follow" :on="autoScroll" @click="autoScroll = !autoScroll; autoScroll && scrollToBottom()" />
          <span aria-hidden="true">Follow</span>
        </label>
        <UiButton :disabled="filteredLines.length === 0" @click="copyView">Copy</UiButton>
        <UiButton variant="quiet" :disabled="tabLines.length === 0" @click="clearView">
          {{ clearTarget.label === 'all' ? 'Clear all' : `Clear ${clearTarget.label}` }}
        </UiButton>
        </template>
        <UiButton v-else-if="laravelProject" @click="projectActions.openProject(laravelProject)">Open project</UiButton>
      </div>
    </header>

    <div v-if="onLaravel && laravelProject" class="lv-laravel" v-bind="tabPanelAttrs('lv', activeTab)">
      <LaravelLogPanel :key="laravelProject.id" :project="laravelProject" />
    </div>

    <!-- Proses di dalam satu project (prefiks concurrently). -->
    <div v-if="partChips.length > 0" class="lv-chips lv-chips--parts" role="group" :aria-label="`Processes in ${scopedProject}`">
      <button
        class="lv-chip"
        :class="{ 'lv-chip--active': partFilter === '' }"
        :aria-pressed="partFilter === ''"
        @click="partFilter = ''"
      >
        All processes
      </button>
      <button
        v-for="c in partChips"
        :key="c.part"
        class="lv-chip"
        :class="{ 'lv-chip--active': partFilter === c.part }"
        :aria-pressed="partFilter === c.part"
        @click="partFilter = c.part"
      >
        {{ c.part }}<span v-if="c.errors > 0" class="lv-chip__err">{{ c.errors }}</span>
      </button>
    </div>

    <!-- Project berhenti: baris sampai saat berhenti tetap ditampilkan. -->
    <UiBanner
      v-if="focusedProject && focusedState === 'exited' && tabLines.length > 0"
      class="lv-stopped"
      tone="err"
      :title="`${focusedProject.name} stopped${focusedInfo?.exitCode != null ? ` with exit code ${focusedInfo.exitCode}` : ''}`"
    >
      Its output up to {{ tabLines[tabLines.length - 1]?.ts }} is kept below.
      <template #actions>
        <UiButton variant="accent" @click="projectActions.start(focusedProject)">Start {{ focusedProject.name }}</UiButton>
      </template>
    </UiBanner>

    <div v-show="!onLaravel" ref="logAreaRef" class="lv-area" v-bind="onLaravel ? {} : tabPanelAttrs('lv', activeTab)" tabindex="0" @click="focusContainer" @scroll.passive="onAreaScroll">
      <button v-if="hiddenCount > 0" type="button" class="lv-older" @click.stop="showOlder">
        Show {{ Math.min(hiddenCount, RENDER_STEP).toLocaleString() }} older lines
        <span class="lv-older__count">({{ hiddenCount.toLocaleString() }} hidden)</span>
      </button>
      <div
        v-for="(line, i) in visibleLines"
        :key="hiddenCount + i"
        :data-log-idx="hiddenCount + i"
        class="lv-line"
        :class="{ 'lv-line--error': line.level === 'error', 'lv-line--warn': line.level === 'warn' }"
      >
        <span class="lv-ts">{{ line.ts }}</span>
        <span class="lv-src" :title="line.src" :style="{ color: sourceColor(line.src, line.level) }">{{ sourceLabel(line.src) }}</span>
        <span class="lv-text"><template v-for="(g, k) in segments(line.text)" :key="k"><mark v-if="g.m" class="lv-mark">{{ g.t }}</mark><template v-else>{{ g.t }}</template></template><LogPathLink :text="line.text" :src="line.src" /></span>
      </div>
      <EmptyState
        v-if="tabLines.length === 0 && focusedProject"
        :title="wasCleared ? `${focusedProject.name} log cleared` : `No output from ${focusedProject.name} yet`"
        icon="lines"
      >
        <template v-if="wasCleared">No lines from {{ focusedProject.name }} since you cleared it. New output appears here.</template>
        <template v-else>{{ focusedState === 'stopped' || focusedState === 'exited' ? 'It is stopped. Start it and its output appears here as it runs.' : 'It is running but has not printed anything yet.' }}</template>
        <template v-if="focusedState === 'stopped' || focusedState === 'exited'" #actions>
          <UiButton variant="accent" size="md" @click="projectActions.start(focusedProject)">Start {{ focusedProject.name }}</UiButton>
        </template>
      </EmptyState>
      <EmptyState v-else-if="tabLines.length === 0" :title="wasCleared ? 'Log cleared' : 'No output yet'" icon="lines">
        Lines appear here when a service or project writes to its log.
      </EmptyState>
      <EmptyState v-else-if="filteredLines.length === 0" title="No lines match" icon="search">
        Nothing in this view matches the current filter.
        <template #actions>
          <UiButton @click="textFilter = ''; problemsOnly = false">Clear filter</UiButton>
        </template>
      </EmptyState>
    </div>

    <footer v-show="!onLaravel" class="lv-footer">
      <span class="lv-footer__stats">
        {{ filteredLines.length }}<template v-if="filterWords.length > 0 || problemsOnly"> of {{ tabLines.length }}</template> {{ filteredLines.length === 1 && !filterWords.length && !problemsOnly ? 'line' : 'lines' }}
        <span v-if="errorCount > 0" class="lv-footer__errors">&nbsp;· {{ errorCount }} {{ errorCount === 1 ? 'error' : 'errors' }}</span>
        <span v-else class="lv-footer__ok">&nbsp;· 0 errors</span>
      </span>
      <span class="lv-footer__right">
        <span class="lv-footer__cap">Last 500 lines per source</span>
        <UiButton @click="exportLogs">Export logs</UiButton>
      </span>
    </footer>
  </div>
</template>

<style scoped src="./LogsViewer.css"></style>
