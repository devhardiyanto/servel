// node --test "src/editor/tests/*.test.mjs"
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fileIcon } from '../fileIcons.ts'
import { nestEntries, nestParent } from '../nesting.ts'
import { gitLookup, gitNote } from '../gitStatus.ts'
import { MENUS, menuForKey, resolveMenu, shortLabel } from '../menus.ts'

const f = (name, dir = false) => ({ name, path: `/p/${name}`, dir })

test('file icons by name and extension', () => {
  assert.equal(fileIcon('InvoiceController.php').label, 'php')
  assert.equal(fileIcon('composer.json').label, '{}')
  assert.equal(fileIcon('.env').label, '$')
  assert.equal(fileIcon('.env.example').label, '$')
  assert.equal(fileIcon('welcome.blade.php').label, 'bl')
  assert.equal(fileIcon('artisan').label, '·')
  assert.equal(fileIcon('App.VUE').label, 'V')
  assert.equal(fileIcon('noext.').label, '·')
})

test('nesting: lockfiles and .env variants fold under their parent', () => {
  assert.equal(nestParent('composer.lock'), 'composer.json')
  assert.equal(nestParent('pnpm-lock.yaml'), 'package.json')
  assert.equal(nestParent('.env.testing'), '.env')
  assert.equal(nestParent('.env'), null)
  const out = nestEntries([f('app', true), f('.env'), f('.env.example'), f('artisan'), f('composer.json'), f('composer.lock'), f('package.json'), f('package-lock.json')])
  assert.deepEqual(out.map((n) => [n.e.name, n.nested.map((x) => x.name)]), [
    ['app', []], ['.env', ['.env.example']], ['artisan', []], ['composer.json', ['composer.lock']], ['package.json', ['package-lock.json']],
  ])
})

test('nesting: no parent, no nesting', () => {
  const out = nestEntries([f('composer.lock'), f('.env.example'), f('yarn.lock')])
  assert.deepEqual(out.map((n) => n.e.name), ['composer.lock', '.env.example', 'yarn.lock'])
  // Folder bernama seperti induk tidak menampung file.
  assert.deepEqual(nestEntries([f('composer.json', true), f('composer.lock')]).map((n) => n.nested.length), [0, 0])
})

test('git lookup: own status, inherited untracked and ignored folders', () => {
  const g = gitLookup([{
    folder: '/w/acme-api', state: 'ok', message: '',
    files: [
      { path: '/w/acme-api/app/Http/InvoiceController.php', status: 'M', dir: false },
      { path: '/w/acme-api/scratch.php', status: 'U', dir: false },
      { path: '/w/acme-api/vendor', status: 'I', dir: true },
      { path: '/w/acme-api/storage/new', status: 'U', dir: true },
      { path: '/w/acme-api/.env', status: 'I', dir: false },
    ],
  }])
  assert.equal(g.status('/w/acme-api/app/Http/InvoiceController.php'), 'M')
  assert.equal(g.status('/w/acme-api/scratch.php'), 'U')
  assert.equal(g.status('/w/acme-api/vendor/autoload.php'), 'I')
  assert.equal(g.ignored('/w/acme-api/vendor/laravel/framework'), true)
  assert.equal(g.status('/w/acme-api/storage/new/a.txt'), 'U')
  assert.equal(g.ignored('/w/acme-api/.env'), true)
  assert.equal(g.status('/w/acme-api/routes/web.php'), null)
})

test('git lookup: Windows paths ignore case', () => {
  const g = gitLookup([{ folder: 'C:\\dev\\shop-web', state: 'ok', message: '', files: [{ path: 'C:\\dev\\shop-web\\node_modules', status: 'I', dir: true }] }])
  assert.equal(g.ignored('c:\\Dev\\shop-web\\node_modules\\vue\\index.js'), true)
  assert.equal(g.ignored('C:\\dev\\shop-web\\src\\main.ts'), false)
})

test('git notes for folders without status', () => {
  assert.match(gitNote({ folder: '/a', state: 'no-git', message: '', files: [] }, 'a'), /Git was not found/)
  assert.match(gitNote({ folder: '/a', state: 'not-repo', message: '', files: [] }, 'docs-site'), /docs-site is not a git repository/)
  assert.match(gitNote({ folder: '/a', state: 'error', message: 'bad index', files: [] }, 'a'), /bad index/)
  assert.equal(gitNote({ folder: '/a', state: 'ok', message: '', files: [] }, 'a'), null)
})

test('menus resolve palette commands and drop missing ones', () => {
  assert.deepEqual(MENUS.map((m) => m.label), ['File', 'Edit', 'Selection', 'View', 'Go', 'Terminal', 'Help'])
  assert.equal(shortLabel('File: Save'), 'Save')
  assert.equal(shortLabel('Rename Symbol'), 'Rename Symbol')
  const run = () => {}
  const file = MENUS[0]
  const got = resolveMenu(file, [{ label: 'File: Save', keys: 'Ctrl S', run }, { label: 'View: Close Editor', keys: 'Ctrl W', run }])
  assert.deepEqual(got.map((e) => e.sep ? '-' : e.label), ['Save', '-', 'Close Editor'])
  const go = resolveMenu(MENUS.find((m) => m.id === 'go'), [])
  assert.deepEqual(go.map((e) => [e.label, e.quick]), [['Go to File…', '']])
  assert.equal(menuForKey('F').id, 'file')
  assert.equal(menuForKey('z'), null)
})
