import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { useConfig } from './useConfig'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('mengulang penyimpanan onboarding tanpa menambahkan project pertama dua kali', async () => {
  const { addProject, config, markOnboarded } = useConfig()
  const write = vi.mocked(invoke)
  write.mockResolvedValueOnce(undefined).mockRejectedValueOnce('disk full').mockResolvedValueOnce(undefined)
  const project = await addProject('/home/dev/acme-shop')
  await expect(markOnboarded()).rejects.toBe('disk full')
  expect(config.value.onboarded).toBe(false)
  expect(config.value.projects).toEqual([project])
  await markOnboarded()
  expect(config.value.onboarded).toBe(true)
  expect(config.value.projects).toEqual([project])
  await markOnboarded()
  expect(write).toHaveBeenCalledTimes(3)
})
