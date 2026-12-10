import { open } from '@tauri-apps/plugin-dialog'
import { asDbError, dbQueryFileOpen } from './api'
import { currentConn, openQueryTab, toast } from './store'

export const sqlFilter = [{ name: 'SQL', extensions: ['sql'] }]

export async function chooseSqlFile(): Promise<string | null> {
  return await open({ title: 'Open SQL file', filters: sqlFilter, multiple: false, directory: false })
}

export async function openSqlFile(path?: string, line: number | null = null, connId = currentConn()?.id ?? null, database = ''): Promise<boolean> {
  try {
    const file = path ?? await chooseSqlFile()
    if (!file) return false
    const data = await dbQueryFileOpen(file, line)
    openQueryTab(data.text, connId, database, file, line ?? undefined, data.firstLine, data.partial)
    return true
  } catch (e) {
    toast(asDbError(e).message)
    return false
  }
}
