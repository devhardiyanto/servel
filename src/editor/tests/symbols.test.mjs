// node --test "src/editor/tests/*.test.mjs"
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { chainAt, flatten, normalize, kindName } from '../symbols.ts'

const r = (l1, c1, l2, c2) => ({ start: { line: l1, character: c1 }, end: { line: l2, character: c2 } })

test('hierarchical symbols', () => {
  const tree = normalize([{ name: 'User', kind: 5, range: r(4, 0, 10, 1), selectionRange: r(4, 6, 4, 10), children: [{ name: 'name', kind: 6, range: r(6, 4, 9, 5), selectionRange: r(6, 20, 6, 24) }] }])
  assert.equal(tree.length, 1)
  assert.deepEqual(chainAt(tree, { line: 7, character: 2 }).map((s) => s.name), ['User', 'name'])
  assert.deepEqual(chainAt(tree, { line: 1, character: 0 }), [])
  assert.deepEqual(flatten(tree).map((f) => [f.sym.name, f.container]), [['User', ''], ['name', 'User']])
  assert.equal(kindName(6), 'method')
})

test('flat symbol information becomes a tree', () => {
  const loc = (range) => ({ uri: 'file:///a.go', range })
  const tree = normalize([
    { name: 'inner', kind: 12, location: loc(r(2, 0, 3, 0)) },
    { name: 'Outer', kind: 23, location: loc(r(1, 0, 5, 0)) },
    { name: 'last', kind: 12, location: loc(r(7, 0, 8, 0)) },
  ])
  assert.deepEqual(tree.map((s) => s.name), ['Outer', 'last'])
  assert.deepEqual(tree[0].children.map((s) => s.name), ['inner'])
  assert.deepEqual(normalize(null), [])
})
