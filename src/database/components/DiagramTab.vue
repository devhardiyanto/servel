<script setup lang="ts">
// ER diagram (KD-S2): kotak per tabel, garis dari kolom FK. Posisi tersimpan
// per database; klik menyorot relasi, dobel klik membuka struktur.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbDiagramPng, dbDiagramPositions, dbSaveDiagramPositions, dbSchemaDiagram, dbTree, type DiagramPosition, type DiagramTable } from '../api'
import { diagramKey, edge, keysOnly, layout, relationships, tableHeight, tableWidth } from '../schemaDiagram'
import { formatDetail } from '../treeFormat'
import DiagramBox from './DiagramBox.vue'
import Icon from './Icon.vue'
import { openStructure, tabCommands, toast, type Tab } from '../store'

const props = defineProps<{ tab: Tab }>()
const id = props.tab.connId!
const database = props.tab.path?.[0] ?? ''
const svg = ref<SVGSVGElement>()
const all = ref<DiagramTable[]>([])
const compact = ref(false)
const tables = computed(() => (compact.value ? keysOnly(all.value) : all.value))
const counts = ref<Record<string, string>>({})
const view = ref({ width: 0, height: 0 })
const positions = ref<DiagramPosition[]>([])
const selected = ref(props.tab.table ? diagramKey(props.tab.table) : '')
watch(() => props.tab.table, (table) => { if (table) selected.value = diagramKey(table) })
const dragViewBox = ref('')
const loading = ref(false)
const exporting = ref(false)
const error = ref('')
const clipping = ref({ x: 0, y: 0, factor: 1 })
const links = computed(() => relationships(tables.value))
const placed = computed(() => new Map(positions.value.map((p) => [p.table, p])))
const related = computed(() => new Set(links.value.filter((r) => r.from === selected.value || r.to === selected.value).flatMap((r) => [r.from, r.to])))
const plural = (n: number, one: string) => `${n.toLocaleString('en-US')} ${one}${n === 1 ? '' : 's'}`
/** Kolom FK tabel terpilih beserta kolom yang dirujuknya. */
const marked = computed(() => new Set(links.value.filter((r) => r.from === selected.value || r.to === selected.value)
  .flatMap((r) => [`${r.from}:${r.fromColumn}`, `${r.to}:${r.toColumn}`])))
const content = computed(() => {
  const boxes = tables.value.flatMap((table) => {
    const point = placed.value.get(diagramKey(table.table))
    return point ? [{ ...point, height: tableHeight(table) }] : []
  })
  const x = Math.min(0, ...boxes.map((p) => p.x - 45))
  const y = Math.min(0, ...boxes.map((p) => p.y - 45))
  return { x, y, width: Math.max(400, ...boxes.map((p) => p.x + tableWidth + 62)) - x,
    height: Math.max(240, ...boxes.map((p) => p.y + p.height + 45)) - y }
})
// Diagram kecil tampil 100%, bukan diperbesar memenuhi panel.
const bounds = computed(() => ({ ...content.value, width: Math.max(content.value.width, view.value.width), height: Math.max(content.value.height, view.value.height) }))
const percent = computed(() => Math.round(Math.min(view.value.width / bounds.value.width, view.value.height / bounds.value.height) * clipping.value.factor * 100))
const viewBox = computed(() => {
  const b = bounds.value
  const z = clipping.value
  if (dragViewBox.value) return dragViewBox.value
  return [b.x + z.x, b.y + z.y, b.width / z.factor, b.height / z.factor].join(' ')
})
let dragging: { id: string; pointer: number; x: number; y: number; moved: boolean } | null = null
let saving = Promise.resolve()

async function load(): Promise<void> {
  if (loading.value) return
  loading.value = true
  error.value = ''
  try {
    const [objects, saved] = await Promise.all([dbSchemaDiagram(id, database), dbDiagramPositions(id, database)])
    all.value = objects
    positions.value = layout(objects, relationships(objects), saved)
    void loadCounts()
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { loading.value = false }
}

/** Perkiraan baris dari pohon. Gagal hanya mengosongkan angkanya. */
async function loadCounts(): Promise<void> {
  const schemas = [...new Set(all.value.map((t) => t.table.schema))]
  const found: Record<string, string> = {}
  await Promise.all(schemas.map(async (schema) => {
    const nodes = await dbTree(id, [database, ...(schema === null ? [] : [schema]), 'tables']).catch(() => [])
    for (const n of nodes) found[JSON.stringify([schema, n.name])] = formatDetail(n.detail)
  }))
  counts.value = found
}

function autoLayout(): void {
  positions.value = layout(tables.value, links.value, [])
  fit()
  persist()
}

function persist(): void {
  const data = positions.value.map((p) => ({ ...p }))
  saving = saving.then(() => dbSaveDiagramPositions(id, database, data)).catch((e) => { error.value = asDbError(e).message })
}

function point(event: PointerEvent): DOMPoint | undefined {
  const matrix = svg.value?.getScreenCTM()
  return matrix ? new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse()) : undefined
}

