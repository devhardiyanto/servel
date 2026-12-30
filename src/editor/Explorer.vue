<script setup lang="ts">
// Seret memakai pointer event: penangan drop file Tauri di Windows menelan drag HTML5.
import { computed, reactive, ref, watch } from 'vue'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'
import { baseName, dirName, isInside, relPath, rootFor, samePath } from './paths'
import UiIcon from '@/components/ui/UiIcon.vue'
import FileIcon from './FileIcon.vue'
import { setEditorSetting } from './settings'
import { useExplorerTree, type Row } from './useExplorerTree'
import { useExplorerOperations, type ExplorerEvents } from './useExplorerOperations'

const props = defineProps<{ roots: string[]; activePath: string | null; dirty: string[]; rootLabel?: string }>()
const emit = defineEmits<ExplorerEvents>()
const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)
const tree = useExplorerTree(props)
const {
  children, expanded, failed, focusPath, treeEl, rows, focusedIndex, loadDir, init, toggle, hasKids,
  lookup, gitNotes, letter, rowLabel, refresh, reveal, focusRow, refreshAll, collapseAll,
} = tree
const {
  edit, editError, clip, confirmDel, targetDir, startNew, startRename, editKey,
  commitEdit, askDelete, doDelete, clash, infoText, clashKeepBoth, clashReplace, moveTo, paste,
  undoOp, editAfter, editValue,
} = useExplorerOperations(props, tree, emit)

function copyText(text: string): void {
  void navigator.clipboard.writeText(text).then(() => emit('toast', 'Copied.'), () => emit('toast', "Couldn't copy to the clipboard."))
}
function rootOf(p: string): string {
  return rootFor(props.roots, p) ?? props.roots[0]
}
/** Folder dengan nama projectnya bila workspace. */
function dirLabel(dir: string): string {
  const root = rootOf(dir)
  const rel = relPath(dir, root)
  return props.roots.length > 1 ? [baseName(root), rel].filter(Boolean).join('/') : rel || baseName(root)
}
const isActive = (r: Row): boolean => !!props.activePath && samePath(props.activePath, r.e.path)
// Baris file yang aktif selalu terlihat, kecuali sedang mengetik nama.
watch(() => props.activePath, (p) => { if (p && !edit.value) void reveal(p, true) })
const dontAsk = ref(false)
watch(confirmDel, (d) => { if (d) dontAsk.value = false })
function confirmedDelete(): void {
  if (dontAsk.value) setEditorSetting('confirmDelete', false)
  void doDelete()
}
/** File terbuka di dalam yang akan dihapus dan belum disimpan. */
const dirtyInDel = computed(() => {
  const d = confirmDel.value
  return d ? props.dirty.filter((p) => isInside(p, d.path)) : []
})
const dirtyText = computed(() => {
  const n = dirtyInDel.value.length
  if (n === 1 && samePath(dirtyInDel.value[0], confirmDel.value!.path)) return { title: 'It has unsaved changes', tab: 'The tab stays open with the name struck through' }
  return n === 1
    ? { title: `${baseName(dirtyInDel.value[0])} has unsaved changes`, tab: 'Its tab stays open with the name struck through' }
    : { title: `${n} open files in it have unsaved changes`, tab: 'Their tabs stay open with the names struck through' }
})

// Menu konteks
function openMenu(ev: MouseEvent | null, r: Row | undefined): void {
  if (r) focusPath.value = r.e.path
  const el = r ? treeEl.value?.querySelector<HTMLElement>(`[data-path="${CSS.escape(r.e.path)}"]`) : null
  const box = el?.getBoundingClientRect()
  const x = ev ? ev.clientX : (box ? box.left + 24 : 40)
  const y = ev ? ev.clientY : (box ? box.bottom : 80)
  const isRoot = !r || r.root
  menu.value = {
    x, y,
    items: [
      { label: 'New File…', run: () => startNew('file', targetDir(r)) },
      { label: 'New Folder…', run: () => startNew('folder', targetDir(r)) },
      { sep: true, label: '' },
      { label: 'Cut', keys: 'Ctrl X', disabled: isRoot, run: () => { if (r) clip.value = { mode: 'cut', path: r.e.path } } },
      { label: 'Copy', keys: 'Ctrl C', disabled: isRoot, run: () => { if (r) clip.value = { mode: 'copy', path: r.e.path } } },
      { label: 'Paste', keys: 'Ctrl V', disabled: !clip.value, run: () => paste(r) },
      { sep: true, label: '' },
      { label: 'Copy Path', keys: 'Shift Alt C', disabled: !r, run: () => r && copyText(r.e.path) },
      { label: 'Copy Relative Path', disabled: !r, run: () => r && copyText(relPath(r.e.path, rootOf(r.e.path))) },
      { sep: true, label: '' },
      { label: 'Rename…', keys: 'F2', disabled: isRoot, run: () => startRename(r) },
      { label: 'Delete', keys: 'Delete', disabled: isRoot, run: () => askDelete(r) },
    ],
  }
}
function moreMenu(ev: MouseEvent): void {
  const box = (ev.currentTarget as HTMLElement).getBoundingClientRect()
  menu.value = { x: box.left, y: box.bottom + 4, items: [{ label: 'Refresh', run: refreshAll }, { label: 'Collapse Folders', run: collapseAll }] }
}
function closeMenu(): void {
  menu.value = null
  focusRow()
}

