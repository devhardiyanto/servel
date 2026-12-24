<script setup lang="ts">
// Nilai satu key (KD-R1): jenis, jumlah, ukuran, TTL, lalu tabel, JSON, atau teks mentah.
import { computed, ref, watch } from 'vue'
import type { RedisKey, RedisKeyValue } from '../api'
import { kindBadge, matchingRows, replyText, valueSummary } from '../redisKeys'
import Icon from './Icon.vue'
import JsonView from './JsonView.vue'

const props = defineProps<{ item: RedisKey; detail: RedisKeyValue; busy: boolean }>()
const emit = defineEmits<{ refresh: []; expiry: [seconds: number | null]; rename: []; field: [] }>()
const seconds = ref<number | string>('')
const format = ref<'table' | 'json' | 'raw'>('table')
const filter = ref('')
watch(() => props.detail, (value) => { seconds.value = value.ttl ?? '' }, { immediate: true })
watch(() => props.item.token, () => { filter.value = '' })

const text = computed(() => props.detail.kind === 'string')
const view = computed(() => text.value && format.value === 'table' ? 'json' : format.value)
const validTtl = computed(() => typeof seconds.value === 'number' && Number.isInteger(seconds.value) && seconds.value >= 1 && seconds.value <= 4_294_967_295)
const isPair = computed(() => ['hash', 'zset', 'stream'].includes(props.detail.kind))
const heads = computed(() => ({ zset: ['member', 'score'], stream: ['entry id', 'fields'], hash: ['field', 'value'] } as Record<string, string[]>)[props.detail.kind] ?? ['value'])
const rows = computed(() => matchingRows(Array.isArray(props.detail.data) ? props.detail.data as unknown[] : [], filter.value))
const print = (value: unknown) => typeof value === 'string' ? value : JSON.stringify(value)
const cells = (row: unknown) => isPair.value && Array.isArray(row) ? [print(row[0]), print(row[1])] : [print(row)]
const json = computed(() => text.value ? String(props.detail.data) : JSON.stringify(props.detail.kind === 'hash' && Array.isArray(props.detail.data)
  ? Object.fromEntries(props.detail.data as [string, unknown][]) : props.detail.data, null, 2))
</script>

<template>
  <header class="nr-head">
    <span class="nr-ty">{{ kindBadge(item.kind) }}</span><h2 :title="item.name">{{ item.name || '(empty key)' }}</h2>
    <span class="kd-help">{{ valueSummary(detail.kind, detail.length, detail.bytes) }}</span><span class="kd-sp"></span>
    <form @submit.prevent="validTtl && emit('expiry', Number(seconds))">
      <label>TTL (s) <input v-model.number="seconds" class="kd-input mono nr-number" type="number" min="1" max="4294967295" placeholder="none" /></label>
      <button type="submit" class="kd-btn sm" :disabled="busy || !validTtl">Set</button>
      <button type="button" class="kd-btn sm quiet" :disabled="busy || detail.ttl === null" title="Remove the expiry" @click="emit('expiry', null)">Persist</button>
    </form>
    <button type="button" class="kd-btn sm quiet" :disabled="busy" @click="emit('rename')">Rename</button>
    <button type="button" class="kd-btn sm quiet" :disabled="busy" @click="emit('refresh')"><Icon name="refresh" />Refresh</button>
  </header>
  <div class="nr-tools">
    <label v-if="!text && view === 'table'" class="nr-find"><Icon name="search" /><input v-model="filter" type="search" :placeholder="detail.kind === 'hash' ? 'Filter fields' : 'Filter items'" :aria-label="detail.kind === 'hash' ? 'Filter fields' : 'Filter items'" /></label>
    <div class="kd-seg" role="group" aria-label="Value view">
      <button v-if="!text" type="button" :aria-pressed="view === 'table'" @click="format = 'table'">Table</button>
      <button type="button" :aria-pressed="view === 'json'" @click="format = 'json'">JSON</button>
      <button type="button" :aria-pressed="view === 'raw'" @click="format = 'raw'">Raw</button>
    </div>
    <span v-if="detail.partial" class="kd-help">Showing the first part of the value.</span>
    <span class="kd-sp"></span>
    <button v-if="detail.kind === 'hash'" type="button" class="kd-btn sm quiet" :disabled="busy" @click="emit('field')"><Icon name="plus" />Field</button>
  </div>
  <div class="nr-value">
    <table v-if="view === 'table'" class="bd-grid">
      <thead><tr><th class="rn">#</th><th v-for="head in heads" :key="head">{{ head }}</th></tr></thead>
      <tbody>
        <tr v-for="{ no, row } in rows" :key="no"><td class="rn">{{ no }}</td><td v-for="(cell, i) in cells(row)" :key="i">{{ cell }}</td></tr>
        <tr v-if="!rows.length"><td class="rn"></td><td :colspan="heads.length" class="none">{{ filter ? 'Nothing matches the filter.' : 'Empty' }}</td></tr>
      </tbody>
    </table>
    <JsonView v-else-if="view === 'json'" class="nr-code" :text="json" />
    <pre v-else class="nr-code">{{ text ? detail.data : replyText(detail.data) }}</pre>
  </div>
</template>
