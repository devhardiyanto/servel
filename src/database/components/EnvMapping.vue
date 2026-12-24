<script setup lang="ts">
import type { DbKind, EnvField, EnvLine, EnvLink } from '../api'
import { DB_TYPES } from '../connections'
import { guessSource, previewValue, remoteMapping } from '../envLink'
import { computed } from 'vue'

const props = defineProps<{ rows: EnvLine[]; savedPassword: boolean }>()
const link = defineModel<EnvLink>('link', { required: true })
const kind = defineModel<DbKind>('kind', { required: true })
const password = defineModel<string>('password', { required: true })
const emit = defineEmits<{ remote: [value: boolean] }>()
const types = DB_TYPES.filter(t => t.kind)
const guess = computed(() => guessSource(kind.value, props.rows, link.value.keys))
// URL hanya tampil bila env-nya punya, supaya tabel sependek desain (KD-C8).
const hasUrl = computed(() => !!link.value.keys.url || props.rows.some(r => /UR[IL]|DSN/i.test(r.key ?? '') || r.value.includes('://')))
function choose(value: DbKind) {
  kind.value = value
  remap()
}
function typeKey(e: KeyboardEvent) {
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
  if (!step) return
  e.preventDefault()
  const index = (types.findIndex(t => t.kind === kind.value) + step + types.length) % types.length
  choose(types[index].kind!)
  ;((e.currentTarget as HTMLElement).children[index] as HTMLElement).focus()
}
const fields: Record<EnvField, string> = { url: 'URL', host: 'Host', port: 'Port', database: 'Database', user: 'User', password: 'Password' }
function overridden(field: EnvField) {
  if (field === 'url') return false
  const value = link.value.overrides?.[field]
  return value != null && value !== false
}
function remap() {
  const { keys, overrides } = link.value
  const host = overrides?.host
  emit('remote', kind.value !== 'sqlite' && (host == null ? remoteMapping(keys, props.rows)
    : !/^(localhost|127\.0\.0\.1|::1)$/i.test(host.trim())))
}
function toggle(field: EnvField) {
  if (field === 'url') return
  const local = link.value.overrides ??= {}
  if (overridden(field)) delete local[field]
  else if (field === 'password') local.password = true
  else if (field === 'port') local.port = 0
  else local[field] = ''
  if (field === 'host') remap()
  if (field === 'password') password.value = ''
}
</script>

<template>
  <div class="c6 kd-f">
    <span id="em-type" class="lb">Type</span>
    <div class="types" role="radiogroup" aria-labelledby="em-type" @keydown="typeKey">
      <button v-for="t in types" :key="t.id" type="button" role="radio" :aria-checked="kind === t.kind" :tabindex="kind === t.kind ? 0 : -1" @click="choose(t.kind!)">
        <span aria-hidden="true">{{ t.initials }}</span>{{ t.label }}</button>
    </div>
    <span class="kd-help">{{ guess ? `Guessed from ${guess}. Change it if the guess is wrong.` : 'Choose the type of this database.' }}</span>
  </div>
  <table class="c6 mapping">
    <thead><tr><th>Field</th><th>Environment key</th><th>Value now</th><th title="Applies only to this connection. Turn it off to use the environment again.">Override</th></tr></thead>
    <tbody>
      <tr v-for="(label, field) in fields" :key="field" v-show="field === 'url' ? hasUrl : kind !== 'sqlite' || field === 'database'">
        <td>{{ label }}</td>
        <td><select v-model="link.keys[field]" :aria-label="'Key for ' + label" class="kd-input mono" :disabled="overridden(field)"
          @change="(field === 'host' || field === 'url') && remap()">
          <option :value="undefined">None</option>
          <option v-if="link.keys[field] && !rows.some(r => r.key === link.keys[field])" :value="link.keys[field]" disabled>{{ link.keys[field] }} (missing)</option>
          <option v-for="row in rows" :key="row.line" :value="row.key">{{ row.key }}</option>
        </select></td>
        <td class="kd-mono">
          <template v-if="field !== 'url' && link.overrides && overridden(field)">
            <input v-if="field === 'password'" v-model="password" type="password" autocomplete="new-password"
              aria-label="Local password" class="kd-input" :placeholder="savedPassword ? 'Saved in keyring' : 'Enter password'" />
            <input v-else-if="field === 'port'" type="number" min="1" max="65535" aria-label="Local port" class="kd-input"
              :value="link.overrides.port || ''" @input="link.overrides.port = Number(($event.target as HTMLInputElement).value)" />
            <input v-else v-model="link.overrides[field]" :aria-label="'Local ' + label" class="kd-input" @input="field === 'host' && remap()" />
          </template>
          <template v-else>{{ field === 'password' && link.keys[field] ? 'hidden' : previewValue(link.keys[field], rows) }}</template>
        </td>
        <td><button v-if="field !== 'url'" type="button" class="kd-tog" role="switch" :aria-label="'Override ' + label"
          :aria-checked="overridden(field)" @click="toggle(field)"></button></td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.c6 { grid-column: span 6; min-width: 0; }
.types { display: flex; flex-wrap: wrap; gap: 6px; }
.types button { display: inline-flex; align-items: center; gap: 7px; height: 30px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--bg); color: var(--text); font: 13px var(--font-sans); }
.types button > span { font: 10px var(--font-mono); color: var(--muted); }
.types button:hover { background: var(--surface2); }
.types button[aria-checked="true"] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
.types button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.mapping { width: 100%; table-layout: fixed; text-align: left; border-collapse: collapse; }
.mapping td, .mapping th { border-bottom: 1px solid var(--border); padding: 5px 8px; overflow-wrap: anywhere; }
.mapping th { color: var(--muted); }
.mapping th:first-child, .mapping th:last-child { width: 86px; }
.mapping .kd-input { width: 100%; min-width: 0; }
</style>
