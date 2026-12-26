<script setup lang="ts">
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import type { Project } from '@/types/mise'
import type { useProjectEnvironment } from '@/composables/useProjectEnvironment'
import { useProjectActions, canRun } from '@/composables/useProjectActions'
import { useProjectRuntime, isActive } from '@/composables/useProjectRuntime'
import { computed } from 'vue'

const props = defineProps<{ p: Project; form: ReturnType<typeof useProjectEnvironment> }>()
const runtime = useProjectRuntime()
const state = computed(() => runtime.stateOf(props.p.id))
const actions = useProjectActions()
const {
  activeName, envOptions, envDirty, selectEnv, openNewEnv, textMode, toRows, toText, restartToApply, runningEnv,
  envHelpOpen, showEnvSearch, envSearch, envSaving, saveEnv, pasteNote, pasteDetail, envText, visibleRows,
  rows, showGroups, defaultStart, onPaste, removeRow, addRow, envError, deleteEnvOpen, newEnvOpen, newEnvName,
  newEnvError, createEnv, newEnvCopy, envs, deleteEnv,
} = props.form
</script>

<template>
      <div class="pd-envbar">
        <span class="pd-envlabel" aria-hidden="true">Environment</span>
        <UiInput
          as="select"
          width="180px"
          aria-label="Environment used when the project starts"
          :model-value="activeName"
          :options="envOptions"
          :disabled="envDirty"
          :title="envDirty ? 'Save or undo your changes first' : undefined"
          @update:model-value="selectEnv"
        />
        <UiButton
          v-if="activeName"
          variant="quiet"
          :disabled="envDirty"
          :aria-label="`Delete ${activeName}`"
          :title="envDirty ? 'Save or undo your changes first' : `Delete ${activeName}`"
          @click="deleteEnvOpen = true"
        ><UiIcon name="trash" /></UiButton>
      </div>
      <div class="pd-envbar pd-envbar--2">
        <UiButton variant="quiet" :disabled="envDirty" @click="openNewEnv"><UiIcon name="plus" />New environment</UiButton>
        <span class="pd-sp"></span>
        <UiButton variant="quiet" @click="textMode ? toRows() : toText()">{{ textMode ? 'Edit as rows' : 'Edit as .env' }}</UiButton>
      </div>
      <UiStatusNotice
        v-if="restartToApply"
        tone="info"
        :title="`Running with ${runningEnv || 'Default'}`"
        :detail="`Restart ${p.name} to use ${activeName || 'Default'}. Nothing changes until then.`"
        retryable
        retry-label="Restart"
        @retry="actions.restart(p)"
      />
      <div class="pd-envhelp">
        <p class="pd-dim">Wins over the same name in the project's .env.</p>
        <button
          type="button"
          class="pd-help"
          :aria-expanded="envHelpOpen"
          aria-controls="pd-envhelp-text"
          aria-label="How environment variables work"
          @click="envHelpOpen = !envHelpOpen"
          @keydown.esc="envHelpOpen = false"
        >?</button>
      </div>
      <div v-if="envHelpOpen" id="pd-envhelp-text" class="pd-envhelp-text">
        <p>Kova sets these when it starts the project. Names you leave out still come from .env. Values stay on this PC.</p>
        <p v-if="activeName">An empty value uses Default (greyed). Type a value to override it for {{ activeName }}; clear it to go back to Default.</p>
        <p>Services › MySQL › Connect copies connection values for you.</p>
      </div>
      <div class="pd-envtools">
        <UiInput
          v-if="showEnvSearch"
          v-model="envSearch"
          class="pd-envsearch"
          type="search"
          mono
          aria-label="Search variables"
          :placeholder="`Search ${rows.length} variables`"
        />
        <span v-else class="pd-sp"></span>
        <UiButton :disabled="!envDirty || envSaving" @click="saveEnv(false)">Save</UiButton>
        <UiButton
          variant="primary"
          :disabled="!canRun(p) || envSaving || (!envDirty && isActive(state))"
          :loading="envSaving"
          @click="saveEnv(true)"
        >{{ isActive(state) ? 'Save & restart' : 'Save & start' }}</UiButton>
      </div>
      <UiStatusNotice
        v-if="pasteNote"
        :tone="pasteNote.skipped.length ? 'warn' : 'ok'"
        :title="pasteNote.title"
        :detail="pasteDetail"
        dismissible
        @dismiss="pasteNote = null"
      />
      <UiInput
        v-if="textMode"
        v-model="envText"
        as="textarea"
        :rows="12"
        mono
        :label="activeName ? `${activeName} · only the values that differ from Default` : 'Default · one KEY=VALUE per line'"
        help="Comments (#), blank lines, export and quoted values are fine. PORT is set in Project settings."
        placeholder="APP_ENV=local"
      />
      <template v-else>
        <p v-if="showEnvSearch && envSearch.trim() && visibleRows.length === 0" class="pd-dim">No variable matches "{{ envSearch.trim() }}".</p>
        <template v-for="{ r, i } in visibleRows" :key="i">
        <h3 v-if="showGroups && i === 0 && defaultStart > 0" class="pd-env-group">Set in {{ activeName }}</h3>
        <h3 v-if="showGroups && i === defaultStart" class="pd-env-group">From Default <span>type a value to change it for {{ activeName }}</span></h3>
        <div class="pd-env">
          <UiInput
            v-model="r.k"
            mono
            :readonly="r.inh"
            :aria-label="`Name of variable ${i + 1}`"
            placeholder="NAME or paste KEY=VALUE lines"
            @paste="onPaste($event, i, 'k')"
          />
          <UiInput
            v-model="r.v"
            mono
            :aria-label="`Value for ${r.k || `variable ${i + 1}`}`"
            :placeholder="r.inh ? r.ph || '(empty in Default)' : 'value'"
            @paste="onPaste($event, i, 'v')"
          />
          <UiButton
            variant="quiet"
            :disabled="r.inh && r.v === ''"
            :aria-label="r.inh ? `Use Default for ${r.k}` : `Remove ${r.k || `variable ${i + 1}`}`"
            :title="r.inh ? 'Use the Default value' : undefined"
            @click="removeRow(i)"
          ><UiIcon name="close" /></UiButton>
        </div>
        </template>
        <div><UiButton variant="quiet" @click="addRow"><UiIcon name="plus" />Add variable</UiButton></div>
      </template>
      <UiBanner v-if="envError" tone="err" title="Check the variables">{{ envError }}</UiBanner>
    <UiModal :open="newEnvOpen" title="New environment" :subtitle="p.name" size="sm" @close="newEnvOpen = false">
      <div class="pd-modal">
        <UiInput
          v-model="newEnvName"
          mono
          label="Name"
          placeholder="staging"
          :error="newEnvError || undefined"
          help="Letters, numbers, - and _. Shown on the project while it runs."
          :maxlength="40"
          @keydown.enter="createEnv"
        />
        <UiInput
          v-model="newEnvCopy"
          as="select"
          label="Copy changes from"
          :options="[{ value: '', label: 'Nothing (start from Default)' }, ...envs.map((e) => ({ value: e.name, label: e.name }))]"
          help="Default's variables always apply. Add only the values this environment changes."
        />
      </div>
      <template #footer>
        <UiButton variant="quiet" size="md" @click="newEnvOpen = false">Cancel</UiButton>
        <UiButton variant="primary" size="md" :disabled="!newEnvName.trim() || !!newEnvError" @click="createEnv">Create environment</UiButton>
      </template>
    </UiModal>
    <UiModal :open="deleteEnvOpen" :title="`Delete ${activeName}?`" size="sm" danger @close="deleteEnvOpen = false">
      <p class="pd-text">Its values are removed from Kova. {{ p.name }} uses Default the next time it starts. Default does not change.</p>
      <template #footer>
        <UiButton variant="quiet" size="md" @click="deleteEnvOpen = false">Cancel</UiButton>
        <UiButton variant="danger" size="md" @click="deleteEnv">Delete environment</UiButton>
      </template>
    </UiModal>
