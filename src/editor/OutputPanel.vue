<script setup lang="ts">
// Panel Output (MVP 3): log language server (stderr dan window/logMessage)
// per server, supaya error server bisa dibaca tanpa membuka jendela utama.
import { computed, nextTick, ref, watch } from 'vue'
import { clearLog, logs, status, type Server } from './lsp'

const server = defineModel<Server | null>({ required: true })
const pre = ref<HTMLElement | null>(null)
const servers = computed(() => (Object.keys(logs) as Server[]).filter((s) => logs[s]))
const lines = computed(() => (server.value ? logs[server.value] ?? [] : []))
watch(servers, (list) => { if (!server.value && list.length) server.value = list[0] }, { immediate: true })
watch(() => lines.value.length, () => {
  const el = pre.value
  if (!el) return
  // Ikut ke bawah hanya bila pengguna sudah di bawah.
  const atEnd = el.scrollHeight - el.scrollTop - el.clientHeight < 40
  if (atEnd) void nextTick(() => { el.scrollTop = el.scrollHeight })
})
</script>

<template>
  <div class="ko">
    <div class="ko-bar">
      <label class="ko-lbl">Log
        <select v-model="server" class="ko-sel" aria-label="Language server log">
          <option v-if="!servers.length" :value="null">No language server yet</option>
          <option v-for="s in servers" :key="s" :value="s">{{ status[s]?.label ?? s }}</option>
        </select>
      </label>
      <button type="button" class="ke-btn" :disabled="!server" @click="server && clearLog(server)">Clear</button>
    </div>
    <pre ref="pre" class="ko-pre" tabindex="0" aria-label="Log output">{{ lines.length ? lines.join('\n') : 'Nothing logged yet. Lines from the language server show here.' }}</pre>
  </div>
</template>

<style scoped>
.ko { height: 100%; display: flex; flex-direction: column; min-height: 0; }
.ko-bar { flex: none; display: flex; align-items: center; gap: 10px; padding: 6px 12px; }
.ko-lbl { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 12px; }
.ko-sel { height: 24px; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); color: var(--text); font: 12px var(--font-sans); }
.ko-sel:focus-visible, .ko-pre:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ko-pre { flex: 1; min-height: 0; margin: 0; padding: 4px 12px 8px; overflow: auto; color: var(--text); font: 12px/1.5 'Cascadia Mono', Consolas, monospace; white-space: pre-wrap; word-break: break-word; }
</style>
