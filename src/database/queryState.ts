import { shallowRef } from 'vue'
import { dbQueryPreferences, type CompletionTable, type QueryPreferences } from './api'

export const completionCache = new Map<string, Promise<CompletionTable[]>>()

export function invalidateCompletion(id: string): void {
  const prefix = JSON.stringify([id]).slice(0, -1) + ','
  for (const key of completionCache.keys()) if (key.startsWith(prefix)) completionCache.delete(key)
}
export const queryPreferences = shallowRef<QueryPreferences>({ retention: 1000, snippets: [], confirmWrites: true })
let refreshing: Promise<void> | undefined

export function loadQueryPreferences(): Promise<void> {
  refreshing ??= dbQueryPreferences().then((value) => { queryPreferences.value = value })
    .finally(() => { refreshing = undefined })
  return refreshing
}
