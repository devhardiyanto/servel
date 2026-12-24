<script setup lang="ts">
// Settings Kova Database (KD-X3). Perubahan langsung tersimpan.
import { onMounted, ref } from 'vue'
import { chord } from '@/editor/keys'
import { asDbError, type QueryPreferences } from '../api'
import { defaultQueryPreferences, loadQueryPreferences, queryPreferences, saveQueryPreferences } from '../queryState'
import { shortcutError, shortcutIds, shortcutKey, shortcuts, type Shortcut } from '../databaseShortcuts'
import { confirm } from '../store'
import { UNLOCK_MINUTES } from '../timing'

const sections = ['General', 'Editor', 'Query', 'Safety', 'Drivers', 'Keyboard shortcuts'] as const
const recording = ref<Shortcut>()
const error = ref('')
const loading = ref(false)
const saving = ref(false)
const ready = ref(false)
const value = (e: Event) => (e.target as HTMLInputElement).value
const current = ref(0)
const drivers = ['MySQL and MariaDB', 'PostgreSQL', 'SQLite', 'SQL Server', 'Redis', 'MongoDB']

function show(index: number): void {
  current.value = index
  document.getElementById(`bs-settings-${index}`)?.scrollIntoView({ block: 'nearest' })
}

async function load(): Promise<void> {
  loading.value = true
  error.value = ''
  try { await loadQueryPreferences(); ready.value = true }
  catch (e) { error.value = asDbError(e).message }
  finally { loading.value = false }
}

async function save(patch: Partial<QueryPreferences>): Promise<void> {
  if (saving.value) return
  saving.value = true
  error.value = ''
  try { await saveQueryPreferences(patch) }
  catch (e) { error.value = asDbError(e).message }
  finally { saving.value = false }
}

function capture(e: KeyboardEvent): void {
  const id = recording.value
  if (!id || ['Alt', 'Shift', 'Control', 'Meta', 'Tab'].includes(e.key)) return
  e.preventDefault()
  e.stopPropagation()
  if (e.key === 'Escape') { recording.value = undefined; return }
  const key = chord(e)
  error.value = shortcutError(id,key,queryPreferences.value.shortcuts)
  if (!error.value) {
    recording.value = undefined
    void save({ shortcuts: { ...queryPreferences.value.shortcuts, [id]: key } })
  }
}

async function reset(): Promise<void> {
  if (!(await confirm({ title: 'Reset database settings?', body: 'Restore the default appearance, query, safety and keyboard settings.', action: 'Reset to defaults' }))) return
  await save({ ...defaultQueryPreferences(), snippets: queryPreferences.value.snippets })
}

onMounted(() => { void load() })
</script>