// Keyboard
function treeKey(ev: KeyboardEvent): void {
  if (edit.value) return
  const list = rows.value
  if (!list.length) return
  const i = focusedIndex.value
  const cur = list[i]
  const ctrl = ev.ctrlKey || ev.metaKey
  const k = ev.key.length === 1 ? ev.key.toLowerCase() : ev.key
  let handled = true
  if (k === 'ArrowDown') focusPath.value = list[Math.min(list.length - 1, i + 1)].e.path
  else if (k === 'ArrowUp') focusPath.value = list[Math.max(0, i - 1)].e.path
  else if (k === 'Home') focusPath.value = list[0].e.path
  else if (k === 'End') focusPath.value = list[list.length - 1].e.path
  else if (k === 'ArrowRight' && hasKids(cur)) {
    if (!expanded.has(cur.e.path)) toggle(cur.e)
    else if (list[i + 1]?.depth > cur.depth) focusPath.value = list[i + 1].e.path
  } else if (k === 'ArrowLeft') {
    if (hasKids(cur) && expanded.has(cur.e.path)) expanded.delete(cur.e.path)
    else {
      const parent = list.slice(0, i).reverse().find((r) => r.depth < cur.depth)
      if (parent) focusPath.value = parent.e.path
    }
  } else if (k === 'Enter' && !ctrl) { if (cur.e.dir) toggle(cur.e); else emit('open', cur.e.path, false) }
  else if (k === ' ' && !cur.e.dir) emit('open', cur.e.path, true)
  else if (k === 'F2') startRename(cur)
  else if (k === 'Delete') askDelete(cur)
  else if (ctrl && k === 'x' && !cur.root) clip.value = { mode: 'cut', path: cur.e.path }
  else if (ctrl && k === 'c' && !cur.root) clip.value = { mode: 'copy', path: cur.e.path }
  else if (ctrl && k === 'v') void paste(cur)
  else if (ctrl && k === 'z') void undoOp()
  else if (ev.shiftKey && ev.altKey && k === 'c') copyText(cur.e.path)
  else if (k === 'ContextMenu' || (ev.shiftKey && k === 'F10')) openMenu(null, cur)
  else if (k === 'Escape' && clip.value) clip.value = null
  else handled = false
  if (handled) {
    ev.preventDefault()
    ev.stopPropagation()
    // Dialog, menu, dan input rename memegang fokus sendiri.
    if (!confirmDel.value && !menu.value && !edit.value) focusRow()
  }
}

