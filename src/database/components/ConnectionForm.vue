<script setup lang="ts">
// New/Edit connection langkah 2 (KD-C3, C4): General, SSL, Tunnel / Proxy.
// Test connection mencoba seluruh rute dan menampilkan hasil per langkah.
// Password tidak pernah dibaca kembali dari keyring; kosong = tetap.
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import EnvMapping from './EnvMapping.vue'
import ProjectPicker from './ProjectPicker.vue'
import Modal from './Modal.vue'
import Icon from './Icon.vue'
import TestSteps from './TestSteps.vue'
import ConnectionAdvanced from './ConnectionAdvanced.vue'
import ConnectionSsl from './ConnectionSsl.vue'
import ConnectionTunnel from './ConnectionTunnel.vue'
import {
  asDbError, dbEnvSave, dbEnvTest, type EnvLink, type EnvLine, type SshHost, dbSaveConnection, dbTestConnection, type Connection, type ConnectionInput, type DbError, type Secrets, type TestResult,
} from '../api'
import { cleanAdvanced, COLORS, colorCss, groupNames, isLocalHost, isRemote, parseConnectionUrl, typeFor, validateAdvanced, validateInput, withAdvanced } from '../connections'
import { remoteMapping } from '../envLink'
import { queryPreferences } from '../queryState'
import { confirmSshHost, db, type FormSection } from '../store'

const props = defineProps<{ initial: ConnectionInput; existing: Connection | null; section: FormSection; isNew: boolean; env?: { project: string; link: EnvLink; rows: EnvLine[]; pending?: Secrets } }>()
const emit = defineEmits<{ back: []; changeSource: [input: ConnectionInput, link: EnvLink, pending: Secrets]; close: []; saved: [conn: Connection, connect: boolean] }>()

const form = reactive<ConnectionInput>(JSON.parse(JSON.stringify(props.initial)) as ConnectionInput)
const link = ref<EnvLink | undefined>(props.env && JSON.parse(JSON.stringify(props.env.link)))
const autoTls = computed(() => !!link.value && ['redis', 'mongodb'].includes(form.kind))
watch(() => form.kind, kind => {
  if (kind === 'sqlite') {
    form.tunnel = null
    if (link.value) {
      const { database, url } = link.value.keys
      link.value.keys = { database, url }
      link.value.overrides = { database: link.value.overrides?.database }
    }
  }
  if (autoTls.value && form.tls === 'off') form.tls = 'prefer'
}, { immediate: true })
const tab = ref<FormSection>(props.section)
const password = ref(props.env?.pending?.password ?? '')
const pwTouched = ref(false)
const sshSecret = ref(props.env?.pending?.tunnelSecret ?? '')
const sshTouched = ref(props.env?.pending?.tunnelSecret != null)
const url = ref('')
const urlError = ref('')
const newGroup = ref(false)
const portText = ref(form.port === null ? '' : String(form.port))

const testing = ref<'all' | 'tunnel' | null>(null)
const result = ref<TestResult | null>(null)
const resultFor = ref<'all' | 'tunnel'>('all')
const saving = ref(false)
const saveError = ref<DbError | null>(null)
const showErrors = ref(false)

