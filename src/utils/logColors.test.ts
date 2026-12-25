import { describe, expect, it } from 'vitest'
import { sourceColor, sourceKind } from './logColors'

describe('sourceKind', () => {
  it('separates projects, services and Kova itself', () => {
    expect(sourceKind('acme-api')).toBe('project')
    expect(sourceKind('MYSQL')).toBe('service')
    expect(sourceKind('ACME-SEARCH')).toBe('service')
    expect(sourceKind('KOVA')).toBe('app')
    expect(sourceKind('2048')).toBe('project')
    expect(sourceKind()).toBe('app')
  })
  it('keeps red and amber for problems', () => {
    expect(sourceColor('REDIS')).toBe('var(--src-service)')
    expect(sourceColor('REDIS', 'error')).toBe('var(--red)')
  })
})
