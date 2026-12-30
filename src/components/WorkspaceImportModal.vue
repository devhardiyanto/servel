<script setup lang="ts">
// Import workspace (canvas W2, W3, W9): tabel folder dengan hasil deteksi, atau
// sebab file tidak terbaca. Tidak ada yang berubah sebelum tombol import ditekan.
import { computed } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiChip from '@/components/ui/UiChip.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiModal from '@/components/ui/UiModal.vue'
import FrameworkLogo from '@/components/ui/FrameworkLogo.vue'
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { frameworkIcon } from '@/utils/framework'
import { useWorkspaceImport } from '@/composables/useWorkspaceImport'
import { samePath } from '@/utils/paths'
import type { ImportRow } from '@/utils/workspaceImport'

const { preview: p, importError: err, busy, ready, skipped, single, read, locate, openOnly, confirm, openErrorInEditor } = useWorkspaceImport()

const kindOf = (r: ImportRow) => r.project?.kind || r.detected?.kind || ''
function detected(r: ImportRow): string {
  if (r.state === 'missing') return 'Folder not found'
  if (r.state === 'unsupported') return r.path.startsWith('\\\\') ? 'Inside WSL, not supported yet' : 'Remote folder, not supported'
  if (r.state === 'duplicate') return `Same folder as ${p.value?.rows.find((x) => x !== r && samePath(x.path, r.path))?.name ?? 'above'}`
  if (r.state === 'editor') return 'Editor only'
  return [kindOf(r), r.project?.command || r.detected?.command].filter(Boolean).join(' · ')
}
const names = (rows: ImportRow[]) => rows.map((r) => r.name).join(', ')
const moving = computed(() => p.value?.rows.filter((r) => r.movesFrom).length ?? 0)
const projectsText = (n: number) => `${n} project${n === 1 ? '' : 's'}`
const many = (n: number) => `${n} folder${n === 1 ? '' : 's'}`
</script>

<template>
  <UiModal :open="!!p" title="Import workspace" :size="single ? 'md' : 'xl'" :subtitle="p ? `${p.source} · ${many(p.rows.length)}` : ''" @close="p = null">
    <template #badge><UiChip tone="accent">Preview</UiChip></template>
    <template v-if="p">
      <UiBanner v-if="p.changed" tone="warn" title="Projects changed while this was open">Nothing was imported. The list below is up to date; check it and import again.</UiBanner>
      <div class="wi-scroll">
        <table class="wi-table">
          <thead><tr><th colspan="2">Folder</th><th>Detected</th><th>In Kova</th></tr></thead>
          <tbody>
            <tr v-for="r in p.rows" :key="r.path + r.written">
              <td class="wi-ic" :class="{ 'wi-warn': r.state === 'missing' || r.state === 'unsupported' }">
                <UiIcon v-if="r.state === 'missing' || r.state === 'unsupported'" name="warning" />
                <FrameworkLogo v-else-if="frameworkIcon(kindOf(r))" :kind="kindOf(r)" :size="14" />
                <UiIcon v-else name="folder" />
              </td>
              <td class="wi-name"><b>{{ r.name }}</b><span class="wi-path" :title="r.path">{{ r.written }}</span></td>
              <td :class="{ 'wi-warn': r.state === 'missing' || r.state === 'unsupported' }">{{ detected(r) }}</td>
              <td>
                <template v-if="r.state === 'link'"><span class="wi-mono">Link: {{ r.project?.name }}</span><span v-if="r.movesFrom && !single" class="wi-path">Moves from {{ r.movesFrom }}</span></template>
                <span v-else-if="r.state === 'new'" class="wi-mono">New project</span>
                <span v-else-if="r.state === 'editor'">Not a project</span>
                <UiChip v-else-if="r.state === 'unsupported' || r.state === 'duplicate'">Skipped</UiChip>
                <span v-else class="wi-locate"><UiButton @click="locate(r)">Locate…</UiButton>Skipped</span>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-if="single && ready.length">One folder: it stays a single project and opens like a folder. No group is made.</p>
      <details v-if="p.applied && (p.applied.used.length || p.applied.notUsed.length)" class="wi-more">
        <summary><b>Settings</b> {{ p.applied.used.length }} used · {{ p.applied.notUsed.length }} not used</summary>
        <AppliedSettingsList :applied="p.applied" />
      </details>
      <p class="wi-note">
        Kova reads the folders and the settings it knows, and never writes to this file. Each folder also keeps its own .vscode/settings.json.
        <template v-if="p.hasTasks">Tasks in the file are not imported; projects start with the command shown above.</template>
      </p>
    </template>
    <template #footer>
      <span class="wi-foot" role="status">
        <template v-if="p?.updates && !single">Updates the {{ p.updates }} group. </template>
        <template v-if="moving && !single">{{ projectsText(moving) }} will move from another group. </template>
        <template v-if="p?.staying.length && !single">{{ projectsText(p.staying.length) }} not in this file will stay in the group: {{ p.staying.map((x) => x.name).join(', ') }}. </template>
        <template v-if="skipped.length">{{ many(skipped.length) }} will be skipped: {{ names(skipped) }}</template>
      </span>
      <UiButton size="md" @click="p = null">Cancel</UiButton>
      <UiButton size="md" title="Open the folders in Kova Editor without adding them to Projects" :disabled="!ready.length || busy" @click="openOnly">Open only</UiButton>
      <UiButton size="md" variant="accent" :loading="busy" :disabled="!ready.length" @click="confirm">
        {{ single && ready[0]?.state === 'link' ? 'Use settings' : single && ready[0]?.state === 'editor' ? 'Open folder' : `Import ${many(ready.length)}` }}
      </UiButton>
    </template>
  </UiModal>
  <UiModal :open="!!err" title="Import workspace" :subtitle="err?.file" @close="err = null">
    <template v-if="err">
      <UiBanner tone="err" title="The file could not be read">{{ err.message }}</UiBanner>
      <pre v-if="err.snippet.length" class="wi-snip" aria-label="Lines around the error"><span v-for="[n, l] in err.snippet" :key="n" :class="{ on: n === err.line }"><span class="wi-ln">{{ n }}</span>{{ l }}
