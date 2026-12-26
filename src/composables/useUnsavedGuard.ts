// Environment dapat menyimpan draf saat tab Database terbuka. Periksa
// keduanya sebelum meninggalkan project, dan hanya Database saat menutup tab.
import { onBeforeUnmount, ref, shallowRef } from 'vue'

let databaseGuard: (() => Promise<boolean>) | null = null

export function registerDatabaseGuard(check: () => Promise<boolean>): void {
  databaseGuard = check
  onBeforeUnmount(() => {
    if (databaseGuard === check) databaseGuard = null
  })
}

async function confirmDatabaseLeave(): Promise<boolean> {
  return databaseGuard ? databaseGuard() : true
}

export interface UnsavedSource {
  /** Nama yang ditampilkan, mis. "Default" atau "staging". */
  label: string
  /** Pemilik perubahan, mis. nama project. */
  owner: string
  /** Jumlah nilai yang berubah, untuk kalimat dialog. */
  changes?: number
  /** Simpan; `false` bila gagal (mis. validasi), sehingga tetap di tempat. */
  save: () => Promise<boolean>
  discard: () => void
}

const source = shallowRef<UnsavedSource | null>(null)
const asking = ref<{ resolve: (leave: boolean) => void } | null>(null)
const saving = ref(false)

function setSource(s: UnsavedSource | null): void {
  source.value = s
  // Tidak ada lagi yang perlu disimpan: pertanyaan yang masih terbuka dianggap boleh lanjut.
  if (!s && asking.value && !saving.value) answer(true)
}

/** `true` = boleh lanjut (tidak ada perubahan, dibuang, atau tersimpan). */
async function confirmLeave(): Promise<boolean> {
  if (databaseGuard && !(await databaseGuard())) return false
  if (!source.value) return true
  if (asking.value) return false
  return new Promise((resolve) => {
    asking.value = { resolve }
  })
}

function answer(leave: boolean): void {
  const a = asking.value
  asking.value = null
  a?.resolve(leave)
}

async function choose(choice: 'discard' | 'stay' | 'save'): Promise<void> {
  // Esc atau klik di luar dialog saat Save berjalan: tunggu hasil Save.
  if (saving.value) return
  const s = source.value
  if (choice === 'stay' || !s) return answer(choice !== 'stay')
  if (choice === 'discard') {
    s.discard()
    source.value = null
    return answer(true)
  }
  saving.value = true
  try {
    const ok = await s.save()
    if (ok) source.value = null
    answer(ok)
  } finally {
    saving.value = false
  }
}

export function useUnsavedGuard() {
  return { source, asking, saving, setSource, confirmDatabaseLeave, confirmLeave, choose }
}
