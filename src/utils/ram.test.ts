import { describe, expect, it } from 'vitest'
import { summarizeRam } from './ram'

describe('summarizeRam', () => {
  it('lists language servers between projects and Kova', () => {
    const r = summarizeRam({ servicesMb: 200, servicesEstimated: false, projectsMb: 100, kovaMb: 150, languageServersMb: 400, measuredAt: null })
    expect(r?.text).toBe('RAM 850 MB (services 200 MB + projects 100 MB + language servers 400 MB + Kova 150 MB)')
    expect(r?.title).toContain('Language servers 400 MB')
  })

  it('leaves language servers out when none run', () => {
    const r = summarizeRam({ servicesMb: 0, servicesEstimated: false, projectsMb: 0, kovaMb: 186, languageServersMb: 0, measuredAt: null })
    expect(r?.text).toBe('RAM 186 MB (Kova)')
  })
})
