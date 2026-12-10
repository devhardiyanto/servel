<script setup lang="ts">
import type { RedisKey } from '../api'
import type { RedisBranch } from '../redisKeys'

defineProps<{ branch: RedisBranch; active: string | null; selected: string[]; disabled: boolean }>()
const emit = defineEmits<{ inspect: [key: RedisKey]; toggle: [token: string] }>()
</script>

<template>
  <ul class="nr-key-tree">
    <li v-for="group in branch.groups.values()" :key="group.path">
      <details :open="!branch.path || undefined">
        <summary>{{ group.name }} <span class="kd-faint">{{ group.count }}</span></summary>
        <RedisKeyTree :branch="group" :active="active" :selected="selected" :disabled="disabled"
          @inspect="emit('inspect', $event)" @toggle="emit('toggle', $event)" />
      </details>
    </li>
    <li v-for="key in branch.keys" :key="key.token" class="nr-key-row">
      <input type="checkbox" :aria-label="`Select ${key.name}`" :checked="selected.includes(key.token)"
        :disabled="disabled" @change="emit('toggle', key.token)" />
      <button type="button" class="kd-btn sm quiet" :aria-pressed="key.token === active" :title="key.name"
        @click="emit('inspect', key)">{{ key.name || '(empty key)' }}</button>
      <span class="kd-tag">{{ key.kind }}</span>
    </li>
  </ul>
</template>
