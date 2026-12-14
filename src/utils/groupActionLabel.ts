type Target = { id: string }

/** Selama pencarian, aksi kelompok tetap mencakup project di luar hasil. */
export function groupActionLabel(action: 'Start' | 'Stop', targets: Target[], visible: Target[] | null): string {
  if (!visible) return `${action} all`
  const matches = new Set(visible.map((p) => p.id))
  const hidden = targets.filter((p) => !matches.has(p.id)).length
  return `${action} all ${targets.length} in group (${hidden} hidden)`
}
