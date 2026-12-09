// Artisan di palet (canvas ND1, ND2): susun argumen dari isian form dan
// pratinjau perintah. Argumen jadi kolom isian, opsi tanpa nilai jadi
// checkbox, opsi bernilai jadi kolom.

export interface ArtisanArg { name: string; required: boolean; array: boolean; description: string }
export interface ArtisanOpt { name: string; shortcut: string; acceptValue: boolean; valueRequired: boolean; array: boolean; description: string }
export interface ArtisanCmd { name: string; description: string; arguments: ArtisanArg[]; options: ArtisanOpt[] }

export interface FormValues {
  args: Record<string, string>
  /** Opsi checkbox yang dicentang, atau nilai opsi isian (kosong = tidak dipakai). */
  opts: Record<string, boolean | string>
}

export function emptyValues(c: ArtisanCmd): FormValues {
  return {
    args: Object.fromEntries(c.arguments.map((a) => [a.name, ''])),
    opts: Object.fromEntries(c.options.map((o) => [o.name, o.acceptValue ? '' : false])),
  }
}

/** Argumen untuk `php artisan` (tanpa `php artisan`), urut seperti signature. */
export function buildArgs(c: ArtisanCmd, v: FormValues): string[] {
  const out = [c.name]
  for (const a of c.arguments) {
    const val = (v.args[a.name] ?? '').trim()
    if (!val) continue
    if (a.array) out.push(...val.split(/\s+/))
    else out.push(val)
  }
  for (const o of c.options) {
    const val = v.opts[o.name]
    if (o.acceptValue) {
      const s = typeof val === 'string' ? val.trim() : ''
      if (s) out.push(`--${o.name}=${s}`)
    } else if (val === true) {
      out.push(o.shortcut ? `-${o.shortcut}` : `--${o.name}`)
    }
  }
  return out
}

/** Argumen wajib yang belum diisi. */
export function missingArgs(c: ArtisanCmd, v: FormValues): string[] {
  return c.arguments.filter((a) => a.required && !(v.args[a.name] ?? '').trim()).map((a) => a.name)
}

function quote(s: string): string {
  return /^[A-Za-z0-9_\-:=./\\@,]+$/.test(s) ? s : `"${s.replace(/"/g, '\\"')}"`
}

export function preview(args: string[]): string {
  return `php artisan ${args.map(quote).join(' ')}`
}

/** Cocok dengan teks palet: `make mod` menemukan make:model. */
export function matchCommand(c: ArtisanCmd, q: string): boolean {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean)
  const hay = `${c.name} ${c.description}`.toLowerCase()
  return words.every((w) => hay.includes(w))
}
