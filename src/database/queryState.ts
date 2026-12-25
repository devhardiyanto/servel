import { shallowRef } from 'vue'
import { dbQueryPreferences, dbQueryPreferencesSave, type CompletionTable, type QueryPreferences } from './api'

export const completionCache = new Map<string, Promise<CompletionTable[]>>()

export function invalidateCompletion(id: string): void {
  const prefix = JSON.stringify([id]).slice(0, -1) + ','
  for (const key of completionCache.keys()) if (key.startsWith(prefix)) completionCache.delete(key)
}
export function defaultQueryPreferences(): QueryPreferences {
  return { retention: 1000, snippets: [], confirmWrites: true, pageSize: 200, fontSize: 13, tabSize: 4,
    unlockMinutes: 5, theme: 'follow', metadataCompletion: true, onStart: 'tabs', remoteReadOnly: true, shortcuts: {} }
}
export const queryPreferences = shallowRef<QueryPreferences>(defaultQueryPreferences())
let saving = Promise.resolve()
export function saveQueryPreferences(patch: Partial<QueryPreferences>): Promise<void> {
  const pending = saving.then(async () => {
    queryPreferences.value = await dbQueryPreferencesSave({ ...queryPreferences.value, ...patch })
  })
  saving = pending.catch(() => {})
  return pending
}
let refreshing: Promise<void> | undefined

export function loadQueryPreferences(): Promise<void> {
  refreshing ??= dbQueryPreferences().then((value) => { queryPreferences.value = value })
    .finally(() => { refreshing = undefined })
  return refreshing
}
