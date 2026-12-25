<script setup lang="ts">
import { ref, toRef, watch, nextTick, onMounted, onUnmounted } from 'vue'
import type { LogLine } from '@/composables/useLogs'
import { useLogCopy } from '@/composables/useLogCopy'
import { sourceColor } from '@/utils/logColors'
import { useSourceLabel } from '@/composables/useSourceLabel'

const props = withDefaults(defineProps<{
  lines: LogLine[]
  maxHeight?: string
  /** Kolom nama sumber; dimatikan bila semua baris dari satu project. */
  showSource?: boolean
}>(), {
  maxHeight: '200px',
  showSource: true,
})

const sourceLabel = useSourceLabel()
const containerRef = ref<HTMLElement | null>(null)
const linesRef = toRef(props, 'lines')
const { handleKeydown, handleCopy, focusContainer } = useLogCopy(containerRef, linesRef)

watch(
  () => props.lines.length,
  async () => {
    await nextTick()
    if (containerRef.value) {
      containerRef.value.scrollTop = containerRef.value.scrollHeight
    }
  },
)

onMounted(async () => {
  document.addEventListener('keydown', handleKeydown)
  containerRef.value?.addEventListener('copy', handleCopy)
  await nextTick()
  if (containerRef.value) {
    containerRef.value.scrollTop = containerRef.value.scrollHeight
  }
})

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown)
  containerRef.value?.removeEventListener('copy', handleCopy)
})

</script>

<template>
  <div
    ref="containerRef"
    class="log-tail-body"
    :style="{ maxHeight: maxHeight }"
    tabindex="0"
    @click="focusContainer"
  >
    <div
      v-for="(line, i) in lines"
      :key="i"
      :data-log-idx="i"
      class="log-line"
      :class="{ 'log-line--warn': line.level === 'warn', 'log-line--error': line.level === 'error' }"
    >
      <span class="log-ts">{{ line.ts }}</span>
      <span v-if="showSource" class="log-src" :title="line.src" :style="{ color: sourceColor(line.src, line.level) }">{{ sourceLabel(line.src) }}</span>
      <span class="log-text">{{ line.text }}</span>
    </div>
    <div v-if="lines.length === 0" class="log-empty">
      No output yet. Command output appears here.
    </div>
  </div>
</template>

<style scoped>
.log-tail-body {
  background: var(--bg-sunken);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  overflow-y: auto;
  padding: var(--space-2) 0;
  height: 100%;
  box-sizing: border-box;
  user-select: text;
  outline: none;
}

.log-tail-body:focus-visible {
  border-color: var(--accent);
  box-shadow: inset 0 0 0 1px var(--accent);
}

.log-line {
  display: flex;
  align-items: baseline;
  gap: var(--space-3);
  padding: 0 var(--space-3);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  line-height: 1.65;
  color: var(--text);
  overflow-wrap: anywhere;
  user-select: text;
}

.log-line--warn { background: color-mix(in srgb, var(--amber) 6%, transparent); }
.log-line--error { background: color-mix(in srgb, var(--red) 8%, transparent); }
.log-line--warn .log-text {
  color: color-mix(in srgb, var(--amber) 80%, var(--text));
}

.log-line--error .log-text {
  color: color-mix(in srgb, var(--red) 80%, var(--text));
}

.log-ts {
  color: var(--faint);
  flex-shrink: 0;
  font-size: var(--text-xs);
  min-width: 56px;
}

.log-src {
  flex: none;
  width: 14ch;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.log-text {
  flex: 1;
  min-width: 0;
  user-select: text;
}

.log-empty {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--faint);
  padding: 0 var(--space-3);
}
</style>