const type = computed(() => typeFor(form.kind))
const isWindowsHost = navigator.userAgent.includes('Windows')
const windowsAuth = computed(() => form.kind === 'mssql' && !!form.advanced?.windowsAuth)
const isFile = computed(() => form.kind === 'sqlite')
const groups = computed(() => groupNames(db.connections))
const invalid = computed(() => {
  const advanced = validateAdvanced(form.advanced)
  if (advanced) return advanced
  if (!link.value) return validateInput(form)
  const { overrides, keys } = link.value
  if (form.kind === 'mongodb' && keys.url && (form.tunnel || Object.values(overrides ?? {}).some(v => v != null && v !== false))) {
    return 'Map individual MongoDB fields before using SSH or overrides.'
  }
  if (!Object.values(keys).some(Boolean)) return 'Choose at least one environment key.'
  if (overrides?.password && !password.value && !props.existing?.link?.overrides?.password) return 'Enter a password override.'
  if (overrides?.port != null && (!Number.isInteger(overrides.port) || overrides.port < 1 || overrides.port > 65535)) return 'Port must be a number from 1 to 65535.'
  return validateInput({ ...form, host: overrides?.host ?? 'env', database: overrides?.database ?? 'env', port: null })
})
// Koneksi baru ke komputer lain dimulai terkunci (KD-X3), sampai saklarnya disentuh.
const productionTouched = ref(false)
const remote = computed(() => {
  if (!link.value) return isRemote(form)
  const host = link.value.overrides?.host
  return form.kind !== 'sqlite' && (host == null ? remoteMapping(link.value.keys, props.env?.rows ?? []) : !isLocalHost(host))
})
watch(remote, (value) => { if (!link.value && props.isNew && !productionTouched.value) form.production = value && queryPreferences.value.remoteReadOnly })
const productionHelp = computed(() => {
  if (!props.isNew || productionTouched.value) return 'Read-only until you unlock writes for a few minutes. Red tag everywhere this connection shows.'
  if (form.production) return 'On because the host is on another computer. Writes stay locked until you unlock them for a few minutes.'
  return remote.value ? 'Off. Turn it on to keep writes locked until you unlock them.' : 'Off because the host is on this computer. Remote hosts start on.'
})
const title = computed(() => (props.isNew && props.env ? `Add connection from ${props.env.project} env` : props.isNew ? `New ${type.value.label} connection` : `Edit ${props.existing?.name ?? form.name}`))

const SECTIONS: { id: FormSection; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'ssl', label: 'SSL' },
  { id: 'tunnel', label: 'Tunnel / Proxy' },
  { id: 'advanced', label: 'Advanced' },
]

function setPort(v: string): void {
  portText.value = v
  const n = Number(v.trim())
  form.port = v.trim() === '' ? null : Number.isFinite(n) ? n : NaN
}

function applyUrl(): void {
  urlError.value = ''
  if (!url.value.trim()) return
  const p = parseConnectionUrl(url.value)
  if (!p) { urlError.value = 'Kova cannot read this URL. Example: postgres://user@host:5432/db'; return }
  if (p.kind !== form.kind) { urlError.value = `This is a ${typeFor(p.kind).label} URL. Go back and pick ${typeFor(p.kind).label}, or paste a ${type.value.label} URL.`; return }
  form.host = p.host
  if (p.port !== null) setPort(String(p.port))
  if (p.user) form.user = p.user
  form.database = p.database
  if (p.password !== null) { password.value = p.password; pwTouched.value = true }
  if (!form.name.trim()) form.name = p.database || p.host
  url.value = ''
}

async function browseFile(): Promise<void> {
  const p = await openDialog({ title: 'Choose SQLite database', multiple: false, directory: false, filters: [{ name: 'SQLite', extensions: ['sqlite', 'sqlite3', 'db', 'db3'] }, { name: 'All files', extensions: ['*'] }] })
  if (typeof p === 'string') {
    form.database = p
    if (!form.name.trim()) form.name = p.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') ?? ''
  }
}

function secrets(): Secrets {
  const local = link.value?.overrides?.password ? password.value || null : null
  return { password: link.value ? local : pwTouched.value ? password.value : null, tunnelSecret: sshTouched.value ? sshSecret.value : null }
}

function cleanInput(): ConnectionInput {
  return { ...form, name: form.name.trim(), host: form.host.trim(), group: form.group?.trim() || null, advanced: cleanAdvanced(form.advanced, form.kind) }
}

let testRevision = 0
function invalidateTest(): void {
  testRevision++
  result.value = null
  testing.value = null
  saveError.value = null
}
watch([form, link, password, pwTouched, sshSecret, sshTouched, portText], invalidateTest, { deep: true, flush: 'sync' })
onBeforeUnmount(invalidateTest)

