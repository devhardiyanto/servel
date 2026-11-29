import { describe, expect, it } from 'vitest'
import { shouldBlockKey, type KeyLike } from './webviewGuards'

function key(k: string, mods: Partial<Omit<KeyLike, 'key'>> = {}): KeyLike {
  return { key: k, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...mods }
}

describe('shouldBlockKey', () => {
  it('blocks browser shortcuts with Ctrl or Cmd', () => {
    for (const k of ['r', 'p', 'f', 'u', 's', 'w', '=', '-', '0']) {
      expect(shouldBlockKey(key(k, { ctrlKey: true }), false)).toBe(true)
      expect(shouldBlockKey(key(k, { metaKey: true }), false)).toBe(true)
    }
    expect(shouldBlockKey(key('R', { ctrlKey: true }), false)).toBe(true)
  })

  it('keeps copy, paste, cut and undo', () => {
    for (const k of ['c', 'v', 'x', 'z', 'k']) {
      expect(shouldBlockKey(key(k, { ctrlKey: true }), true)).toBe(false)
      expect(shouldBlockKey(key(k, { ctrlKey: true }), false)).toBe(false)
    }
  })

  it('blocks select all only outside text fields', () => {
    expect(shouldBlockKey(key('a', { ctrlKey: true }), false)).toBe(true)
    expect(shouldBlockKey(key('a', { ctrlKey: true }), true)).toBe(false)
  })

  it('blocks devtools and reload with Ctrl Shift', () => {
    expect(shouldBlockKey(key('I', { ctrlKey: true, shiftKey: true }), false)).toBe(true)
    expect(shouldBlockKey(key('r', { ctrlKey: true, shiftKey: true }), false)).toBe(true)
    expect(shouldBlockKey(key('k', { ctrlKey: true, shiftKey: true }), false)).toBe(false)
  })

  it('blocks bare F keys and history navigation', () => {
    for (const k of ['F5', 'F12', 'F3', 'BrowserBack']) expect(shouldBlockKey(key(k), false)).toBe(true)
    expect(shouldBlockKey(key('ArrowLeft', { altKey: true }), false)).toBe(true)
    expect(shouldBlockKey(key('ArrowUp', { altKey: true }), false)).toBe(false)
    expect(shouldBlockKey(key('F10', { shiftKey: true }), false)).toBe(true)
    expect(shouldBlockKey(key('Escape', { shiftKey: true }), false)).toBe(true)
  })

  it('leaves plain typing and Ctrl Alt alone', () => {
    expect(shouldBlockKey(key('a'), false)).toBe(false)
    expect(shouldBlockKey(key('Enter'), true)).toBe(false)
    expect(shouldBlockKey(key('r', { ctrlKey: true, altKey: true }), false)).toBe(false)
  })
})
