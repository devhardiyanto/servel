import { asDbError, dbLock, dbLockState, dbUnlock, type LockState } from './api'
import { isLocked, remainingMs } from './timing'
import { db, connById, toast } from './databaseState'

// --- kunci production ---------------------------------------------------------

export async function refreshLock(id: string): Promise<void> {
  try {
    db.locks[id] = await dbLockState(id)
  } catch {
    // Backend belum mendukung: anggap terkunci bila production.
    const c = connById(id)
    if (c?.production) db.locks[id] = { production: true, unlockedUntil: null }
  }
}

export function lockOf(id: string | null | undefined): LockState | null {
  if (!id) return null
  const c = connById(id)
  return db.locks[id] ?? (c?.production ? { production: true, unlockedUntil: null } : null)
}

export function writesLocked(id: string | null | undefined): boolean {
  return isLocked(lockOf(id), db.now)
}

/** Buka dialog unlock; selesai true bila izin tulis aktif. */
export function requestUnlock(connId: string): Promise<boolean> {
  if (connId.startsWith('project-tab:')) {
    toast('Use Allow writes at the top of the project database tab.')
    return Promise.resolve(false)
  }
  return new Promise((resolve) => {
    db.dialog = { kind: 'unlock', connId, resolve }
  })
}

export async function unlock(connId: string, minutes: number): Promise<void> {
  db.locks[connId] = await dbUnlock(connId, minutes)
}

export async function lockNow(connId: string): Promise<void> {
  try {
    db.locks[connId] = await dbLock(connId)
  } catch (e) {
    toast(asDbError(e).message)
    db.locks[connId] = { production: true, unlockedUntil: null }
  }
}

/**
 * Jalankan aksi tulis. Bila backend menjawab `locked`, minta izin lewat
 * dialog unlock lalu coba sekali lagi. Error lain diteruskan.
 */
export async function withWriteLock<T>(connId: string, fn: () => Promise<T>): Promise<T | null> {
  try {
    return await fn()
  } catch (e) {
    const err = asDbError(e)
    if (err.kind !== 'locked') throw err
    if (!(await requestUnlock(connId))) return null
    return await fn()
  }
}

/** Detik berjalan untuk hitung mundur; kunci lokal ditandai habis tepat waktu. */
export function startClock(): () => void {
  const t = setInterval(() => {
    db.now = Date.now()
    for (const [id, l] of Object.entries(db.locks)) {
      if (l.unlockedUntil && remainingMs(l, db.now) <= 0) db.locks[id] = { ...l, unlockedUntil: null }
    }
  }, 1000)
  return () => clearInterval(t)
}
