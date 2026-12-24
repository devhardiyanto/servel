<script setup lang="ts">
import type { RedisKey } from '../api'
import { kindBadge, type RedisBranch } from '../redisKeys'
import Icon from './Icon.vue'

withDefaults(defineProps<{ branch: RedisBranch; active: string | null; selected: string[]; disabled: boolean; depth?: number }>(), { depth: 0 })
const emit = defineEmits<{ inspect: [key: RedisKey]; toggle: [token: string] }>()
</script>

<template>
  <ul class="nr-key-tree" :style="{ '--depth': depth }">
    <li v-for="group in branch.groups.values()" :key="group.path">
      <details :open="!branch.path || undefined">
        <summary><Icon name="chev" /><Icon name="folder" /><span class="t">{{ group.name }}</span><span class="c">{{ group.count.toLocaleString('en-US') }}</span></summary>
        <RedisKeyTree :branch="group" :active="active" :selected="selected" :disabled="disabled" :depth="depth + 1"
          @inspect="emit('inspect', $event)" @toggle="emit('toggle', $event)" />
      </details>
    </li>
    <li v-for="key in branch.keys" :key="key.token" class="nr-key-row" :class="{ on: key.token === active }">
      <input type="checkbox" :aria-label="`Select ${key.name}`" :checked="selected.includes(key.token)"
        :disabled="disabled" @change="emit('toggle', key.token)" />
      <button type="button" :aria-pressed="key.token === active" :title="key.name" @click="emit('inspect', key)">
        <span class="nr-ty">{{ kindBadge(key.kind) }}</span><span class="t">{{ key.name || '(empty key)' }}</span></button>
    </li>
  </ul>
</template>
