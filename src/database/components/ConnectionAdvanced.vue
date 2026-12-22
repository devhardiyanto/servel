<script setup lang="ts">
// Bagian Advanced di form koneksi (KD-C10): batas waktu, charset, dan
// perintah SET atau PRAGMA yang dijalankan di setiap koneksi baru.
import { computed } from 'vue'
import type { Advanced, DbKind } from '../api'
import { hasCharset, hasInitSql, validateAdvanced } from '../connections'

const advanced = defineModel<Advanced | null | undefined>({ required: true })
const props = defineProps<{ kind: DbKind }>()

const bad = computed(() => validateAdvanced(advanced.value))
const example = computed(() => (props.kind === 'sqlite' ? 'PRAGMA busy_timeout = 5000;' : props.kind === 'postgres' ? 'SET search_path TO shop, public;' : props.kind === 'mssql' ? 'SET LOCK_TIMEOUT 5000;' : "SET time_zone = '+07:00';"))

function set(change: Partial<Advanced>): void {
  advanced.value = { timeoutSecs: null, charset: null, initSql: null, ...advanced.value, ...change }
}
</script>

<template>
  <div class="kd-f c2">
    <label for="cf-timeout">Connect timeout</label>
    <input
      id="cf-timeout" class="kd-input mono" type="number" min="1" max="300" step="1" placeholder="15" :value="advanced?.timeoutSecs ?? ''" :aria-invalid="!!bad" aria-describedby="cf-timeout-h"
      @input="set({ timeoutSecs: ($event.target as HTMLInputElement).value === '' ? null : Number(($event.target as HTMLInputElement).value) })"
    />
    <span id="cf-timeout-h" class="kd-help" :class="{ bad }">Seconds for each step, 1 to 300. Default is {{ kind === 'mongodb' ? 10 : 15 }}.</span>
  </div>
  <div v-if="hasCharset(kind)" class="kd-f c4">
    <label for="cf-charset">Character set</label>
    <select id="cf-charset" class="kd-input" :value="advanced?.charset ?? ''" aria-describedby="cf-charset-h" @change="set({ charset: ($event.target as HTMLSelectElement).value || null })">
      <option value="">Default (utf8mb4)</option>
      <option value="utf8mb4">utf8mb4</option>
      <option value="utf8">utf8</option>
    </select>
    <span id="cf-charset-h" class="kd-help">MySQL and MariaDB only. Choose utf8 for servers older than MySQL 5.5.3.</span>
  </div>
  <div v-if="hasInitSql(kind)" class="kd-f c6">
    <label for="cf-init">Run on every new connection</label>
    <textarea
      id="cf-init" class="kd-input mono cf-init" rows="4" spellcheck="false" :placeholder="example" :value="advanced?.initSql ?? ''" aria-describedby="cf-init-h"
      @input="set({ initSql: ($event.target as HTMLTextAreaElement).value || null })"
    ></textarea>
    <span id="cf-init-h" class="kd-help">Only {{ kind === 'sqlite' ? 'PRAGMA' : 'SET' }} statements that change this connection. Kova runs them before your first query and again after a reconnect.</span>
  </div>
</template>

<style scoped src="./connectionForm.css"></style>
