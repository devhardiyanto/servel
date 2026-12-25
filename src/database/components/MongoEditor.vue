<script setup lang="ts">
// Editor Extended JSON MongoDB (KD-R2): nomor baris, baris yang salah
// ditandai, dan Save mati selama JSON belum valid.
import { computed, nextTick, onMounted, ref } from 'vue'
import type { MongoDiagnostic } from '../api'
import Icon from './Icon.vue'

const props = defineProps<{ isNew: boolean; diagnostic: MongoDiagnostic | null; validating: boolean; writing: boolean; error: string }>()
const draft = defineModel<string>({ required: true })
const emit = defineEmits<{ format: []; cancel: []; save: [] }>()

const area = ref<HTMLTextAreaElement>()
const top = ref(0)
const lines = computed(() => draft.value.split('\n').length)
const blocked = computed(() => props.writing || props.validating || !!props.diagnostic)

function goTo(line: number, column: number): void {
  const at = draft.value.split('\n').slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0) + column - 1
  area.value?.focus()
  area.value?.setSelectionRange(at, at)
}
onMounted(() => void nextTick(() => area.value?.focus()))
</script>

<template>
  <aside class="me" aria-label="Document editor">
    <header><b>{{ isNew ? 'Insert document' : 'Edit document' }}</b><span class="kd-sp"></span>
      <button type="button" class="kd-ib" aria-label="Close editor" :disabled="writing" @click="emit('cancel')"><Icon name="x" /></button></header>
    <div class="ed">
      <div class="gut" aria-hidden="true"><div :style="{ transform: `translateY(${-top}px)` }">
        <span v-for="n in lines" :key="n" :class="{ bad: diagnostic?.line === n }">{{ n }}</span></div></div>
      <div class="tx">
        <div v-if="diagnostic" class="band" :style="{ transform: `translateY(${(diagnostic.line - 1) * 20 + 8 - top}px)` }" aria-hidden="true"></div>
        <textarea ref="area" v-model="draft" wrap="off" aria-label="Document Extended JSON" spellcheck="false" :disabled="writing"
          :aria-invalid="!!diagnostic" :aria-describedby="diagnostic ? 'mongo-json-diagnostic' : undefined"
          @scroll="top = ($event.target as HTMLTextAreaElement).scrollTop" @keydown.ctrl.s.prevent.stop="blocked || emit('save')" @keydown.meta.s.prevent.stop="blocked || emit('save')"></textarea>
      </div>
    </div>
    <button v-if="diagnostic" id="mongo-json-diagnostic" type="button" class="diag" title="Go to this line" @click="goTo(diagnostic.line, diagnostic.column)">
      <Icon name="warn" /><span role="alert">Line {{ diagnostic.line }}, col {{ diagnostic.column }}: {{ diagnostic.message }}</span></button>
    <p v-if="error" class="diag" role="alert"><Icon name="warn" /><span>{{ error }}</span></p>
    <footer>
      <button class="kd-btn sm quiet" type="button" :disabled="blocked" @click="emit('format')"><Icon name="index" />Format</button><span class="kd-sp"></span>
      <button class="kd-btn sm quiet" type="button" :disabled="writing" @click="emit('cancel')">Cancel</button>
      <button class="kd-btn sm pri" type="button" :disabled="blocked" @click="emit('save')"><span v-if="writing" class="kd-spin" aria-hidden="true"></span>{{ isNew ? 'Insert document' : 'Save document' }}</button>
    </footer>
  </aside>
</template>

<style scoped>
.me { display: flex; flex-direction: column; min-width: 0; min-height: 0; overflow: hidden; border-left: 1px solid var(--border); background: var(--surface); }
.me header, .me footer { display: flex; align-items: center; gap: 8px; padding: 6px 8px 6px 12px; flex: none; }
.me header { border-bottom: 1px solid var(--border); color: var(--muted); font-size: 12.5px; }
.me footer { border-top: 1px solid var(--border); padding: 8px 12px; }
.ed { flex: 1; min-height: 44px; display: flex; background: var(--bg); overflow: hidden; }
.gut { width: 44px; flex: none; padding: 8px 10px 0 0; overflow: hidden; text-align: right; font: 12px/20px var(--font-mono); color: var(--faint); border-right: 1px solid var(--border); user-select: none; }
.gut span { display: block; }
.gut .bad { color: var(--red); font-weight: 600; }
.tx { position: relative; flex: 1; min-width: 0; overflow: hidden; }
.tx textarea { position: relative; width: 100%; height: 100%; border: 0; resize: none; padding: 8px 10px; background: none; color: var(--text); font: 12px/20px var(--font-mono); outline: none; }
.tx:focus-within { box-shadow: inset 0 0 0 1px var(--accent); }
.band { position: absolute; inset: 0 0 auto; height: 20px; background: color-mix(in srgb, var(--red) 14%, transparent); }
.diag { display: flex; align-items: flex-start; gap: 8px; margin: 0; padding: 8px 12px; border: 0; border-top: 1px solid color-mix(in srgb, var(--red) 45%, transparent); background: color-mix(in srgb, var(--red) 9%, transparent); color: var(--red); font: 12px/1.5 var(--font-mono); text-align: left; overflow-wrap: anywhere; flex: none; max-height: 30%; overflow: auto; }
.diag .kd-icon { flex: none; margin-top: 2px; }
button.diag:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
</style>
