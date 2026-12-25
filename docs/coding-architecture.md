# Arsitektur kode Kova

Aturan tetap untuk menulis dan merapikan kode, mengikuti pola refaktor P0 di v3.39.3 (PR #115). Kode yang sudah ada di `main` adalah rujukan utama. Dokumen ini melengkapi [AGENTS.md](../AGENTS.md) dan [development-pattern.md](development-pattern.md).

## 1. Ukuran file dan tanggung jawab

- Maksimal 400 baris fisik per file di seluruh codebase, termasuk script, template, style, komentar, dan baris kosong. Berlaku untuk Vue, TypeScript, Rust, CSS, PHP, JavaScript, PowerShell, tes, dan skrip.
- Satu file, satu tanggung jawab yang jelas. Target ideal 150 sampai 300 baris.
- Pecah per domain dan tanggung jawab, bukan secara mekanis. Tidak ada `part1.ts`, `part2.ts`, `helper2.ts`, dan tidak memindahkan kompleksitas ke satu composable besar.
- Jangan memadatkan kode demi batas baris. `npm run check:lines` adalah quality gate wajib.

## 2. Frontend: Composition API dan composable

Semua komponen memakai `<script setup lang="ts">`.

| Lapisan | Tanggung jawab |
|---|---|
| Container / view | Menyusun halaman, menghubungkan composable dengan komponen anak, mengatur komunikasi antarbagian. Tanpa logika bisnis rumit. |
| Presentational | Render dan interaksi UI dengan props dan `defineEmits` bertipe. Tidak bergantung pada state global bila tidak perlu. Memakai komponen UI yang ada. |
| Composable (`useFeatureName.ts`) | State reaktif, computed, watcher, lifecycle, efek samping, dan logika bisnis per domain. Dependensi lewat parameter. Hanya mengembalikan yang dipakai consumer. Tidak ada circular dependency atau god composable. |
| Utility murni | Parsing, formatting, validasi, kalkulasi, filter, transformasi. Tanpa lifecycle Vue atau DOM, dengan unit test. |
| Type dan kontrak | Interface atau type eksplisit, dipisah dari implementasi. Hindari `any`, non-null assertion, dan casting yang tidak perlu. Sesuai dengan kontrak Rust. |
| API / IPC | Akses Tauri IPC terpisah dari presentasi, lewat wrapper atau composable. Request, response, dan error bertipe; tidak ada `invoke` ganda untuk kontrak yang sama. |
| Styling | Scoped style untuk kebutuhan lokal; CSS diekstrak bila komponen terlalu besar. Token desain yang ada, tanpa duplikasi CSS atau selector global yang bocor. |

Contoh struktur:

```text
src/components/ProjectRecovery.vue, ProjectRecoverySteps.vue, ProjectRecoveryActions.vue
src/composables/useProjectRecovery.ts, useProjectReadiness.ts, useProjectRecoveryActions.ts
src/types/projectRecovery.ts
src/utils/projectRecovery.ts, projectRecovery.test.ts
```

Komponen induk cukup menjadi penghubung:

```vue
<script setup lang="ts">
import ProjectRecoverySteps from './ProjectRecoverySteps.vue'
import ProjectRecoveryActions from './ProjectRecoveryActions.vue'
import { useProjectRecovery } from '@/composables/useProjectRecovery'

const props = defineProps<{ projectId: string }>()
const { steps, error, recovering, retry, openLogs } = useProjectRecovery(() => props.projectId)
</script>

<template>
  <ProjectRecoverySteps :steps="steps" :error="error" />
  <ProjectRecoveryActions :loading="recovering" @retry="retry" @open-logs="openLogs" />
</template>
```

Rujukan nyata hasil refaktor v3.39.3:

| Komponen induk | Composable |
|---|---|
| `ProjectDetail.vue` | `useProjectOverview.ts`, `useProjectEnvironment.ts`, `useProjectTabs.ts` |
| `Onboarding.vue` | `useSetupEngine.ts`, `useSetupMise.ts` |
| `Settings.vue` | `useEngineSettings.ts`, `useServiceSettings.ts`, `useSystemIntegration.ts` |
| `RuntimeTools.vue` | `useDistroTools.ts`, `useToolInstallActions.ts` |
| `EditorApp.vue` | `useEditorModel.ts`, `useEditorViews.ts`, `useEditorFiles.ts`, `useEditorSession.ts`, `useEditorSave.ts` |
| `Explorer.vue` | `useExplorerTree.ts`, `useExplorerOperations.ts` |
| `TableTab.vue` | `useTableRows.ts` |
| `QueryTab.vue` | `useQueryDocument.ts` |
| `ProjectDatabasePanel.vue` | `useProjectDatabase.ts` |

Kova Database punya pengecualian lokasi: fungsi murni diletakkan langsung di `src/database/<nama>.ts` (mis. `cells.ts`, `gridSource.ts`, `structureKeys.ts`) dengan tes di sebelahnya, dan komponen serta kelas CSS-nya terpisah dari `src/components/ui/`. Peta lengkapnya di [kova-database.md](kova-database.md).

## 3. Backend: modul Rust per domain

- Satu modul, satu tanggung jawab utama. `mod.rs` sebagai pintu masuk bila sesuai struktur yang ada; API publik lewat re-export eksplisit.
- Visibilitas sekecil mungkin (`pub(super)`, `pub(crate)`). Tidak ada dependensi modul melingkar.
- Pisahkan bila perlu: command handler (menerima request Tauri), logika domain, models (struct, enum, kontrak data), validasi, process (child process dan lifecycle), storage (persistence dan filesystem), parser (data mentah ke data bertipe), dan tes.
- Command Tauri tetap tipis; logika rumit di modul domain.
- `Result<T, E>` untuk operasi yang bisa gagal. Enum untuk state dengan beberapa kemungkinan, bukan kombinasi boolean yang bisa menghasilkan state tidak valid.
- Jangan menahan `MutexGuard` melewati `await`. Perhatikan cleanup resource, pembatalan, timeout, child process, dan concurrency.
- Pertahankan nama command, argumen IPC, nama event, serialisasi serde, dan data yang sudah tersimpan.
- Jangan memakai `include!` untuk memecah source secara mekanis. Jangan menjalankan `cargo fmt`.

Contoh struktur:

```text
src-tauri/src/lib.rs, ipc.rs, startup.rs
src-tauri/src/sites/mod.rs, open.rs, recovery.rs
src-tauri/src/sites/process/launch.rs, tests.rs
src-tauri/src/sites/recovery/validation.rs, tests.rs
```

Rujukan nyata: `src-tauri/src/lib.rs`, `ipc.rs`, `startup.rs`, `sites/process/`, `commands/config/`, `dumps/`, `db/`.

**Ukuran future perintah.** Tauri menyusun future setiap perintah async di main thread, dan stack bawaan Windows hanya 1 MB (v3.39.16 mati karenanya). Fungsi async yang memuat driver, klien HTTP, atau banyak cabang besar mengembalikan `BoxFuture` (`Box::pin`). Tes `command_futures_stay_small` dan `scripts/check-stack.mjs` menjaganya.

## 4. State management

- Single source of truth. `ref` untuk state yang berubah, `computed` untuk turunan, `watch` hanya untuk efek samping yang perlu. Jangan menyimpan salinan state turunan.
- Bedakan state bersama dan state per instance. Jaga isolasi state per project, tab, koneksi, dan jendela.
- Transisi state eksplisit untuk operasi async. Cegah race condition, respons basi, dan eksekusi ganda.
- Bersihkan listener, watcher, timer, dan subscription, dan pertahankan lifecycle saat composable diekstrak.

## 5. Clean code

SRP, separation of concerns, DRY, KISS, YAGNI, composition over inheritance, dependensi eksplisit, early return, nama yang bermakna, fungsi kecil dan fokus, transformasi immutable bila sesuai. Hindari nesting dalam, magic number tanpa konteks, abstraksi yang tidak perlu, dan helper generik yang hanya dipakai sekali tanpa alasan arsitektural.

## 6. Aturan refaktor

- Pertahankan perilaku, alur bisnis, UI/UX (kecuali yang diminta), API publik dan kontrak data, shortcut keyboard, penanganan error dan pemulihan, lifecycle state dan cleanup, serta backward compatibility.
- Refaktor bertahap. Pisahkan perubahan struktur dari perubahan perilaku.
- Setelah refaktor: tidak ada file di atas 400 baris, tidak ada import tak terpakai atau dead code baru, tidak ada circular dependency atau logika ganda baru, tidak ada regresi, dan semua quality gate AGENTS.md lulus.

## Ringkasan

| Area | Pola |
|---|---|
| Frontend | Vue Composition API dan arsitektur composable |
| Komponen | Container dan presentational |
| Backend | Modul per domain |
| State | Single source of truth |
| Dependensi | Injeksi eksplisit |
| Logika | Fungsi murni, separation of concerns |
| Async | Transisi state eksplisit |
| Refaktor | Bertahap, perilaku dipertahankan |
| Kualitas | SOLID, DRY, KISS, YAGNI |
| Ukuran file | Batas keras 400 baris |
| Pengujian | Unit, integrasi, regresi |
