<script setup lang="ts">
import UiButton from '@/components/ui/UiButton.vue'
import { useToast } from '@/composables/useToast'
import { invoke } from '@tauri-apps/api/core'
import { useVersionContext } from '@/composables/useVersionContext'
import { useConfig } from '@/composables/useConfig'
import { useUpdateCheck } from '@/composables/useUpdateCheck'
import SettingRow from '@/components/SettingRow.vue'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import { useEngineStatus } from '@/composables/useEngineStatus'
import { computed } from 'vue'

const props = defineProps<{ version: string; dataDir: string }>()
const versionCtx = useVersionContext()
const { config } = useConfig()
const toast = useToast()

const {
  latestVersion,
  updateAvailable,
  checking: checkingUpdate,
  lastChecked,
  checkError: updateCheckError,
  canInstall,
  phase: updatePhase,
  bannerVisible: updateBannerVisible,
  bannerHidden: updateHidden,
  installPercent: updatePercent,
  showBanner: showUpdatePanel,
  installOnQuit,
  check: checkUpdate,
  download: downloadUpdate,
  apply: applyUpdate,
  openReleasePage,
} = useUpdateCheck()

const updateCheckedText = computed(() =>
  lastChecked.value ? new Date(lastChecked.value).toTimeString().slice(0, 5) : '',
)
const { engineLabel: diagEngine, engineStatus: diagEngineStatus } = useEngineStatus()
async function copyDiagnostics(): Promise<void> {
  const platform = (await invoke<string>('get_platform').catch(() => '')) || navigator.platform
  const ctx = versionCtx.ctx.value
  const text = [
    `Kova ${props.version}`,
    `OS: ${platform} (${navigator.userAgent})`,
    `Engine: ${diagEngine.value} · ${diagEngineStatus.value}`,
    `mise: ${ctx?.miseVersion ?? 'not installed'}`,
    `PHP (global): ${ctx?.php?.version ?? '-'} · Node (global): ${ctx?.node?.version ?? '-'}`,
    `Data folder: ${props.dataDir}`,
    `Projects: ${config.value.projects.length} · Profiles: ${config.value.profiles.length}`,
  ].join('\n')
  try {
    await navigator.clipboard.writeText(text)
    toast.show('Copied diagnostics. Paste it into the bug report.')
  } catch {
    toast.error('Could not copy the diagnostics.', { copy: false })
  }
}
async function openDataDir(): Promise<void> {
  try {
    await invoke('project_open_in', { target: 'folder', path: props.dataDir })
  } catch (err) {
    toast.error(String(err))
  }
}
</script>

<template>
  <div class="section-block">
    <h2 class="section-title">About</h2>
    <div class="about-block">
      <span class="about-name">kova</span>
      <span class="about-desc">Local dev environment manager</span>
      <span class="about-version">v{{ version || '...' }}</span>
    </div>
  </div>

  <div class="section-block">
    <h2 class="section-title">Updates</h2>
    <p v-if="updateBannerVisible" class="update-progress-note">
      {{ updatePhase === 'ready' ? `Kova ${latestVersion} is ready to install.` : `Kova ${latestVersion} is available.` }}
      Use the update panel in the lower right corner.
    </p>
    <p v-else-if="updateHidden && updatePhase === 'downloading'" class="update-progress-note">
      Downloading Kova {{ latestVersion }}{{ updatePercent !== null ? ` · ${updatePercent}%` : '' }}.
      <UiButton variant="quiet" @click="showUpdatePanel">Show progress</UiButton>
    </p>
    <div v-else-if="updateAvailable" class="update-banner">
      <span class="ub-text">{{ updatePhase === 'ready' ? 'Ready to install' : 'New version available' }}: <strong>v{{ latestVersion }}</strong></span>
      <span class="ub-actions">
        <UiButton v-if="canInstall" variant="quiet" @click="openReleasePage">Release notes</UiButton>
        <UiButton
          v-if="canInstall && (updatePhase === 'available' || updatePhase === 'idle')"
          variant="primary"
          @click="downloadUpdate"
        >Update</UiButton>
        <UiButton v-else-if="canInstall && updatePhase === 'ready'" variant="primary" @click="applyUpdate">Restart now</UiButton>
        <UiButton v-else-if="!canInstall" variant="primary" @click="openReleasePage">Open release page</UiButton>
      </span>
    </div>

    <p v-if="installOnQuit && updatePhase === 'ready'" class="update-progress-note">
      Kova {{ latestVersion }} will be installed when you quit Kova.
    </p>

    <!-- Hasil lama disembunyikan saat memeriksa; gagal tidak tampil
         sebagai "latest version". -->
    <UiStatusNotice
      v-if="updateCheckError && !checkingUpdate"
      tone="err"
      title="Could not check for updates"
      :detail="updateCheckError"
      retryable
      @retry="checkUpdate"
    >
      <template #actions>
        <UiButton variant="quiet" @click="openReleasePage">Open release page</UiButton>
      </template>
    </UiStatusNotice>
    <div class="update-row">
      <UiButton :loading="checkingUpdate" :disabled="checkingUpdate" @click="checkUpdate">
        {{ checkingUpdate ? 'Checking…' : 'Check for updates' }}
      </UiButton>
      <span v-if="!checkingUpdate && !updateAvailable && !updateCheckError && lastChecked" class="update-uptodate">
        You have the latest version · checked {{ updateCheckedText }}
      </span>
    </div>
  </div>

  <div class="section-block">
    <h2 class="section-title">Diagnostics</h2>
    <SettingRow label="Diagnostics" desc="Versions, engine and paths, for bug reports">
      <UiButton @click="copyDiagnostics">Copy info</UiButton>
    </SettingRow>
    <SettingRow label="mise" desc="Installs and switches PHP, Node, Go and Python">
      <span class="setting-value-mono">{{ versionCtx.ctx.value?.miseVersion ? `v${versionCtx.ctx.value.miseVersion}` : 'not installed' }}</span>
    </SettingRow>
    <SettingRow label="Data folder" :desc="dataDir || '…'">
      <UiButton :disabled="!dataDir" @click="openDataDir">Open</UiButton>
    </SettingRow>
  </div>
</template>

<style scoped src="./sections.css"></style>

<style scoped>
/* Section About sudah berupa kartu: blok nama bukan kartu bersarang, dan
   baris update punya ruang bawah seperti SettingRow. */
.settings-content--cards .about-block {
  gap: var(--space-1);
  padding: var(--space-3) 0;
  background: none;
  border: 0;
  border-radius: 0;
}
.settings-content--cards .update-row { margin-top: 0; padding: var(--space-3) 0; }
.settings-content--cards .update-banner,
.settings-content--cards .update-progress-note { margin-top: var(--space-3); }
.about-block {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-4);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}

.about-name {
  font-family: var(--font-mono);
  font-size: var(--text-lg);
  font-weight: 700;
  color: var(--accent);
}

.about-desc {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--muted);
}

.about-version {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--faint);
}

.update-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-top: var(--space-3);
  padding: var(--space-3) var(--space-4);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
  border-radius: var(--radius-sm);
}

.ub-text {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--text);
}

.ub-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}

.update-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-3);
}

.update-uptodate {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--muted);
}

.placeholder-text {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--faint);
  margin: 0;
  padding: var(--space-4) 0;
}

.update-progress-note { margin: var(--space-2) 0 0; font-size: var(--text-xs); color: var(--faint); }
</style>
