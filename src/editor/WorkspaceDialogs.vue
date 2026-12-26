<script setup lang="ts">
// Dialog workspace: What was applied, Make a workspace, dan pratinjau folder.
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { baseName } from './paths'
import type { EditorPanels } from './useEditorPanels'

const props = defineProps<{ panels: EditorPanels; root: string }>()
const {
  wsPreview, usableFolders, applied, showApplied, copyApplied, notInKova, makeWs,
  confirmMakeWorkspace, openPreviewWorkspace,
} = props.panels
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
</script>

<template>
  <div v-if="showApplied" class="ke-scrim">
    <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-ap-t" @keydown.esc="showApplied = false">
      <h2 id="ke-ap-t">What was applied</h2>
      <AppliedSettingsList v-if="applied && (applied.used.length || applied.notUsed.length)" :applied="applied" />
      <p v-else>No .vscode/settings.json or .code-workspace settings for this window. Settings › Editor in Kova applies.</p>
      <div class="acts">
        <button v-if="applied && (applied.used.length || applied.notUsed.length)" type="button" class="ke-btn" @click="copyApplied">Copy list</button>
        <button v-focus type="button" class="ke-btn pri" @click="showApplied = false">Done</button>
      </div>
    </div>
  </div>
  <div v-if="makeWs" class="ke-scrim">
    <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-mw-t" @keydown.esc="makeWs = null">
      <h2 id="ke-mw-t">Make a workspace</h2>
      <p>{{ baseName(root) }} will open together with the folder you picked.</p>
      <label class="ke-field">Workspace name
        <input v-model="makeWs.name" v-focus type="text" maxlength="60" @keydown.enter.prevent="confirmMakeWorkspace" />
      </label>
      <ul class="ke-wsl">
        <li><b>{{ baseName(root) }}</b><span class="p">{{ root }}</span><span class="st">{{ notInKova.includes(root) ? 'Added to Kova' : 'Project' }}</span></li>
        <li><b>{{ baseName(makeWs.folder) }}</b><span class="p">{{ makeWs.folder }}</span><span class="st">Added to Kova if it is not a project yet</span></li>
      </ul>
      <p class="ke-hint">Kova makes a group with both folders. No .code-workspace file is written. To undo, move the project out of the group in Projects.</p>
      <p v-if="makeWs.error" class="ke-hint err" role="alert">{{ makeWs.error }}</p>
      <div class="acts">
        <button type="button" class="ke-btn" @click="makeWs = null">Cancel</button>
        <button type="button" class="ke-btn pri" :disabled="!makeWs.name.trim()" @click="confirmMakeWorkspace">Make workspace</button>
      </div>
    </div>
  </div>
  <div v-if="wsPreview" class="ke-scrim">
    <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-ws-t" @keydown.esc="wsPreview = null">
      <h2 id="ke-ws-t">{{ wsPreview.title }}</h2>
      <p>Preview: Kova opens the folders below in one window. {{ wsPreview.source === 'Kova project group' ? 'From your Kova project group.' : wsPreview.source }}</p>
      <ul class="ke-wsl">
        <li v-for="f in wsPreview.folders" :key="f.path" :class="{ off: !f.exists || f.unsupported }">
          <b>{{ f.name }}</b><span class="p">{{ f.path }}</span>
          <span v-if="f.unsupported" class="why">Skipped: {{ f.unsupported }}</span>
          <span v-else-if="!f.exists" class="why">Skipped: folder not found</span>
        </li>
      </ul>
      <p v-if="wsPreview.ignored.length" class="ke-hint">Not applied: {{ wsPreview.ignored.join(', ') }}. Kova reads the folder list only.</p>
      <div class="acts">
        <button type="button" class="ke-btn" @click="wsPreview = null">Cancel</button>
        <button v-focus type="button" class="ke-btn pri" :disabled="!usableFolders.length" @click="openPreviewWorkspace">Open {{ usableFolders.length }} folder{{ usableFolders.length === 1 ? '' : 's' }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ke-wsl { list-style: none; margin: 12px 0 0; padding: 0; max-height: 40vh; overflow: auto; border: 1px solid var(--border); border-radius: 6px; }
.ke-wsl li { display: flex; flex-wrap: wrap; gap: 2px 10px; padding: 6px 10px; border-bottom: 1px solid var(--border); }
.ke-wsl li:last-child { border-bottom: 0; }
.ke-wsl li .p { color: var(--muted); font-size: 12px; }
.ke-wsl li .p { font-family: var(--font-mono); overflow-wrap: anywhere; }
.ke-wsl li .st { width: 100%; color: var(--muted); font-size: 12px; }
.ke-wsl li .why { width: 100%; color: var(--amber); font-size: 12px; }
.ke-wsl li.off b { color: var(--muted); }
</style>
