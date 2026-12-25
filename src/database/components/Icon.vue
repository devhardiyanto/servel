<script setup lang="ts">
// Ikon garis 16×16 jendela Kova Database (sama gayanya dengan artboard KD).
withDefaults(defineProps<{ name: string; size?: number }>(), { size: 14 })
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" class="kd-icon">
    <template v-if="name === 'db'"><ellipse cx="8" cy="4" rx="5" ry="2" /><path d="M3 4v8c0 1.1 2.2 2 5 2s5-.9 5-2V4M3 8c0 1.1 2.2 2 5 2s5-.9 5-2" /></template>
    <template v-else-if="name === 'search'"><circle cx="7" cy="7" r="4" /><path d="M10 10l3.5 3.5" /></template>
    <template v-else-if="name === 'plus'"><path d="M8 3v10M3 8h10" /></template>
    <template v-else-if="name === 'import'"><path d="M8 2.5v8M5 7.5l3 3 3-3M3 13h10" /></template>
    <template v-else-if="name === 'chev'"><path d="M6 4l4 4-4 4" /></template>
    <template v-else-if="name === 'back'"><path d="M10 4L6 8l4 4" /></template>
    <template v-else-if="name === 'table'"><rect x="2.5" y="3" width="11" height="10" rx="1.5" /><path d="M2.5 6.5h11M6.5 6.5V13" /></template>
    <template v-else-if="name === 'view'"><rect x="2.5" y="3" width="11" height="10" rx="1.5" stroke-dasharray="2 1.5" /><path d="M2.5 6.5h11" /></template>
    <template v-else-if="name === 'func'"><path d="M10.5 3c-2 0-2.5 1-2.8 3L6.8 11c-.3 1.6-.9 2-2.3 2M5 6.5h5" /></template>
    <template v-else-if="name === 'trigger'"><path d="M9 2L4 9h4l-1 5 5-7H8z" /></template>
    <template v-else-if="name === 'column'"><rect x="5.5" y="2.5" width="5" height="11" rx="1" /></template>
    <template v-else-if="name === 'key'"><circle cx="5" cy="10" r="2.5" /><path d="M7 8.5l5.5-5.5M10.5 5l1.5 1.5" /></template>
    <template v-else-if="name === 'index'"><path d="M3 4h10M3 8h7M3 12h4" /></template>
    <template v-else-if="name === 'folder'"><path d="M2.5 4.5h4l1.2 1.5h5.8v6.5h-11z" /></template>
    <template v-else-if="name === 'schema'"><rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" /><rect x="9" y="9" width="4.5" height="4.5" rx="1" /><path d="M4.7 7v4.2H9" /></template>
    <template v-else-if="name === 'code'"><path d="M6 4L2 8l4 4M10 4l4 4-4 4" /></template>
    <template v-else-if="name === 'refresh'"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 3v3h-3" /></template>
    <template v-else-if="name === 'x'"><path d="M4 4l8 8M12 4l-8 8" /></template>
    <template v-else-if="name === 'lock'"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></template>
    <template v-else-if="name === 'unlock'"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 4.8-1" /></template>
    <template v-else-if="name === 'check'"><path d="M3.5 8.5l3 3 6-7" /></template>
    <template v-else-if="name === 'warn'"><path d="M8 2.5l6 11H2z" /><path d="M8 7v3M8 12v.01" /></template>
    <template v-else-if="name === 'error'"><circle cx="8" cy="8" r="5.5" /><path d="M6 6l4 4M10 6l-4 4" /></template>
    <template v-else-if="name === 'terminal'"><path d="M3 5l3 3-3 3M8 11.5h5" /></template>
    <template v-else-if="name === 'up'"><path d="M4 10l4-4 4 4" /></template>
    <template v-else-if="name === 'down'"><path d="M4 6l4 4 4-4" /></template>
    <template v-else-if="name === 'stop'"><rect x="4.5" y="4.5" width="7" height="7" rx=".7" /></template>
    <template v-else-if="name === 'pin'"><path d="M6 2.5h4M6.8 2.5v4L5 9h6L9.2 6.5v-4M8 9v4.5" /></template>
    <template v-else-if="name === 'link'"><path d="M6.5 9.5l3-3M7 5l1.5-1.5a2.5 2.5 0 0 1 3.5 3.5L10.5 8.5M9 11l-1.5 1.5A2.5 2.5 0 0 1 4 9l1.5-1.5" /></template>
    <template v-else-if="name === 'collection'"><rect x="3" y="3.5" width="10" height="3.5" rx="1" /><rect x="3" y="9" width="10" height="3.5" rx="1" /></template>
    <template v-else-if="name === 'dot'"><circle cx="8" cy="8" r="2" /></template>
    <template v-else-if="name === 'copy'"><rect x="5" y="5" width="8.5" height="8.5" rx="1.5" /><path d="M11 5V3.5A1 1 0 0 0 10 2.5H3.5a1 1 0 0 0-1 1V10a1 1 0 0 0 1 1H5" /></template>
    <template v-else-if="name === 'export'"><path d="M8 10.5v-8M5 5.5l3-3 3 3M3 13h10" /></template>
    <template v-else-if="name === 'trash'"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 9h5.8l.6-9" /></template>
    <template v-else-if="name === 'clock'"><circle cx="8" cy="8" r="5.5" /><path d="M8 5v3.2l2 1.3" /></template>
    <template v-else-if="name === 'bookmark'"><path d="M4 2.5h8v11l-4-2.5-4 2.5z" /></template>
    <template v-else-if="name === 'settings'"><circle cx="8" cy="8" r="2.2" /><path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6l1.4 1.4M11 11l1.4 1.4M3.6 12.4l1.4-1.4M11 5l1.4-1.4" /></template>
    <template v-else-if="name === 'swap'"><path d="M4 5.5h9M10.5 3l2.5 2.5L10.5 8M12 11H3M5.5 8.5L3 11l2.5 2.5" /></template>
    <template v-else-if="name === 'diff'"><path d="M5 3v6M2 6h6M8.5 12.5H14" /></template>
    <template v-else-if="name === 'play'"><path d="M5 3.5l7 4.5-7 4.5z" /></template>
    <template v-else-if="name === 'save'"><path d="M3 3h8l2 2v8H3zM5.5 3v3.5h4V3M5.5 13V9.5h5V13" /></template>
    <template v-else-if="name === 'file'"><path d="M4 2.5h5l3 3v8H4zM9 2.5v3h3" /></template>
    <template v-else-if="name === 'zoomin'"><circle cx="7" cy="7" r="4" /><path d="M10 10l3.5 3.5M7 5.5v3M5.5 7h3" /></template>
    <template v-else-if="name === 'zoomout'"><circle cx="7" cy="7" r="4" /><path d="M10 10l3.5 3.5M5.5 7h3" /></template>
    <template v-else-if="name === 'fit'"><path d="M3 6V3h3M10 3h3v3M13 10v3h-3M6 13H3v-3" /></template>
    <template v-else-if="name === 'format'"><path d="M3 4h10M3 8h6M3 12h8" /></template>
    <template v-else-if="name === 'plan'"><rect x="6" y="2.5" width="4" height="3" rx=".7" /><rect x="2.5" y="10.5" width="4" height="3" rx=".7" /><rect x="9.5" y="10.5" width="4" height="3" rx=".7" /><path d="M8 5.5V8M4.5 10.5V8h7v2.5" /></template>
    <template v-else-if="name === 'eye'"><path d="M1.8 8S4 4 8 4s6.2 4 6.2 4S12 12 8 12 1.8 8 1.8 8z" /><circle cx="8" cy="8" r="1.8" /></template>
    <template v-else-if="name === 'edit'"><path d="M3 13l.6-2.8L10.5 3.3l2.2 2.2-6.9 6.9z" /></template>
    <template v-else><circle cx="8" cy="8" r="5" /></template>
  </svg>
</template>
