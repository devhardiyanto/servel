<script setup lang="ts">
// Settings › Container engine: pilihan engine, status, dan konfirmasi ganti engine.
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import SettingRow from '@/components/SettingRow.vue'
import { useConfig } from '@/composables/useConfig'
import type { useEngineSettings } from '@/composables/useEngineSettings'
import type { EnginePreference } from '@/types/prereq'

const props = defineProps<{ state: ReturnType<typeof useEngineSettings> }>()
const { config } = useConfig()
const {
  composePath, engineInfo, checkingEngine, switchingEngine, platform, engineRunning,
  activeEngineLabel, ENGINE_OPTIONS, checkEngine, engineCheckedText,
  suggestWslc, pendingEngine, servicesRunning, requestEngine, confirmEngine,
} = props.state
</script>

<template>
  <div class="section-block">
    <h2 class="section-title">Container engine</h2>

    <SettingRow
      v-if="platform === 'windows'"
      label="Engine"
      desc="Auto uses WSL containers, unless Docker still holds your Kova containers"
    >
      <UiSegmented
        label="Container engine"
        :model-value="config.containerRuntime"
        :options="ENGINE_OPTIONS.map((o) => ({ value: o.value, label: o.label, disabled: switchingEngine }))"
        @update:model-value="requestEngine($event as EnginePreference)"
      />
    </SettingRow>

    <SettingRow
      label="Status"
      :desc="engineInfo?.engine_version ? `${activeEngineLabel} v${engineInfo.engine_version}` : activeEngineLabel"
    >
      <span
        class="status-pill"
        :class="engineRunning === true ? 'status-pill--green' : 'status-pill--red'"
      >
        <span class="status-dot"></span>
        <span v-if="engineRunning === true">Running</span>
        <span v-else-if="engineRunning === false">
          {{ engineInfo?.engine_problem === 'permission' ? 'No access' : engineInfo?.engine_installed ? 'Stopped' : 'Not installed' }}
        </span>
        <span v-else>Checking…</span>
      </span>
      <span v-if="engineCheckedText && !checkingEngine" class="engine-checked">{{ engineCheckedText }}</span>
      <UiButton :loading="checkingEngine" @click="checkEngine">{{ checkingEngine ? 'Checking…' : 'Check again' }}</UiButton>
    </SettingRow>

    <UiStatusNotice
      v-if="suggestWslc"
      class="engine-suggest"
      tone="info"
      title="WSL containers are available on this PC"
      detail="They run your services without Docker Desktop. Your databases stay in Docker's volumes: dump them to a .sql file first, then use Restore database (Services → Connect → Data) after switching."
    >
      <template #actions>
        <UiButton variant="primary" :disabled="switchingEngine" @click="requestEngine('wslc')">Use WSL containers</UiButton>
      </template>
    </UiStatusNotice>

    <SettingRow v-if="platform === 'windows'" label="WSL version" desc="Built-in containers need WSL 3.0.1 or newer">
      <span class="setting-value-mono">{{ engineInfo?.wsl_version ?? 'Unknown' }}</span>
    </SettingRow>

    <SettingRow
      v-if="engineInfo?.engine !== 'wslc'"
      label="Docker Compose file path"
      desc="Path to generated compose file"
    >
      <span class="setting-value-mono">{{ composePath || 'Not created yet' }}</span>
    </SettingRow>

    <!-- Masalah Docker yang bisa diperbaiki pengguna. -->
    <p v-if="engineInfo?.engine === 'docker' && engineInfo.engine_problem === 'permission'" class="section-hint section-hint--note restore-error">
      Permission denied on the Docker socket. Add your user to the docker group with
      <code>sudo usermod -aG docker $USER</code>, then log out and back in.
    </p>
    <p v-else-if="engineInfo?.engine === 'docker' && engineInfo.engine_problem === 'compose'" class="section-hint section-hint--note restore-error">
      Docker Compose v2 is missing, so services cannot start. Install the docker-compose-plugin package
      (Debian/Ubuntu: <code>sudo apt install docker-compose-plugin</code>).
    </p>
    <p v-if="engineInfo?.engine === 'wslc'" class="section-hint section-hint--note">
      WSL containers keep their own images and volumes, separate from Docker Desktop.
      Databases created under Docker will not appear here until you restore them.
      <template v-if="engineInfo?.elevated">
        Kova is running as Administrator, which uses a separate WSL container session.
      </template>
    </p>
  </div>

  <UiModal
    :open="!!pendingEngine"
    :title="pendingEngine ? `Switch to ${ENGINE_OPTIONS.find((o) => o.value === pendingEngine)?.label}?` : ''"
    size="sm"
    @close="pendingEngine = null"
  >
    <p class="engine-confirm">
      <template v-if="servicesRunning > 0">{{ servicesRunning }} running {{ servicesRunning === 1 ? 'service stays' : 'services stay' }} on the current engine; stop {{ servicesRunning === 1 ? 'it' : 'them' }} first and start {{ servicesRunning === 1 ? 'it' : 'them' }} again after the switch. </template>
      WSL containers and Docker keep separate data, so databases from one engine are not visible on the other. Use Restore database to move them.
    </p>
    <template #footer>
      <UiButton size="md" data-autofocus @click="pendingEngine = null">Cancel</UiButton>
      <UiButton variant="primary" size="md" @click="confirmEngine">Switch engine</UiButton>
    </template>
  </UiModal>
</template>

<style scoped src="./sections.css"></style>
<style scoped>
.engine-checked { font-size: var(--text-xs); color: var(--faint); white-space: nowrap; }
.engine-suggest { margin: var(--space-2) 0; }
.status-pill {
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 20px;
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  border: 1px solid;
}
.status-pill--green {
  background: color-mix(in srgb, var(--green) 12%, transparent);
  border-color: color-mix(in srgb, var(--green) 35%, transparent);
  color: var(--green);
}
.status-pill--red {
  background: color-mix(in srgb, var(--red) 12%, transparent);
  border-color: color-mix(in srgb, var(--red) 35%, transparent);
  color: var(--red);
}
.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}
.engine-confirm { margin: 0; line-height: 1.6; }
</style>