function start(event: PointerEvent, key: string): void {
  if (event.button !== 0) return
  const p = point(event)
  const pos = placed.value.get(key)
  if (!p || !pos) return
  selected.value = key
  dragViewBox.value = viewBox.value
  dragging = { id: key, pointer: event.pointerId, x: p.x - pos.x, y: p.y - pos.y, moved: false }
  ;(event.currentTarget as SVGGElement).setPointerCapture(event.pointerId)
}

function move(event: PointerEvent): void {
  if (!dragging || dragging.pointer !== event.pointerId) return
  const p = point(event)
  const pos = placed.value.get(dragging.id)
  if (!p || !pos) return
  pos.x = p.x - dragging.x
  pos.y = p.y - dragging.y
  dragging.moved = true
}

function end(event: PointerEvent): void {
  if (!dragging || dragging.pointer !== event.pointerId) return
  if (dragging.moved) persist()
  dragging = null
  dragViewBox.value = ''
}

function key(event: KeyboardEvent, table: DiagramTable): void {
  const name = diagramKey(table.table)
  if (event.key === 'Enter') { event.preventDefault(); openStructure(id, table.table); return }
  if (event.key === ' ') { event.preventDefault(); selected.value = name; return }
  const delta: Record<string, [number, number]> = { ArrowLeft: [-20,0], ArrowRight: [20,0], ArrowUp: [0,-20], ArrowDown: [0,20] }
  const step = event.shiftKey ? delta[event.key] : null
  const p = placed.value.get(name)
  if (!step || !p) return
  event.preventDefault()
  p.x += step[0]
  p.y += step[1]
  persist()
}

function fit(): void { clipping.value = { x: 0, y: 0, factor: 1 } }

function zoom(amount: number): void {
  const old = clipping.value.factor
  const factor = Math.max(0.5, Math.min(4, old * amount))
  clipping.value = { factor, x: clipping.value.x + bounds.value.width * (1/old - 1/factor)/2,
    y: clipping.value.y + bounds.value.height * (1/old - 1/factor)/2 }
}

function wheel(event: WheelEvent): void {
  if (!event.ctrlKey && !event.metaKey) return
  event.preventDefault()
  zoom(event.deltaY < 0 ? 1.15 : 1/1.15)
}

