// node --test "src/editor/tests/*.test.mjs"
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { findLogLink, projectFor } from '../logLinks.ts'

test('finds path and line in log text', () => {
  assert.deepEqual(findLogLink('ErrorException in C:\\dev\\shop-api\\app\\User.php on line 12'), { path: 'C:\\dev\\shop-api\\app\\User.php', line: 12, absolute: true })
  assert.deepEqual(findLogLink('at /home/dev/go-search-api/main.go:7:3'), { path: '/home/dev/go-search-api/main.go', line: 7, absolute: true })
  assert.deepEqual(findLogLink('#0 C:\\dev\\shop-api\\vendor\\x\\Y.php(88): foo()'), { path: 'C:\\dev\\shop-api\\vendor\\x\\Y.php', line: 88, absolute: true })
  assert.deepEqual(findLogLink('[vite] error src/App.vue:12:5 missing'), { path: 'src/App.vue', line: 12, absolute: false })
  assert.equal(findLogLink('GET http://localhost:8000/ 200'), null)
  assert.equal(findLogLink('Server running on port 8000'), null)
})

test('maps a path to its project folder', () => {
  const folders = ['C:\\dev\\shop-api', 'C:\\dev\\shop-api-admin', '/home/dev/docs-site']
  assert.equal(projectFor('c:\\DEV\\shop-api\\app\\User.php', folders), 'C:\\dev\\shop-api')
  assert.equal(projectFor('C:/dev/shop-api-admin/x.php', folders), 'C:\\dev\\shop-api-admin')
  assert.equal(projectFor('/home/dev/docs-site/a.md', folders), '/home/dev/docs-site')
  assert.equal(projectFor('/home/dev/other/a.md', folders), null)
})
