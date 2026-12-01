import { describe, expect, it } from 'vitest'
import { fitTabs } from './tabFit'

describe('fitTabs', () => {
  const w = [70, 110, 40, 60, 40] // Overview, Environment 187, Logs, Dumps, Mail
  it('returns null when everything fits', () => {
    expect(fitTabs(w, 400, 18, 60, 0)).toBeNull()
  })
  it('keeps leading tabs and leaves room for More', () => {
    expect(fitTabs(w, 300, 18, 60, 0)).toEqual([0, 1])
  })
  it('always shows the active tab', () => {
    expect(fitTabs(w, 300, 18, 60, 4)).toEqual([0, 4])
  })
  it('shows only the active tab when space is tiny', () => {
    expect(fitTabs(w, 120, 18, 60, 3)).toEqual([3])
  })
})
