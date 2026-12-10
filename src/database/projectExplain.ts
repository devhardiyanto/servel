import { shallowRef } from 'vue'

export const projectExplain = shallowRef<{ projectId: string; sql: string; bindings: unknown[] } | null>(null)