// Seret untuk memindah
const drag = reactive({ from: '' as string, active: false, x: 0, y: 0, over: '' as string, startX: 0, startY: 0 })
function rowDown(ev: PointerEvent, r: Row): void {
  if (ev.button !== 0 || r.root || edit.value) return
  drag.from = r.e.path
  drag.active = false
  drag.startX = ev.clientX
  drag.startY = ev.clientY
  window.addEventListener('pointermove', dragMove)
  window.addEventListener('pointerup', dragUp, { once: true })
  window.addEventListener('keydown', dragKey, true)
}
function dropDirAt(x: number, y: number): string {
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-path]')
  if (!el) return ''
  const p = el.dataset.path!
  return el.dataset.dir === '1' ? p : dirName(p)
}
function dragMove(ev: PointerEvent): void {
  if (!drag.active && Math.hypot(ev.clientX - drag.startX, ev.clientY - drag.startY) < 5) return
  drag.active = true
  drag.x = ev.clientX
  drag.y = ev.clientY
  const dir = dropDirAt(ev.clientX, ev.clientY)
  // Tidak boleh ke dirinya sendiri atau ke dalamnya.
  drag.over = dir && !isInside(dir, drag.from) ? dir : ''
}
function endDrag(): void {
  window.removeEventListener('pointermove', dragMove)
  window.removeEventListener('keydown', dragKey, true)
  drag.active = false
  drag.over = ''
  drag.from = ''
}
function dragUp(): void {
  const { active, over, from } = drag
  endDrag()
  if (active && over && from) void moveTo(from, over)
}
function dragKey(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    window.removeEventListener('pointerup', dragUp)
    endDrag()
  }
}
function rowClick(r: Row, pin: boolean): void {
  if (drag.active) return
  focusPath.value = r.e.path
  if (r.e.dir) { if (!pin) toggle(r.e) }
  else emit('open', r.e.path, !pin)
}

// Rename: pilih nama tanpa ekstensi seperti VS Code.
const vSelect = { mounted: (el: HTMLInputElement) => { el.focus(); const dot = el.value.lastIndexOf('.'); el.setSelectionRange(0, dot > 0 ? dot : el.value.length) } }
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
defineExpose({ init, refresh, reveal, focus: focusRow, newFile: () => startNew('file'), newFolder: () => startNew('folder'), undo: () => undoOp(), loadDir })
</script>

