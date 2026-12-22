<script setup lang="ts">
// Dialog filter satu kolom dari menu header grid (KD-D3).
import Modal from './Modal.vue'
import type { Filter } from '../api'

const filter = defineModel<Filter>({ required: true })
const emit = defineEmits<{ apply: []; close: [] }>()
</script>

<template>
  <Modal :title="`Filter ${filter.column}`" @close="emit('close')">
    <form class="kd-dbody" @submit.prevent="emit('apply')">
      <label class="kd-f">Operator
        <select v-model="filter.op" class="kd-input">
          <option value="eq">Equals</option><option value="ne">Does not equal</option>
          <option value="lt">Less than</option><option value="le">Less than or equal</option>
          <option value="gt">Greater than</option><option value="ge">Greater than or equal</option>
          <option value="contains">Contains</option><option value="notContains">Does not contain</option>
          <option value="null">Is NULL</option><option value="notNull">Is not NULL</option>
        </select>
      </label>
      <label v-if="filter.op !== 'null' && filter.op !== 'notNull'" class="kd-f">Filter value <input v-model="filter.value" class="kd-input" data-autofocus aria-label="Filter value" /></label>
      <button type="submit" class="kd-btn sm pri">Apply filter</button>
    </form>
  </Modal>
</template>
