<script setup lang="ts">
// Settings › Editor (MVP 4). Dipakai di jendela utama (Settings) dan di
// jendela editor (palet › Preferences: Editor Settings). Disimpan di
// localStorage (lihat `settings.ts`); jendela editor yang terbuka ikut berubah.
import { editorSettings as s, setEditorSetting, DEFAULTS, type AutoSave } from './settings'
import SettingRow from '@/components/SettingRow.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'

const sizes = [11, 12, 13, 14, 15, 16, 18, 20]
const autoSaves: { value: AutoSave; label: string }[] = [
  { value: 'off', label: 'Off' },
  { value: 'afterDelay', label: 'Delayed' },
  { value: 'onFocusChange', label: 'On leave' },
]
const idles = [
  { value: '10', label: '10 min' },
  { value: '30', label: '30 min' },
  { value: '60', label: '1 hour' },
  { value: '0', label: 'Never' },
]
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
    <SettingRow label="Font size" desc="Editor and terminal text, in pixels.">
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
    <SettingRow label="Format on save" desc="PHP uses the project formatter (Pint, PHP-CS-Fixer, phpcbf); other files use the language server.">
      <UiToggle label="Format on save" :on="s.formatOnSave" @click="setEditorSetting('formatOnSave', !s.formatOnSave)" />
    </SettingRow>
    <SettingRow label="Auto save" desc="Delayed saves a second after you stop typing; On leave saves when focus leaves the file. Unsaved changes are kept in backups either way.">
      <UiSegmented
        label="Auto save"
        :model-value="s.autoSave"
        :options="autoSaves"
        @update:model-value="setEditorSetting('autoSave', $event as AutoSave)"
      />
    </SettingRow>
    <SettingRow label="Stop idle servers" desc="Language servers use the most memory. Kova stops one when no file of its type has been open for this long, and starts it again when you open one. Never keeps them running until the window closes.">
      <UiSegmented
        label="Stop idle servers"
        :model-value="String(s.stopIdleMinutes)"
        :options="idles"
        @update:model-value="setEditorSetting('stopIdleMinutes', Number($event) as 0 | 10 | 30 | 60)"
      />
    </SettingRow>
    <SettingRow label="Defaults" desc="Font size 13, tab size 4, spaces, no wrap, no format on save, auto save off, stop idle servers after 30 min.">
      <UiButton @click="reset">Reset</UiButton>
    </SettingRow>
  </div>
</template>

<style scoped>
.es { display: flex; flex-direction: column; }
.es-step { display: inline-flex; align-items: center; gap: var(--space-2); }
.es-num { min-width: 28px; text-align: center; font: 500 var(--text-sm) var(--font-mono); color: var(--text); font-variant-numeric: tabular-nums; }
</style>
