// Uji fungsi murni Kova Editor: `node --test "src/editor/tests/*.test.mjs"`
// (Node 22.18+ membaca file .ts langsung; versi lebih lama: tambah --experimental-strip-types).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { baseName, dirName, isInside, joinPath, movedPath, placeOf, relPath, rootFor, samePath, splitNewName, tabHints } from '../paths.ts'

test('paths on Windows and Unix', () => {
  assert.equal(baseName('C:\\dev\\shop-api\\app\\User.php'), 'User.php')
  assert.equal(dirName('C:\\dev\\shop-api\\app'), 'C:\\dev\\shop-api')
  assert.equal(dirName('C:\\dev'), 'C:\\')
  assert.equal(dirName('/home/dev/x'), '/home/dev')
  assert.equal(dirName('/x'), '/')
  assert.equal(joinPath('C:\\dev', 'a.txt'), 'C:\\dev\\a.txt')
  assert.equal(joinPath('/home/dev/', 'a.txt'), '/home/dev/a.txt')
})

test('inside and moved', () => {
  assert.ok(isInside('C:\\Dev\\Shop\\a.php', 'c:\\dev\\shop'))
  assert.ok(!isInside('C:\\dev\\shop-api\\a.php', 'C:\\dev\\shop'))
  assert.ok(!isInside('/home/dev/Shop/a', '/home/dev/shop'))
  assert.ok(samePath('C:\\A', 'c:\\a'))
  assert.equal(movedPath('/home/dev/app/src/a.ts', '/home/dev/app/src', '/home/dev/app/lib'), '/home/dev/app/lib/a.ts')
  assert.equal(movedPath('/home/dev/app/srcx/a.ts', '/home/dev/app/src', '/x'), null)
  assert.equal(relPath('C:\\dev\\shop\\app\\User.php', 'C:\\dev\\shop'), 'app/User.php')
  assert.deepEqual(splitNewName(' app/ Models/User.php '), ['app', 'Models', 'User.php'])
})

test('nested workspace folders use the deepest one', () => {
  const roots = ['C:\\dev\\acme', 'C:\\dev\\acme\\source\\api', 'C:\\dev\\acme\\source\\api-admin']
  assert.equal(rootFor(roots, 'c:\\dev\\acme\\source\\api\\app\\A.php'), roots[1])
  assert.equal(rootFor(roots, 'C:\\dev\\acme\\source\\api-admin\\A.php'), roots[2])
  assert.equal(rootFor(roots, 'C:\\dev\\acme\\compose.yaml'), roots[0])
  assert.equal(rootFor(roots, 'D:\\x.txt'), null)
})

test('tab hints tell files with the same name apart', () => {
  assert.deepEqual(tabHints(['/d/a/x.php', '/d/a/y.php'], ['/d/a']), ['', ''])
  assert.deepEqual(tabHints(['/d/a/x.php', '/d/b/x.php'], ['/d/a', '/d/b']), ['a', 'b'])
  assert.deepEqual(tabHints(['/d/a/web/index.vue', '/d/a/api/index.vue', '/d/a/index.vue'], ['/d/a']), ['web', 'api', './'])
  assert.deepEqual(tabHints(['/d/a/x/ui/i.ts', '/d/a/y/ui/i.ts'], ['/d/a', '/d/b']), ['a · x/ui', 'a · y/ui'])
})

test('place shown next to a file name', () => {
  assert.equal(placeOf('acme-api/app/Http/A.php', true), 'acme-api · app/Http')
  assert.equal(placeOf('acme-api/composer.json', true), 'acme-api')
  assert.equal(placeOf('app/Http/A.php', false), 'app/Http')
  assert.equal(placeOf('artisan', false), '')
})
