import { describe, expect, it } from 'vitest'
import { groupMysqlDatabases, isSystemDatabase, selectTableSql } from './mysqlTree'
import type { TreeNode } from './api'

const node = (name: string): TreeNode => ({ name, path: [name], kind: 'database', detail: null, hasChildren: true })

describe('pohon MySQL dan MariaDB', () => {
  it('menempatkan grup sistem di bawah database aplikasi, termasuk bila database awal adalah mysql', () => {
    const roots = ['mysql', 'analytics', 'billing', 'performance_schema', 'sys'].map(node)
    expect(groupMysqlDatabases(roots).map((entry) => entry.name)).toEqual(['analytics', 'billing', 'System'])
    expect(roots.filter(isSystemDatabase).map((entry) => entry.path)).toEqual([['mysql'], ['performance_schema'], ['sys']])
  })
  it('mengutip identifier query baru sesuai dialek', () => {
    expect(selectTableSql({database:'db', schema:null, name:'odd`name', kind:'table'}, true)).toBe('SELECT * FROM `db`.`odd``name`;')
    expect(selectTableSql({database:'db', schema:'audit', name:'odd"name', kind:'table'}, false)).toBe('SELECT * FROM "audit"."odd""name";')
  })
})

describe('selectTableSql for SQL Server', () => {
  it('brackets names and limits with TOP', () => {
    expect(selectTableSql({ database: 'acme', schema: 'sales', name: 'or]ders', kind: 'table' }, false, true)).toBe('SELECT TOP (200) * FROM [sales].[or]]ders];')
  })
})