</span></pre>
    </template>
    <template #footer>
      <UiButton v-if="err?.line" size="md" class="wi-left" @click="openErrorInEditor"><UiIcon name="external" />Open in Kova Editor</UiButton>
      <UiButton size="md" @click="err = null">Cancel</UiButton>
      <UiButton size="md" variant="accent" @click="err && read(err.file)">Try again</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.wi-scroll { flex: none; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow-x: auto; }
.wi-table { width: 100%; border-collapse: collapse; color: var(--text); font-size: var(--text-sm); line-height: 1.4; }
.wi-table th { padding: 6px 10px; text-align: left; font-weight: 500; font-size: var(--text-xs); color: var(--muted); }
.wi-table td { padding: 8px 10px; border-top: 1px solid var(--border); vertical-align: middle; }
.wi-table td + td { min-width: 120px; }
.wi-ic { width: 16px; color: var(--muted); }
.wi-ic > * { display: block; }
.wi-name b { display: block; font-weight: 500; }
.wi-path { display: block; color: var(--muted); font: 400 var(--text-xs) var(--font-mono); overflow-wrap: anywhere; }
.wi-mono { font: 400 var(--text-xs) var(--font-mono); }
.wi-table .wi-warn { color: var(--amber); }
.wi-locate { display: inline-flex; align-items: center; gap: 8px; color: var(--muted); font-size: var(--text-xs); }
.wi-more { flex: none; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm); }
.wi-more summary { cursor: pointer; }
.wi-more summary b { margin-right: 6px; color: var(--text); font-weight: 600; }
.wi-note, .wi-foot { font-size: var(--text-xs); }
p { margin: 0; }
.wi-foot { flex: 1; min-width: 0; color: var(--muted); overflow-wrap: anywhere; }
.wi-left { margin-right: auto; }
.wi-snip { margin: 0; padding: 6px 0; flex: none; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); font: 400 var(--text-xs)/1.7 var(--font-mono); overflow-x: auto; white-space: pre; }
.wi-snip > span { display: block; padding: 0 10px; }
.wi-snip .on { background: color-mix(in srgb, var(--red) 14%, transparent); color: var(--red); }
.wi-ln { display: inline-block; min-width: 32px; color: var(--muted); user-select: none; }
</style>