async function test(which: 'all' | 'tunnel'): Promise<void> {
  invalidateTest()
  const revision = testRevision
  testing.value = which
  resultFor.value = which
  try {
    const input = cleanInput()
    const credentials = secrets()
    if (link.value && invalid.value) { showErrors.value = true; return }
    const run = (trust?: SshHost) => link.value
      ? dbEnvTest(input, link.value, credentials, which === 'tunnel', trust)
      : dbTestConnection(input, credentials, which === 'tunnel', trust)
    let response = await run()
    if (revision !== testRevision) return
    const host = response.error?.sshHost
    if (host && await confirmSshHost(host) && revision === testRevision) {
      response = await run(host)
    }
    if (revision === testRevision) result.value = response
  } catch (e) {
    if (revision === testRevision) result.value = { ok: false, serverVersion: null, steps: [], error: asDbError(e) }
  } finally {
    if (revision === testRevision) testing.value = null
  }
}

const totalMs = computed(() => result.value?.steps.reduce((n, s) => n + s.ms, 0) ?? 0)

async function save(andConnect: boolean): Promise<void> {
  showErrors.value = true
  if (invalid.value) return
  saving.value = true
  saveError.value = null
  try {
    const c = link.value ? await dbEnvSave(cleanInput(), link.value, secrets())
      : await dbSaveConnection(cleanInput(), secrets())
    emit('saved', c, andConnect)
  } catch (e) {
    saveError.value = asDbError(e)
  } finally {
    saving.value = false
  }
}

function changeSource() {
  if (!link.value || !props.env) return
  emit('changeSource', cleanInput(), link.value, secrets())
}

const errFor = (field: 'name' | 'host' | 'port' | 'file' | 'ssh') => {
  if (!showErrors.value || !invalid.value) return false
  const m = invalid.value
  return (field === 'name' && /name/.test(m)) || (field === 'host' && /Enter the host/.test(m)) || (field === 'port' && /Port/.test(m))
    || (field === 'file' && /file/.test(m) && isFile.value) || (field === 'ssh' && /SSH|key/.test(m))
}
</script>

