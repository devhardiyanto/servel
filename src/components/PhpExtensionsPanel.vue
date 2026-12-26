<script setup lang="ts">
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import { computed, ref, watch } from 'vue'
import { usePhpExtensions } from '@/composables/usePhpExtensions'

const props = defineProps<{ focusVersion?: string | null }>()
const {
  selected, status, loading, loadError,
  busy, pending, actionError, installName, rolledBack, rolledBackExt, rollbackCause,
  toggle, fixHttps, installExt,
} = usePhpExtensions(props)

const emit = defineEmits<{ shown: [version: string] }>()
// Daftar versi di kiri menyorot versi yang panel ini tampilkan.
watch(selected, (v) => v && emit('shown', v), { immediate: true })

const filter = ref('')
/** Extension PECL yang sering dipakai; nama lain boleh diketik. */
const SUGGESTED = ['redis', 'xdebug', 'imagick', 'mongodb', 'apcu', 'igbinary', 'pcov', 'memcached', 'yaml']

const toggleable = computed(() => {
  const q = filter.value.trim().toLowerCase()
  return (status.value?.extensions ?? []).filter((e) => e.available && (!q || e.name.includes(q)))
})

const builtin = computed<string[]>(() =>
  (status.value?.extensions ?? []).filter((e) => e.builtin).map((e) => e.name),
)

const enabledCount = computed<number>(() => (status.value?.extensions ?? []).filter((e) => e.available && e.loaded).length)

</script>

<template>
  <div class="px">
    <h2 class="px-title">PHP {{ selected || status?.version }}</h2>
    <p class="px-hint">Changes here apply to every project and terminal that uses this version. Kova backs up php.ini first.</p>
    <UiBanner
      v-if="rolledBack"
      tone="err"
      :title="`${rolledBackExt} was not turned on. Nothing changed.`"
      dismissible
      @dismiss="actionError = ''"
    >
      {{ rollbackCause }}. Kova put php.ini back as it was, so PHP and your projects work as before.
      To use {{ rolledBackExt }}, get a build made for this PHP version (same version, thread safety and
      architecture) and install it below.
    </UiBanner>
    <UiBanner v-else-if="actionError" tone="err" title="The change did not finish" dismissible @dismiss="actionError = ''">{{ actionError }}</UiBanner>

    <div v-if="loading && !status" class="px-grid" aria-busy="true" aria-label="Reading PHP">
      <SkeletonBox v-for="n in 8" :key="n" width="100%" height="34px" />
    </div>
    <p v-else-if="loadError" class="px-error">{{ loadError }}</p>

    <template v-if="status">
      <div class="px-meta">
        <span :title="status.iniPath">php.ini: {{ status.iniPath }}{{ status.iniExists ? '' : ' (created on first change)' }}</span>
      </div>

      <div v-if="status.https" class="px-https" :class="{ 'px-https--ok': status.https.ok }">
        <div class="px-https__text">
          <strong>HTTPS certificates</strong>
          <span v-if="status.https.ok" :title="status.https.cainfo ?? ''">Set: {{ status.https.cainfo }}</span>
          <span v-else>
            Not set, so HTTPS calls from curl fail with error 60.
          </span>
        </div>
        <UiButton
          :variant="status.https.ok ? 'default' : 'accent'"
          :disabled="busy !== null || pending.size > 0"
          @click="fixHttps"
        >{{ busy === '__https' ? 'Setting…' : status.https.ok ? 'Set again' : 'Fix' }}</UiButton>
      </div>

      <div class="px-toolbar">
        <UiInput v-model="filter" type="search" width="220px" placeholder="Filter extensions" aria-label="Filter extensions" />
        <span class="px-count">{{ enabledCount }} of {{ status.extensions.filter((e) => e.available).length }} enabled</span>
      </div>

      <div class="px-grid">
        <div v-for="ext in toggleable" :key="ext.name" class="px-item">
          <span class="px-name">{{ ext.name }}</span>
          <span v-if="pending.has(ext.name)" class="px-checking" aria-live="polite"><span class="px-spin" aria-hidden="true"></span>checking…</span>
          <UiToggle
            v-else
            size="sm"
            :on="ext.loaded"
            :label="`${ext.loaded ? 'Disable' : 'Enable'} ${ext.name}`"
            :disabled="busy !== null || pending.has(ext.name)"
            @click="toggle(ext)"
          />
        </div>
        <p v-if="toggleable.length === 0" class="px-hint">No extension matches "{{ filter }}".</p>
      </div>

      <details v-if="builtin.length" class="px-builtin">
        <summary>{{ builtin.length }} built into this PHP (always on)</summary>
        <p>{{ builtin.join(', ') }}</p>
      </details>
      <div v-if="status.canInstall" class="px-install">
        <span class="px-install__label">Install another extension</span>
        <div class="px-install__row">
          <UiInput
            v-model="installName"
            width="220px"
            list="px-install-list"
            aria-label="Extension to install"
            placeholder="redis, xdebug, imagick…"
            :disabled="busy !== null || pending.size > 0"
            @keydown.enter="installExt"
          />
          <datalist id="px-install-list">
            <option v-for="n in SUGGESTED" :key="n" :value="n" />
          </datalist>
          <UiButton variant="accent" :disabled="busy !== null || pending.size > 0 || !installName.trim()" @click="installExt">
            {{ busy === '__install' ? 'Downloading…' : 'Download & enable' }}
          </UiButton>
        </div>
        <p class="px-hint">
          Downloads the build that matches PHP {{ status.version }} from downloads.php.net, puts it in
          <code>{{ status.extensionDir }}</code> and turns it on. If PHP rejects it, the file is removed and php.ini
          is put back.
        </p>
      </div>
      <p v-else class="px-hint">
        Need redis, xdebug or imagick? Install it with <code>pecl install</code> for PHP {{ status.version }}; it
        then appears here to enable.
      </p>
    </template>
  </div>
