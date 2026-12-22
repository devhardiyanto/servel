<script setup lang="ts">
// Filter, Sort, Projection, dan batas halaman MongoDB (KD-R2).
import Icon from './Icon.vue'

defineProps<{ disabled: boolean }>()
const filter = defineModel<string>('filter', { required: true })
const sort = defineModel<string>('sort', { required: true })
const projection = defineModel<string>('projection', { required: true })
const limit = defineModel<number>('limit', { required: true })
const emit = defineEmits<{ find: [] }>()
</script>

<template>
  <form class="nr-query" @submit.prevent="emit('find')">
    <label class="nr-q nr-filter-q"><b>Filter</b><input v-model="filter" type="text" spellcheck="false" autocomplete="off" placeholder='{ "status": { "$gte": 500 } }' /></label>
    <button class="kd-btn sm pri" type="submit" :disabled="disabled" title="Find (Enter)"><Icon name="play" />Find</button>
    <label class="nr-q"><b>Sort</b><input v-model="sort" type="text" spellcheck="false" autocomplete="off" placeholder='{ "ts": -1 }' /></label>
    <label class="nr-q"><b>Projection</b><input v-model="projection" type="text" spellcheck="false" autocomplete="off" placeholder='{ "_id": 1, "status": 1 }' /></label>
    <select v-model.number="limit" class="kd-input" aria-label="Documents per page" @change="emit('find')"><option :value="50">50 / page</option><option :value="100">100 / page</option><option :value="500">500 / page</option></select>
  </form>
</template>