<template>
  <Modal :title="title" :width="env ? '940px' : '760px'" @close="!saving && emit('close')">
    <template #lead>
      <button v-if="isNew && !env" type="button" class="kd-ib" aria-label="Back to types" title="Back to types" @click="emit('back')"><Icon name="back" /></button>
      <span v-if="!env" class="cf-ini" aria-hidden="true">{{ type.initials }}</span>
    </template>
    <template #head>
      <span class="kd-help">{{ [env && `Environment · ${env.link.source.name}`, isNew && 'Step 2 of 2'].filter(Boolean).join(' · ') }}</span>
    </template>

    <div class="cf" :inert="saving">
      <nav class="cf-tabs" aria-label="Sections" role="tablist" aria-orientation="vertical">
        <button
          v-for="s in SECTIONS" :key="s.id" type="button" role="tab" :aria-selected="tab === s.id" :class="{ on: tab === s.id }"
          :disabled="['ssl', 'tunnel'].includes(s.id) && isFile" :title="s.id === 'tunnel' && isFile ? 'SQLite opens a local file, so it has no tunnel' : undefined" @click="tab = s.id"
        >{{ s.label }}<span v-if="s.id === 'tunnel' && form.tunnel" class="cf-on" role="img" aria-label="on"></span></button>
      </nav>

      <form class="cf-body" role="tabpanel" @submit.prevent="save(true)">
        <template v-if="tab === 'general'">
          <EnvMapping v-if="env && link" v-model:link="link" v-model:kind="form.kind" v-model:password="password"
            :rows="env.rows" :saved-password="!!existing?.link?.overrides?.password"
            @remote="form.production = !!existing?.production || $event && queryPreferences.remoteReadOnly" />
          <div class="kd-f" :class="env ? 'c2' : 'c3'">
            <label for="cf-name">Name</label>
            <input id="cf-name" v-model="form.name" data-autofocus class="kd-input" type="text" spellcheck="false" :aria-invalid="errFor('name')" />
          </div>
          <div class="kd-f" :class="env ? 'c2' : 'c3'">
            <span class="lb" id="cf-color">Color</span>
            <div class="cf-sws" role="radiogroup" aria-labelledby="cf-color">
              <button
                v-for="c in COLORS" :key="c" type="button" role="radio" :aria-checked="form.color === c" :aria-label="`Color ${c}`" :title="c"
                :style="{ background: colorCss(c, '') }" :class="{ on: form.color === c }" @click="form.color = c"
              ></button>
            </div>
          </div>

          <div v-if="form.kind === 'mssql'" class="kd-f c6">
            <label for="cf-auth">Sign in with</label>
            <select id="cf-auth" class="kd-input" :value="windowsAuth ? 'windows' : 'sql'" aria-describedby="cf-auth-h" @change="form.advanced = withAdvanced(form.advanced, { windowsAuth: ($event.target as HTMLSelectElement).value === 'windows' })">
              <option value="sql">SQL Server login</option>
              <option value="windows" :disabled="!isWindowsHost && !windowsAuth">Windows account{{ isWindowsHost ? '' : ' (Kova on Windows only)' }}</option>
            </select>
            <span v-if="windowsAuth" id="cf-auth-h" class="kd-help" :class="{ bad: !isWindowsHost }">{{ isWindowsHost ? 'Leave the user empty to use the account signed in to this computer, or enter DOMAIN\\name and its password.' : 'This works only when Kova runs on Windows. Choose SQL Server login on this computer.' }}</span>
          </div>

          <template v-if="isFile && !env">
            <div class="kd-f c6">
              <label for="cf-file">Database file</label>
              <div class="kd-row">
                <input id="cf-file" v-model="form.database" class="kd-input mono" type="text" spellcheck="false" placeholder="/home/dev/data/app.db" :aria-invalid="errFor('file')" />
                <button type="button" class="kd-btn" @click="browseFile">Browse…</button>
              </div>
            </div>
          </template>
          <template v-else-if="!env">
            <div class="kd-f c4">
              <label for="cf-host">Host</label>
              <input id="cf-host" v-model="form.host" class="kd-input mono" type="text" spellcheck="false" :aria-invalid="errFor('host')" />
            </div>
            <div class="kd-f c2">
              <label for="cf-port">Port</label>
              <input id="cf-port" :value="portText" class="kd-input mono" type="text" inputmode="numeric" :placeholder="String(type.defaultPort ?? '')" :aria-invalid="errFor('port')" @input="setPort(($event.target as HTMLInputElement).value)" />
            </div>
            <div class="kd-f c3">
              <label for="cf-user">User</label>
              <input id="cf-user" v-model="form.user" class="kd-input mono" type="text" spellcheck="false" autocomplete="off" :placeholder="windowsAuth ? 'Signed-in account' : ''" />
            </div>
            <div class="kd-f c3">
              <label for="cf-pw">Password</label>
              <input
                id="cf-pw" v-model="password" class="kd-input" type="password" autocomplete="new-password"
                :placeholder="existing?.hasPassword && !pwTouched ? 'Saved in the system keyring' : ''" @input="pwTouched = true"
              />
            </div>
            <div class="kd-f c3">
              <label for="cf-db">Database</label>
              <input id="cf-db" v-model="form.database" class="kd-input mono" type="text" spellcheck="false" placeholder="All databases" />
            </div>
          </template>

          <div class="kd-f" :class="env ? 'c2' : 'c3'">
            <label for="cf-group">Group</label>
            <input v-if="newGroup" id="cf-group" v-model="form.group" class="kd-input" type="text" placeholder="Group name" @keydown.esc.stop="newGroup = false; form.group = 'Saved'" />
            <select v-else id="cf-group" class="kd-input" :value="form.group ?? 'Saved'" @change="($event.target as HTMLSelectElement).value === '__new' ? (newGroup = true, form.group = '') : (form.group = ($event.target as HTMLSelectElement).value)">
              <option v-for="g in groups" :key="g" :value="g">{{ g }}</option>
              <option v-if="form.group && !groups.includes(form.group)" :value="form.group">{{ form.group }}</option>
              <option value="__new">New group…</option>
            </select>
          </div>

          <ProjectPicker v-if="!link" v-model="form.projectId" />

          <div class="kd-check c6">
            <button
              id="cf-prod" type="button" role="switch" class="kd-tog" :aria-checked="form.production" aria-describedby="cf-prod-h"
              @click="form.production = !form.production; productionTouched = true"
            ></button>
            <span class="cf-sw">
              <label for="cf-prod"><b>Production connection</b></label>
              <span id="cf-prod-h" class="kd-help">{{ productionHelp }}</span>
            </span>
          </div>

          <div v-if="!isFile && !env" class="kd-f c6">
            <label for="cf-url">Or paste a URL</label>
            <input
              id="cf-url" v-model="url" class="kd-input mono" type="text" spellcheck="false" :placeholder="`${form.kind === 'postgres' ? 'postgres' : form.kind}://user@host:${type.defaultPort}/db`"
              :aria-invalid="!!urlError" aria-describedby="cf-url-h" @change="applyUrl" @keydown.enter.prevent="applyUrl"
            />
            <span id="cf-url-h" class="kd-help" :class="{ bad: urlError }">{{ urlError || 'Kova fills the fields above from the URL. The password goes to the keyring, not the file.' }}</span>
          </div>
        </template>

        <ConnectionSsl v-else-if="tab === 'ssl'" v-model:tls="form.tls" v-model:advanced="form.advanced" :kind="form.kind" :auto="autoTls" />

        <ConnectionTunnel
          v-else-if="tab === 'tunnel'" v-model="form.tunnel" v-model:secret="sshSecret" v-model:touched="sshTouched" :invalid="errFor('ssh')"
          :testing="testing" :result="resultFor === 'tunnel' ? result : null" @test="test('tunnel')"
        />

        <ConnectionAdvanced v-else v-model="form.advanced" :kind="form.kind" />

        <div v-if="result && resultFor === 'all' && (!result.ok || env)" class="c6 cf-steps" :class="{ err: !result.ok }">
          <TestSteps :result="result" :tunnel="form.tunnel" :host="env ? '' : isFile ? form.database : `${form.host}${form.port ? ':' + form.port : ''}`" :user="env ? '' : form.user" />
          <p v-if="result.error?.detail" class="kd-help kd-mono cf-detail">{{ result.error.detail }}</p>
        </div>
        <button type="submit" hidden></button>
      </form>
    </div>

    <template #foot>
      <button type="button" class="kd-btn" :disabled="!!testing || saving" @click="test('all')">
        <span v-if="testing === 'all'" class="kd-spin" aria-hidden="true"></span>Test connection
      </button>
      <span class="cf-out" :class="{ linked: env }" role="status" aria-live="polite">
        <span v-if="testing === 'all'" class="kd-help">Testing…</span>
        <span v-else-if="saveError" class="kd-res err">{{ saveError.kind === 'keyring' ? `Couldn't save the password in the system keyring: ${saveError.message}` : saveError.message }}</span>
        <span v-else-if="showErrors && invalid" class="kd-res err">{{ invalid }}</span>
        <span v-else-if="result && resultFor === 'all'" class="kd-res" :class="result.ok ? 'ok' : 'err'">
          <Icon v-if="result.ok" name="check" />{{ result.ok ? `Connected · ${result.serverVersion ?? type.label} · ${totalMs} ms` : (result.error?.message ?? 'Connection failed.') }}
        </span>
      </span>
      <span class="kd-sp"></span>
      <button v-if="env" type="button" class="kd-btn quiet" :disabled="saving" @click="changeSource">Change source</button>
      <button type="button" class="kd-btn" :class="{ quiet: !env }" :disabled="saving" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn" :disabled="saving || !!testing" @click="save(false)">{{ env ? (existing ? 'Save changes' : 'Add connection') : 'Save' }}</button>
      <button type="button" class="kd-btn pri" :disabled="saving || !!testing" @click="save(true)">Save and connect</button>
    </template>
  </Modal>
</template>

<style scoped src="./connectionForm.css"></style>
