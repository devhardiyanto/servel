import { expect, it } from 'vitest'
import { sentence } from './sentence'

it('turns raw messages into sentences', () => {
  expect(sentence('signature does not match ')).toBe('Signature does not match.')
  expect(sentence('Already done.')).toBe('Already done.')
  expect(sentence('  ')).toBe('')
  expect(sentence('config.json is read-only')).toBe('config.json is read-only.')
})
