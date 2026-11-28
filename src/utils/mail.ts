// Fungsi murni untuk tab Mail (pesan dari API Mailpit v1).

export interface MailAddress {
  Name?: string
  Address?: string
}

export interface MailSummary {
  ID: string
  Subject?: string
  From?: MailAddress | null
  To?: MailAddress[] | null
  Created?: string
  Snippet?: string
  Attachments?: number
  Size?: number
  Read?: boolean
  Tags?: string[]
}

export interface MailAttachment {
  PartID: string
  FileName?: string
  ContentType?: string
  Size?: number
}

export interface MailMessage {
  ID: string
  Subject?: string
  From?: MailAddress | null
  To?: MailAddress[] | null
  Cc?: MailAddress[] | null
  Date?: string
  Text?: string
  HTML?: string
  Attachments?: MailAttachment[] | null
  Tags?: string[]
}

/** `Ana <ana@example.com>`, atau alamat saja. */
export function formatAddress(a: MailAddress | null | undefined): string {
  if (!a) return ''
  const addr = a.Address ?? ''
  const name = (a.Name ?? '').trim()
  return name && name !== addr ? `${name} <${addr}>` : addr
}

export function formatAddresses(list: MailAddress[] | null | undefined): string {
  return (list ?? []).map(formatAddress).filter(Boolean).join(', ')
}

/** Ukuran untuk manusia: 512 B, 1.2 KB, 3.4 MB. */
export function formatSize(bytes: number | undefined): string {
  const b = bytes ?? 0
  if (b < 1024) return `${b} B`
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`
  return `${(b / 1024 / 1024).toFixed(1)} MB`
}

/**
 * HTML pesan untuk `<iframe sandbox srcdoc>`. Iframe tanpa izin apa pun
 * (tanpa script, form, popup, atau navigasi atas); CSP di dalam dokumen
 * menolak semua muatan dari luar, termasuk gambar jarak jauh dan font.
 * Gambar `data:` dan style inline tetap tampil.
 */
export function safeSrcdoc(html: string): string {
  const csp = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:"
  // Latar putih bawaan seperti klien mail: pesan HTML ditulis untuk latar terang.
  const base = '<style>html{background:#fff;color:#000}</style>'
  const head = `<meta http-equiv="Content-Security-Policy" content="${csp}"><meta name="referrer" content="no-referrer"><base target="_blank">${base}`
  return `<!doctype html><html><head>${head}</head><body>${html}</body></html>`
}
