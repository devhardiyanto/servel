export type Server = 'php' | 'typescript' | 'vue' | 'go'

export const DEFAULT_LABEL: Record<Server, string> = {
  php: 'PHP', typescript: 'TypeScript: vtsls', vue: 'Vue: vue_ls + vtsls', go: 'Go: gopls',
}
/** Program yang perlu dipasang bila server tidak ada (status bar). */
export const INSTALL: Record<Server, { name: string; command: string }> = {
  php: { name: 'Intelephense', command: 'npm install -g intelephense' },
  typescript: { name: 'vtsls', command: 'npm install -g @vtsls/language-server' },
  vue: { name: 'vue-language-server and vtsls', command: 'npm install -g @vue/language-server @vtsls/language-server' },
  go: { name: 'gopls', command: 'go install golang.org/x/tools/gopls@latest' },
}

/** Server dan languageId LSP untuk nama file, atau null bila tidak ada. */
export function serverFor(name: string): { server: Server; languageId: string } | null {
  const lower = name.toLowerCase()
  if (lower.endsWith('.blade.php')) return null
  const ext = lower.slice(lower.lastIndexOf('.') + 1)
  switch (ext) {
    case 'php': return { server: 'php', languageId: 'php' }
    case 'ts': case 'mts': case 'cts': return { server: 'typescript', languageId: 'typescript' }
    case 'tsx': return { server: 'typescript', languageId: 'typescriptreact' }
    case 'js': case 'mjs': case 'cjs': return { server: 'typescript', languageId: 'javascript' }
    case 'jsx': return { server: 'typescript', languageId: 'javascriptreact' }
    case 'vue': return { server: 'vue', languageId: 'vue' }
    case 'go': return { server: 'go', languageId: 'go' }
    default: return null
  }
}
export const baseOf = (p: string) => p.split(/[\\/]/).pop() ?? p

/** URI file sama dengan yang dibuat Rust (`lsp::path_uri`). */
export function pathUri(path: string): string {
  let s = path.replace(/\\/g, '/')
  if (!s.startsWith('/')) s = '/' + s
  let out = 'file://'
  for (const ch of new TextEncoder().encode(s)) {
    const c = String.fromCharCode(ch)
    if (/[A-Za-z0-9\-_.~/]/.test(c)) out += c
    else if (c === ':' && out.length <= 10) out += c
    else out += '%' + ch.toString(16).toUpperCase().padStart(2, '0')
  }
  return out
}

/** Path dari URI, dengan pemisah yang sama dengan folder root. */
export function uriPath(uri: string, sep: string): string {
  let p = decodeURIComponent(uri.replace(/^file:\/\//, ''))
  if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1)
  return sep === '\\' ? p.replace(/\//g, '\\') : p
}

/** Buang HTML berbahaya dari Markdown hover (server bisa saja disusupi). */
export function sanitize(html: string): string {
  const doc = new DOMParser().parseFromString(`<div>${html}</div>`, 'text/html')
  doc.querySelectorAll('script,style,iframe,object,embed,link,meta,form,input,button,img').forEach((n) => n.remove())
  doc.querySelectorAll('*').forEach((el) => {
    for (const a of Array.from(el.attributes)) {
      const v = a.value.trim().toLowerCase()
      if (a.name.startsWith('on') || ((a.name === 'href' || a.name === 'src') && v.startsWith('javascript:'))) el.removeAttribute(a.name)
    }
  })
  return doc.body.firstElementChild?.innerHTML ?? ''
}
