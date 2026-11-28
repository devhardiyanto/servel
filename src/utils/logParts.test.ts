import { describe, expect, it } from 'vitest'
import { partOf } from './logParts'

describe('partOf', () => {
  it('reads the [name] prefix of concurrently and Kova processes', () => {
    expect(partOf('[queue] Processing job', false)).toBe('queue')
    expect(partOf('[vite] ready in 300 ms', true)).toBe('vite')
    expect(partOf('[server]', false)).toBe('server')
    expect(partOf('[a.b:c-d_1] x', false)).toBe('a.b:c-d_1')
  })

  it('treats lines without a prefix as the dev server only with extra processes', () => {
    expect(partOf('GET /users 200', true)).toBe('server')
    expect(partOf('GET /users 200', false)).toBe('')
  })

  it('ignores brackets that are not a prefix', () => {
    expect(partOf('[2026-11-28 10:00:00] local.ERROR', false)).toBe('')
    expect(partOf('[queue]x', false)).toBe('')
    expect(partOf(' [queue] x', false)).toBe('')
    expect(partOf(`[${'x'.repeat(25)}] y`, false)).toBe('')
  })
})
