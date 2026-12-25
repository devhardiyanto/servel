import '@fontsource/inter/400.css'
import '@fontsource/inter/500.css'
import '@fontsource/inter/600.css'
import '@fontsource/jetbrains-mono/400.css'
import '@fontsource/jetbrains-mono/500.css'

import './assets/styles/tokens.css'
import './assets/styles/base.css'

import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import TrayPopup from './views/TrayPopup.vue'
import { invoke } from '@tauri-apps/api/core'
import { installWebviewGuards } from './utils/webviewGuards'

const view = new URLSearchParams(location.search).get('view')

if (view === 'editor') {
  // Jendela Kova Editor (spike): CodeMirror dimuat di chunk sendiri,
  // jadi jendela utama tidak ikut menanggungnya. Guard pintasan editor
  // berbeda (fase bubble), dipasang oleh modul editor.
  void import('./editor/main').then((m) => m.mountEditor('#app'))
} else if (view === 'database') {
  // Jendela Kova Database, juga di chunk sendiri.
  void import('./database/main').then((m) => m.mountDatabase('#app'))
} else {
  // Pintasan browser bawaan webview dimatikan di build rilis saja, supaya
  // muat ulang dan devtools tetap ada saat pengembangan.
  if (import.meta.env.PROD) installWebviewGuards()

  // Jendela popup tray memuat halaman yang sama dengan `?view=tray`.
  const isTrayPopup = view === 'tray'
  if (isTrayPopup) document.documentElement.classList.add('tray-popup')

  const app = createApp(isTrayPopup ? TrayPopup : App)
  app.use(createPinia())
  app.mount('#app')

  // Ditampilkan setelah mount, tanpa requestAnimationFrame: webview tersembunyi bisa
  // menunda callback itu.
  if (!isTrayPopup) void invoke('app_ready').catch(() => {})
}
