import { test } from 'node:test'
import assert from 'node:assert/strict'
import { searchError } from '../searchText.ts'

test('regex errors keep only the reason', () => {
  assert.equal(searchError('regex: regex parse error:\n    invoices.(show\n             ^\nerror: unclosed group'), 'Regex error: unclosed group.')
  assert.equal(searchError('glob: error parsing glob'), 'Include or exclude pattern: error parsing glob.')
  assert.equal(searchError('No folder is open.'), 'No folder is open.')
})
