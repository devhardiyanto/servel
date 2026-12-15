import { describe, expect, it } from 'vitest'
import { announceText, sizeText, statusLabel } from './updateProgress'

describe('updateProgress', () => {
  it('menulis ukuran dengan atau tanpa total', () => {
    expect(sizeText(6_081_741, 15_518_925)).toBe('5.8 of 14.8 MB')
    expect(sizeText(1_048_576, null)).toBe('1.0 MB')
  })

  it('label status bar per fase', () => {
    expect(statusLabel('downloading', 39)).toBe('Downloading update · 39%')
    expect(statusLabel('downloading', null)).toBe('Downloading update')
    expect(statusLabel('ready', 100)).toBe('Update ready to install')
    expect(statusLabel('error', null)).toBe('Update failed')
    expect(statusLabel('idle', null)).toBe('')
  })

  it('pengumuman tidak memuat persen', () => {
    expect(announceText('downloading', '3.39.7')).toBe('Downloading Kova 3.39.7.')
    expect(announceText('idle', '3.39.7')).toBe('')
  })
})
