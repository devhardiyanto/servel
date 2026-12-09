<script setup lang="ts">
// Konfirmasi aksi berbahaya (KD-O2, C6). `typeText`: tombol aktif hanya bila
// nama yang diketik cocok persis (Truncate, Drop).
import { computed, ref } from 'vue'
import Modal from './Modal.vue'

const props = defineProps<{ title: string; body: string; action: string; danger: boolean; typeText: string | null }>()
const emit = defineEmits<{ done: [ok: boolean] }>()
const typed = ref('')
const ready = computed(() => !props.typeText || typed.value === props.typeText)

function go(): void {
  if (ready.value) emit('done', true)
}
</script>

<template>
  <Modal :title="title" width="460px" role="alertdialog" describedby="kd-confirm-body" @close="emit('done', false)">
    <div class="kd-dbody">
      <p id="kd-confirm-body" class="cd-body">{{ body }}</p>
      <div v-if="typeText" class="kd-f">
        <label for="kd-confirm-type">Type <b class="kd-mono">{{ typeText }}</b> to confirm</label>
        <input id="kd-confirm-type" v-model="typed" data-autofocus class="kd-input mono" type="text" spellcheck="false" autocomplete="off" @keydown.enter.prevent="go" />
      </div>
    </div>
    <template #foot>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" :data-autofocus="typeText ? undefined : ''" @click="emit('done', false)">Cancel</button>
      <button type="button" class="kd-btn" :class="danger ? 'danger solid' : 'pri'" :disabled="!ready" @click="go">{{ action }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.cd-body { margin: 0; color: var(--muted); }
</style>
