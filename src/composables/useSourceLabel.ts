import { computed } from 'vue'
import { useServices } from '@/composables/useServices'

/** Nama sumber log untuk ditampilkan: backend menulis MYSQL dan MISE, layar menulis MySQL dan mise. */
export function useSourceLabel(): (src: string) => string {
  const { definitions } = useServices()
  const names = computed(() => {
    const m: Record<string, string> = { MISE: 'mise', KOVA: 'Kova', ENV: 'Env' }
    for (const d of definitions.value) m[d.id] = m[d.id.toUpperCase()] = d.name
    return m
  })
  return (src) => names.value[src] ?? src
}
