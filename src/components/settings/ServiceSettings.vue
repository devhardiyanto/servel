<script setup lang="ts">
import UiChip from '@/components/ui/UiChip.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import { useConfig } from '@/composables/useConfig'
import SettingRow from '@/components/SettingRow.vue'
import type { useServiceSettings } from '@/composables/useServiceSettings'

const { config } = useConfig()
const props = defineProps<{ state: ReturnType<typeof useServiceSettings> }>()
const {
  newProfileName, editingId, editingName, handleCreateProfile, startEditProfile,
  commitEditProfile, cancelEditProfile, handleDeleteProfile,
  restoreService, restoreFile, restoring, restoreResult, pickRestoreFile, runRestore,
} = props.state
</script>

<template>
  <div class="section-block">
    <h2 class="section-title">Profiles</h2>
    <p class="section-hint">
      Saved sets of services. Change the active profile with the switcher on Services.
    </p>

    <div class="profile-list">
      <div v-for="p in config.profiles" :key="p.id" class="profile-item">
        <template v-if="editingId === p.id">
          <UiInput
            v-model="editingName"
            class="profile-field"
            :maxlength="40"
            :aria-label="`New name for profile ${p.name}`"
            @keyup.enter="commitEditProfile"
            @keyup.esc="cancelEditProfile"
          />
          <div class="profile-actions">
            <UiButton @click="commitEditProfile">Save</UiButton>
            <UiButton @click="cancelEditProfile">Cancel</UiButton>
          </div>
        </template>
        <template v-else>
          <div class="profile-info">
            <span class="profile-name">{{ p.name }}</span>
            <UiChip v-if="p.id === config.activeProfileId" tone="accent" class="profile-badge">active</UiChip>
            <span class="profile-count">{{ p.serviceIds.length }} {{ p.serviceIds.length === 1 ? 'service' : 'services' }}</span>
          </div>
          <div class="profile-actions">
            <UiButton @click="startEditProfile(p.id, p.name)">Rename</UiButton>
            <UiButton
              variant="danger"
              :disabled="config.profiles.length <= 1"
              :title="config.profiles.length <= 1 ? 'At least one profile is needed' : 'Delete profile'"
              @click="handleDeleteProfile(p.id, p.name)"
            >Delete</UiButton>
          </div>
        </template>
      </div>
    </div>

    <div class="profile-create">
      <UiInput
        v-model="newProfileName"
        class="profile-field"
        :maxlength="40"
        placeholder="New profile name"
        aria-label="New profile name"
        @keyup.enter="handleCreateProfile"
      />
      <UiButton
        variant="accent"
        :disabled="!newProfileName.trim()"
        @click="handleCreateProfile"
      >Create from selection</UiButton>
    </div>
  </div>

  <div class="section-block">
    <h2 class="section-title">Restore database</h2>
    <p class="section-hint">
      Import a .sql dump into MySQL or PostgreSQL. Kova starts the service, waits until it
      accepts connections, then runs the dump. Useful after switching engines.
    </p>

    <SettingRow label="Service">
      <UiSegmented
        v-model="restoreService"
        label="Restore target"
        :options="[
          { value: 'mysql', label: 'MySQL', disabled: restoring },
          { value: 'postgres', label: 'PostgreSQL', disabled: restoring },
        ]"
      />
    </SettingRow>

    <SettingRow label="Dump file" :desc="restoreFile ?? 'No file chosen'">
      <UiButton :disabled="restoring" @click="pickRestoreFile">Choose…</UiButton>
      <UiButton
        :disabled="!restoreFile || restoring"
        @click="runRestore"
      >{{ restoring ? 'Restoring…' : 'Restore' }}</UiButton>
    </SettingRow>

    <p
      v-if="restoreResult"
      class="section-hint section-hint--note"
      :class="{ 'restore-error': !restoreResult.ok }"
    >{{ restoreResult.text }}</p>
  </div>
</template>

<style scoped src="./sections.css"></style>

<style scoped>
.settings-content--cards .profile-list { gap: 0; margin-top: var(--space-1); }
.settings-content--cards .profile-item {
  min-height: 52px;
  padding: var(--space-2) 0;
  background: none;
  border: 0;
  border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  border-radius: 0;
}
.settings-content--cards .profile-name { font-size: var(--text-sm); font-weight: 500; }
.settings-content--cards .profile-create { margin-top: 0; padding: var(--space-3) 0; }
.profile-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.profile-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.profile-info {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.profile-name {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.profile-badge {
  /* Chip standar (sama dengan "global" di Runtimes), bukan pil huruf besar. */
  flex-shrink: 0;
  height: 20px;
  padding: 0 6px;
}

.profile-count {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--faint);
  flex-shrink: 0;
}

.profile-actions {
  display: flex;
  gap: var(--space-2);
  flex-shrink: 0;
}

.profile-create {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-4);
}

.profile-field { flex: 1; }
</style>
