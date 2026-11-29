// Simbol dokumen dari LSP (`textDocument/documentSymbol`) untuk Quick Open
// `@` dan breadcrumbs. Server bisa menjawab pohon (DocumentSymbol) atau
// daftar datar (SymbolInformation); keduanya dinormalkan ke pohon `Sym`.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export interface Pos { line: number; character: number }
export interface Range { start: Pos; end: Pos }
export interface Sym { name: string; kind: number; detail?: string; range: Range; sel: Range; children: Sym[] }
export interface FlatSym { sym: Sym; container: string }

const KIND: Record<number, string> = {
  1: 'file', 2: 'module', 3: 'namespace', 4: 'package', 5: 'class', 6: 'method', 7: 'property', 8: 'field',
  9: 'constructor', 10: 'enum', 11: 'interface', 12: 'function', 13: 'variable', 14: 'constant', 15: 'string',
  16: 'number', 17: 'boolean', 18: 'array', 19: 'object', 20: 'key', 21: 'null', 22: 'enum member', 23: 'struct',
  24: 'event', 25: 'operator', 26: 'type',
}
export function kindName(kind: number): string {
  return KIND[kind] ?? 'symbol'
}

function before(a: Pos, b: Pos): boolean {
  return a.line < b.line || (a.line === b.line && a.character <= b.character)
}
export function contains(r: Range, p: Pos): boolean {
  return before(r.start, p) && before(p, r.end)
}

/** Jawaban server → pohon simbol, urut posisi. */
export function normalize(result: unknown): Sym[] {
  if (!Array.isArray(result)) return []
  const out: Sym[] = []
  const flat: { s: Sym; container?: string }[] = []
  for (const it of result as Record<string, unknown>[]) {
    if (!it || typeof it.name !== 'string') continue
    if (it.range && it.selectionRange) out.push(fromTree(it))
    else if (it.location && typeof it.location === 'object') {
      const range = (it.location as { range: Range }).range
      flat.push({ s: { name: it.name, kind: Number(it.kind) || 0, range, sel: range, children: [] }, container: typeof it.containerName === 'string' ? it.containerName : undefined })
    }
  }
  if (flat.length) {
    // Daftar datar: susun pohon dari rentang (simbol di dalam rentang simbol lain).
    flat.sort((a, b) => a.s.range.start.line - b.s.range.start.line || a.s.range.start.character - b.s.range.start.character)
    const stack: Sym[] = []
    for (const { s } of flat) {
      while (stack.length && !contains(stack[stack.length - 1].range, s.range.start)) stack.pop()
      if (stack.length) stack[stack.length - 1].children.push(s)
      else out.push(s)
      stack.push(s)
    }
  }
  return out
}
function fromTree(it: Record<string, unknown>): Sym {
  const kids = Array.isArray(it.children) ? (it.children as Record<string, unknown>[]).filter((c) => c && typeof c.name === 'string').map(fromTree) : []
  return { name: String(it.name), kind: Number(it.kind) || 0, detail: typeof it.detail === 'string' ? it.detail : undefined, range: it.range as Range, sel: it.selectionRange as Range, children: kids }
}

/** Semua simbol dengan nama induknya (untuk Quick Open `@`). */
export function flatten(tree: Sym[], container = ''): FlatSym[] {
  const out: FlatSym[] = []
  for (const s of tree) {
    out.push({ sym: s, container })
    out.push(...flatten(s.children, container ? `${container}.${s.name}` : s.name))
  }
  return out
}

/** Rantai simbol yang memuat posisi (untuk breadcrumbs). */
export function chainAt(tree: Sym[], p: Pos): Sym[] {
  const out: Sym[] = []
  let level = tree
  for (;;) {
    const hit = level.find((s) => contains(s.range, p))
    if (!hit) return out
    out.push(hit)
    level = hit.children
  }
}
