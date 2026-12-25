<script setup lang="ts">
// Dialog "Use PHP 8.4.14 in a project": pilih project, Kova menulis mise.toml-nya.
import { computed, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import { frameworkTool } from '@/utils/framework'
import type { Project } from '@/types/mise'

const props = defineProps<{
  version: string | null
  tool: string
  label: string
  projects: Project[]
  currentFor: (name: string) => string
}>()
const emit = defineEmits<{ close: []; use: [projectId: string] }>()

const usePick = ref('')
const useShowAll = ref(false)
/** Projects of this tool: detected kind, or a mise.toml that already pins it. */
const useCandidates = computed(() =>
  useShowAll.value ? props.projects : props.projects.filter((p) => frameworkTool(p.kind) === props.tool || !!props.currentFor(p.name)),
)
watch(() => props.version, (v) => {
  useShowAll.value = false
  usePick.value = v ? (useCandidates.value.find((p) => props.currentFor(p.name) !== v)?.id ?? useCandidates.value[0]?.id ?? '') : ''
})
</script>

<template>
  <UiModal :open="!!version" :title="version ? `Use ${label} ${version} in a project` : ''" size="sm" @close="emit('close')">
    <p class="rtt-text">Kova writes <code class="rtt-mono">{{ tool }} = "{{ version }}"</code> to the project's mise.toml.</p>
    <div class="rtt-pick" role="radiogroup" :aria-label="`Project for ${label} ${version}`">
      <label v-for="p in useCandidates" :key="p.id" class="rtt-pick__row">
        <input v-model="usePick" type="radio" name="rtt-use" :value="p.id" />
        <span class="rtt-pick__lbl">
          <span class="rtt-pick__name">{{ p.name }}</span>
          <span class="rtt-dim">{{ currentFor(p.name) ? `now ${label} ${currentFor(p.name)} · mise.toml` : `uses the global ${label}` }}</span>
        </span>
      </label>
      <p v-if="useCandidates.length === 0" class="rtt-dim">No project uses {{ label }} yet.</p>
    </div>
    <p class="rtt-dim">
      <template v-if="!useShowAll">Only projects that use {{ label }} are listed. </template>The project restarts only when you say so.
      <button v-if="!useShowAll && useCandidates.length < projects.length" type="button" class="rtt-link" @click="useShowAll = true">Show all projects</button>
    </p>
    <template #footer>
      <UiButton variant="quiet" size="md" @click="emit('close')">Cancel</UiButton>
      <UiButton variant="primary" size="md" :disabled="!usePick" @click="emit('use', usePick)">Use {{ label }} {{ version }}</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.rtt-mono { font-family: var(--font-mono); font-size: var(--text-xs); }
.rtt-dim { color: var(--faint); font-size: var(--text-xs); }
.rtt-text { margin: 0 0 var(--space-3); line-height: 1.6; }
.rtt-pick { margin: 0 0 var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
.rtt-pick__row {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding: var(--space-3);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--surface2);
  cursor: pointer;
}
.rtt-pick__row:hover, .rtt-pick__row:has(input:checked) { border-color: var(--accent); }
.rtt-pick__row input { margin: 3px 0 0; accent-color: var(--accent); }
.rtt-pick__lbl { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.rtt-link { background: none; border: 0; padding: 0; margin-left: var(--space-1); color: var(--accent); font: inherit; cursor: pointer; text-decoration: underline; }
.rtt-pick__name { font-weight: 600; }
</style>
