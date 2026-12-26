<script setup lang="ts">
import { openExternal } from '@/utils/openExternal'
import UiButton from '@/components/ui/UiButton.vue'
import { invoke } from '@tauri-apps/api/core'
import { useVersionContext } from '@/composables/useVersionContext'
import { useRuntimeLocation } from '@/composables/useRuntimeLocation'
import RuntimeTools from '@/components/RuntimeTools.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SettingRow from '@/components/SettingRow.vue'
import { computed, ref } from 'vue'

// Version manager (mise) & projects
const versionCtx = useVersionContext()
const { ctx: miseCtx, busy: miseBusy, lastError: miseError } = versionCtx
const runtimeLoc = useRuntimeLocation()
const wslMiseVersion = computed(() => runtimeLoc.distroMise.value)

// State "mise is not installed" di Runtimes.
const isWindowsHost = navigator.userAgent.includes('Windows')
const installingMise = ref(false)
async function installMise(): Promise<void> {
  installingMise.value = true
  try {
    await invoke<string>('mise_install_winget')
    await versionCtx.refresh()
  } catch (err) {
    versionCtx.lastError.value = String(err)
  } finally {
    installingMise.value = false
  }
}
function openMiseDocs(): void {
  void openExternal('https://mise.jdx.dev/getting-started.html')
}
</script>

<template>
  <div class="section-block">
    <RuntimeTools v-if="versionCtx.isMise.value" />
    <h1 v-if="miseCtx && !versionCtx.isMise.value" class="rts-title">Runtimes</h1>
    <EmptyState v-if="miseCtx && !versionCtx.isMise.value" title="mise is not installed" icon="lines">
      Kova uses mise to install and switch PHP, Node, Go and Python. Install it once; your projects' mise.toml files keep working.
      <code class="setting-value-mono">{{ isWindowsHost ? 'winget install jdx.mise' : 'curl https://mise.run | sh' }}</code>
      <span v-if="miseError && !/not installed/i.test(miseError)" class="rts-err">{{ miseError }}</span>
      <template #actions>
        <UiButton v-if="isWindowsHost" variant="primary" :loading="installingMise" @click="installMise">Install mise</UiButton>
        <UiButton variant="quiet" @click="openMiseDocs">I'll install it myself</UiButton>
      </template>
    </EmptyState>
  </div>

  <div v-if="versionCtx.isMise.value || runtimeLoc.loc.value" class="section-block">
    <h2 class="section-title">Version manager<template v-if="runtimeLoc.loc.value"> in {{ runtimeLoc.loc.value }}</template></h2>

    <!-- Lokasi WSL (canvas L8): mise milik distro, bukan milik Windows. -->
    <template v-if="runtimeLoc.loc.value">
      <SettingRow
        label="mise"
        :desc="wslMiseVersion ? `Manages PHP, Node, Go and Python for projects in ${runtimeLoc.loc.value}` : wslMiseVersion === null ? `Not installed in ${runtimeLoc.loc.value}. Install it from the list above.` : `Checking ${runtimeLoc.loc.value}…`"
      >
        <span class="setting-value-mono">{{ wslMiseVersion ? `v${wslMiseVersion}` : wslMiseVersion === null ? 'not installed' : '…' }}</span>
      </SettingRow>
      <SettingRow
        v-if="wslMiseVersion"
        label="Repair"
        :desc="`Runs mise inside ${runtimeLoc.loc.value}. Reshim fixes missing commands; Clear cache refreshes version lists; Doctor writes a report to the log`"
      >
        <UiButton :disabled="miseBusy" @click="versionCtx.repair('reshim', runtimeLoc.loc.value)">Reshim</UiButton>
        <UiButton :disabled="miseBusy" @click="versionCtx.repair('cache-clear', runtimeLoc.loc.value)">Clear cache</UiButton>
        <UiButton :disabled="miseBusy" @click="versionCtx.repair('doctor', runtimeLoc.loc.value)">Doctor</UiButton>
      </SettingRow>
    </template>
    <template v-else>
    <SettingRow
      label="mise"
      :desc="miseCtx?.provider === 'mise' ? 'Manages PHP, Node, Go and Python per project folder' : 'Not installed. PHP and Node versions need mise.'"
    >
      <span class="setting-value-mono">{{ miseCtx?.miseVersion ? `v${miseCtx.miseVersion}` : 'not installed' }}</span>
    </SettingRow>

    <SettingRow
      v-if="miseCtx?.miseVersion"
      label="Repair"
      desc="Reshim fixes missing commands; Clear cache refreshes version lists; Doctor writes a report to the log"
    >
      <UiButton :disabled="miseBusy" @click="versionCtx.repair('reshim')">Reshim</UiButton>
      <UiButton :disabled="miseBusy" @click="versionCtx.repair('cache-clear')">Clear cache</UiButton>
      <UiButton :disabled="miseBusy" @click="versionCtx.repair('doctor')">Doctor</UiButton>
    </SettingRow>
    </template>

    <p v-if="miseError" class="section-hint section-hint--note">{{ miseError }}</p>
  </div>
</template>

<style scoped>
.rts-err { display: block; margin-top: var(--space-2); color: var(--red); }
.rts-title { margin: 0; font-size: var(--text-xl); font-weight: 600; letter-spacing: -0.015em; color: var(--text); }
</style>

<style scoped src="./sections.css"></style>
