// Tanpa import supaya bisa diuji langsung dengan `node --test`.

/** Pesan error dari Rust. Error regex berisi beberapa baris; yang berguna baris `error:` terakhir. */
export function searchError(raw: string): string {
  const m = /^([a-z-]+):\s*([\s\S]*)$/.exec(raw)
  const kind = m?.[1] ?? ''
  const body = (m?.[2] ?? raw).trim()
  const line = body.split('\n').map((l) => l.trim()).filter((l) => l.startsWith('error:')).pop()
  const text = (line ? line.slice(6).trim() : body.split('\n')[0]).replace(/\.$/, '')
  if (kind === 'regex') return `Regex error: ${text}.`
  if (kind === 'glob') return `Include or exclude pattern: ${text}.`
  return `${text}.`
}