<template>
  <aside class="kx" aria-label="Explorer">
    <div class="kx-sh">
      <span>Explorer</span>
      <span v-if="dirty.length" class="kx-badge">{{ dirty.length }} unsaved</span>
      <span class="kx-sp"></span>
      <button type="button" class="ke-ib" aria-label="New file" title="New file" @click="startNew('file')"><UiIcon name="file-plus" /></button>
      <button type="button" class="ke-ib" aria-label="New folder" title="New folder" @click="startNew('folder')"><UiIcon name="folder-plus" /></button>
      <button type="button" class="ke-ib" aria-label="More Explorer actions" title="More Explorer actions" aria-haspopup="menu" @click="moreMenu"><UiIcon name="more" /></button>
    </div>
    <div ref="treeEl" class="kx-tree" role="tree" aria-label="Files" @keydown="treeKey" @contextmenu.prevent.self="openMenu($event, undefined)">
      <template v-for="(r, i) in rows" :key="r.e.path">
        <div
          v-if="!(edit?.kind === 'rename' && edit.path === r.e.path)"
          :data-row="i" :data-path="r.e.path" :data-dir="r.e.dir ? '1' : '0'" role="treeitem"
          class="kx-row" :class="{ sel: isActive(r), focus: focusPath === r.e.path, root: r.root, cut: clip?.mode === 'cut' && clip.path === r.e.path, drop: drag.over === r.e.path, ign: !r.root && lookup.ignored(r.e.path) }"
          :style="{ paddingLeft: `${(r.root ? 6 : 10) + Math.max(0, r.depth - 1) * 14}px` }"
          :tabindex="i === focusedIndex ? 0 : -1" :aria-level="r.depth + 1" :aria-selected="isActive(r)"
          :aria-expanded="hasKids(r) ? expanded.has(r.e.path) : undefined" :title="r.root ? r.e.path : r.e.name" :aria-label="rowLabel(r)"
          @click="rowClick(r, false)" @dblclick="rowClick(r, true)" @pointerdown="rowDown($event, r)"
          @contextmenu.prevent.stop="openMenu($event, r)" @focus="focusPath = r.e.path"
        >
          <span v-if="r.e.dir" class="kx-caret" aria-hidden="true"><UiIcon name="chevron" :class="{ open: expanded.has(r.e.path) }" /></span>
          <span v-else-if="r.nested.length" class="kx-caret nest" aria-hidden="true" @click.stop="toggle(r.e)" @dblclick.stop><UiIcon name="chevron" :class="{ open: expanded.has(r.e.path) }" /></span>
          <span v-else class="kx-caret" aria-hidden="true"></span>
          <FileIcon v-if="!r.e.dir" :name="r.e.name" />
          <UiIcon v-else-if="!r.root" name="folder" class="kx-dir" />
          <span class="kx-name">{{ r.e.name }}</span>
          <span v-if="r.nested.length && !expanded.has(r.e.path)" class="kx-nest" aria-hidden="true">+ {{ r.nested.length === 1 ? r.nested[0].name : `${r.nested.length} files` }}</span>
          <span v-if="letter(r)" class="kx-gs" :class="`g${letter(r)}`" aria-hidden="true">{{ letter(r) }}</span>
        </div>
        <div v-else class="kx-edit" :style="{ paddingLeft: `${10 + Math.max(0, r.depth - 1) * 14 + 16}px` }">
          <input v-model="editValue" v-select class="kx-input" spellcheck="false" aria-label="New name" :aria-invalid="!!editError" @keydown="editKey" @blur="commitEdit" />
          <p v-if="editError" class="kx-ee" role="alert">{{ editError }}</p>
        </div>
        <div v-if="edit && editAfter(r)" class="kx-edit" :style="{ paddingLeft: `${10 + r.depth * 14 + 16}px` }">
          <input
            v-model="editValue" v-select class="kx-input" spellcheck="false" :placeholder="edit.kind === 'file' ? 'File name' : 'Folder name'"
            :aria-label="edit.kind === 'file' ? 'New file name' : 'New folder name'" :aria-invalid="!!editError" @keydown="editKey" @blur="commitEdit"
          />
          <p v-if="editError" class="kx-ee" role="alert">{{ editError }}</p>
          <p v-else class="kx-ee tip">Enter creates, Esc cancels. {{ edit.kind === 'file' ? 'a/b.php also creates folder a.' : 'a/b also creates folder a.' }}</p>
        </div>
      </template>
      <p v-for="[p, msg] in failed" :key="p" class="kx-err" role="alert">{{ baseName(p) }}: {{ msg }}</p>
      <p v-for="n in gitNotes" :key="n" class="kx-hint kx-git">{{ n }}</p>
      <p v-if="roots.length && rows.length === 1 && !failed.size && children.get(roots[0])?.length === 0" class="kx-hint">This folder is empty. Use New file to start.</p>
    </div>
    <button v-if="roots.length === 1" type="button" class="kx-add" @click="emit('addFolder')">Add folder to workspace…</button>
    <div v-if="drag.active" class="kx-ghost" :style="{ left: drag.x + 12 + 'px', top: drag.y + 8 + 'px' }" aria-hidden="true">
      {{ baseName(drag.from) }}<template v-if="drag.over"> → {{ baseName(drag.over) }}</template>
    </div>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Explorer" @close="closeMenu" />
    <div v-if="confirmDel" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="kx-del-t" @keydown.esc="confirmDel = null; focusRow()">
        <h2 id="kx-del-t">Move {{ confirmDel.name }} to the Recycle Bin?</h2>
        <div v-if="dirtyInDel.length" class="kx-warn" role="note">
          <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M8 2.2 14.4 13.4H1.6z M8 6.4v3.4 M8 11.4v.4"/></svg>
          <div><b>{{ dirtyText.title }}</b><p>{{ dirtyText.tab }}, so you can still save your changes somewhere else.</p></div>
        </div>
        <p>You can restore it from the Recycle Bin, or press Ctrl Z in the Explorer right after.</p>
        <div class="acts">
          <label class="kx-ask"><input v-model="dontAsk" type="checkbox" />Don't ask again</label>
          <button type="button" class="ke-btn" @click="confirmDel = null; focusRow()">Cancel</button>
          <button v-focus type="button" class="ke-btn pri" @click="confirmedDelete">Move to Recycle Bin</button>
        </div>
      </div>
    </div>
      <div v-if="clash" class="ke-scrim">
      <div class="ke-modal" role="dialog" aria-modal="true" aria-labelledby="kx-clash-t" @keydown.esc="clash = null">
        <h2 id="kx-clash-t">{{ baseName(clash.dir) }} already has {{ baseName(clash.from) }}</h2>
        <p>Moving {{ baseName(clash.from) }} from {{ dirLabel(dirName(clash.from)) }} into {{ dirLabel(clash.dir) }}.</p>
        <ul class="kx-clash">
          <li><span class="kx-clash-k">Moving</span> {{ baseName(clash.from) }} · {{ infoText(clash.moving) }}</li>
          <li><span class="kx-clash-k">Already there</span> {{ baseName(clash.from) }} · {{ infoText(clash.existing) }}</li>
        </ul>
        <p class="ke-hint">Replace moves the file that is already there to the Recycle Bin first, so you can get it back.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="clash = null">Cancel</button>
          <button v-focus type="button" class="ke-btn" @click="clashKeepBoth">Keep both</button>
          <button type="button" class="ke-btn danger" @click="clashReplace">Replace</button>
        </div>
      </div>
    </div>
