<script setup lang="ts">
// Koneksi manual: tautkan ke project Kova (tanpa env). Muncul di tab Database
// project dan di kelompok project pada pohon koneksi.
import { onMounted, ref } from 'vue'
import { dbEnvProjects, type EnvProject } from '../api'

const model = defineModel<string | null | undefined>()
const projects = ref<EnvProject[]>([])
onMounted(async () => {
  projects.value = await dbEnvProjects().catch(() => [])
})
</script>

<template>
  <div class="kd-f c3">
    <label for="cf-project">Project</label>
    <select id="cf-project" class="kd-input" :value="model ?? ''" @change="model = ($event.target as HTMLSelectElement).value || null">
      <option value="">None</option>
      <option v-for="p in projects" :key="p.id" :value="p.id">{{ p.name }}</option>
      <option v-if="model && !projects.some((p) => p.id === model)" :value="model">Missing project</option>
    </select>
  </div>
</template>
