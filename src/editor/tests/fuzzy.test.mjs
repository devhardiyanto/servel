// Uji urutan Quick Open: `node --test "src/editor/tests/*.test.mjs"`.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fuzzy, rank } from '../fuzzy.ts'

const paths = [
  'acme-web/server/api/invoice.controller.ts',
  'acme-api/tests/Feature/InvoiceControllerTest.php',
  'acme-admin/app/Http/Controllers/InvoiceController.php',
  'acme-api/app/Http/Controllers/InvoiceController.php',
]

test('shorter names and the current folder come first', () => {
  const got = rank('invctrl', paths, 40, 'acme-api/').map((m) => m.path)
  assert.equal(got[0], 'acme-api/app/Http/Controllers/InvoiceController.php')
  assert.equal(got[1], 'acme-admin/app/Http/Controllers/InvoiceController.php')
  assert.equal(got.length, 4)
})

test('best letters win over the first occurrence', () => {
  const m = fuzzy('ic', 'app/InvoiceController.php')
  assert.deepEqual(m.hits, [4, 11])
  assert.equal(fuzzy('zz', 'app/a.php'), null)
  assert.deepEqual(fuzzy('', 'a').hits, [])
})

test('a match in the file name beats a match in the folder', () => {
  assert.equal(rank('user', ['user/a/index.ts', 'src/models/User.php'])[0].path, 'src/models/User.php')
})
