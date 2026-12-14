import { invoke } from '@tauri-apps/api/core'
import { ask, open as openDialog } from '@tauri-apps/plugin-dialog'
import { useConfig } from '@/composables/useConfig'
import { ref } from 'vue'

export function useServiceSettings() {
  const { config, createProfile, renameProfile, deleteProfile } = useConfig()
  const newProfileName = ref('')
  const editingId = ref<string | null>(null)
  const editingName = ref('')

  function handleCreateProfile(): void {
    const name = newProfileName.value.trim()
    if (!name) return
    // Snapshot selection saat ini sebagai preset awal profil baru.
    createProfile(name, [...config.value.selectedServiceIds])
    newProfileName.value = ''
  }

  function startEditProfile(id: string, name: string): void {
    editingId.value = id
    editingName.value = name
  }

  function commitEditProfile(): void {
    const name = editingName.value.trim()
    if (editingId.value && name) renameProfile(editingId.value, name)
    editingId.value = null
    editingName.value = ''
  }

  function cancelEditProfile(): void {
    editingId.value = null
    editingName.value = ''
  }

  async function handleDeleteProfile(id: string, name: string): Promise<void> {
    if (config.value.profiles.length <= 1) return
    let ok = false
    try {
      ok = await ask(`Delete profile "${name}"?`, { title: 'Delete profile', kind: 'warning' })
    } catch {
      ok = window.confirm(`Delete profile "${name}"?`)
    }
    if (!ok) return
    deleteProfile(id)
  }

  const restoreService = ref<'mysql' | 'postgres'>('mysql')
  const restoreFile = ref<string | null>(null)
  const restoring = ref(false)
  const restoreResult = ref<{ ok: boolean; text: string } | null>(null)

  async function pickRestoreFile(): Promise<void> {
    try {
      const selected = await openDialog({
        multiple: false,
        title: 'Choose a .sql dump',
        filters: [{ name: 'SQL dump', extensions: ['sql'] }],
      })
      if (typeof selected === 'string') {
        restoreFile.value = selected
        restoreResult.value = null
      }
    } catch (err) {
      restoreResult.value = { ok: false, text: String(err) }
    }
  }

  async function runRestore(): Promise<void> {
    if (!restoreFile.value || restoring.value) return
    let ok = false
    try {
      ok = await ask(
        `Restore ${restoreFile.value} into ${restoreService.value === 'mysql' ? 'MySQL' : 'PostgreSQL'}? ` +
          'Statements in the dump run as-is (it may drop or overwrite tables).',
        { title: 'Restore database', kind: 'warning' },
      )
    } catch {
      ok = window.confirm('Restore this dump?')
    }
    if (!ok) return
    restoring.value = true
    restoreResult.value = null
    try {
      await invoke<void>('services_restore', { service: restoreService.value, file: restoreFile.value })
      restoreResult.value = { ok: true, text: 'Restore finished. Details are in the Logs.' }
    } catch (err) {
      restoreResult.value = { ok: false, text: String(err) }
    } finally {
      restoring.value = false
    }
  }

  return {
    newProfileName, editingId, editingName, handleCreateProfile, startEditProfile,
    commitEditProfile, cancelEditProfile, handleDeleteProfile,
    restoreService, restoreFile, restoring, restoreResult, pickRestoreFile, runRestore,
  }
}
