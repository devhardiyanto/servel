<script setup lang="ts">
// Settings › Editor (MVP 4). Dipakai di jendela utama (Settings) dan di
// jendela editor (palet › Preferences: Editor Settings). Disimpan di
// localStorage (lihat `settings.ts`); jendela editor yang terbuka ikut berubah.
import { editorSettings as s, setEditorSetting, DEFAULTS, type AutoSave } from './settings'

const sizes = [11, 12, 13, 14, 15, 16, 18, 20]
const autoSaves: { id: AutoSave; label: string }[] = [
  { id: 'off', label: 'Off' },
  { id: 'afterDelay', label: 'After a short delay' },
  { id: 'onFocusChange', label: 'When focus leaves the file' },
]
function reset(): void {
  for (const k of Object.keys(DEFAULTS) as (keyof typeof DEFAULTS)[]) setEditorSetting(k, DEFAULTS[k] as never)
}
</script>

<template>
  <div class="es">
    <label class="es-row">
      <span class="es-l">Font size<small>Editor and terminal text, in pixels.</small></span>
      <select class="es-sel" :value="s.fontSize" @change="setEditorSetting('fontSize', Number(($event.target as HTMLSelectElement).value))">
        <option v-for="n in sizes" :key="n" :value="n">{{ n }}</option>
      </select>
    </label>
    <label class="es-row">
      <span class="es-l">Tab size<small>Columns per indent level.</small></span>
      <select class="es-sel" :value="s.tabSize" @change="setEditorSetting('tabSize', Number(($event.target as HTMLSelectElement).value))">
        <option v-for="n in [2, 4, 8]" :key="n" :value="n">{{ n }}</option>
      </select>
    </label>
    <label class="es-row">
      <span class="es-l">Indent with spaces<small>Off: Tab inserts a tab character.</small></span>
      <input type="checkbox" class="es-cb" :checked="s.insertSpaces" @change="setEditorSetting('insertSpaces', ($event.target as HTMLInputElement).checked)" />
    </label>
    <label class="es-row">
      <span class="es-l">Word wrap<small>Wrap long lines at the window edge (Alt Z).</small></span>
      <input type="checkbox" class="es-cb" :checked="s.wordWrap" @change="setEditorSetting('wordWrap', ($event.target as HTMLInputElement).checked)" />
    </label>
    <label class="es-row">
      <span class="es-l">Format on save<small>PHP uses the project formatter (Pint, PHP-CS-Fixer, phpcbf), other files the language server.</small></span>
      <input type="checkbox" class="es-cb" :checked="s.formatOnSave" @change="setEditorSetting('formatOnSave', ($event.target as HTMLInputElement).checked)" />
    </label>
    <label class="es-row">
      <span class="es-l">Auto save<small>Unsaved changes are kept in backups either way.</small></span>
      <select class="es-sel" :value="s.autoSave" @change="setEditorSetting('autoSave', ($event.target as HTMLSelectElement).value as AutoSave)">
        <option v-for="a in autoSaves" :key="a.id" :value="a.id">{{ a.label }}</option>
      </select>
    </label>
    <div class="es-foot"><button type="button" class="es-reset" @click="reset">Reset to defaults</button></div>
  </div>
</template>

<style scoped>
.es { display: flex; flex-direction: column; gap: 2px; }
.es-row { display: flex; align-items: center; gap: 16px; min-height: 44px; padding: 4px 0; border-bottom: 1px solid var(--border); }
.es-l { flex: 1; display: flex; flex-direction: column; gap: 2px; color: var(--text); font-size: 13px; }
.es-l small { color: var(--muted); font-size: 12px; }
.es-sel { min-width: 120px; height: 28px; padding: 0 6px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--bg); color: var(--text); font: 13px var(--font-sans); }
.es-cb { width: 16px; height: 16px; accent-color: var(--accent); }
.es-sel:focus-visible, .es-cb:focus-visible, .es-reset:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.es-foot { padding-top: 10px; }
.es-reset { height: 26px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--surface2); color: var(--text); font: 500 12px var(--font-sans); cursor: pointer; }
.es-reset:hover { background: var(--surface3); }
</style>
