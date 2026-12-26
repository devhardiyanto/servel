// Tampilan CodeMirror dari token Kova (tema gelap tetap, lihat canvas E1).
import { EditorView } from '@codemirror/view'
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'

/** Font kode Kova (ikut terpasang di aplikasi), tanpa ligatur. */
export const CODE_FONT = "'JetBrains Mono', 'Cascadia Mono', Consolas, 'DejaVu Sans Mono', monospace"

const svg = (attrs: string, body: string): string => `url('data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" ${attrs}>${body}</svg>`)}')`
/** Garis bergelombang; warnanya harus literal karena berada di dalam gambar. */
const squiggle = (color: string): string => svg('width="6" height="3"', `<path d="m0 2.5 l2 -1.5 l1 0 l2 1.5 l1 0" stroke="${color}" fill="none" stroke-width=".9"/>`)
const severity = (color: string, body: string): string => `${svg(`viewBox="0 0 16 16" fill="none" stroke="${color}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"`, body)} center / 14px no-repeat`

export const kovaTheme = EditorView.theme(
  {
    '&': { height: '100%', color: 'var(--text)', backgroundColor: 'var(--bg)', fontSize: '13px' },
    '.cm-scroller': { fontFamily: CODE_FONT, lineHeight: '20px', fontVariantLigatures: 'none' },
    '.cm-content': { caretColor: 'var(--text)', padding: '4px 0' },
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--text)' },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection': { backgroundColor: 'rgba(111,195,234,.25)' },
    '.cm-activeLine': { backgroundColor: 'rgba(255,255,255,.035)' },
    // Nomor baris memakai --faint: kontras cukup di atas --bg (audit-005 U25).
    '.cm-gutters': { backgroundColor: 'var(--bg)', color: 'var(--faint)', border: 'none' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--text)' },
    '.cm-lineNumbers .cm-gutterElement': { padding: '0 16px 0 12px', minWidth: '40px' },
    '.cm-matchingBracket': { backgroundColor: 'rgba(111,195,234,.18)', outline: '1px solid rgba(111,195,234,.4)' },
    '.cm-searchMatch': { backgroundColor: 'rgba(240,198,116,.25)' },
    '.cm-searchMatch.cm-searchMatch-selected': { backgroundColor: 'rgba(240,198,116,.45)' },
    '.cm-panels': { backgroundColor: 'var(--surface)', color: 'var(--text)' },
    '.cm-panels.cm-panels-top': { borderBottom: '1px solid var(--border)' },
    '.cm-panel input, .cm-panel button': { fontFamily: 'var(--font-sans)', fontSize: '12px' },
    '.cm-tooltip': { backgroundColor: 'var(--surface2)', border: '1px solid var(--border-strong)', borderRadius: '8px', boxShadow: 'var(--shadow-md)', zIndex: '20' },
    '.cm-tooltip-section:not(:first-child)': { borderTop: '1px solid var(--border)' },
    '.cm-lsp-hover-tooltip, .cm-lsp-signature-tooltip': { padding: '10px 12px', maxWidth: '460px', fontSize: '12px' },
    // Masalah di bawah kursor (WS-E1).
    '.cm-diagnostic': { padding: '10px 12px', margin: '0', border: 'none', maxWidth: '460px', fontFamily: 'var(--font-sans)' },
    '.cm-lintRange-error': { backgroundImage: squiggle('#f19a9a') },
    '.cm-lintRange-warning': { backgroundImage: squiggle('#f0c674') },
    '.cm-lintRange-info, .cm-lintRange-hint': { backgroundImage: squiggle('#6fc3ea') },
    '.cm-lintRange-active': { backgroundColor: 'rgba(255,255,255,.06)' },
    '.ke-dg-m': { position: 'relative', paddingLeft: '20px', fontWeight: '500', overflowWrap: 'anywhere' },
    '.ke-dg-m::before': { content: '""', position: 'absolute', left: '0', top: '3px', width: '14px', height: '14px', background: severity('#f19a9a', '<circle cx="8" cy="8" r="6"/><path d="M6 6l4 4M10 6l-4 4"/>') },
    '.cm-diagnostic-warning .ke-dg-m::before': { background: severity('#f0c674', '<path d="M8 2.5L14 13H2zM8 7v2.5M8 11.2h.01"/>') },
    '.cm-diagnostic-info .ke-dg-m::before, .cm-diagnostic-hint .ke-dg-m::before': { background: severity('#6fc3ea', '<circle cx="8" cy="8" r="6"/><path d="M8 7.5v3.5M8 5.2h.01"/>') },
    '.ke-dg-s': { marginTop: '4px', color: 'var(--muted)', fontSize: '12px' },
    '.ke-dg-b': { marginTop: '8px' },
    // Daftar completion (WS-E4): kotak jenis, nama, lalu asalnya di kanan.
    '.cm-tooltip.cm-tooltip-autocomplete > ul': { fontFamily: CODE_FONT, minWidth: '300px', maxHeight: '240px', padding: '4px' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { display: 'flex', alignItems: 'center', gap: '8px', height: '24px', boxSizing: 'border-box', padding: '0 8px', borderRadius: '6px', fontSize: '12.5px' },
    '&.cm-editor .cm-tooltip-autocomplete ul li[aria-selected]': { background: 'var(--surface3)', color: 'var(--text)' },
    '.cm-completionLabel': { overflow: 'hidden', textOverflow: 'ellipsis' },
    '.cm-completionMatchedText': { textDecoration: 'none', color: 'var(--accent)' },
    '.cm-completionDetail': { marginLeft: 'auto', paddingLeft: '16px', fontStyle: 'normal', fontFamily: 'var(--font-sans)', fontSize: '12px', color: 'var(--faint)' },
    '.cm-completionIcon': { flex: 'none', width: '16px', height: '16px', boxSizing: 'border-box', padding: '0', borderRadius: '4px', backgroundColor: 'var(--surface3)', color: '#c3a6f0', font: '600 10px/16px var(--font-mono)', opacity: '1' },
    '.cm-completionIcon-method::after': { content: '"m"' },
    '.cm-completionIcon-function::after': { content: '"f"' },
    '.cm-completionIcon-class::after': { content: '"C"' },
    '.cm-completionIcon-interface::after': { content: '"I"' },
    '.cm-completionIcon-property::after': { content: '"p"' },
    '.cm-completionIcon-variable::after': { content: '"v"' },
    '.cm-completionIcon-constant::after': { content: '"c"' },
    '.cm-completionIcon-enum::after': { content: '"E"' },
    '.cm-completionIcon-keyword::after': { content: '"k"' },
    '.cm-tooltip.cm-completionInfo': { maxWidth: '260px', margin: '0 4px', padding: '10px 12px', fontSize: '12px' },
    '.cm-foldPlaceholder': { backgroundColor: 'var(--surface2)', border: 'none', color: 'var(--muted)' },
  },
  { dark: true },
)

export const kovaHighlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword, t.definitionKeyword], color: '#c3a6f0' },
    { tag: [t.string, t.special(t.string), t.regexp], color: '#a9dcae' },
    { tag: [t.function(t.variableName), t.function(t.propertyName)], color: '#e8c98a' },
    { tag: [t.variableName, t.self], color: '#f0b9a2' },
    { tag: [t.typeName, t.className, t.namespace, t.tagName], color: '#8ad0f0' },
    { tag: [t.number, t.bool, t.null, t.atom], color: '#f0c674' },
    { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: 'var(--faint)', fontStyle: 'italic' },
    { tag: [t.attributeName, t.propertyName], color: '#b8c7e0' },
    { tag: [t.heading], color: '#8ad0f0', fontWeight: '600' },
    { tag: [t.link, t.url], color: '#6fc3ea', textDecoration: 'underline' },
    { tag: t.invalid, color: 'var(--red)' },
  ]),
)
