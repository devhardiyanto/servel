import { EditorState, type Text } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { type OpenOrigin } from './api'
import { type Server } from './lsp'

export type Eol = '\n' | '\r\n'
export interface Banner { kind: 'conflict' | 'changed' | 'deleted' | 'error' | 'large' | 'line'; title: string; text: string }
export interface Compare { text: string; mtime: number }
/** File dibuka dari link kova:// atau frame Laravel log (canvas NC3). */
export interface Origin { from: OpenOrigin; note: string }
export interface Tab {
  path: string
  name: string
  rel: string
  state: EditorState
  saved: Text
  mtime: number | null
  eol: Eol
  bom: boolean
  encoding: string
  large: boolean
  readonly: boolean
  lang: string
  preview: boolean
  dirty: boolean
  banner: Banner | null
  /** Isi file di disk yang sedang dibandingkan dengan isi tab (WS-F7). */
  compare?: Compare | null
  /** Isinya kembali dari sesi sebelumnya dan belum disimpan atau dibuang (WS-F9). */
  restored?: boolean
  /** Baris info "Opened from ..." dengan Show in Laravel log. */
  origin?: Origin | null
  server: Server | null
}
export interface Group { key: number; tabs: Tab[]; active: number; view: EditorView | null }
