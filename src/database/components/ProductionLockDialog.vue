<script setup lang="ts">
// Buka izin tulis di koneksi production (KD-X1): pilih lama izin, ketik nama
// koneksi, lalu Unlock. Selama terbuka, title bar dan status bar menampilkan
// hitung mundur dengan Lock now.
import { computed, ref } from 'vue'
import Icon from './Icon.vue'
import Modal from './Modal.vue'
import { asDbError } from '../api'
import { address } from '../connections'
import { connById, db, unlock } from '../store'
import { queryPreferences } from '../queryState'
import { clockTime, UNLOCK_MINUTES } from '../timing'

const props = defineProps<{ connId: string }>()
const emit = defineEmits<{ done: [ok: boolean] }>()

const conn = computed(() => connById(props.connId))
const minutes = ref<number>(queryPreferences.value.unlockMinutes)
const typed = ref('')
const busy = ref(false)
const error = ref('')
const ready = computed(() => !!conn.value && typed.value === conn.value.name)
const until = computed(() => clockTime(db.now + minutes.value * 60_000))
const preview = computed(() => `${minutes.value}:00`)

async function go(): Promise<void> {
  if (!ready.value || busy.value) return
  busy.value = true
  error.value = ''
  try {
    await unlock(props.connId, minutes.value)
    emit('done', true)
  } catch (e) {
    error.value = asDbError(e).message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Modal v-if="conn" :title="`Unlock writes on ${conn.name}`" width="520px" role="alertdialog" describedby="kd-unlock-body" @close="emit('done', false)">
    <div class="kd-dbody">
      <p id="kd-unlock-body" class="ul-p">
        For the next {{ minutes }} minutes, this window can change data on <b>{{ conn.name }}</b> ({{ address(conn) }}). Other windows and connections stay locked.
      </p>
      <ul class="ul-list">
        <li>Grid edits and Save changes</li>
        <li>INSERT, UPDATE and DELETE in query tabs, still with Preview changes</li>
        <li>Structure edits, Truncate and Drop</li>
      </ul>
      <div class="kd-f">
        <span id="kd-unlock-min" class="lb">Unlock for</span>
        <div class="kd-seg" role="radiogroup" aria-labelledby="kd-unlock-min">
          <button v-for="m in UNLOCK_MINUTES" :key="m" type="button" role="radio" :aria-checked="minutes === m" @click="minutes = m">{{ m }} min</button>
        </div>
      </div>
      <div class="kd-f">
        <label for="kd-unlock-type">Type <b class="kd-mono">{{ conn.name }}</b> to unlock</label>
        <input id="kd-unlock-type" v-model="typed" data-autofocus class="kd-input mono" type="text" spellcheck="false" autocomplete="off" @keydown.enter.prevent="go" />
      </div>
      <div class="kd-card ul-card">
        <span class="kd-help">While unlocked, the title bar and the status bar show</span>
        <span class="ul-chip" aria-hidden="true"><Icon name="unlock" :size="12" />Writes unlocked {{ preview }}<span class="b">Lock now</span></span>
      </div>
      <span class="kd-help">Writes lock again at {{ until }}, when the timer ends, or when you click Lock now.</span>
      <p v-if="error" class="kd-res err" role="alert">{{ error }}</p>
    </div>
    <template #foot>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('done', false)">Keep locked</button>
      <button type="button" class="kd-btn danger solid" :disabled="!ready || busy" @click="go"><Icon name="unlock" />Unlock for {{ minutes }} minutes</button>
    </template>
  </Modal>
</template>

<style scoped>
.ul-p { margin: 0; }
.ul-list { margin: 0; padding: 0 0 0 18px; display: flex; flex-direction: column; gap: 3px; font-size: 12.5px; color: var(--muted); }
.ul-card { display: flex; align-items: center; gap: 10px; padding: 8px 10px; flex-wrap: wrap; }
.ul-chip { display: inline-flex; align-items: center; gap: 6px; height: 24px; padding: 0 4px 0 8px; border-radius: var(--radius-xs); background: var(--red); color: var(--bg); font: 600 12px var(--font-sans); white-space: nowrap; }
.ul-chip .b { height: 18px; padding: 0 6px; border-radius: 4px; background: rgba(0, 0, 0, .18); font-size: 11px; display: inline-flex; align-items: center; }
</style>
