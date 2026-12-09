<script setup lang="ts">
// Flame graph sederhana (SVG, tanpa pustaka). Lebar kotak = waktu inklusif
// panggilan itu. Klik atau Enter pada kotak memperbesar ke kotak itu; kotak
// yang cukup lebar untuk berlabel bisa difokus dengan Tab.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import { flameDepth, formatUs, shortName, type Profile } from '@/utils/profile'

const props = defineProps<{ profile: Profile }>()
const emit = defineEmits<{ select: [name: string] }>()

const ROW = 18
const LABEL_PX = 48
const root = ref<HTMLElement | null>(null)
const width = ref(800)
/** Kotak yang diperbesar (indeks ke profile.flame), atau null. */
const zoom = ref<number | null>(null)

let ro: ResizeObserver | null = null
onMounted(() => {
  if (!root.value) return
  width.value = root.value.clientWidth || 800
  ro = new ResizeObserver(() => { if (root.value) width.value = root.value.clientWidth || width.value })
  ro.observe(root.value)
})
onBeforeUnmount(() => ro?.disconnect())
watch(() => props.profile.id, () => { zoom.value = null })

const view = computed(() => {
  const z = zoom.value != null ? props.profile.flame[zoom.value] : null
  const total = props.profile.total || props.profile.flame.find((r) => r.d === 0)?.w || 0
  return z ? { x0: z.x, span: z.w, d0: z.d } : { x0: 0, span: total, d0: 0 }
})

const rects = computed(() => {
  const { x0, span, d0 } = view.value
  if (span <= 0) return []
  const k = width.value / span
  return props.profile.flame
    .map((r, i) => ({ i, name: props.profile.names[r.n] ?? '?', d: r.d, x: (r.x - x0) * k, w: r.w * k, us: r.w }))
    .filter((r) => r.d >= d0 && r.x + r.w > 0 && r.x < width.value && r.w >= 1)
    .map((r) => ({ ...r, x: Math.max(0, r.x), w: Math.min(r.w, width.value - Math.max(0, r.x)), d: r.d - d0 }))
})
const height = computed(() => Math.max(1, flameDepth(rects.value)) * ROW)

function label(r: { name: string; w: number }): string {
  const s = shortName(r.name)
  const fit = Math.floor((r.w - 6) / 6.5)
  if (fit < 3) return ''
  return s.length > fit ? `${s.slice(0, Math.max(1, fit - 1))}…` : s
}

function pick(i: number, name: string): void {
  zoom.value = zoom.value === i ? null : i
  emit('select', name)
}

/** Warna stabil per nama (rona hangat seperti flame graph biasa). */
function fill(name: string): string {
  let h = 0
  for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0
  return `hsl(${20 + (h % 30)}, ${55 + (h % 20)}%, ${50 + (h % 12)}%)`
}
</script>

<template>
  <div class="pf">
    <div class="pf-bar">
      <span class="pf-hint">Width is time spent in a call and everything it called. Click a box to zoom in.</span>
      <UiButton v-if="zoom != null" @click="zoom = null">Reset zoom</UiButton>
    </div>
    <div ref="root" class="pf-wrap">
      <svg
        class="pf-svg"
        :width="width"
        :height="height"
        :viewBox="`0 0 ${width} ${height}`"
        role="group"
        :aria-label="`Flame graph of ${profile.method} ${profile.uri}`"
      >
        <g
          v-for="r in rects"
          :key="r.i"
          class="pf-box"
          :transform="`translate(${r.x},${r.d * ROW})`"
          :tabindex="r.w >= LABEL_PX ? 0 : undefined"
          :role="r.w >= LABEL_PX ? 'button' : undefined"
          :aria-label="r.w >= LABEL_PX ? `${r.name}, ${formatUs(r.us)}` : undefined"
          @click="pick(r.i, r.name)"
          @keydown.enter.prevent="pick(r.i, r.name)"
          @keydown.space.prevent="pick(r.i, r.name)"
        >
          <title>{{ r.name }} · {{ formatUs(r.us) }}</title>
          <rect :width="Math.max(0.5, r.w - 1)" :height="ROW - 1" rx="2" :fill="fill(r.name)" />
          <text v-if="r.w >= LABEL_PX" x="4" :y="ROW - 5">{{ label(r) }}</text>
        </g>
      </svg>
    </div>
  </div>
</template>

<style scoped>
.pf { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.pf-bar { display: flex; gap: var(--space-2); align-items: center; min-height: 26px; }
.pf-hint { margin-right: auto; color: var(--faint); font-size: var(--text-xs); }
.pf-wrap { width: 100%; overflow: hidden; border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); }
.pf-svg { display: block; }
.pf-box { cursor: pointer; }
.pf-box text { font-family: var(--font-mono); font-size: 11px; fill: #1a1206; pointer-events: none; }
.pf-box:hover rect { filter: brightness(1.1); }
.pf-box:focus { outline: none; }
.pf-box:focus-visible rect { stroke: var(--accent); stroke-width: 2px; }
</style>
