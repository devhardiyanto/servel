<script setup lang="ts">
// Panel DDL tertunda di bawah editor struktur (KD-S1).
import { computed, ref } from 'vue'
import type { DbKind } from '../api'
import { copyText } from '../databaseState'
import Icon from './Icon.vue'
import SqlCode from './SqlCode.vue'

const props = defineProps<{ changes: number; statements: string[] | null; problem: string; hint: string; kind?: DbKind; laravel: boolean; busy: boolean }>()
const emit = defineEmits<{ discard: []; migrate: []; apply: [] }>()
const run = ref<HTMLButtonElement>()
const sql = computed(() => (props.statements ?? []).map((s) => `${s};`).join('\n'))
const ready = computed(() => !!sql.value && !props.busy)
const note = computed(() => (props.kind === 'mysql' || props.kind === 'mariadb'
  ? `${props.kind === 'mysql' ? 'MySQL' : 'MariaDB'} commits ALTER TABLE on its own, it cannot be rolled back.`
  : 'If one statement fails, none are kept.'))
defineExpose({ focus: () => run.value?.focus() })
</script>

<template>
  <section class="st-ddl" aria-label="Pending DDL">
    <div class="row"><span class="st-chip" role="status">{{ changes }} pending {{ changes === 1 ? 'change' : 'changes' }}</span><span class="kd-help">Nothing runs until you apply. {{ note }}</span></div>
    <p v-if="hint" class="st-problem hint" role="status">{{ hint }}</p>
    <p v-else-if="problem" class="st-problem" role="alert">{{ problem }}</p>
    <SqlCode v-else-if="sql" :sql="sql" label="DDL to review" />
    <p v-else class="st-problem wait">Preparing the DDL…</p>
    <div class="row">
      <span v-if="laravel" class="kd-help st-hint"><Icon name="folder" />Laravel project: keep this change in git as a migration.</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn sm quiet" :disabled="busy" @click="emit('discard')">Discard</button>
      <button type="button" class="kd-btn sm" :disabled="!sql" @click="copyText(sql)"><Icon name="copy" />Copy SQL</button>
      <button v-if="laravel" type="button" class="kd-btn sm pri" :disabled="busy || !!problem || !!hint" @click="emit('migrate')"><Icon name="file" />Create migration instead</button>
      <button ref="run" type="button" class="kd-btn sm" :class="{ pri: !laravel }" :disabled="!ready" @click="emit('apply')"><Icon name="play" />Apply ALTER</button>
    </div>
  </section>
</template>
