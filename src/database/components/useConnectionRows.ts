import { computed, ref, watch } from 'vue'
import type { Connection, TreeNode } from '../api'
import { type GroupMode, groupConnections, hasObjectTree, matchesConnection } from '../connections'
import { pinnedFirst } from '../pinnedTables'
import { db, live, nodeId } from '../store'

export type Row =
  | { type: 'group'; key: string; label: string; hint: string; projectId?: string }
  | { type: 'add'; key: string; projectId: string }
  | { type: 'conn'; key: string; id: string; level: 1; conn: Connection; expanded: boolean }
  | { type: 'node'; key: string; id: string; level: number; conn: Connection; node: TreeNode; expanded: boolean }
  | { type: 'note'; key: string; level: number; text: string; tone: 'muted' | 'err' | 'loading'; conn: Connection; retryPath?: string[] }

export function useConnectionRows() {
  const groupKey = 'kova.db.group'
  const savedGroup = localStorage.getItem(groupKey)
  const mode = ref<GroupMode>(savedGroup === 'folder' || savedGroup === 'type' ? savedGroup : 'project')
  watch(mode, value => localStorage.setItem(groupKey, value))
  const filter = ref('')
  const q = computed(() => filter.value.trim().toLowerCase())

  /** Ada node termuat di bawah path ini yang cocok dengan filter. */
  function subtreeMatches(connId: string, path: string[]): boolean {
    const st = db.nodes[nodeId(connId, path)]
    if (!st?.items) return false
    return st.items.some((n) => n.name.toLowerCase().includes(q.value) || (n.hasChildren && subtreeMatches(connId, n.path)))
  }

  const groups = computed(() => {
    const list = q.value ? db.connections.filter((c) => matchesConnection(c, q.value) || subtreeMatches(c.id, [])) : db.connections
    return groupConnections(list, mode.value)
  })

  const rows = computed<Row[]>(() => {
    const out: Row[] = []
    const filtering = !!q.value
    for (const g of groups.value) {
      out.push({ type: 'group', key: `g:${g.id}`, label: g.label, hint: g.hint, projectId: g.projectId })
      for (const c of g.items) {
        const id = nodeId(c.id, [])
        const nameHit = matchesConnection(c, q.value)
        const expanded = !!db.expanded[id] || (filtering && !nameHit && subtreeMatches(c.id, []))
        out.push({ type: 'conn', key: id, id, level: 1, conn: c, expanded })
        if (expanded) pushConnChildren(out, c, filtering && !nameHit)
      }
      if (g.projectId) out.push({ type: 'add', key: 'add:' + g.id, projectId: g.projectId })
    }
    return out
  })

  function pushConnChildren(out: Row[], c: Connection, filtering: boolean): void {
    const l = live(c.id)
    const k = (s: string) => `${c.id}:${s}`
    if (l.status === 'connecting') { out.push({ type: 'note', key: k('conn'), level: 2, text: 'Connecting…', tone: 'loading', conn: c }); return }
    if (l.status === 'error') { out.push({ type: 'note', key: k('err'), level: 2, text: l.error?.message ?? 'Could not connect.', tone: 'err', conn: c }); return }
    if (l.status !== 'connected') { out.push({ type: 'note', key: k('idle'), level: 2, text: 'Not connected. Press Enter to connect.', tone: 'muted', conn: c }); return }
    if (hasObjectTree(c.kind)) pushChildren(out, c, [], 2, filtering)
  }

  function pushChildren(out: Row[], c: Connection, path: string[], level: number, filtering: boolean): void {
    const st = db.nodes[nodeId(c.id, path)]
    const k = (s: string) => `${nodeId(c.id, path)}:${s}`
    if (!st || (st.loading && !st.items)) {
      out.push({ type: 'note', key: k('loading'), level, text: 'Loading…', tone: 'loading', conn: c })
      return
    }
    if (st.error) { out.push({ type: 'note', key: k('err'), level, text: st.error.message, tone: 'err', conn: c, retryPath: path }); return }
    const items = st.items ?? []
    if (!items.length) { out.push({ type: 'note', key: k('empty'), level, text: 'Empty', tone: 'muted', conn: c }); return }
    for (const n of pinnedFirst(items, (node) => nodeId(c.id, node.path))) {
      const id = nodeId(c.id, n.path)
      const hit = n.name.toLowerCase().includes(q.value)
      const deep = filtering && n.hasChildren && subtreeMatches(c.id, n.path)
      if (filtering && !hit && !deep) continue
      const expanded = n.hasChildren && (!!db.expanded[id] || (filtering && deep))
      out.push({ type: 'node', key: id, id, level, conn: c, node: n, expanded })
      if (expanded) pushChildren(out, c, n.path, level + 1, filtering && !hit)
    }
  }

  const items = computed(() => rows.value.filter((r): r is Extract<Row, { type: 'conn' | 'node' }> => r.type === 'conn' || r.type === 'node'))
  /** Satu-satunya treeitem dengan tabindex 0 (roving). */
  const focusId = computed(() => (db.selected && items.value.some((r) => r.id === db.selected) ? db.selected : items.value[0]?.id ?? null))

  return {
    mode, filter, rows, items, focusId,
  }
}
