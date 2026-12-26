<script setup lang="ts">
// Satu komponen tombol untuk seluruh aplikasi.
// - default: netral (surface2)
// - primary: aksen solid, satu aksi utama per area. `accent` tampil sama.
// - danger:  garis merah; di dialog konfirmasi (UiModal danger) menjadi solid
// - quiet:   transparan, aksi sekunder
type Variant = 'default' | 'accent' | 'primary' | 'danger' | 'quiet'
type Size = 'sm' | 'md' | 'lg'

withDefaults(
  defineProps<{
    variant?: Variant
    size?: Size
    type?: 'button' | 'submit'
    loading?: boolean
    disabled?: boolean
  }>(),
  { variant: 'default', size: 'sm', type: 'button', loading: false, disabled: false },
)
</script>

<template>
  <button
    :type="type"
    class="ui-btn"
    :class="[`ui-btn--${variant}`, `ui-btn--${size}`]"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
  >
    <span v-if="loading" class="ui-btn__spinner" aria-hidden="true"></span>
    <slot />
  </button>
</template>

<style scoped>
.ui-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  font-family: var(--font-sans);
  line-height: var(--leading-tight);
  white-space: nowrap;
  border: 1px solid transparent;
  border-radius: var(--radius-xs);
  cursor: pointer;
  transition:
    background var(--dur-fast) var(--ease),
    border-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease),
    opacity var(--dur-fast) var(--ease);
}
.ui-btn:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.ui-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
/* Sedang bekerja: tetap terbaca sebagai aksi utama. */
.ui-btn[aria-busy='true']:disabled { opacity: 0.7; cursor: progress; }

/* Sizes */
.ui-btn--sm { font-size: var(--text-xs); font-weight: 500; min-height: 26px; padding: 0 10px; }
.ui-btn--md { font-size: var(--text-sm); font-weight: 500; min-height: 32px; padding: 0 12px; }
.ui-btn--lg { font-size: var(--text-md); font-weight: 500; padding: var(--space-2) var(--space-6); border-radius: var(--radius-sm); }

/* Variants */
.ui-btn--default {
  background: var(--surface2);
  border-color: var(--border-strong);
  color: var(--text);
}
.ui-btn--default:hover:not(:disabled) { background: var(--surface3); }

.ui-btn--quiet {
  background: transparent;
  color: var(--muted);
}
.ui-btn--quiet:hover:not(:disabled) { color: var(--text); background: var(--surface2); }

.ui-btn--danger {
  background: transparent;
  border-color: color-mix(in srgb, var(--red) 45%, transparent);
  color: var(--red);
}
.ui-btn--danger:hover:not(:disabled) { background: color-mix(in srgb, var(--red) 10%, transparent); }

.ui-btn--accent,
.ui-btn--primary {
  background: var(--accent);
  color: var(--accent-ink);
}
.ui-btn--accent:hover:not(:disabled),
.ui-btn--primary:hover:not(:disabled) { background: var(--accent-hover); }

.ui-btn__spinner {
  width: 0.9em;
  height: 0.9em;
  border: 1.5px solid currentColor;
  border-right-color: transparent;
  border-radius: 50%;
  animation: ui-btn-spin 0.7s linear infinite;
}
@keyframes ui-btn-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) {
  .ui-btn__spinner { animation-duration: 2s; }
}
</style>
