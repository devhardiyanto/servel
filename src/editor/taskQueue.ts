export interface TaskQueue<K> {
  /** Jalankan setelah semua tugas `key` sebelumnya selesai, berhasil atau gagal. */
  run: <T>(key: K, task: () => T | Promise<T>) => Promise<T>
  busy: (key: K) => boolean
  /** Selesai saat tidak ada lagi tugas `key`, termasuk yang masuk selama menunggu. */
  idle: (key: K) => Promise<void>
  anyBusy: () => boolean
  /** Seperti `idle`, untuk semua kunci. */
  allIdle: () => Promise<void>
}

/** Antrean per kunci: tugas dengan kunci sama berurutan, kunci lain tidak menunggu. */
export function createTaskQueue<K>(): TaskQueue<K> {
  const last = new Map<K, Promise<unknown>>()
  function run<T>(key: K, task: () => T | Promise<T>): Promise<T> {
    const p = (last.get(key) ?? Promise.resolve()).then(task, task)
    last.set(key, p)
    const done = () => { if (last.get(key) === p) last.delete(key) }
    p.then(done, done)
    return p
  }
  async function idle(key: K): Promise<void> {
    for (let p = last.get(key); p; p = last.get(key)) await p.then(() => {}, () => {})
  }
  async function allIdle(): Promise<void> {
    while (last.size) await Promise.all([...last.keys()].map(idle))
  }
  return { run, busy: (key) => last.has(key), idle, anyBusy: () => last.size > 0, allIdle }
}
