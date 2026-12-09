import { createApp } from 'vue'
import DatabaseApp from './DatabaseApp.vue'
import { installEditorGuards } from '../editor/keys'

export function mountDatabase(sel: string): void {
  if (import.meta.env.PROD) installEditorGuards()
  document.documentElement.classList.add('kova-db')
  createApp(DatabaseApp).mount(sel)
}