<template>
  <section class="bs-shell">
    <p v-if="loading && !ready" class="bd-note kd-row" role="status"><span class="kd-spin" aria-hidden="true"></span>Loading settings…</p>
    <p v-if="error" class="dq-notice" role="alert">{{ error }} <button v-if="!ready" class="kd-btn sm" type="button" @click="load">Retry</button></p>
    <div v-if="ready" class="bs-settings">
      <nav aria-label="Settings sections">
        <button v-for="(section,i) in sections" :key="section" type="button" :aria-current="current === i || undefined" @click="show(i)">{{ section }}</button>
        <span class="kd-sp"></span>
        <span class="kd-help bs-saving" role="status">{{ saving ? 'Saving…' : '' }}</span>
        <button class="kd-btn sm quiet" type="button" :disabled="saving" @click="reset">Reset to defaults</button>
      </nav>
      <fieldset :disabled="saving" class="bs-settings-fields"><div class="bs-cols"><div>
        <section id="bs-settings-0"><h2>General</h2><div class="kd-card">
          <div class="bs-set"><label for="st-theme"><b>Theme</b><span class="kd-help">Follows the Kova app</span></label>
            <select id="st-theme" class="kd-input" :value="queryPreferences.theme" @change="save({theme: value($event) as QueryPreferences['theme']})">
              <option value="follow">Follow Kova</option><option value="dark">Dark</option><option value="light">Light</option></select></div>
          <div class="bs-set"><label for="st-start"><b>On start</b><span class="kd-help">Unsaved SQL is skipped</span></label>
            <select id="st-start" class="kd-input wide" :value="queryPreferences.onStart" @change="save({onStart: value($event) as QueryPreferences['onStart']})">
              <option value="tabs">Reopen last tabs</option><option value="welcome">Welcome tab</option></select></div>
        </div></section>
        <section id="bs-settings-1"><h2>Editor</h2><div class="kd-card">
          <div class="bs-set"><label for="st-font"><b>Font size</b><span class="kd-help">Editor and grid</span></label>
            <input id="st-font" class="kd-input num" type="number" min="10" max="22" :value="queryPreferences.fontSize" @change="save({fontSize: Number(value($event))})"></div>
          <div class="bs-set"><span><b>Tab size</b></span>
            <div id="st-tab" class="kd-seg" role="group" aria-label="Tab size"><button v-for="n in [2,4,8]" :key="n" type="button" :aria-pressed="queryPreferences.tabSize === n" @click="save({tabSize: n})">{{ n }}</button></div></div>
          <div class="bs-set"><label for="st-meta"><b>Autocomplete from metadata</b><span class="kd-help">Tables, columns, aliases</span></label>
            <button id="st-meta" type="button" role="switch" class="kd-tog" :aria-checked="queryPreferences.metadataCompletion" @click="save({metadataCompletion: !queryPreferences.metadataCompletion})"></button></div>
        </div></section>
        <section id="bs-settings-2"><h2>Query</h2><div class="kd-card">
          <div class="bs-set"><label for="st-page"><b>Rows per page</b><span class="kd-help">Loaded at a time in results</span></label>
            <input id="st-page" class="kd-input num" type="number" min="1" max="1000" :value="queryPreferences.pageSize" @change="save({pageSize: Number(value($event))})"></div>
          <div class="bs-set"><label for="st-hist"><b>History retention</b><span class="kd-help">Kept per connection, 0 is off</span></label>
            <input id="st-hist" class="kd-input num" type="number" min="0" max="5000" :value="queryPreferences.retention" @change="save({retention: Number(value($event))})"></div>
          <div class="bs-set"><label for="st-conf"><b>Confirm writes</b><span class="kd-help">Preview before UPDATE and DELETE run</span></label>
            <button id="st-conf" type="button" role="switch" class="kd-tog" :aria-checked="queryPreferences.confirmWrites" @click="save({confirmWrites: !queryPreferences.confirmWrites})"></button></div>
        </div></section>
        </div><div>
        <section id="bs-settings-3"><h2>Safety defaults</h2><div class="kd-card">
          <div class="bs-set"><label for="st-remote"><b>Remote connections start read-only</b><span class="kd-help">New ones start as production</span></label>
            <button id="st-remote" type="button" role="switch" class="kd-tog" :aria-checked="queryPreferences.remoteReadOnly" @click="save({remoteReadOnly: !queryPreferences.remoteReadOnly})"></button></div>
          <div class="bs-set"><label for="st-unlock"><b>Unlock duration</b><span class="kd-help">Production writes</span></label>
            <select id="st-unlock" class="kd-input" :value="queryPreferences.unlockMinutes" @change="save({unlockMinutes: Number(value($event))})"><option v-for="n in UNLOCK_MINUTES" :key="n" :value="n">{{ n }} minutes</option></select></div>
        </div></section>
        <section id="bs-settings-4"><h2>Drivers</h2><div class="kd-card tight">
          <div v-for="name in drivers" :key="name" class="bs-set"><span>{{ name }}</span><span class="kd-tag ok">built in</span></div>
        </div></section>
        <section id="bs-settings-5"><h2>Keyboard shortcuts</h2><div class="kd-card tight">
          <div v-for="id in shortcutIds" :key="id" class="bs-set"><span>{{ shortcuts[id].label }}</span>
            <button type="button" class="kd-btn sm" :title="recording === id ? 'Press the new keys, or Escape to cancel' : 'Click, then press the new keys'" @click="recording = recording === id ? undefined : id; error = ''"
              @keydown="capture" @blur="recording = undefined"
              :aria-label="`Record shortcut for ${shortcuts[id].label}`">{{ recording === id ? 'Press keys…' : shortcutKey(id,queryPreferences.shortcuts).split('+').join(' ') }}</button></div>
        </div></section>
      </div></div></fieldset>
    </div>
  </section>
</template>