</template>

<style scoped>
.px {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.px-title {
  font-family: var(--font-sans);
  margin: 0;
  font-size: var(--text-lg);
  font-weight: 600;
  color: var(--text);
}

.px-hint,
.px-error {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  line-height: 1.55;
  color: var(--muted);
  margin: 0;
}

.px-hint code {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  overflow-wrap: anywhere;
}

.px-error {
  color: var(--red);
  overflow-wrap: anywhere;
}

.px-meta {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--faint);
  min-width: 0;
}

.px-meta span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100%;
}

.px-https {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: var(--space-3) var(--space-4);
  border: 1px solid var(--border-strong);
  background: var(--surface2);
  border-radius: var(--radius-md);
}

.px-https--ok {
  border-color: var(--border);
  background: var(--surface);
}

.px-https__text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1 1 180px;
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--muted);
}

.px-https__text strong {
  color: var(--text);
  font-weight: 600;
}

.px-https__text span {
  overflow-wrap: anywhere;
}

.px-toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.px-count {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--faint);
}

.px-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
  gap: var(--space-2);
}

.px-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: 7px 10px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  min-width: 0;
}

.px-checking { margin-left: auto; font-size: var(--text-xs); color: var(--muted); }
.px-spin { display: inline-block; width: 10px; height: 10px; margin-right: 6px; border: 2px solid var(--border-strong); border-top-color: var(--accent); border-radius: 50%; animation: px-spin 0.8s linear infinite; }
@keyframes px-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .px-spin { animation: none; } }
.px-name {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
}

.px-install {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding-top: var(--space-3);
  border-top: 1px solid var(--border);
}

.px-install__label {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  font-weight: 600;
  color: var(--text);
}

.px-install__row {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.px-builtin {
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  color: var(--muted);
}

.px-builtin summary {
  cursor: pointer;
}

.px-builtin p {
  margin: var(--space-2) 0 0;
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  line-height: 1.6;
  color: var(--faint);
}
</style>
