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
import UiBanner from '@/components/ui/UiBanner.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import FileNotice from './FileNotice.vue'
import SessionNotices from './SessionNotices.vue'
import CloseProblem from './CloseProblem.vue'
import SevIcon from './SevIcon.vue'
import OutlineView from './OutlineView.vue'
import Watermark from './Watermark.vue'
import TabStrip from './TabStrip.vue'
import WorkspaceDialogs from './WorkspaceDialogs.vue'
import QuickPick from './QuickPick.vue'
import ContextMenu from './ContextMenu.vue'
import KovaView from './KovaView.vue'
import TinkerTab from './TinkerTab.vue'
import { openTinker, tinkerTab } from './tinker'
import { showMain, encodingLabel } from './api'
import { capabilities, restartServer } from './lsp'
import { editorSettings } from './settings'
import { baseName } from './paths'
import { kindName } from './symbols'
import { useEditorModel } from './useEditorModel'
import { useEditorViews } from './useEditorViews'
import { useEditorFiles } from './useEditorFiles'
import { useEditorSession } from './useEditorSession'
import { useEditorTools } from './useEditorTools'
import { useEditorSave } from './useEditorSave'
import { useEditorTabs } from './useEditorTabs'
import { useEditorClose } from './useEditorClose'
import { useEditorRecent } from './useEditorRecent'
import { useEditorNotices } from './useEditorNotices'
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
  canFix: () => !!model.current.value && !!capabilities(model.current.value.path)?.codeActionProvider,
  quickFix: () => void tools.showCodeActions(),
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
const notices = useEditorNotices(model, persistence, { closeTab: tabs.closeTab, showInLaravelLog: files.showInLaravelLog })
const panels = useEditorPanels(model, views, files)
const { openRecent } = useEditorRecent(model)
const palette = useEditorPalette(model, views, files, tools, persistence, tabs, panels, openRecent)
const keys = useEditorKeys(model, views, tools, persistence, tabs, panels, palette, openRecent)
const closing = useEditorClose(model, session, persistence)
useEditorWindow(model, files, session, tools, persistence, panels, keys, closing.mayClose)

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
  onDiskChange, onMoved, onDeleted, chooseEncoding,
} = persistence
const {
  asking, answer, closeTab, tabMenu,
} = tabs
const {
  revealCrumb, goSymbol, focusTree, showOutline, outline, outlineInstall, showSearch,
  closeTinker, openHit, notInKova, kovaHintDismissed, addToKova, addFolderToWorkspace,
} = panels
const {
  index, indexing, commands, quickItems, quickPlaceholder, quickHint, quickEmpty, openQuick, onPick, closeQuick,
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
      <SearchPanel v-show="side === 'search'" ref="searchPanel" :root-name="rootName" :roots="roots" :rel="relOf" :apply="applyReplace" @open="openHit" @toast="toast" />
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
      <UiBanner v-if="notInKova.length && !kovaHintDismissed" class="ke-note" tone="info" :title="`${baseName(notInKova[0])} is not a Kova project`">
        Editing, search and the terminal work. Logs, tasks and Environment need a project.
        <template #actions>
          <button type="button" class="ke-btn" @click="addToKova(notInKova[0])">Add to Kova</button>
          <button type="button" class="ke-btn quiet" @click="kovaHintDismissed = true">Dismiss</button>
        </template>
      </UiBanner>
      <div v-show="!tinkerTab.shown" class="ke-groups">
        <section
          v-for="(g, gi) in groups" :key="g.key" class="ke-group" :class="{ focused: gi === fg && groups.length > 1 }"
          :aria-label="groups.length > 1 ? `Editor group ${gi + 1}` : 'Editor'" @focusin="fg = gi"
        >
          <TabStrip :group="g" :index="gi" :many="groups.length > 1" :hint-of="hintOf" @activate="(i) => activate(gi, i)" @close="(i) => closeTab(gi, i)" @menu="(e, i) => tabMenu(e, gi, i)" @key="(e, i) => tabKey(e, gi, i)" />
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
              <button type="button" class="x" aria-label="Hide this note" @click="activeOf(g)!.origin = null"><UiIcon name="close" /></button>
            </div>
            <SessionNotices v-if="gi === fg" :notices="notices" />
            <FileNotice v-if="activeOf(g)!.banner" :tab="activeOf(g)!" :banner="activeOf(g)!.banner!" @act="(n) => notices.act(activeOf(g)!, n)" />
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
        <PanelTabs :tab="panelTab" :errors="problemCounts.e" :warnings="problemCounts.w" @show="showPanelTab" @hide="hideTerminal" />
        <div class="ke-pbody">
          <ProblemsPanel v-if="panelTab === 'problems'" :rel="relOf" :multi="multi" @open="(p, l, c) => openFile(p, { line: l, col: c })" />
          <OutputPanel v-else-if="panelTab === 'output'" v-model="outputServer" />
          <TerminalPanel v-show="panelTab === 'terminal'" ref="termPanel" :active="panelTab === 'terminal'" :folder-name="baseName(root)" :font-size="editorSettings.fontSize" @hide="hideTerminal" @error="toast" />
        </div>
      </section>
    </main>

    <footer class="ke-status" aria-label="Status bar">
      <span :title="roots.join('\n')">{{ rootName }}<template v-if="multi"> (Workspace)</template></span>
      <span v-if="indexing">Indexing files…</span>
      <button type="button" class="sb prob" :title="`${problemCounts.e} errors, ${problemCounts.w} warnings (Ctrl Shift M)`" :aria-label="`${problemCounts.e} errors, ${problemCounts.w} warnings`" @click="togglePanel('problems')">
        <SevIcon kind="error" />{{ problemCounts.e }}<SevIcon kind="warning" class="w" />{{ problemCounts.w }}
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
      v-if="qo.open" v-model="qo.text" :items="quickItems" :placeholder="quickPlaceholder" :label="qo.label" :hint="quickHint"
      :busy="qo.mode === 'quick' && indexing && !index" :empty="quickEmpty" @pick="onPick" @close="closeQuick"
    />

    <CloseProblem :state="closing" />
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
    <WorkspaceDialogs :panels="panels" :root="root" />
    <div v-if="settingsOpen" class="ke-scrim">
      <div class="ke-modal ke-set" role="dialog" aria-modal="true" aria-labelledby="ke-set-t" @keydown.esc="settingsOpen = false">
        <h2 id="ke-set-t">Editor settings</h2>
        <p>Also in Kova › Settings › Editor. Changes apply right away.</p>
        <div class="ke-set-body"><EditorSettingsForm /></div>
        <div class="acts"><button v-focus type="button" class="ke-btn pri" @click="settingsOpen = false; focused.view?.focus()">Done</button></div>
      </div>
    </div>
    <EditPreview v-if="preview" :title="preview.title" :note="preview.note" :files="preview.files" @apply="applyPreview" @cancel="preview = null; focused.view?.focus()" />

    <div class="ke-toast-wrap" role="status" aria-live="polite">
      <div v-if="toastState" class="ke-toast">
        <SevIcon :kind="toastState.action ? 'ok' : 'info'" />
        <span class="tx">{{ toastState.text }}</span>
        <button v-if="toastState.action" type="button" class="ke-btn" @click="toastAction">{{ toastState.action.label }}<kbd v-if="toastState.action.keys">{{ toastState.action.keys }}</kbd></button>
        <button type="button" class="ke-ib" aria-label="Dismiss" title="Dismiss" @click="toastState = null"><UiIcon name="close" /></button>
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
.kova-editor .ke-btn.quiet { background: none; border-color: transparent; color: var(--muted); }
.kova-editor .ke-btn.quiet:hover { background: var(--surface3); color: var(--text); }
.kova-editor .ke-btn.danger { background: var(--red); border-color: var(--red); color: var(--red-ink); }
.kova-editor .ke-btn kbd { margin-left: 8px; padding: 0 4px; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); color: var(--muted); font: 11px var(--font-mono); }
.kova-editor .ke-ib { width: 24px; height: 24px; flex: none; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.kova-editor .ke-ib:hover:not(:disabled) { background: var(--surface2); color: var(--text); }
.kova-editor .ke-ib:disabled { opacity: .4; cursor: default; }
.kova-editor .ke-ib:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kova-editor .ke-note { flex: none; margin: 8px 12px 0; }
.kova-editor .ke-scrim { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, .35); display: flex; justify-content: center; align-items: flex-start; }
.kova-editor .ke-modal { margin-top: 18vh; width: min(440px, calc(100% - 32px)); background: var(--surface); border: 1px solid var(--border-strong); border-radius: 12px; box-shadow: var(--shadow-md); padding: 18px 20px; }
.kova-editor .ke-modal h2 { margin: 0 0 8px; font-size: 16px; }
.kova-editor .ke-modal p { margin: 0; color: var(--muted); }
.kova-editor .ke-field { display: flex; flex-direction: column; gap: 4px; font-size: 13px; margin: 8px 0; }
.kova-editor .ke-field input { padding: 6px 8px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--surface2); color: inherit; font: inherit; }
.kova-editor .ke-field input:focus-visible { outline: none; border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
.kova-editor .ke-hint.err { color: var(--red); }
.kova-editor .ke-input { width: 100%; box-sizing: border-box; height: 30px; padding: 0 10px; border: 1px solid var(--accent); border-radius: 6px; background: var(--bg); color: var(--text); font: 13px var(--font-sans); outline: none; }
.kova-editor .ke-modal .ke-hint { margin-top: 6px; font-size: 12px; }
.kova-editor .ke-ws { width: min(620px, calc(100% - 32px)); }
.kova-editor .ke-modal .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>

<style scoped src="./editorLayout.css"></style>
