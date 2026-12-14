import { ref, type Ref } from 'vue'
import { useConfig } from './useConfig'
import { useServices } from './useServices'
import { invoke } from '@tauri-apps/api/core'
import { useToast } from '@/composables/useToast'
import type { ServiceDef } from '@/types/service'

export function useServiceMenu(connectId: Ref<string | null>) {
  // Menu ⋯ per service dan custom service (Flow J)
  const toast = useToast()
  const services = useServices()
  const { definitions } = services
  const addOpen = ref(false)
  const editDef = ref<ServiceDef | null>(null)
  const portDef = ref<ServiceDef | null>(null)
  const deleteDef = ref<ServiceDef | null>(null)
  const removeDef = ref<ServiceDef | null>(null)
  const backupFirst = ref(true)
  const removeData = ref(false)
  const working = ref(false)
  const detailTab = ref<{ id: string; tab: 'connect' | 'data' | 'logs'; n: number } | null>(null)
  const canBackup = (d: ServiceDef | null) => d?.id === 'mysql' || d?.id === 'postgres'

  async function onServiceMenu(id: string, action: string): Promise<void> {
    const def = definitions.value.find((d) => d.id === id)
    if (!def) return
    try {
      if (action === 'restart') await services.restart(id)
      else if (action === 'shell') await invoke('service_shell', { id })
      else if (action === 'port') portDef.value = def
      else if (action === 'logs') {
        connectId.value = id
        detailTab.value = { id, tab: 'logs', n: Date.now() }
      } else if (action === 'edit') {
        editDef.value = def
        addOpen.value = true
      } else if (action === 'delete-data') {
        backupFirst.value = canBackup(def)
        deleteDef.value = def
      } else if (action === 'remove') {
        removeData.value = false
        removeDef.value = def
      }
    } catch (err) {
      toast.error(String(err))
    }
  }

  async function confirmDeleteData(): Promise<void> {
    const def = deleteDef.value
    if (!def) return
    working.value = true
    try {
      const saved = await invoke<string | null>('service_delete_data', { id: def.id, backupFirst: backupFirst.value && canBackup(def) })
      deleteDef.value = null
      toast.show(saved ? `${def.name} data deleted. Backup: ${saved}` : `${def.name} data deleted. It starts empty.`, { timed: true })
    } catch (err) {
      toast.error(`Could not delete ${def.name} data: ${String(err)}`)
    } finally {
      working.value = false
    }
  }

  async function confirmRemove(): Promise<void> {
    const def = removeDef.value
    if (!def) return
    working.value = true
    try {
      await invoke('service_remove', { id: def.id, deleteData: removeData.value })
      if (connectId.value === def.id) connectId.value = null
      await useConfig().removeCustomService(def.id)
      await services.reloadDefinitions()
      removeDef.value = null
      toast.show(`Removed ${def.name}${removeData.value ? ' and its data' : ''}`)
    } catch (err) {
      toast.error(`Could not remove ${def.name}: ${String(err)}`)
    } finally {
      working.value = false
    }
  }

  function onCustomSaved(id: string): void {
    connectId.value = id
  }

  return {
    addOpen, editDef, portDef, deleteDef, removeDef, backupFirst, removeData, working,
    detailTab, canBackup, onServiceMenu, confirmDeleteData, confirmRemove, onCustomSaved,
  }
}
