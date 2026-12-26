<script setup lang="ts">
// Kova Editor: satu jendela per folder; satu file hanya terbuka di satu grup split.
import { computed, defineAsyncComponent } from 'vue'
import TerminalPanel from './TerminalPanel.vue'
import Explorer from './Explorer.vue'
import SearchPanel from './SearchPanel.vue'
import ProblemsPanel from './ProblemsPanel.vue'
import PanelTabs from './PanelTabs.vue'
import OutputPanel from './OutputPanel.vue'
import EditPreview from './EditPreview.vue'
import EditorSettingsForm from './EditorSettings.vue'
import TitleBar from './TitleBar.vue'
import OutlineView from './OutlineView.vue'
import Watermark from './Watermark.vue'
import QuickPick from './QuickPick.vue'
import ContextMenu from './ContextMenu.vue'
import KovaView from './KovaView.vue'
import TinkerTab from './TinkerTab.vue'
import { openTinker, tinkerTab } from './tinker'
import { showMain, encodingLabel } from './api'
import { restartServer } from './lsp'
import { editorSettings } from './settings'
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { baseName } from './paths'
import { kindName } from './symbols'
import { useEditorModel } from './useEditorModel'
import { useEditorViews } from './useEditorViews'
import { useEditorFiles } from './useEditorFiles'
import { useEditorSession } from './useEditorSession'
import { useEditorTools } from './useEditorTools'
import { useEditorSave } from './useEditorSave'
import { useEditorTabs } from './useEditorTabs'
import { useEditorPanels } from './useEditorPanels'
import { useEditorPalette } from './useEditorPalette'
import { useEditorKeys } from './useEditorKeys'
import { useEditorWindow } from './useEditorWindow'

// Dimuat saat ada konflik simpan.
const ComparePane = defineAsyncComponent(() => import('./ComparePane.vue'))

const model = useEditorModel()
const views = useEditorViews(model, {
  scheduleBackup: () => session.scheduleBackup(),
  scheduleBulb: () => tools.scheduleBulb(),
  moveBulb: () => tools.moveBulb(),
  saveOnFocusChange: () => persistence.saveOnFocusChange(),
  globalKey: (value) => keys.globalKey(value),
})
const files = useEditorFiles(model, views, {
  scheduleBackup: () => session.scheduleBackup(),
})
const session = useEditorSession(model, views, files, {
  closeGroup: (value) => tabs.closeGroup(value),
})
const tools = useEditorTools(model, files)
const persistence = useEditorSave(model, views, files, session, tools)
const tabs = useEditorTabs(model, views, persistence)
const panels = useEditorPanels(model, views, files)
const palette = useEditorPalette(model, views, files, tools, persistence, tabs, panels)
const keys = useEditorKeys(model, views, tools, persistence, tabs, panels, palette)
useEditorWindow(model, files, session, tools, persistence, panels, keys)

const {
  root, roots, multi, rootName, relOf, loadError, groups, fg, focused, current, allTabs, hintOf, docOf,
  cursor, activeOf, side, panelOpen, panelTab, outputServer, togglePanel,
  showPanelTab, hideTerminal, toastState, toast, toastAction, menu, settingsOpen, qo,
} = model
const {
  mountHost, activate, crumbSymbols, crumbDirs,
} = views
const {
  openFile, originText, showInLaravelLog, applyReplace,
} = files
const {
  lspOf, lspText, lspMenu, problemCounts, prompting, endPrompt, preview, applyPreview,
  showCodeActions, bulb, vSelect,
} = tools
const {
  save, saveAs, openCompare, closeCompare, useDisk, onDiskChange, onMoved, onDeleted, chooseEncoding,
} = persistence
const {
  asking, answer, closeTab, tabMenu,
} = tabs
const {
  revealCrumb, goSymbol, focusTree, showOutline, outline, outlineInstall, showSearch,
  closeTinker, openHit, wsPreview, usableFolders, applied, showApplied, copyApplied, notInKova,
  kovaHintDismissed, makeWs, addToKova, addFolderToWorkspace, confirmMakeWorkspace,
  openPreviewWorkspace,
} = panels
const {
  index, indexing, commands, quickItems, quickPlaceholder, quickEmpty, openQuick, onPick, closeQuick,
} = palette
const {
  tabKey,
} = keys

