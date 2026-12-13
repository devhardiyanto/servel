<script setup lang="ts">
// New/Edit connection langkah 2 (KD-C3, C4): General, SSL, Tunnel / Proxy.
// Test connection mencoba seluruh rute dan menampilkan hasil per langkah.
// Password tidak pernah dibaca kembali dari keyring; kosong = tetap.
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import EnvMapping from './EnvMapping.vue'
import Modal from './Modal.vue'
import Icon from './Icon.vue'
import TestSteps from './TestSteps.vue'
import {
  asDbError, dbEnvSave, dbEnvTest, type EnvLink, type EnvLine, type SshHost, dbSaveConnection, dbTestConnection, type Connection, type ConnectionInput, type DbError, type Secrets, type TestResult, type Tunnel,
} from '../api'
import { COLORS, colorCss, groupNames, parseConnectionUrl, typeFor, validateInput } from '../connections'
import { confirmSshHost, db, type FormSection } from '../store'

const props = defineProps<{ initial: ConnectionInput; existing: Connection | null; section: FormSection; isNew: boolean; env?: { link: EnvLink; rows: EnvLine[]; pending?: Secrets } }>()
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
const isFile = computed(() => form.kind === 'sqlite')
const groups = computed(() => groupNames(db.connections))
const invalid = computed(() => {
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
const title = computed(() => (props.isNew ? `New ${type.value.label} connection` : `Edit ${props.existing?.name ?? form.name}`))

const SECTIONS: { id: FormSection; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'ssl', label: 'SSL' },
  { id: 'tunnel', label: 'Tunnel / Proxy' },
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

function setTunnel(on: boolean): void {
  form.tunnel = on ? (form.tunnel ?? { kind: 'ssh', host: '', port: 22, user: '', auth: 'key', keyPath: null, hasSecret: false }) : null
}
const tunnel = computed(() => form.tunnel as Tunnel)

async function browseKey(): Promise<void> {
  const p = await openDialog({ title: 'Choose private key', multiple: false, directory: false })
  if (typeof p === 'string' && form.tunnel) form.tunnel.keyPath = p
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
  return { ...form, name: form.name.trim(), host: form.host.trim(), group: form.group?.trim() || null }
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
const tunnelStep = computed(() => result.value?.steps.find((s) => s.step === 'tunnel') ?? null)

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
      <span class="cf-ini" aria-hidden="true">{{ type.initials }}</span>
    </template>
    <template #head>
      <span class="kd-help">{{ env ? 'Environment · ' + env.link.source.name : 'Manual' }}{{ isNew ? ' · Step 2 of 2' : '' }}</span>
    </template>

    <div class="cf" :inert="saving">
      <nav class="cf-tabs" aria-label="Sections" role="tablist" aria-orientation="vertical">
        <button
          v-for="s in SECTIONS" :key="s.id" type="button" role="tab" :aria-selected="tab === s.id" :class="{ on: tab === s.id }"
          :disabled="s.id !== 'general' && isFile" :title="s.id === 'tunnel' && isFile ? 'SQLite opens a local file, so it has no tunnel' : undefined" @click="tab = s.id"
        >{{ s.label }}<span v-if="s.id === 'tunnel' && form.tunnel" class="kd-tag ok">on</span></button>
      </nav>

      <form class="cf-body" role="tabpanel" @submit.prevent="save(true)">
        <template v-if="tab === 'general'">
          <div class="kd-f c3">
            <label for="cf-name">Name</label>
            <input id="cf-name" v-model="form.name" data-autofocus class="kd-input" type="text" spellcheck="false" :aria-invalid="errFor('name')" />
          </div>
          <div class="kd-f c3">
            <span class="lb" id="cf-color">Color</span>
            <div class="cf-sws" role="radiogroup" aria-labelledby="cf-color">
              <button
                v-for="c in COLORS" :key="c" type="button" role="radio" :aria-checked="form.color === c" :aria-label="`Color ${c}`" :title="c"
                :style="{ background: colorCss(c, '') }" :class="{ on: form.color === c }" @click="form.color = c"
              ></button>
            </div>
          </div>

          <EnvMapping v-if="env && link" v-model:link="link" v-model:kind="form.kind" v-model:password="password"
            :rows="env.rows" :saved-password="!!existing?.link?.overrides?.password"
            @remote="form.production = !!existing?.production || $event" @back="changeSource" />
          <template v-else-if="isFile">
            <div class="kd-f c6">
              <label for="cf-file">Database file</label>
              <div class="kd-row">
                <input id="cf-file" v-model="form.database" class="kd-input mono" type="text" spellcheck="false" placeholder="/home/dev/data/app.db" :aria-invalid="errFor('file')" />
                <button type="button" class="kd-btn" @click="browseFile">Browse…</button>
              </div>
            </div>
          </template>
          <template v-else>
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
              <input id="cf-user" v-model="form.user" class="kd-input mono" type="text" spellcheck="false" autocomplete="off" />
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

          <div class="kd-f c3">
            <label for="cf-group">Group</label>
            <input v-if="newGroup" id="cf-group" v-model="form.group" class="kd-input" type="text" placeholder="Group name" @keydown.esc.stop="newGroup = false; form.group = 'Saved'" />
            <select v-else id="cf-group" class="kd-input" :value="form.group ?? 'Saved'" @change="($event.target as HTMLSelectElement).value === '__new' ? (newGroup = true, form.group = '') : (form.group = ($event.target as HTMLSelectElement).value)">
              <option v-for="g in groups" :key="g" :value="g">{{ g }}</option>
              <option v-if="form.group && !groups.includes(form.group)" :value="form.group">{{ form.group }}</option>
              <option value="__new">New group…</option>
            </select>
          </div>

          <div class="kd-check c6">
            <button
              id="cf-prod" type="button" role="switch" class="kd-tog danger" :aria-checked="form.production" aria-describedby="cf-prod-h"
              @click="form.production = !form.production"
            ></button>
            <span class="cf-sw">
              <label for="cf-prod"><b>Production connection</b></label>
              <span id="cf-prod-h" class="kd-help">Read-only until you unlock writes for a few minutes. Red tag everywhere this connection shows.</span>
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

        <template v-else-if="tab === 'ssl'">
          <div class="kd-f c6">
            <span class="lb" id="cf-tls">SSL</span>
            <div class="kd-seg" role="radiogroup" aria-labelledby="cf-tls">
              <button v-for="o in (autoTls ? ['prefer', 'require'] as const : ['off', 'prefer', 'require'] as const)" :key="o" type="button" role="radio" :aria-checked="form.tls === o" @click="form.tls = o">
                {{ o === 'off' ? 'Off' : o === 'prefer' ? (autoTls ? 'Auto' : 'Prefer') : 'Require' }}
              </button>
            </div>
            <span v-if="autoTls" class="kd-help">Auto follows the environment, including Azure Cache on port 6380 and secure URLs. Require always uses TLS.</span>
            <span v-else class="kd-help">
              {{ form.tls === 'off' ? 'Data travels unencrypted. Fine for a database on this computer.'
                : form.tls === 'prefer' ? 'Encrypt when the server supports it, otherwise connect without SSL.'
                  : 'Refuse to connect unless the server accepts SSL.' }}
            </span>
          </div>
        </template>

        <template v-else-if="tab === 'tunnel'">
          <div class="kd-check c6">
            <button id="cf-ssh" type="button" role="switch" class="kd-tog" :aria-checked="!!form.tunnel" @click="setTunnel(!form.tunnel)"></button>
            <label for="cf-ssh"><b>Use SSH tunnel</b></label>
          </div>
          <template v-if="form.tunnel">
            <div class="kd-f c3">
              <label for="cf-sh">SSH host</label>
              <input id="cf-sh" v-model="tunnel.host" class="kd-input mono" type="text" spellcheck="false" :aria-invalid="errFor('ssh') && !tunnel.host" />
            </div>
            <div class="kd-f c1">
              <label for="cf-sp">SSH port</label>
              <input id="cf-sp" v-model.number="tunnel.port" class="kd-input mono" type="text" inputmode="numeric" />
            </div>
            <div class="kd-f c2">
              <label for="cf-su">SSH user</label>
              <input id="cf-su" v-model="tunnel.user" class="kd-input mono" type="text" spellcheck="false" :aria-invalid="errFor('ssh') && !tunnel.user" />
            </div>
            <div class="kd-f c6">
              <span class="lb" id="cf-auth">Auth</span>
              <div class="kd-seg" role="radiogroup" aria-labelledby="cf-auth">
                <button type="button" role="radio" :aria-checked="tunnel.auth === 'key'" @click="tunnel.auth = 'key'">Key file</button>
                <button type="button" role="radio" :aria-checked="tunnel.auth === 'password'" @click="tunnel.auth = 'password'">Password</button>
                <button type="button" role="radio" :aria-checked="tunnel.auth === 'agent'" @click="tunnel.auth = 'agent'">SSH agent</button>
              </div>
            </div>
            <div v-if="tunnel.auth === 'key'" class="kd-f c4">
              <label for="cf-key">Private key</label>
              <div class="kd-row">
                <input id="cf-key" v-model="tunnel.keyPath" class="kd-input mono" type="text" spellcheck="false" placeholder="/home/dev/.ssh/id_ed25519" :aria-invalid="errFor('ssh') && !tunnel.keyPath" />
                <button type="button" class="kd-btn" @click="browseKey">Browse…</button>
              </div>
            </div>
            <div v-if="tunnel.auth !== 'agent'" class="kd-f" :class="tunnel.auth === 'key' ? 'c2' : 'c3'">
              <label for="cf-ss">{{ tunnel.auth === 'key' ? 'Key passphrase' : 'SSH password' }}</label>
              <input
                id="cf-ss" v-model="sshSecret" class="kd-input" type="password" autocomplete="new-password"
                :placeholder="tunnel.hasSecret && !sshTouched ? 'Saved in the system keyring' : tunnel.auth === 'key' ? 'If the key has one' : ''" @input="sshTouched = true"
              />
            </div>
            <div class="c6 kd-row cf-tt">
              <button type="button" class="kd-btn sm" :disabled="!!testing || !tunnel.host" @click="test('tunnel')">
                <span v-if="testing === 'tunnel'" class="kd-spin" aria-hidden="true"></span>Test SSH tunnel
              </button>
              <span v-if="result && resultFor === 'tunnel'" class="kd-res" :class="tunnelStep?.ok ? 'ok' : 'err'" role="status">
                {{ tunnelStep?.ok ? `${tunnel.host} reachable, ${tunnel.auth === 'password' ? 'password' : tunnel.auth === 'agent' ? 'agent key' : 'key'} accepted · ${tunnelStep.ms} ms` : (result.error?.message ?? 'The tunnel did not open.') }}
              </span>
            </div>
            <p class="kd-help c6">Tests use a free local port, so they never collide with an open connection. Test connection below checks the whole route to the database.</p>
          </template>
          <p v-else class="kd-help c6">Turn this on when the database is only reachable through a bastion host, for example a server in a private network.</p>
        </template>

        <div v-if="result && resultFor === 'all' && (!result.ok || env)" class="c6 cf-steps">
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
          {{ result.ok ? `Connected · ${result.serverVersion ?? type.label} · ${totalMs} ms` : (result.error?.message ?? 'Connection failed.') }}
        </span>
      </span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" :disabled="saving" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn" :disabled="saving || !!testing" @click="save(false)">{{ env ? (existing ? 'Save changes' : 'Add connection') : 'Save' }}</button>
      <button type="button" class="kd-btn pri" :disabled="saving || !!testing" @click="save(true)">Save and connect</button>
    </template>
  </Modal>
</template>

<style scoped>
.cf { flex: 1; min-height: 0; display: flex; overflow: hidden; }
.cf-ini { width: 26px; height: 26px; border-radius: var(--radius-xs); background: var(--surface3); display: flex; align-items: center; justify-content: center; font: 700 11px var(--font-sans); flex: none; }
.cf-tabs { width: 150px; flex: none; border-right: 1px solid var(--border); padding: 10px 8px; display: flex; flex-direction: column; gap: 2px; }
.cf-tabs button { height: 30px; border: 0; border-radius: var(--radius-xs); background: none; color: var(--muted); text-align: left; padding: 0 10px; font: 13px var(--font-sans); display: flex; align-items: center; justify-content: space-between; }
.cf-tabs button.on { background: var(--surface2); color: var(--text); }
.cf-tabs button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.cf-tabs button:disabled { opacity: .5; }
.cf-body { flex: 1; min-width: 0; padding: 14px 16px; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 12px; align-content: start; overflow: auto; }
.c1 { grid-column: span 1; } .c2 { grid-column: span 2; } .c3 { grid-column: span 3; } .c4 { grid-column: span 4; } .c6 { grid-column: span 6; }
.cf-sws { display: flex; gap: 6px; align-items: center; height: 30px; }
.cf-sws button { width: 20px; height: 20px; border-radius: 5px; border: 2px solid transparent; padding: 0; }
.cf-sws button.on { border-color: var(--text); }
.cf-sws button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cf-sw { display: flex; flex-direction: column; gap: 2px; }
.cf-sw label { cursor: pointer; }
.kd-help.bad { color: var(--red); }
.cf-tt { gap: 10px; }
.cf-steps { border: 1px solid rgba(241, 154, 154, .35); border-radius: var(--radius-sm); padding: 10px 12px; display: flex; flex-direction: column; gap: 8px; }
.cf-detail { margin: 0; word-break: break-word; user-select: text; }
.cf-out { min-width: 0; flex: 1 1 200px; overflow: hidden; }
.cf-out.linked .kd-res { white-space: normal; overflow-wrap: anywhere; }
.cf-out .kd-res { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
@media (max-width: 720px) { .cf-tabs { width: 112px; } .c1, .c2, .c3, .c4 { grid-column: span 6; } }
</style>
