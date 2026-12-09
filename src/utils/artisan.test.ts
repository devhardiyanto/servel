import { describe, expect, it } from 'vitest'
import { buildArgs, emptyValues, matchCommand, missingArgs, preview, type ArtisanCmd } from './artisan'

const model: ArtisanCmd = {
  name: 'make:model',
  description: 'Create a new Eloquent model class',
  arguments: [{ name: 'name', required: true, array: false, description: '' }],
  options: [
    { name: 'migration', shortcut: 'm', acceptValue: false, valueRequired: false, array: false, description: '' },
    { name: 'factory', shortcut: 'f', acceptValue: false, valueRequired: false, array: false, description: '' },
    { name: 'policy', shortcut: '', acceptValue: false, valueRequired: false, array: false, description: '' },
    { name: 'path', shortcut: '', acceptValue: true, valueRequired: false, array: false, description: '' },
  ],
}

describe('artisan form', () => {
  it('builds args in signature order', () => {
    const v = emptyValues(model)
    expect(missingArgs(model, v)).toEqual(['name'])
    v.args.name = 'Refund'
    v.opts.migration = true
    v.opts.policy = true
    v.opts.path = 'app/Billing'
    expect(buildArgs(model, v)).toEqual(['make:model', 'Refund', '-m', '--policy', '--path=app/Billing'])
    expect(missingArgs(model, v)).toEqual([])
  })
  it('quotes values with spaces in the preview', () => {
    expect(preview(['make:model', 'Refund', '-m'])).toBe('php artisan make:model Refund -m')
    expect(preview(['db:seed', '--class=My Seeder'])).toBe('php artisan db:seed "--class=My Seeder"')
  })
  it('matches palette text', () => {
    expect(matchCommand(model, 'make mod')).toBe(true)
    expect(matchCommand(model, 'eloquent')).toBe(true)
    expect(matchCommand(model, 'migrate')).toBe(false)
  })
})