const dirtyPaths = computed(() => allTabs.value.filter((t) => t.dirty).map((t) => t.path))
/** Fokus awal dialog pada tombol default (Save). */
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
</script>

<template>
  <div class="ke">
    <TitleBar :commands="commands" :root="root" :root-name="rootName" @quick="openQuick" @toast="toast" />
    <nav class="ke-act" aria-label="Side bar">
      <button type="button" class="ke-ab" :aria-pressed="side === 'explorer'" aria-label="Explorer" title="Explorer (Ctrl Shift E)" @click="focusTree">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M14 3H6v18h12V7z M14 3v4h4"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'search'" aria-label="Search" title="Search (Ctrl Shift F)" @click="showSearch()">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'outline'" aria-label="Outline" title="Outline" @click="showOutline">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M4 6h3 M10 6h10 M7 12h3 M13 12h7 M7 18h3 M13 18h7"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'kova'" aria-label="Kova" title="Kova: project status, services, Logs" @click="side = 'kova'">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z M12 12l8-4.5 M12 12v9 M12 12L4 7.5"/></svg>
      </button>
    </nav>
    <div class="ke-side">
      <Explorer
        v-show="side === 'explorer'" ref="explorer" :roots="roots" :active-path="current?.path ?? null" :dirty="dirtyPaths"
        @open="(p, pv) => openFile(p, { preview: pv, focus: !pv })" @moved="onMoved" @deleted="onDeleted" @changed="onDiskChange" @toast="toast"
        @add-folder="addFolderToWorkspace"
      />
      <OutlineView
        v-if="side === 'outline'" ref="outlineView" v-bind="outline" @go="(s) => goSymbol(fg, s)"
        @restart="current?.server && restartServer(current.server)" @copy-install="outlineInstall"
      />
      <SearchPanel v-show="side === 'search'" ref="searchPanel" :root-name="rootName" :rel="relOf" :apply="applyReplace" @open="openHit" @toast="toast" />
      <KovaView v-if="side === 'kova'" :roots="roots" :name="rootName" @tinker="openTinker" @add-to-kova="addToKova" />
    </div>
    <div v-if="loadError" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="ke-le-t">
        <h2 id="ke-le-t">This editor window has no folder</h2>
        <p>{{ loadError }}. Open the project again from Kova (project detail › Kova Editor).</p>
        <div class="acts">
          <button v-focus type="button" class="ke-btn pri" @click="showMain()">Show Kova</button>
        </div>
      </div>
    </div>

    <main class="ke-main">
      <div v-if="notInKova.length && !kovaHintDismissed" class="ke-banner info" role="status">
        <span class="bt"><b>{{ baseName(notInKova[0]) }} is not a Kova project.</b> Editing, search and the terminal work. Logs, tasks and Environment need a project.</span>
        <button type="button" class="ke-btn pri" @click="addToKova(notInKova[0])">Add to Kova</button>
        <button type="button" class="ke-btn" @click="kovaHintDismissed = true">Dismiss</button>
      </div>
      <div v-show="!tinkerTab.shown" class="ke-groups">
        <section
          v-for="(g, gi) in groups" :key="g.key" class="ke-group" :class="{ focused: gi === fg && groups.length > 1 }"
          :aria-label="groups.length > 1 ? `Editor group ${gi + 1}` : 'Editor'" @focusin="fg = gi"
        >
          <div class="ke-tabs" role="tablist" :aria-label="`Open files${groups.length > 1 ? ` in group ${gi + 1}` : ''}`">
            <div
              v-for="(t, i) in g.tabs" :key="t.path" class="ke-tab" :class="{ on: i === g.active, pv: t.preview }" role="tab"
              :aria-selected="i === g.active" :title="t.rel" :tabindex="i === Math.max(0, g.active) ? 0 : -1" :data-tab="`${g.key}-${i}`"
              :aria-label="`${t.name}${hintOf(t) ? `, ${hintOf(t)}` : ''}${t.dirty ? ', unsaved' : ''}${t.preview ? ', preview' : ''}`"
              @click="activate(gi, i)" @dblclick="t.preview = false" @keydown="tabKey($event, gi, i)"
              @auxclick.prevent="closeTab(gi, i)" @contextmenu.prevent="tabMenu($event, gi, i)"
            >
              <span class="nm" :class="{ del: t.banner?.kind === 'deleted' }">{{ t.name }}</span>
              <span v-if="hintOf(t)" class="hint">{{ hintOf(t) }}</span>
              <span v-if="t.dirty" class="dot" aria-label="unsaved">●</span>
              <button v-else type="button" class="x" :aria-label="`Close ${t.name}`" tabindex="-1" @click.stop="closeTab(gi, i)">×</button>
            </div>
          </div>
          <template v-if="activeOf(g)">
            <nav class="ke-crumb" aria-label="Breadcrumbs">
              <template v-for="(c, k) in crumbDirs(activeOf(g)!)" :key="c.path">
                <span v-if="k" class="cs" aria-hidden="true">›</span>
                <button type="button" class="cb" :title="`Reveal ${c.name} in the Explorer`" @click="revealCrumb(c.path)">{{ c.name }}</button>
              </template>
              <template v-for="s in crumbSymbols(g)" :key="s.name + s.sel.start.line">
                <span class="cs" aria-hidden="true">›</span>
                <button type="button" class="cb sym" :title="`${kindName(s.kind)} ${s.name}`" @click="goSymbol(gi, s)">{{ s.name }}</button>
              </template>
            </nav>
            <div v-if="activeOf(g)!.origin" class="ke-origin" role="status">
              <span class="bt">{{ originText(activeOf(g)!.origin!) }}</span>
              <button type="button" class="ke-btn" @click="showInLaravelLog(activeOf(g)!)">Show in Laravel log</button>
              <button type="button" class="x" aria-label="Hide this note" @click="activeOf(g)!.origin = null">×</button>
            </div>
            <div v-if="activeOf(g)!.banner" class="ke-banner" :class="activeOf(g)!.banner!.kind" role="status">
              <span class="bt">{{ activeOf(g)!.banner!.text }}</span>
              <template v-if="activeOf(g)!.banner!.kind === 'conflict' || activeOf(g)!.banner!.kind === 'changed'">
                <button v-if="!activeOf(g)!.compare && !activeOf(g)!.large" type="button" class="ke-btn pri" @click="openCompare(activeOf(g)!)">Compare</button>
                <button type="button" class="ke-btn" :class="{ pri: activeOf(g)!.compare }" @click="save(activeOf(g), true)">Overwrite with mine</button>
                <button type="button" class="ke-btn" @click="useDisk(activeOf(g)!)">Use disk version</button>
                <button v-if="activeOf(g)!.compare" type="button" class="ke-btn" @click="closeCompare(activeOf(g)!)">Keep editing</button>
              </template>
              <button v-else-if="activeOf(g)!.banner!.kind === 'deleted'" type="button" class="ke-btn" @click="save(activeOf(g), true)">Save to restore</button>
              <template v-else-if="activeOf(g)!.banner!.kind === 'error'">
                <button type="button" class="ke-btn" @click="saveAs(activeOf(g)!)">Save as…</button>
                <button type="button" class="ke-btn" @click="save(activeOf(g))">Try again</button>
              </template>
              <button v-else-if="activeOf(g)!.banner!.kind === 'restored' || activeOf(g)!.banner!.kind === 'line'" type="button" class="ke-btn" @click="activeOf(g)!.banner = null">Dismiss</button>
            </div>
          </template>
          <ComparePane v-if="activeOf(g)?.compare" :key="`${activeOf(g)!.path}:${activeOf(g)!.compare!.mtime}`" :name="activeOf(g)!.name" :disk="activeOf(g)!.compare!" :mine="docOf(activeOf(g)!).doc.toString()" />
          <div v-show="!activeOf(g)?.compare" :ref="(el) => mountHost(g, el)" class="ke-host" :class="{ empty: !activeOf(g) }"></div>
          <button
            v-if="bulb && bulb.key === g.key && gi === fg && !activeOf(g)?.compare" type="button" class="ke-bulb" :style="{ top: `${bulb.top}px`, left: `${bulb.left}px` }"
            aria-label="Show code actions (Ctrl .)" title="Show code actions (Ctrl .)" @mousedown.prevent @click="showCodeActions"
          ><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M8 1.5a4.5 4.5 0 0 0-2.6 8.2c.4.3.6.7.6 1.1V12h4v-1.2c0-.4.2-.8.6-1.1A4.5 4.5 0 0 0 8 1.5z M6.2 14h3.6"/></svg></button>
          <Watermark v-if="!activeOf(g)" :commands="commands" :title="multi ? `${rootName} (Workspace, ${roots.length} folders)` : rootName" @quick="openQuick" />
        </section>
      </div>
      <TinkerTab
        v-if="tinkerTab.folder" v-show="tinkerTab.shown" :key="tinkerTab.folder" :folder="tinkerTab.folder" :name="baseName(tinkerTab.folder)"
        :file-count="allTabs.length" @open="(p, l) => openFile(p, { line: l })" @close="closeTinker"
      />
      <section v-show="panelOpen" class="ke-panel" aria-label="Panel">
        <PanelTabs :tab="panelTab" :problems="problemCounts.e + problemCounts.w" @show="showPanelTab" @hide="hideTerminal" />
        <div class="ke-pbody">
          <ProblemsPanel v-if="panelTab === 'problems'" :rel="relOf" @open="(p, l, c) => openFile(p, { line: l, col: c })" />
          <OutputPanel v-else-if="panelTab === 'output'" v-model="outputServer" />
          <TerminalPanel v-show="panelTab === 'terminal'" ref="termPanel" :folder-name="baseName(root)" :font-size="editorSettings.fontSize" @hide="hideTerminal" @error="toast" />
        </div>
      </section>
    </main>

    <footer class="ke-status" aria-label="Status bar">
      <span :title="roots.join('\n')">{{ rootName }}<template v-if="multi"> (Workspace)</template></span>
      <span v-if="indexing">Indexing files…</span>
      <button type="button" class="sb" :title="`${problemCounts.e} errors, ${problemCounts.w} warnings (Ctrl Shift M)`" :aria-label="`${problemCounts.e} errors, ${problemCounts.w} warnings`" @click="togglePanel('problems')">
        <span class="pi err" aria-hidden="true"></span>{{ problemCounts.e }} <span class="pi warn" aria-hidden="true"></span>{{ problemCounts.w }}
      </button>
      <span class="sp"></span>
      <template v-if="current">
        <button v-if="lspOf(current)" type="button" class="sb lsp" :class="lspOf(current)!.state" :title="lspOf(current)!.text" aria-haspopup="menu" @click="lspMenu($event, current)">
          <span class="ldot" aria-hidden="true"></span>{{ lspText(current) }}
        </button>
        <span v-if="current.readonly">Read-only</span>
        <button type="button" class="sb" title="Go to line (Ctrl G)" @click="openQuick(':')">Ln {{ cursor.line }}, Col {{ cursor.col }}<template v-if="cursor.sel"> ({{ cursor.sel }} selected)</template></button>
        <span>{{ current.eol === '\r\n' ? 'CRLF' : 'LF' }}</span>
        <button type="button" class="sb" title="Select encoding" @click="chooseEncoding()">{{ encodingLabel(current.encoding, current.bom) }}</button>
        <span>{{ current.lang }}</span>
      </template>
    </footer>

    <QuickPick
      v-if="qo.open" v-model="qo.text" :items="quickItems" :placeholder="quickPlaceholder" :label="qo.label"
      :busy="qo.mode === 'quick' && indexing && !index" :empty="quickEmpty" @pick="onPick" @close="closeQuick"
    />

    <div v-if="asking" class="ke-scrim">
      <div class="ke-modal" role="dialog" aria-modal="true" :aria-label="asking.title" @keydown.esc="answer('cancel')">
        <h2>{{ asking.title }}</h2>
        <ul v-if="asking.files.length" class="ke-files"><li v-for="f in asking.files" :key="f">{{ f }}</li></ul>
        <p>{{ asking.body }}</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="answer('cancel')">Cancel</button>
          <button type="button" class="ke-btn" @click="answer('discard')">Don't save</button>
          <button v-focus type="button" class="ke-btn pri" @click="answer('save')">Save</button>
        </div>
      </div>
    </div>

    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Menu" @close="menu = null" />

    <div v-if="prompting" class="ke-scrim">
      <form class="ke-modal" role="dialog" aria-modal="true" aria-labelledby="ke-pr-t" @submit.prevent="endPrompt(true)" @keydown.esc="endPrompt(false)">
        <h2 id="ke-pr-t">{{ prompting.title }}</h2>
        <input v-model="prompting.value" v-select class="ke-input" spellcheck="false" aria-label="New name" />
        <p class="ke-hint">Enter to preview the changes, Esc to cancel.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="endPrompt(false)">Cancel</button>
          <button type="submit" class="ke-btn pri">Preview</button>
        </div>
      </form>
    </div>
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
    <div v-if="settingsOpen" class="ke-scrim">
      <div class="ke-modal ke-set" role="dialog" aria-modal="true" aria-labelledby="ke-set-t" @keydown.esc="settingsOpen = false">
        <h2 id="ke-set-t">Editor settings</h2>
        <p>Also in Kova › Settings › Editor. Changes apply right away.</p>
        <EditorSettingsForm />
        <div class="acts"><button v-focus type="button" class="ke-btn pri" @click="settingsOpen = false; focused.view?.focus()">Done</button></div>
      </div>
    </div>
    <EditPreview v-if="preview" :title="preview.title" :note="preview.note" :files="preview.files" @apply="applyPreview" @cancel="preview = null; focused.view?.focus()" />

    <div class="ke-toast-wrap" role="status" aria-live="polite">
      <div v-if="toastState" class="ke-toast">
        <span>{{ toastState.text }}</span>
        <button v-if="toastState.action" type="button" class="ke-btn" @click="toastAction">{{ toastState.action.label }}</button>
      </div>
    </div>
  </div>
