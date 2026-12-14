import { invoke } from '@tauri-apps/api/core'
import type { Connection, QueryPlan } from './api'

export interface ProjectDatabase {
  connection: Connection | null
  environment: string
  stores: ('sql' | 'redis' | 'mongodb')[]
  sources: { key: string; source: string; value: string | null }[]
  remote: boolean
  historyId: string | null
  guarded: boolean
}
export const dbProjectDatabasePrepare = (projectId: string, connectionId: string | null) =>
  invoke<ProjectDatabase>('db_project_database_prepare', { projectId, connectionId })
export const dbProjectDatabaseUnlock = (id: string, confirmation: string) =>
  invoke<void>('db_project_database_unlock', { id, confirmation })
export const dbProjectDatabaseClose = (id: string) =>
  invoke<void>('db_project_database_close', { id })
export const dbProjectDatabaseWindow = (id: string) =>
  invoke<string>('db_project_database_window', { id })
export const dbProjectDatabaseModel = (projectId: string, table: string) =>
  invoke<string | null>('db_project_database_model', { projectId, table })
export const dbProjectDatabaseExplain = (id: string, database: string, sql: string, bindings: unknown[]) =>
  invoke<QueryPlan>('db_project_database_explain', { id, database, sql, bindings })

export const dbProjectQueryDraft = (projectId: string, connectionId: string, sql: string | null = null) =>
  invoke<string>('db_project_query_draft', { projectId, environment: null, connectionId, sql })
