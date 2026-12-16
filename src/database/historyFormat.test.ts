import { describe, expect, it } from 'vitest'
import { historyTime } from './historyFormat'

describe('historyTime', () => {
  const now = new Date(2026, 11, 16, 12, 0).getTime()
  it('shows only the clock for today', () => expect(historyTime(new Date(2026, 11, 16, 10, 42).getTime(), now)).toBe('10:42'))
  it('names yesterday', () => expect(historyTime(new Date(2026, 11, 15, 17, 5).getTime(), now)).toBe('Yesterday 17:05'))
  it('shows the date before that', () => expect(historyTime(new Date(2026, 11, 14, 9, 3).getTime(), now)).toBe('Dec 14 09:03'))
})