async function exportPng(): Promise<void> {
  if (!svg.value || exporting.value) return
  exporting.value = true
  error.value = ''
  try {
    const path = await save({ title: 'Export ER diagram', defaultPath: `${database}-erd.png`, filters: [{name: 'PNG', extensions: ['png']}] })
    if (!path || !svg.value) return
    const clone = svg.value.cloneNode(true) as SVGSVGElement
    const b = content.value
    const scale = Math.min(2, 4096 / Math.max(b.width, b.height))
    const width = Math.ceil(b.width * scale)
    const height = Math.ceil(b.height * scale)
    clone.setAttribute('viewBox', [b.x,b.y,b.width,b.height].join(' '))
    clone.setAttribute('width', String(width))
    clone.setAttribute('height', String(height))
    const style = getComputedStyle(svg.value)
    for (const name of ['--surface', '--surface2', '--border-strong', '--text', '--muted', '--faint', '--accent', '--amber', '--bg', '--font-sans', '--font-mono']) {
      clone.style.setProperty(name, style.getPropertyValue(name))
    }
    const image = new Image()
    image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(new XMLSerializer().serializeToString(clone))
    await image.decode()
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('Could not render the PNG.')
    ctx.fillStyle = style.getPropertyValue('--bg')
    ctx.fillRect(0, 0, width, height)
    ctx.drawImage(image, 0, 0, width, height)
    await dbDiagramPng(path, canvas.toDataURL('image/png').split(',')[1])
    toast('Exported ER diagram.')
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { exporting.value = false }
}

let watcher: ResizeObserver | undefined
watch(svg, (el) => {
  watcher?.disconnect()
  if (!el) return
  watcher = new ResizeObserver(() => { view.value = { width: el.clientWidth, height: el.clientHeight } })
  watcher.observe(el)
})
onBeforeUnmount(() => watcher?.disconnect())

onMounted(() => {
  tabCommands.set(props.tab.id, { refresh: () => { void load() } })
  void load()
})
</script>

<template>
  <section class="bs-shell">
    <div class="bd-bar">
      <strong>{{ database }}</strong>
      <span v-if="tables.length" class="kd-help">{{ plural(tables.length, 'table') }} · {{ plural(links.length, 'relation') }} from foreign keys</span>
      <span class="kd-sp"></span>
      <div class="kd-seg" role="radiogroup" aria-label="Columns shown">
        <button type="button" role="radio" :aria-checked="!compact" @click="compact = false">All columns</button>
        <button type="button" role="radio" :aria-checked="compact" @click="compact = true">Keys only</button>
      </div>
      <button class="kd-btn sm quiet" type="button" title="Arrange the tables again. This replaces the saved positions." :disabled="!tables.length" @click="autoLayout"><Icon name="schema" />Auto layout</button>
      <button class="kd-btn sm" type="button" :disabled="!tables.length || exporting" @click="exportPng"><span v-if="exporting" class="kd-spin" aria-hidden="true"></span><Icon v-else name="export" />Export PNG</button>
    </div>
    <p v-if="error" class="dq-notice" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></p>
    <p v-if="loading && !tables.length" class="bd-note kd-row" role="status"><span class="kd-spin" aria-hidden="true"></span>Loading tables and foreign keys…</p>
    <p v-else-if="!tables.length && !error" class="bd-note">This database has no tables.</p>
    <div v-if="tables.length" class="er">
      <svg ref="svg" class="bs-diagram" xmlns="http://www.w3.org/2000/svg" :viewBox="viewBox" preserveAspectRatio="xMinYMin meet" role="group"
        aria-label="Entity relationship diagram" font-family="var(--font-sans)" @wheel="wheel">
        <path v-for="(link, i) in links" :key="i" :d="edge(link,placed.get(link.from)!,placed.get(link.to)!)"
          fill="none" :stroke="selected === link.from || selected === link.to ? 'var(--accent)' : 'var(--muted)'"
          stroke-width="1.4"><title>{{ link.name }}</title></path>
        <DiagramBox v-for="t in tables" :key="diagramKey(t.table)" :table="t" :rows="counts[diagramKey(t.table)] ?? ''"
          :x="placed.get(diagramKey(t.table))?.x ?? 0" :y="placed.get(diagramKey(t.table))?.y ?? 0"
          :selected="selected === diagramKey(t.table)" :related="related.has(diagramKey(t.table))" :marked="(i) => marked.has(`${diagramKey(t.table)}:${i}`)"
          @pointerdown="start($event,diagramKey(t.table))" @pointermove="move" @pointerup="end" @pointercancel="end"
          @dblclick="openStructure(id,t.table)" @keydown="key($event,t)" />
      </svg>
      <div class="er-legend kd-help" title="Drag a table to move it. Shift and arrow keys move the focused table. Double-click opens its structure.">
        <span><Icon name="key" :size="12" class="pk" />primary key</span><span><span class="fk">FK</span>foreign key</span>
        <span><svg width="26" height="12" viewBox="0 0 26 12" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M1 6h24M1 1l8 5-8 5M20 1v10" /></svg>many to one</span>
      </div>
      <div class="er-zoom" role="group" aria-label="Zoom">
        <button class="kd-ib" type="button" aria-label="Zoom out" title="Zoom out (Ctrl scroll)" @click="zoom(1/1.15)"><Icon name="zoomout" /></button>
        <span class="pct" role="status">{{ percent }}%</span>
        <button class="kd-ib" type="button" aria-label="Zoom in" title="Zoom in (Ctrl scroll)" @click="zoom(1.15)"><Icon name="zoomin" /></button>
        <button class="kd-ib" type="button" aria-label="Fit to window" title="Fit to window" @click="fit"><Icon name="fit" /></button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.er { position: relative; flex: 1; min-height: 0; display: flex; }
.er-legend, .er-zoom { position: absolute; bottom: 12px; display: flex; align-items: center; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); }
.er-legend { left: 12px; gap: 14px; padding: 6px 10px; flex-wrap: wrap; }
.er-legend > span { display: inline-flex; align-items: center; gap: 6px; }
.er-legend .pk { color: var(--amber); }
.er-legend .fk { padding: 0 4px; border-radius: 3px; border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent); color: var(--accent); font: 600 10px var(--font-sans); }
.er-zoom { right: 12px; gap: 2px; padding: 3px; }
.er-zoom .pct { min-width: 44px; text-align: center; font: 12px var(--font-mono); color: var(--muted); }
</style>
