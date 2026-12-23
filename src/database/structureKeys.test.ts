import { describe, expect, it } from 'vitest'
import type { SchemaColumn } from './api'
import { columnKeys, foreignKeyActions, foreignKeyTarget, indexKind } from './structureKeys'

const col = (name: string, primaryKey = false): SchemaColumn => ({ name, dataType: 'int', nullable: !primaryKey, default: null, autoIncrement: false, primaryKey, comment: '', editable: true })
const idx = (name: string, columns: string[], unique: boolean) => ({ name, columns, unique, editable: true })
const fk = { name: 'invoices_customer_id_foreign', columns: ['customer_id'], targetSchema: null, targetTable: 'customers', targetColumns: ['id'], onDelete: 'SET NULL', onUpdate: 'NO ACTION', editable: true }

describe('structure keys (KD-S1)', () => {
  it('hides RESTRICT on SQL Server', () => {
    expect(foreignKeyActions('mssql')).not.toContain('RESTRICT')
    expect(foreignKeyActions('mysql')).toContain('RESTRICT')
  })
  it('tags PK, UNI and FK columns', () => {
    const keys = columnKeys([col('id', true), col('number'), col('customer_id'), col('status')],
      [idx('PRIMARY', ['id'], true), idx('invoices_number_unique', ['number'], true), idx('invoices_status_due_at_index', ['status', 'due_at'], false)], [fk])
    expect(keys).toEqual({ id: ['PK'], number: ['UNI'], customer_id: ['FK'], status: [] })
  })

  it('names index kinds', () => {
    expect(indexKind(idx('PRIMARY', ['id'], true), ['id'])).toBe('primary')
    expect(indexKind(idx('users_pkey', ['id'], true), ['id'])).toBe('primary')
    expect(indexKind(idx('email_unique', ['email'], true), ['id'])).toBe('unique')
    expect(indexKind(idx('status_index', ['status'], false), ['id'])).toBe('index')
  })

  it('describes the foreign key target', () => {
    expect(foreignKeyTarget(fk)).toBe('customer_id → customers.id')
    expect(foreignKeyTarget({ ...fk, targetSchema: 'billing' })).toBe('customer_id → billing.customers.id')
  })
})
