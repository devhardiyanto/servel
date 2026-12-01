<script setup lang="ts">
// Tab bergaris bawah. Panah kiri/kanan berpindah tab; Home/End ke ujung.
// Panel milik pemanggil memakai `tabPanelAttrs(idBase, value)` supaya
// relasi tab–panel terbaca pembaca layar.
//
// `overflow="menu"`: tab tetap satu baris; yang tidak muat masuk ke menu
// "More". Tab aktif selalu terlihat (menggantikan tab terakhir yang muat).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import { fitTabs } from '@/utils/tabFit'

interface Tab { value: string; label: string; badge?: string | number; alert?: boolean }
const props = withDefaults(
  defineProps<{
    modelValue: string
    tabs: Tab[]
    label: string
    /** Awalan id tab dan panel; panel memakai `${idBase}-panel`. */
    idBase: string
    overflow?: 'wrap' | 'menu'
  }>(),
  { overflow: 'wrap' },
)
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const root = ref<HTMLElement | null>(null)
const measure = ref<HTMLElement | null>(null)
/** Nilai tab yang tampil; null = semua (mode wrap atau semua muat). */
const shownValues = ref<string[] | null>(null)

const visible = computed(() => (shownValues.value ? props.tabs.filter((t) => shownValues.value!.includes(t.value)) : props.tabs))
const hidden = computed<MenuItem[]>(() =>
  shownValues.value
    ? props.tabs
        .filter((t) => !shownValues.value!.includes(t.value))
        .map((t) => ({ id: t.value, label: t.label, hint: t.badge !== undefined && t.badge !== '' ? String(t.badge) : undefined }))
    : [],
)

const GAP = 18
function layout(): void {
  if (props.overflow !== 'menu' || !root.value || !measure.value) {
    shownValues.value = null
    return
  }
  const widths = Array.from(measure.value.querySelectorAll<HTMLElement>('[data-w]')).map((el) => el.offsetWidth)
  const more = measure.value.querySelector<HTMLElement>('[data-more]')?.offsetWidth ?? 64
  const fit = fitTabs(
    widths,
    root.value.clientWidth,
    GAP,
    more,
    props.tabs.findIndex((t) => t.value === props.modelValue),
  )
  shownValues.value = fit ? fit.map((i) => props.tabs[i]!.value) : null
}

let ro: ResizeObserver | null = null
onMounted(() => {
  ro = new ResizeObserver(() => layout())
  if (root.value) ro.observe(root.value)
  void nextTick(layout)
})
onBeforeUnmount(() => ro?.disconnect())
watch(
  () => [props.modelValue, props.tabs.map((t) => `${t.value}:${t.label}:${t.badge ?? ''}`).join('|'), props.overflow],
  () => void nextTick(layout),
)

function go(index: number): void {
  const n = props.tabs.length
  const tab = props.tabs[(index + n) % n]
  if (!tab) return
  emit('update:modelValue', tab.value)
  void nextTick(() => {
    layout()
    void nextTick(() => document.getElementById(`${props.idBase}-tab-${tab.value}`)?.focus())
  })
}
function current(): number {
  return props.tabs.findIndex((t) => t.value === props.modelValue)
}
</script>

<template>
  <div ref="root" class="ui-tabs" :class="{ 'ui-tabs--menu': overflow === 'menu' }" role="tablist" :aria-label="label">
    <button
      v-for="t in visible"
      :key="t.value"
      type="button"
      role="tab"
      :id="`${idBase}-tab-${t.value}`"
      :aria-controls="`${idBase}-panel`"
      class="ui-tab"
      :class="{ 'ui-tab--on': t.value === modelValue }"
      :aria-selected="t.value === modelValue"
      :tabindex="t.value === modelValue ? 0 : -1"
      @click="emit('update:modelValue', t.value)"
      @keydown.right.prevent="go(current() + 1)"
      @keydown.left.prevent="go(current() - 1)"
      @keydown.home.prevent="go(0)"
      @keydown.end.prevent="go(tabs.length - 1)"
    >
      {{ t.label }}
      <span
        v-if="t.badge"
        class="ui-tab__badge"
        :class="{ 'ui-tab__badge--alert': t.alert }"
        :aria-label="t.alert ? `${t.badge} errors` : undefined"
      >{{ t.badge }}</span>
    </button>
    <UiMenu v-if="hidden.length" :items="hidden" trigger-text="More" :label="`More ${label.toLowerCase()}`" @select="emit('update:modelValue', $event)" />
    <!-- Pengukur lebar tiap tab (tidak terlihat, tidak terbaca). -->
    <div v-if="overflow === 'menu'" ref="measure" class="ui-tabs__measure" aria-hidden="true">
      <span v-for="t in tabs" :key="t.value" class="ui-tab" data-w>{{ t.label }}<span v-if="t.badge" class="ui-tab__badge">{{ t.badge }}</span></span>
      <span class="ui-tab" data-more>More<span style="width: 18px"></span></span>
    </div>
  </div>
</template>

<style scoped>
.ui-tabs { display: flex; flex-wrap: wrap; gap: 0 18px; min-width: 0; position: relative; }
.ui-tabs--menu { flex-wrap: nowrap; }
.ui-tabs__measure { position: absolute; left: 0; top: 0; width: 0; height: 0; overflow: hidden; visibility: hidden; pointer-events: none; display: flex; gap: 0 18px; white-space: nowrap; }
.ui-tab {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 6px;
  height: 36px;
  padding: 0;
  border: 0;
  border-bottom: 2px solid transparent;
  background: none;
  color: var(--muted);
  font: 500 var(--text-sm) var(--font-sans);
  white-space: nowrap;
  cursor: pointer;
  transition: color var(--dur-fast) var(--ease), border-color var(--dur-fast) var(--ease);
}
.ui-tab:hover { color: var(--text); }
.ui-tab--on { color: var(--text); border-bottom-color: var(--accent); }
.ui-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.ui-tab__badge {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-xs);
  background: var(--surface3);
  color: var(--text);
  font: 500 var(--text-xs) var(--font-mono);
}
.ui-tab__badge--alert { background: color-mix(in srgb, var(--red) 16%, transparent); color: var(--red); }
</style>
