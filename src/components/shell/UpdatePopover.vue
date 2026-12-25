<script setup lang="ts">
import { sentence } from '@/utils/sentence'
// Update Kova di pojok kanan bawah: tersedia, unduh, siap restart, atau gagal.
// Hide hanya menyembunyikan panel; unduhan tetap jalan dan status bar
// menampilkan progresnya (klik untuk membuka lagi). Unduhan diverifikasi
// dengan kunci update sebelum bisa dipasang.
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import { useUpdateCheck } from '@/composables/useUpdateCheck'
import { announceText, sizeText } from '@/utils/updateProgress'

const u = useUpdateCheck()
const root = ref<HTMLElement | null>(null)
const phase = u.phase
const percent = u.installPercent
const version = computed(() => (phase.value === 'ready' ? u.readyVersion.value : u.latestVersion.value))
const announce = computed(() => announceText(phase.value, version.value))

const title = computed(() => {
  if (phase.value === 'available') return `Kova ${version.value} is available`
  if (phase.value === 'downloading') return `Downloading Kova ${version.value}${percent.value !== null ? ` · ${percent.value}%` : ''}`
  if (phase.value === 'ready') return `Kova ${version.value} is ready`
  return 'Update failed'
})

// Toast lain naik di atas panel ini supaya tidak saling menutupi.
let observer: ResizeObserver | null = null
function setLift(): void {
  const h = root.value?.offsetHeight ?? 0
  if (h) document.documentElement.style.setProperty('--update-lift', `${h + 8}px`)
  else document.documentElement.style.removeProperty('--update-lift')
}
watch(root, (el) => {
  observer?.disconnect()
  observer = null
  if (el && typeof ResizeObserver !== 'undefined') {
    observer = new ResizeObserver(setLift)
    observer.observe(el)
  }
  setLift()
}, { flush: 'post' })
onBeforeUnmount(() => {
  observer?.disconnect()
  document.documentElement.style.removeProperty('--update-lift')
})

/** Esc: unduhan disembunyikan, tawaran update ditutup untuk versi ini. */
function onEsc(): void {
  if (phase.value === 'available') u.dismiss()
  else if (phase.value !== 'ready') u.hideBanner()
}
</script>

<template>
  <span class="up-sr" role="status">{{ announce }}</span>
  <section
    v-if="u.bannerVisible.value"
    ref="root"
    class="up"
    :class="`up--${phase}`"
    aria-labelledby="up-title"
    @keydown.esc="onEsc"
  >
    <div class="up-head">
      <UiIcon v-if="phase !== 'error'" name="download" class="up-ico" />
      <h2 id="up-title" class="up-title">{{ title }}</h2>
      <button
        v-if="phase === 'error'"
        type="button"
        class="up-close"
        aria-label="Hide this message"
        title="Hide"
        @click="u.hideBanner()"
      ><UiIcon name="close" /></button>
    </div>

    <template v-if="phase === 'available'">
      <p class="up-text">You have {{ u.currentVersion.value }}. Projects and services keep running while it downloads.</p>
      <div class="up-acts">
        <UiButton variant="quiet" @click="u.openReleasePage()">Release notes</UiButton>
        <UiButton variant="quiet" @click="u.dismiss()">Not now</UiButton>
        <UiButton variant="primary" @click="u.download()">Update</UiButton>
      </div>
    </template>

    <template v-else-if="phase === 'downloading'">
      <p class="up-text">{{ sizeText(u.downloaded.value, u.totalBytes.value) }}. Checked with the update signing key before it installs.</p>
      <div
        class="up-track"
        role="progressbar"
        :aria-valuenow="percent ?? undefined"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-label="Download progress"
      >
        <div class="up-fill" :class="{ 'up-fill--unknown': percent === null }" :style="{ width: `${percent ?? 30}%` }"></div>
      </div>
      <div class="up-acts">
        <UiButton variant="quiet" @click="u.hideBanner()">Hide</UiButton>
      </div>
    </template>

    <template v-else-if="phase === 'ready'">
      <p class="up-text">Restart to install now, or Later to install when you quit. Running projects stop first.</p>
      <div class="up-acts">
        <UiButton variant="quiet" @click="u.later()">Later</UiButton>
        <UiButton variant="primary" :loading="u.installing.value" @click="u.apply()">Restart now</UiButton>
      </div>
    </template>

    <template v-else-if="phase === 'error'">
      <p class="up-text">{{ sentence(u.installError.value) }} Nothing was installed; you are still on {{ u.currentVersion.value }}.</p>
      <div class="up-acts">
        <UiButton variant="quiet" @click="u.openReleasePage()">Open release page</UiButton>
        <UiButton @click="u.download()">Try again</UiButton>
      </div>
    </template>
  </section>
</template>

<style scoped>
.up {
  position: fixed;
  right: 16px;
  bottom: calc(36px + var(--toast-lift, 0px));
  z-index: 61;
  width: min(360px, calc(100vw - 32px));
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-strong);
  background: var(--surface2);
  box-shadow: var(--shadow-md);
  font-size: var(--text-sm);
  color: var(--text);
}
.up--error { border-color: color-mix(in srgb, var(--red) 55%, var(--border-strong)); }
.up--ready { border-color: color-mix(in srgb, var(--green) 45%, var(--border-strong)); }
.up-head { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
.up-ico { flex: none; color: var(--accent); }
.up--ready .up-ico { color: var(--green); }
.up-title { flex: 1; min-width: 0; margin: 0; font-size: var(--text-sm); font-weight: 600; overflow-wrap: anywhere; }
.up-close {
  flex: none;
  width: 24px;
  height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius-xs);
  background: none;
  color: var(--muted);
  cursor: pointer;
}
.up-close:hover { background: var(--surface3); color: var(--text); }
.up-close:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.up-text { margin: 0; color: var(--muted); font-size: var(--text-xs); line-height: var(--leading-normal); overflow-wrap: anywhere; }
.up-track { height: 4px; border-radius: 2px; background: var(--surface3); overflow: hidden; }
.up-fill { height: 100%; background: var(--accent); transition: width var(--dur-fast) var(--ease); }
.up-fill--unknown { animation: up-slide 1.2s ease-in-out infinite; }
@keyframes up-slide { from { transform: translateX(-100%); } to { transform: translateX(340%); } }
@media (prefers-reduced-motion: reduce) { .up-fill--unknown { animation: none; } }
.up-acts { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: var(--space-2); }
.up-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
