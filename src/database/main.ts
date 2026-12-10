import { createApp } from 'vue'
import DatabaseApp from './DatabaseApp.vue'
import { installEditorGuards } from '../editor/keys'

export function mountDatabase(sel: string): void {
  document.documentElement.classList.add('kova-db')
  createApp(DatabaseApp).mount(sel)
  // Aksi Ctrl T/O/S ditangani shell sebelum guard memblokir shortcut browser.
  if (import.meta.env.PROD) installEditorGuards()
}
