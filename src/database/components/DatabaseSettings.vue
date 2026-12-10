<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { chord } from '@/editor/keys'
import { asDbError, type QueryPreferences } from '../api'
import { defaultQueryPreferences, loadQueryPreferences, queryPreferences, saveQueryPreferences } from '../queryState'
import { shortcutError, shortcutIds, shortcutKey, shortcuts, type Shortcut } from '../databaseShortcuts'
import { confirm } from '../store'

const sections = ['General', 'Editor', 'Query', 'Safety', 'Drivers', 'Keyboard shortcuts'] as const
const recording = ref<Shortcut>()
const error = ref('')
const loading = ref(false)
const saving = ref(false)
const ready = ref(false)
const value = (e: Event) => (e.target as HTMLInputElement).value
const checked = (e: Event) => (e.target as HTMLInputElement).checked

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
    <div class="dq-toolbar"><strong>Settings</strong><span class="kd-sp"></span><span v-if="saving" role="status">Saving…</span>
      <button class="kd-btn sm" type="button" :disabled="saving || !ready" @click="reset">Reset to defaults</button>
    </div>
    <p v-if="loading" class="dq-summary" role="status">Loading settings…</p>
    <p v-if="error" class="dq-notice" role="alert">{{ error }} <button v-if="!ready" class="kd-btn sm" type="button" @click="load">Retry</button></p>
    <div v-if="ready" class="bs-settings">
      <nav aria-label="Settings sections"><a v-for="(section,i) in sections" :key="section" :href="`#bs-settings-${i}`">{{ section }}</a></nav>
      <fieldset :disabled="saving" class="bs-settings-fields">
        <section id="bs-settings-0"><h2>General</h2>
          <label>Theme <select class="kd-input" :value="queryPreferences.theme" @change="save({theme: value($event) as QueryPreferences['theme']})">
            <option value="follow">Follow Kova</option><option value="dark">Dark</option><option value="light">Light</option>
          </select></label>
        </section>
        <section id="bs-settings-1"><h2>Editor</h2>
          <label>Font size <input class="kd-input" type="number" min="10" max="22" :value="queryPreferences.fontSize" @change="save({fontSize: Number(value($event))})"></label>
          <label>Tab size <select class="kd-input" :value="queryPreferences.tabSize" @change="save({tabSize: Number(value($event))})"><option v-for="n in [2,4,8]" :key="n">{{ n }}</option></select></label>
          <label>Autocomplete from metadata <input type="checkbox" :checked="queryPreferences.metadataCompletion" @change="save({metadataCompletion: checked($event)})"></label>
        </section>
        <section id="bs-settings-2"><h2>Query</h2>
          <label>Default page size <input class="kd-input" type="number" min="1" max="1000" :value="queryPreferences.pageSize" @change="save({pageSize: Number(value($event))})"></label>
          <label>History retention per connection <input class="kd-input" type="number" min="0" max="5000" :value="queryPreferences.retention" @change="save({retention: Number(value($event))})"></label>
          <label>Confirm writes <input type="checkbox" :checked="queryPreferences.confirmWrites" @change="save({confirmWrites: checked($event)})"></label>
        </section>
        <section id="bs-settings-3"><h2>Safety</h2>
          <label>Default production unlock duration <select class="kd-input" :value="queryPreferences.unlockMinutes" @change="save({unlockMinutes: Number(value($event))})"><option v-for="n in [5,15,30,60]" :key="n" :value="n">{{ n }} minutes</option></select></label>
        </section>
        <section id="bs-settings-4"><h2>Drivers</h2>
          <dl><dt>MySQL and MariaDB</dt><dd>Built in</dd><dt>PostgreSQL</dt><dd>Built in</dd><dt>SQLite</dt><dd>Built in</dd>
            <dt>Redis</dt><dd>Connection testing</dd><dt>MongoDB</dt><dd>Connection testing</dd></dl>
        </section>
        <section id="bs-settings-5"><h2>Keyboard shortcuts</h2>
          <label v-for="id in shortcutIds" :key="id">{{ shortcuts[id].label }}
            <button type="button" class="kd-btn sm" @click="recording = recording === id ? undefined : id; error = ''"
              @keydown="capture" @blur="recording = undefined"
              :aria-label="`Record shortcut for ${shortcuts[id].label}`">{{ recording === id ? 'Press keys…' : shortcutKey(id,queryPreferences.shortcuts).split('+').join(' ') }}</button>
          </label>
        </section>
      </fieldset>
    </div>
  </section>
</template>
