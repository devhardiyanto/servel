<script setup lang="ts">
import type { DbKind, EnvField, EnvLine, EnvLink } from '../api'
import { DB_TYPES } from '../connections'
import { previewValue, remoteMapping } from '../envLink'

const props = defineProps<{ rows: EnvLine[]; savedPassword: boolean }>()
const link = defineModel<EnvLink>('link', { required: true })
const kind = defineModel<DbKind>('kind', { required: true })
const password = defineModel<string>('password', { required: true })
const emit = defineEmits<{ back: []; remote: [value: boolean] }>()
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
  <div class="c6 kd-row source-row">
    <span class="kd-tag">Environment</span>
    <span class="kd-mono">{{ link.source.name }} · {{ link.lines.join('–') }}</span>
    <button type="button" class="kd-btn sm" @click="emit('back')">Change source</button>
    <span class="kd-sp"></span>
    <label>Type <select class="kd-input" v-model="kind" @change="remap">
      <option v-for="t in DB_TYPES.filter(t => t.kind)" :key="t.id" :value="t.kind">{{ t.label }}</option>
    </select></label>
  </div>
  <table class="c6 mapping">
    <thead><tr><th>Field</th><th>Environment key</th><th>Value now</th><th>Override</th></tr></thead>
    <tbody>
      <tr v-for="(label, field) in fields" :key="field" v-show="kind !== 'sqlite' || field === 'database' || field === 'url'">
        <td>{{ label }}</td>
        <td><select v-model="link.keys[field]" :aria-label="'Key for ' + label" class="kd-input" :disabled="overridden(field)"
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
  <span class="kd-help c6">Overrides apply only to this connection. Turn one off to use the environment again.</span>
</template>

<style scoped>
.c6 { grid-column: span 6; min-width: 0; }
.source-row { flex-wrap: wrap; }
.source-row label { display: flex; align-items: center; gap: 8px; }
.mapping { width: 100%; table-layout: fixed; text-align: left; border-collapse: collapse; }
.mapping td, .mapping th { border-bottom: 1px solid var(--border); padding: 4px; overflow-wrap: anywhere; }
.mapping th { color: var(--muted); }
.mapping th:first-child, .mapping th:last-child { width: 86px; }
.mapping .kd-input { width: 100%; min-width: 0; }
</style>