</template>

<style scoped>
.pd-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.pd-sp { flex: 1; }
.pd-envbar { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.pd-envlabel { font-size: var(--text-xs); color: var(--muted); }
.pd-envbar--2 { margin: calc(-1 * var(--space-2)) 0; }
.pd-modal { display: flex; flex-direction: column; gap: var(--space-4); }
.pd-text { margin: 0; line-height: 1.6; }
.pd-env { display: grid; grid-template-columns: minmax(104px, 2fr) minmax(0, 3.5fr) auto; gap: var(--space-2); align-items: center; }
.pd-env-group { margin: var(--space-2) 0 0; font-size: var(--text-xs); font-weight: 600; color: var(--muted); }
.pd-env-group span { margin-left: var(--space-2); font-weight: 400; color: var(--faint); }
.pd-envhelp { display: flex; align-items: center; gap: var(--space-2); }
.pd-help {
  flex: none;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 1px solid var(--border-strong);
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  font: 600 var(--text-xs) var(--font-sans);
  cursor: pointer;
}
.pd-help:hover, .pd-help[aria-expanded='true'] { color: var(--text); border-color: var(--accent); }
.pd-help:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.pd-envhelp-text {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--muted);
  font-size: var(--text-xs);
}
.pd-envhelp-text p { margin: 0; line-height: 1.5; }
/* Toolbar menempel di atas saat daftar variabel di-scroll. */
.pd-envtools {
  position: sticky;
  top: -16px;
  z-index: 1;
  margin: 0 -16px;
  padding: var(--space-2) 16px;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  background: var(--surface);
  border-bottom: 1px solid var(--border);
}
.pd-envsearch { flex: 1; min-width: 0; }
@container pd (max-width: 400px) {
  .pd-envtools { flex-wrap: wrap; }
  .pd-envsearch { flex-basis: 100%; }
}
</style>