</aside>
</template>

<style scoped>
.kx { grid-row: 1; display: flex; flex-direction: column; min-height: 0; min-width: 0; height: 100%; }
.kx-sh { height: 34px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.kx-sp { flex: 1; }
.kx-badge { height: 18px; padding: 0 6px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--surface2); color: var(--text); font-size: 11px; line-height: 16px; white-space: nowrap; }
.kx-tree { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
.kx-add { flex: none; height: 32px; margin: 8px 10px; padding: 0 12px; border: 1px dashed var(--border-strong); border-radius: 6px; background: none; color: var(--muted); font: 12px var(--font-sans); text-align: left; cursor: pointer; }
.kx-add:hover { background: var(--surface2); color: var(--text); }
.kx-add:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kx-row { display: flex; align-items: center; gap: 4px; height: 22px; padding-right: 8px; color: var(--text); cursor: pointer; white-space: nowrap; user-select: none; }
.kx-row:hover { background: var(--surface2); }
.kx-row.sel { background: color-mix(in srgb, var(--accent) 12%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent); }
.kx-row.root { font-weight: 600; font-size: 12px; }
.kx-row.cut .kx-name { opacity: .55; }
.kx-row.drop { background: color-mix(in srgb, var(--accent) 20%, transparent); box-shadow: inset 0 0 0 1px var(--accent); }
.kx-row:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kx-caret { width: 14px; height: 14px; flex: none; color: var(--muted); }
.kx-caret .open { transform: rotate(90deg); }
.kx-dir { color: var(--muted); }
.kx-caret.nest { cursor: pointer; }
.kx-caret.nest:hover { color: var(--text); }
.kx-name { overflow: hidden; text-overflow: ellipsis; }
.kx-nest { color: var(--faint); font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
.kx-gs { margin-left: auto; padding-left: 8px; font: 500 11px var(--font-mono); }
.kx-gs.gM { color: var(--amber); }
.kx-gs.gU, .kx-gs.gA { color: var(--green); }
.kx-gs.gD, .kx-gs.gC { color: var(--red); }
.kx-gs.gR { color: var(--accent); }
.kx-row.ign .kx-name { color: var(--faint); }
.kx-row.ign .kx-git { border-top: 1px solid var(--border); margin-top: 8px; }
.kx-edit { padding: 1px 8px 1px 0; }
.kx-input { width: 100%; box-sizing: border-box; height: 22px; padding: 0 6px; border: 1px solid var(--accent); border-radius: 3px; background: var(--bg); color: var(--text); font: 13px var(--font-sans); outline: none; }
.kx-input[aria-invalid="true"] { border-color: var(--red); }
.kx-ee { margin: 2px 0 4px; padding: 4px 6px; border-radius: 4px; background: var(--surface2); color: var(--red); font-size: 12px; white-space: normal; }
.kx-ee.tip { background: none; color: var(--muted); }
.kx-err { padding: 8px 14px; color: var(--red); margin: 0; }
.kx-hint { padding: 8px 14px; color: var(--muted); margin: 0; font-size: 12px; }
.kx-ghost { position: fixed; z-index: 80; padding: 3px 8px; border-radius: 4px; background: var(--surface3); border: 1px solid var(--border-strong); font-size: 12px; pointer-events: none; white-space: nowrap; }
/* .ke-modal p memakai dua kelas; aturan di sini harus menang tanpa !important. */
.kx-ask { display: inline-flex; align-items: center; gap: 6px; margin-right: auto; color: var(--muted); font-size: 12px; cursor: pointer; }
.kx-ask input { margin: 0; accent-color: var(--accent); }
.ke-modal .kx-warn { display: flex; gap: 10px; margin: 4px 0 12px; padding: 10px 12px; border-radius: 8px; border: 1px solid color-mix(in srgb, var(--amber) 45%, transparent); background: color-mix(in srgb, var(--amber) 8%, transparent); }
.kx-warn svg { flex: none; margin-top: 1px; color: var(--amber); }
.kx-warn b { font-weight: 600; }
.kx-clash { list-style: none; margin: 8px 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
.kx-clash-k { display: inline-block; min-width: 96px; color: var(--muted); }
</style>
