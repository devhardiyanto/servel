<script setup lang="ts">
// Tambah key, tambah field, atau ganti nama key Redis (KD-R1).
import { computed, ref } from 'vue'
import { redisKinds } from '../redisKeys'
import Modal from './Modal.vue'

const props = defineProps<{ mode: 'key' | 'field' | 'rename'; name: string; database: string; busy: boolean; error: string }>()
const emit = defineEmits<{ close: []; submit: [value: { name: string; kind: string; field: string; value: string }] }>()
const name = ref(props.mode === 'rename' ? props.name : '')
const kind = ref('string')
const field = ref('')
const value = ref('')
const title = computed(() => props.mode === 'key' ? `Add key to db${props.database}` : props.mode === 'field' ? `Set field in ${props.name}` : `Rename ${props.name}`)
const fieldLabel = computed(() => props.mode === 'field' || kind.value === 'hash' || kind.value === 'stream' ? 'Field' : kind.value === 'zset' ? 'Score' : '')
const valueLabel = computed(() => ({ list: 'First item', set: 'First member', zset: 'Member' } as Record<string, string>)[props.mode === 'key' ? kind.value : ''] ?? 'Value')
const ready = computed(() => props.mode === 'field' ? !!field.value : props.mode === 'rename' ? !!name.value && name.value !== props.name : !!name.value && (!fieldLabel.value || !!field.value))
function submit(): void {
  if (ready.value && !props.busy) emit('submit', { name: name.value, kind: kind.value, field: fieldLabel.value ? field.value : '', value: value.value })
}
</script>

<template>
  <Modal :title="title" width="480px" @close="!busy && emit('close')">
    <form id="rd-form" class="kd-dbody" @submit.prevent="submit">
      <div v-if="mode !== 'field'" class="kd-f">
        <label for="rd-name">{{ mode === 'rename' ? 'New name' : 'Key' }}</label>
        <input id="rd-name" v-model="name" data-autofocus class="kd-input mono" placeholder="user:18:profile" spellcheck="false" autocomplete="off" />
        <span class="kd-help">An existing key with this name is never overwritten.</span>
      </div>
      <div v-if="mode === 'key'" class="kd-f">
        <label for="rd-kind">Type</label>
        <select id="rd-kind" v-model="kind" class="kd-input"><option v-for="item in redisKinds" :key="item">{{ item }}</option></select>
      </div>
      <div v-if="mode !== 'rename' && fieldLabel" class="kd-f">
        <label for="rd-field">{{ fieldLabel }}</label>
        <input id="rd-field" v-model="field" :data-autofocus="mode === 'field' ? '' : undefined" class="kd-input mono" :inputmode="fieldLabel === 'Score' ? 'decimal' : undefined" spellcheck="false" autocomplete="off" />
        <span v-if="mode === 'field'" class="kd-help">An existing field with this name gets the new value.</span>
      </div>
      <div v-if="mode !== 'rename'" class="kd-f">
        <label for="rd-value">{{ valueLabel }}</label>
        <textarea id="rd-value" v-model="value" class="kd-input mono nr-text" rows="4" spellcheck="false"></textarea>
      </div>
      <p v-if="error" class="kd-res err" role="alert">{{ error }}</p>
    </form>
    <template #foot>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" :disabled="busy" @click="emit('close')">Cancel</button>
      <button type="submit" form="rd-form" class="kd-btn pri" :disabled="!ready || busy">{{ mode === 'key' ? 'Add key' : mode === 'field' ? 'Set field' : 'Rename' }}</button>
    </template>
  </Modal>
</template>
