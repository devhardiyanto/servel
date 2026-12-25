// Memecah teks JSON (sudah dirapikan) menjadi potongan berwarna untuk JsonView.
// Tidak memvalidasi: teks yang bukan JSON tetap utuh sebagai potongan `text`.
/** `{ "$oid": "…" }` dan `$date` seperti di shell MongoDB (KD-R2). Hanya untuk tampilan. */
export function shellValues(json: string): string {
  return json.replace(/\{\s*"\$oid":\s*("[^"\\]*")\s*\}/g, 'ObjectId($1)').replace(/\{\s*"\$date":\s*("[^"\\]*")\s*\}/g, 'ISODate($1)')
    .replace(/\{\s*"\$number(?:Int|Long|Double|Decimal)":\s*"(-?[\d.]+(?:[eE][+-]?\d+)?)"\s*\}/g, '$1')
}

export type JsonTokenKind = 'key' | 'string' | 'number' | 'literal' | 'null' | 'punct' | 'text'
export interface JsonToken { kind: JsonTokenKind; text: string }

const RX = /("(?:\\.|[^"\\])*")(\s*:)?|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|\b(true|false)\b|\b(null)\b|([{}[\],:])|([^"\d{}[\],:tfn-]+|.)/gy

export function jsonTokens(text: string): JsonToken[] {
  const out: JsonToken[] = []
  const push = (kind: JsonTokenKind, t: string): void => {
    const last = out[out.length - 1]
    if (last && last.kind === kind && (kind === 'text' || kind === 'punct')) last.text += t
    else out.push({ kind, text: t })
  }
  RX.lastIndex = 0
  let m: RegExpExecArray | null
  while (RX.lastIndex < text.length && (m = RX.exec(text))) {
    if (m[1] !== undefined) {
      if (m[2] !== undefined) { push('key', m[1]); push('punct', m[2]) } else push('string', m[1])
    } else if (m[3] !== undefined) push('number', m[3])
    else if (m[4] !== undefined) push('literal', m[4])
    else if (m[5] !== undefined) push('null', m[5])
    else if (m[6] !== undefined) push('punct', m[6])
    else push('text', m[0])
  }
  return out
}
