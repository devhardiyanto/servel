import { Channel, invoke } from '@tauri-apps/api/core'
import type { DatabaseTarget, TableRef } from './api'

export interface FindRequest {
  target: DatabaseTarget
  text: string
  mode: 'contains' | 'exact' | 'starts'
  tables: TableRef[]
  limit: number
  confirmed: boolean
}
interface Field { column: string; value: string }
export interface FindGroup {
  table: TableRef
  rows: { matches: Field[]; context: Field[]; key: Field[] }[]
  timedOut: boolean
  error: string | null
  more: boolean
}

export function dbFindData(key: string, request: FindRequest, receive: (group: FindGroup) => void) {
  return invoke<void>('db_find_data', { key, request, progress: new Channel<FindGroup>(receive) })
}
