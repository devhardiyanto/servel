<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbDiagramPositions, dbSaveDiagramPositions, dbSchemaDiagram, type DiagramPosition, type DiagramTable } from '../api'
import { columnHeight, diagramKey, edge, headerHeight, layout, relationships, tableHeight, tableWidth } from '../schemaDiagram'
import { openStructure, tabCommands, toast, type Tab } from '../store'
import { dbDiagramPng } from '../api'

const props = defineProps<{ tab: Tab }>()
const id = props.tab.connId!
const database = props.tab.path?.[0] ?? ''
const svg = ref<SVGSVGElement>()
const tables = ref<DiagramTable[]>([])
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
const bounds = computed(() => {
  const boxes = tables.value.flatMap((table) => {
    const point = placed.value.get(diagramKey(table.table))
    return point ? [{ ...point, height: tableHeight(table) }] : []
  })
  const x = Math.min(0, ...boxes.map((p) => p.x - 45))
  const y = Math.min(0, ...boxes.map((p) => p.y - 45))
  return { x, y, width: Math.max(400, ...boxes.map((p) => p.x + tableWidth + 62)) - x,
    height: Math.max(240, ...boxes.map((p) => p.y + p.height + 45)) - y }
})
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
    tables.value = objects
    positions.value = layout(objects, relationships(objects), saved)
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { loading.value = false }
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
    const b = bounds.value
    const scale = Math.min(2, 4096 / Math.max(b.width, b.height))
    const width = Math.ceil(b.width * scale)
    const height = Math.ceil(b.height * scale)
    clone.setAttribute('viewBox', [b.x,b.y,b.width,b.height].join(' '))
    clone.setAttribute('width', String(width))
    clone.setAttribute('height', String(height))
    const style = getComputedStyle(svg.value)
    for (const name of ['--surface', '--surface2', '--border-strong', '--text', '--muted', '--accent', '--bg']) {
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

onMounted(() => {
  tabCommands.set(props.tab.id, { refresh: () => { void load() } })
  void load()
})
</script>

<template>
  <section class="bs-shell">
    <div class="dq-toolbar">
      <strong>ER diagram · {{ database }}</strong><span class="kd-sp"></span>
      <button class="kd-btn sm" type="button" aria-label="Zoom out" @click="zoom(1/1.15)">−</button>
      <button class="kd-btn sm" type="button" aria-label="Zoom in" @click="zoom(1.15)">+</button>
      <button class="kd-btn sm" type="button" @click="fit">Fit</button>
      <button class="kd-btn sm" type="button" :disabled="!tables.length || exporting" @click="exportPng">Export PNG</button>
    </div>
    <p v-if="error" class="dq-notice" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></p>
    <p v-if="loading" class="dq-summary" role="status">Loading tables and foreign keys…</p>
    <p v-else-if="!tables.length && !error" class="dq-summary">This database has no tables.</p>
    <svg v-if="tables.length" ref="svg" class="bs-diagram" xmlns="http://www.w3.org/2000/svg" :viewBox="viewBox" role="group"
      aria-label="Entity relationship diagram" font-family="sans-serif" @wheel="wheel">
      <defs>
        <marker id="bs-fk-arrow" markerWidth="6" markerHeight="6" refX="5" refY="3" orient="auto"><path d="M0 0 L6 3 L0 6 Z" fill="context-stroke" /></marker>
      </defs>
      <path v-for="(link, i) in links" :key="i" :d="edge(link,placed.get(link.from)!,placed.get(link.to)!)"
        fill="none" :stroke="selected === link.from || selected === link.to ? 'var(--accent)' : 'var(--muted)'"
        stroke-width="2" marker-end="url(#bs-fk-arrow)"><title>{{ link.name }}</title></path>
      <g v-for="t in tables" :key="diagramKey(t.table)" role="button" tabindex="0" :aria-label="`${t.table.name}, open Structure`"
        :aria-pressed="selected === diagramKey(t.table)" :transform="`translate(${placed.get(diagramKey(t.table))?.x ?? 0} ${placed.get(diagramKey(t.table))?.y ?? 0})`"
        @pointerdown="start($event,diagramKey(t.table))" @pointermove="move" @pointerup="end" @pointercancel="end"
        @dblclick="openStructure(id,t.table)" @keydown="key($event,t)">
        <title>{{ t.table.schema ? t.table.schema + '.' : '' }}{{ t.table.name }}</title>
        <rect :width="tableWidth" :height="tableHeight(t)" rx="6" fill="var(--surface)" stroke-width="2"
          :stroke="selected === diagramKey(t.table) || related.has(diagramKey(t.table)) ? 'var(--accent)' : 'var(--border-strong)'" />
        <path :d="`M2 6 Q2 2 6 2 H${tableWidth - 6} Q${tableWidth-2} 2 ${tableWidth-2} 6 V${headerHeight} H2 Z`" fill="var(--surface2)" />
        <text x="10" y="21" fill="var(--text)" font-size="14" font-weight="600">{{ t.table.name.slice(0, 24) }}</text>
        <g v-for="(c,i) in t.columns" :key="c.name" :transform="`translate(0 ${headerHeight + columnHeight*i})`">
          <text x="10" y="15" fill="var(--text)" font-size="12">{{ c.name.slice(0,22) }}</text>
          <text :x="tableWidth-10" y="15" text-anchor="end" fill="var(--accent)" font-size="10">{{ [c.primaryKey ? 'PK' : '', t.foreignKeys.some((f) => f.columns.includes(c.name)) ? 'FK' : ''].filter(Boolean).join(' · ') }}</text>
        </g>
      </g>
    </svg>
    <div v-if="tables.length" class="dq-summary">{{ tables.length }} tables · Drag to move. Shift + arrows move the focused table.</div>
  </section>
</template>
