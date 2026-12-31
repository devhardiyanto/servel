// Antrean tulis config. Satu penulisan berjalan pada satu waktu, dan penulisan
// yang gagal hanya membatalkan perubahan miliknya: key tingkat atas yang sudah
// diubah lagi oleh perubahan lain tidak disentuh.

export interface ConfigIo<T> {
  get: () => T
  set: (value: T) => void
  write: (value: T) => Promise<void>
}

/** Dikembalikan `mutate` yang tidak jadi mengubah apa pun: langkah itu tidak menulis ke disk. */
export const CANCEL = Symbol('cancel')

export interface ConfigWriter<T> {
  /** Ubah lalu tulis sebagai satu langkah antrean. Gagal = perubahan ini dibatalkan, error diteruskan. */
  commit: (mutate: () => unknown) => Promise<void>
  /** Tulis isi saat ini. Gagal = error diteruskan, memori tidak diubah. */
  flush: () => Promise<void>
  /** Simpan tertunda. Gagal = key yang tidak berubah sejak itu kembali ke isi tersimpan. */
  saveDeferred: (onError: (err: unknown) => void) => Promise<void>
  /** Isi yang diketahui sama dengan disk (setelah dibaca). */
  markSaved: (value: T) => void
}

type Bag = Record<string, unknown>

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

/**
 * `now` dengan setiap key yang masih sama dengan `from` dikembalikan ke `to`.
 * Key yang berbeda dari `from` sudah diubah perubahan lain dan dibiarkan.
 */
export function revertUnchanged<T>(now: T, from: T, to: T): T {
  const out = clone(now) as Bag
  const a = from as Bag
  const b = to as Bag
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    if (!same(out[key], a[key])) continue
    if (key in b) out[key] = clone(b[key])
    else delete out[key]
  }
  return out as T
}

export function createConfigWriter<T>(io: ConfigIo<T>): ConfigWriter<T> {
  let tail: Promise<unknown> = Promise.resolve()
  let lastSaved: T | null = null

  function enqueue<R>(task: () => Promise<R>): Promise<R> {
    const run = tail.then(task, task)
    tail = run.catch(() => undefined)
    return run
  }

  async function writeCurrent(): Promise<void> {
    const snapshot = clone(io.get())
    await io.write(snapshot)
    lastSaved = snapshot
  }

  return {
    commit: (mutate) => enqueue(async () => {
      const before = clone(io.get())
      if (mutate() === CANCEL) return
      const after = clone(io.get())
      try {
        await writeCurrent()
      } catch (err) {
        io.set(revertUnchanged(io.get(), after, before))
        throw err
      }
    }),
    flush: () => enqueue(writeCurrent),
    saveDeferred: (onError) => enqueue(async () => {
      const snapshot = clone(io.get())
      // Commit yang gagal sudah mengembalikan isinya dan melapor sendiri.
      if (lastSaved && same(snapshot, lastSaved)) return
      try {
        await io.write(snapshot)
        lastSaved = snapshot
      } catch (err) {
        if (lastSaved) io.set(revertUnchanged(io.get(), snapshot, lastSaved))
        onError(err)
      }
    }),
    markSaved: (value) => {
      lastSaved = clone(value)
    },
  }
}
