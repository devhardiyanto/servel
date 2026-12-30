<script setup lang="ts">
// Settings › Editor (canvas W4). Dipakai di jendela utama (Settings) dan di
// jendela editor (palet › Preferences: Editor Settings). Disimpan di
// localStorage (lihat `settings.ts`); jendela editor yang terbuka ikut berubah.
import { editorSettings as s, setEditorSetting, DEFAULTS, LARGE_FILE_MB, type AutoSave, type IdleMinutes } from './settings'
import SettingRow from '@/components/SettingRow.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'

const sizes = [11, 12, 13, 14, 15, 16, 18, 20]
const autoSaves: { value: AutoSave; label: string }[] = [
  { value: 'off', label: 'Off' },
  { value: 'afterDelay', label: 'After delay' },
  { value: 'onFocusChange', label: 'On focus change' },
]
const idles = [
  { value: '15', label: '15 min' },
  { value: '30', label: '30 min' },
  { value: '60', label: '1 hour' },
  { value: '0', label: 'Never' },
]
const larges = LARGE_FILE_MB.map((n) => ({ value: String(n), label: `${n} MB` }))
function stepFont(d: number): void {
  const i = sizes.indexOf(s.fontSize)
  const next = sizes[Math.min(sizes.length - 1, Math.max(0, (i < 0 ? 2 : i) + d))]
  if (next) setEditorSetting('fontSize', next)
}
function reset(): void {
  for (const k of Object.keys(DEFAULTS) as (keyof typeof DEFAULTS)[]) setEditorSetting(k, DEFAULTS[k] as never)
}
</script>

<template>
  <div class="es">
    <div class="section-block">
      <h2 class="section-title">Editor</h2>
      <SettingRow label="Font size" desc="JetBrains Mono, used in the editor and the terminal.">
        <div class="es-step" role="group" aria-label="Font size">
          <UiButton size="sm" :disabled="s.fontSize <= sizes[0]!" aria-label="Smaller" @click="stepFont(-1)">−</UiButton>
          <span class="es-num" aria-live="polite">{{ s.fontSize }}</span>
          <UiButton size="sm" :disabled="s.fontSize >= sizes[sizes.length - 1]!" aria-label="Larger" @click="stepFont(1)">+</UiButton>
        </div>
      </SettingRow>
      <SettingRow label="Tab size" desc="Columns per indent level.">
        <UiSegmented
          label="Tab size"
          :model-value="String(s.tabSize)"
          :options="[{ value: '2', label: '2' }, { value: '4', label: '4' }, { value: '8', label: '8' }]"
          @update:model-value="setEditorSetting('tabSize', Number($event))"
        />
      </SettingRow>
      <SettingRow label="Indent with spaces" desc="Off: Tab inserts a tab character.">
        <UiToggle label="Indent with spaces" :on="s.insertSpaces" @click="setEditorSetting('insertSpaces', !s.insertSpaces)" />
      </SettingRow>
      <SettingRow label="Word wrap" desc="Wrap long lines at the window edge (Alt Z).">
        <UiToggle label="Word wrap" :on="s.wordWrap" @click="setEditorSetting('wordWrap', !s.wordWrap)" />
      </SettingRow>
      <SettingRow label="Auto save" desc="Off: Ctrl S saves. After delay saves 1 second after you stop typing.">
        <UiSegmented label="Auto save" :model-value="s.autoSave" :options="autoSaves" @update:model-value="setEditorSetting('autoSave', $event as AutoSave)" />
      </SettingRow>
      <SettingRow label="Format on save" desc="PHP uses the project formatter (Pint, PHP-CS-Fixer or phpcbf); other files use the language server. Without a formatter nothing changes.">
        <UiToggle label="Format on save" :on="s.formatOnSave" @click="setEditorSetting('formatOnSave', !s.formatOnSave)" />
      </SettingRow>
      <SettingRow label="Confirm before moving to the Recycle Bin" desc="Turns the question in Explorer back on after &quot;Don't ask again&quot;.">
        <UiToggle label="Confirm before moving to the Recycle Bin" :on="s.confirmDelete" @click="setEditorSetting('confirmDelete', !s.confirmDelete)" />
      </SettingRow>
      <SettingRow label="Open last files" desc="Reopens the tabs you had when the window closed. Unsaved changes always come back.">
        <UiToggle label="Open last files" :on="s.openLastFiles" @click="setEditorSetting('openLastFiles', !s.openLastFiles)" />
      </SettingRow>
    </div>
    <div class="section-block">
      <h2 class="section-title">Language servers</h2>
      <SettingRow label="Stop idle servers after" desc="A stopped server starts again when you open a file it handles.">
        <UiSegmented
          label="Stop idle servers after" :model-value="String(s.stopIdleMinutes)" :options="idles"
          @update:model-value="setEditorSetting('stopIdleMinutes', Number($event) as IdleMinutes)"
        />
      </SettingRow>
      <SettingRow label="Large files" desc="Files over this size open without highlighting and language servers.">
        <UiSegmented label="Large files" :model-value="String(s.largeFileMb)" :options="larges" @update:model-value="setEditorSetting('largeFileMb', Number($event))" />
      </SettingRow>
    </div>
    <div class="es-foot">
      <p>Settings in a project's .code-workspace or .vscode/settings.json win over these. Shortcuts follow VS Code.</p>
      <UiButton @click="reset">Reset to defaults</UiButton>
    </div>
  </div>
</template>

<style scoped>
.es { grid-column: 1 / -1; width: 100%; max-width: 860px; display: flex; flex-direction: column; gap: var(--space-6); }
:global(.settings-content--cards) .es { gap: calc(var(--space-8) + var(--space-2)); }
.es-foot { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-3); }
.es-foot p { flex: 1 1 260px; margin: 0; color: var(--muted); font-size: var(--text-xs); }
.es-step { display: inline-flex; align-items: center; gap: var(--space-2); }
.es-num { min-width: 28px; text-align: center; font: 500 var(--text-sm) var(--font-mono); color: var(--text); font-variant-numeric: tabular-nums; }
</style>
<style scoped src="../components/settings/sections.css"></style>