</template>

<style>
html.kova-editor { font-variant-ligatures: none; }
html.kova-editor, html.kova-editor body, html.kova-editor #app { height: 100%; margin: 0; overflow: hidden; background: var(--bg); }
/* Dipakai juga oleh komponen anak (Explorer, panel). */
.kova-editor .ke-btn { height: 26px; padding: 0 10px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--surface2); color: var(--text); font: 500 12px var(--font-sans); cursor: pointer; white-space: nowrap; }
.kova-editor .ke-btn:hover { background: var(--surface3); }
.kova-editor .ke-btn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.kova-editor .ke-btn:disabled { opacity: .5; cursor: default; }
.kova-editor .ke-btn.pri { background: var(--accent); border-color: var(--accent); color: var(--bg); }
.kova-editor .ke-scrim { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, .35); display: flex; justify-content: center; align-items: flex-start; }
.kova-editor .ke-modal { margin-top: 18vh; width: min(440px, calc(100% - 32px)); background: var(--surface); border: 1px solid var(--border-strong); border-radius: 12px; box-shadow: var(--shadow-md); padding: 18px 20px; }
.kova-editor .ke-modal h2 { margin: 0 0 8px; font-size: 16px; }
.kova-editor .ke-modal p { margin: 0; color: var(--muted); }
.kova-editor .ke-modal .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>

<style scoped src="./editorLayout.css"></style>
