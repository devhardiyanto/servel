import { nextTick, onBeforeUnmount, ref, useTemplateRef, type ComputedRef } from 'vue'
import type { Project } from '@/types/mise'
import type { useProjectActions } from './useProjectActions'

export function useProjectReorder(all: ComputedRef<Project[]>, actions: ReturnType<typeof useProjectActions>) {
  // Seret untuk mengurutkan
  interface Drag {
    id: string
    pointerId: number
    startY: number
    dy: number
    active: boolean
    /** Tujuan: kelompok ('' = Ungrouped) dan project yang didahului (null = akhir). */
    target: { key: string; before: string | null } | null
  }
  const drag = ref<Drag | null>(null)
  const wrap = useTemplateRef<HTMLElement>('wrap')

  function onGripDown(e: PointerEvent, p: Project): void {
    if (e.button !== 0) return
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    drag.value = { id: p.id, pointerId: e.pointerId, startY: e.clientY, dy: 0, active: false, target: null }
    document.addEventListener('keydown', onDragKey, true)
  }

  function computeTarget(y: number): Drag['target'] {
    const secs = Array.from(wrap.value?.querySelectorAll<HTMLElement>('[data-sec]') ?? [])
    if (!secs.length) return null
    let sec = secs.find((el) => {
      const r = el.getBoundingClientRect()
      return y >= r.top && y <= r.bottom
    })
    if (!sec) sec = y < secs[0].getBoundingClientRect().top ? secs[0] : secs[secs.length - 1]
    const key = sec.dataset.sec ?? ''
    const cards = Array.from(sec.querySelectorAll<HTMLElement>('[data-id]')).filter((el) => el.dataset.id !== drag.value?.id)
    const next = cards.find((el) => {
      const r = el.getBoundingClientRect()
      return y < r.top + r.height / 2
    })
    return { key, before: next?.dataset.id ?? null }
  }

  function onGripMove(e: PointerEvent): void {
    const d = drag.value
    if (!d || e.pointerId !== d.pointerId) return
    d.dy = e.clientY - d.startY
    if (!d.active && Math.abs(d.dy) < 4) return
    d.active = true
    d.target = computeTarget(e.clientY)
    // Gulir daftar bila pointer di dekat tepi atas/bawahnya.
    const scroller = wrap.value?.closest<HTMLElement>('.pv-list')
    if (scroller) {
      const r = scroller.getBoundingClientRect()
      if (e.clientY < r.top + 40) scroller.scrollBy(0, -12)
      else if (e.clientY > r.bottom - 40) scroller.scrollBy(0, 12)
    }
  }

  function endDrag(): void {
    drag.value = null
    document.removeEventListener('keydown', onDragKey, true)
  }

  async function onGripUp(e: PointerEvent): Promise<void> {
    const d = drag.value
    if (!d || e.pointerId !== d.pointerId) return
    const target = d.active ? d.target : null
    endDrag()
    const p = all.value.find((x) => x.id === d.id)
    if (!p || !target) return
    await actions.moveTo(p, target.key || null, target.before)
  }

  function onDragKey(e: KeyboardEvent): void {
    if (e.key === 'Escape' && drag.value) {
      e.preventDefault()
      e.stopPropagation()
      endDrag()
    }
  }
  onBeforeUnmount(endDrag)

  function dropBefore(key: string, id: string | null): boolean {
    const t = drag.value?.active ? drag.value.target : null
    return !!t && t.key === key && t.before === id
  }

  async function onGripKey(e: KeyboardEvent, p: Project): Promise<void> {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return
    e.preventDefault()
    await actions.shift(p, e.key === 'ArrowUp' ? -1 : 1)
    await nextTick()
    wrap.value?.querySelector<HTMLElement>(`[data-grip="${p.id}"]`)?.focus()
  }

  return { drag, onGripDown, onGripUp, onGripMove, endDrag, dropBefore, onGripKey }
}
