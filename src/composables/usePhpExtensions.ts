import { ref, computed, onMounted, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useToast } from '@/composables/useToast'

/** Mirror `PhpExtStatus` di src-tauri/src/php_ext.rs. */
interface PhpExt {
  name: string
  loaded: boolean
  available: boolean
  builtin: boolean
}

interface HttpsStatus {
  ok: boolean
  cainfo: string | null
  cafile: string | null
}

interface PhpExtStatus {
  version: string
  binary: string
  iniPath: string
  iniExists: boolean
  extensionDir: string
  extensions: PhpExt[]
  https: HttpsStatus | null
  canInstall: boolean
}

interface PhpVersion {
  version: string
  active: boolean
}

export function usePhpExtensions(props: { focusVersion?: string | null }) {
  const versions = ref<PhpVersion[]>([])
  const selected = ref<string>('')
  const status = ref<PhpExtStatus | null>(null)
  const loading = ref(false)
  const loadError = ref('')

  /** HTTPS fix and extension download: one at a time, and not during toggles. */
  const busy = ref<string | null>(null)
  /** Extensions being written and checked with php -m; each row shows its own state. */
  const pending = ref(new Set<string>())
  const actionError = ref('')
  const toast = useToast()
  const installName = ref('')

  async function load(): Promise<void> {
    loading.value = true
    loadError.value = ''
    try {
      status.value = await invoke<PhpExtStatus>('php_ext_status', { version: selected.value || null })
      if (!selected.value) selected.value = status.value.version
    } catch (err) {
      status.value = null
      loadError.value = String(err)
    } finally {
      loading.value = false
    }
  }

  async function chooseVersion(v: string): Promise<void> {
    selected.value = v
    actionError.value = ''
    await load()
  }

  /**
   * Extension yang ditolak PHP → php.ini dikembalikan.
   * Ditampilkan sebagai banner: penyebab, bahwa tidak ada yang berubah, dan
   * cara memperbaikinya.
   */
  const rolledBackExt = ref('')
  const rolledBack = computed(() => !!rolledBackExt.value && /put back as it was/i.test(actionError.value))
  const rollbackCause = computed(() => actionError.value.replace(/\.?\s*php\.ini was put back as it was\.?$/i, '').trim())

  async function toggle(ext: PhpExt): Promise<void> {
    if (busy.value || pending.value.has(ext.name)) return
    pending.value = new Set(pending.value).add(ext.name)
    const enable = !ext.loaded
    rolledBackExt.value = ''
    actionError.value = ''
    try {
      // The backend serialises writes, so other toggles can be clicked meanwhile.
      status.value = await invoke<PhpExtStatus>('php_ext_set', {
        version: selected.value || null,
        name: ext.name,
        enable,
      })
      toast.show(`${ext.name} ${enable ? 'enabled' : 'disabled'} for PHP ${status.value.version}. Restart running PHP projects to pick it up.`)
    } catch (err) {
      actionError.value = String(err)
      rolledBackExt.value = enable ? ext.name : ''
    } finally {
      const next = new Set(pending.value)
      next.delete(ext.name)
      pending.value = next
    }
  }

  async function fixHttps(): Promise<void> {
    if (busy.value || pending.value.size) return
    busy.value = '__https'
    actionError.value = ''
    try {
      status.value = await invoke<PhpExtStatus>('php_ext_fix_https', { version: selected.value || null })
      toast.show('HTTPS certificates set. Restart running PHP projects to pick them up.')
    } catch (err) {
      actionError.value = String(err)
    } finally {
      busy.value = null
    }
  }

  async function installExt(): Promise<void> {
    const name = installName.value.trim().toLowerCase()
    if (busy.value || pending.value.size || !name) return
    if (!/^[a-z0-9_]+$/.test(name)) {
      actionError.value = 'Extension names use only letters, digits and underscores, e.g. redis.'
      return
    }
    busy.value = '__install'
    actionError.value = ''
    try {
      status.value = await invoke<PhpExtStatus>('php_ext_install', { version: selected.value || null, name })
      toast.show(`${name} installed and enabled for PHP ${status.value.version}. Restart running PHP projects to pick it up.`)
      installName.value = ''
    } catch (err) {
      actionError.value = String(err)
    } finally {
      busy.value = null
    }
  }

  async function loadVersions(): Promise<void> {
    try {
      versions.value = await invoke<PhpVersion[]>('php_list_installed')
    } catch {
      versions.value = []
    }
  }

  onMounted(async () => {
    await loadVersions()
    selected.value = props.focusVersion && versions.value.some((v) => v.version === props.focusVersion)
      ? props.focusVersion
      : (versions.value.find((v) => v.active)?.version ?? '')
    await load()
  })

  // Runtimes points the panel at the version just installed, made global or
  // used in a project, so the extensions shown are the ones that change.
  watch(
    () => props.focusVersion,
    async (v) => {
      if (!v || v === selected.value) return
      await loadVersions()
      if (versions.value.some((x) => x.version === v)) await chooseVersion(v)
    },
  )

  return {
    versions, selected, status, loading, loadError, chooseVersion,
    busy, pending, actionError, installName, rolledBack, rolledBackExt, rollbackCause,
    toggle, fixHttps, installExt,
  }
}
