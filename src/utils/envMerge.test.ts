import { describe, expect, it } from 'vitest'
import { addMissingEnv } from './envMerge'

describe('addMissingEnv', () => {
  it('menambah key baru dan tidak menimpa nilai yang ada', () => {
    const r = addMissingEnv({ APP_NAME: 'acme-shop' }, [['APP_NAME', 'Laravel'], ['APP_DEBUG', 'true'], ['QUEUE', '']])
    expect(r.env).toEqual({ APP_NAME: 'acme-shop', APP_DEBUG: 'true', QUEUE: '' })
    expect(r.added).toBe(2)
  })

  it('env kosong atau tanpa tambahan', () => {
    expect(addMissingEnv(undefined, [])).toEqual({ env: {}, added: 0 })
  })
})
