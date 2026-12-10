import type { DatabasePair, DatabaseTarget, Difference, TableRef } from './api'

export const tableName = (t: TableRef) => t.schema ? `${t.schema}.${t.name}` : t.name
export const tableId = (t: TableRef) => JSON.stringify([t.schema,t.name])

export function databasePair(a: DatabaseTarget | null,b: DatabaseTarget | null): DatabasePair | null {
  if (!a || !b || (a.connectionId === b.connectionId && a.database === b.database)) return null
  return { source: a, target: b }
}

export const differenceText: Record<Difference,string> = { added: 'Only in source', removed: 'Only in target', changed: 'Different', same: 'Same' }

export const errorMessage = (error: {message:string; detail:string|null}) => error.detail ? `${error.message}\n${error.detail}` : error.message
