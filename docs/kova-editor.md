# Kova Editor: kondisi dan peta pengetahuan

Rujukan tetap untuk siapa pun yang melanjutkan Kova Editor dari sesi lain. Aturan umum ada di [AGENTS.md](../AGENTS.md); jendela utama di [kova.md](kova.md). Perbarui bagian 1 setiap kali rilis menyentuh Kova Editor.

## 1. Kondisi sekarang

Diperbarui 26 Desember 2026.

| Hal | Status |
|---|---|
| Posisi | Editor ringan bergaya VS Code di dalam Kova (CodeMirror 6), jendela terpisah per folder atau workspace. Windows native dulu |
| Status rilis | Label Experimental dilepas di v3.30.0. Saklar di Settings ("Kova Editor: Adds an Open in Kova Editor button to each project"), menyala secara bawaan |
| Selesai di kode | v3.40.3 (audit terhadap artboard dan 11 perbaikan), spike 1 sampai 3, MVP 1 sampai 5 (AI sampai AP), KE1 (AY · v3.33: shell, menu bar, Quick Open, view Kova, Tinker, tampilan kosong) |
| Menunggu uji Windows | Checklist M1 sampai M5 di [kova-editor-spike.md](testing/kova-editor-spike.md); Phpactor belum diuji di Windows (Windows memakai Intelephense) |
| Berikutnya | v3.41 · KE2 Source Control (perubahan, stage, commit, diff, branch, pull/push lewat `git` di PATH). v3.42 · KE3 extensions deklaratif dari Open VSX dan KE4 spike extension host |
| Belum ada | UI git (di v3.41), extensions (v3.42), keybinding selain gaya VS Code (Vim tidak direncanakan), Language tools di Projects (opsional) |

## 2. Fitur

| Area | Fitur | Milestone |
|---|---|---|
| Jendela | Satu folder satu jendela; workspace multi-root dari grup Kova; import `.code-workspace` menjadi grup (v3.40.7), dengan setting-nya dipakai editor; pulih saat proses WebView2 mati dengan cadangan file belum disimpan; hot exit; file dari Windows Explorer dibuka lewat drop | AI, AK, AL, AO |
| File | Explorer, buat, rename, pindah, hapus ke Recycle Bin dengan undo, watcher, simpan atomik dengan deteksi konflik, encoding selain UTF-8, Save as, Keep both / Replace saat nama bentrok | AI, AL, audit 008 |
| Buka dan cari | Quick Open (`@simbol`, `:baris`, `%` teks, `k ` aksi Kova), palet perintah, search seluruh workspace dengan ripgrep, split dua grup, breadcrumbs simbol | AM, K2 |
| Bahasa | LSP lewat jembatan stdio di Rust: Phpactor atau Intelephense (PHP), vtsls (TS/JS), vue_ls + vtsls digabung (Vue), gopls (Go); diagnostics, completion, hover, F12, Problems, rename dengan pratinjau, code action, format on save (PHP: Pint, lalu PHP-CS-Fixer, lalu phpcbf dari project), supervisor server | AJ, AN |
| Terminal | PowerShell lewat ConPTY dan xterm.js; rename, kill, clear | AK, AP |
| Integrasi Kova | View Kova di activity bar (status dev server, Start/Stop/Restart/Open, service profil, Logs singkat), tasks, path di Logs Kova membuka baris kode, link `kova://open?file=..&line=..`, Tinker per project Laravel | AO, K5, K6, N-C2 |
| Shell | Title bar dengan menu bar (File, Edit, Selection, View, Go, Terminal, Help), tampilan kosong dengan pintasan, Settings › Editor, F6 antar bagian, fokus terkunci di dialog | AP, K1, K7, K8 |

## 3. Peta kode frontend (`src/editor/`)

Chunk sendiri (`?view=editor`), jendela utama hanya menambah sekitar 3 KB.

| Lapisan | File |
|---|---|
| Shell | `main.ts`, `EditorApp.vue` (penghubung), `TitleBar.vue`, `MenuBar.vue`, `menus.ts`, `Watermark.vue`, `editorLayout.css`, `theme.ts` |
| Composable | `useEditorModel` (dokumen), `useEditorViews` (CodeMirror view per tab), `useEditorFiles` (buka, baca, encoding), `useEditorSession` (sesi dan hot exit), `useEditorSave` (simpan atomik, konflik), `useEditorNotices` (kartu pesan, file pulihan), `useWorkspaceSearch` (Search dan pilihan Replace), `useEditorTabs`, `useEditorPanels`, `useEditorPalette`, `useEditorTools`, `useEditorKeys`, `useEditorWindow`, `useExplorerTree`, `useExplorerOperations` |
| Panel dan view | `Explorer.vue`, `SearchPanel.vue`, `OutlineView.vue`, `ProblemsPanel.vue`, `OutputPanel.vue`, `TerminalPanel.vue`, `KovaView.vue`, `TinkerTab.vue`, `EditPreview.vue` (pratinjau rename dan edit), `QuickPick.vue`, `ContextMenu.vue` (dipakai juga oleh Kova Database), `EditorSettings.vue` (ditampilkan di Settings jendela utama), `LogPathLink.vue` (dipakai di Logs jendela utama) |
| Bahasa | `lsp.ts`, `lspProtocol.ts`, `lspDiagnostics.ts`, `languages.ts`, `symbols.ts` |
| Logika murni | `fuzzy.ts`, `quickModes.ts`, `quickPrefixes.ts`, `paths.ts`, `nesting.ts`, `edits.ts`, `fileIcons.ts`, `gitStatus.ts`, `logLinks.ts`, `shellCommands.ts`, `devServer.ts`, `tinker.ts`, `settings.ts`, `keys.ts` (penjaga pintasan webview) |
| Kontrak | `api.ts` (perintah Tauri dan saklar Kova Editor), `editorTypes.ts`, `kovaStore.ts` |
| Tes | `src/editor/tests/*.test.mjs`, dijalankan dengan `node --test src/editor/tests/*.test.mjs` (tidak lewat Vitest) |

## 4. Peta kode backend (`src-tauri/src/editor/`)

| Domain | Modul |
|---|---|
| Jendela | `mod.rs`, `window_id.rs`, `wsettings.rs` (setelan per jendela), `recent.rs` |
| File | `fs.rs` (hanya boleh menyentuh folder milik jendela itu), `ops.rs` (buat, rename, pindah, hapus), `watch.rs`, `encoding.rs`, `backup.rs` (cadangan saat crash) |
| Cari | `search.rs` (ripgrep) |
| Bahasa | `lsp.rs` dan `lsp/` (`servers`, `session`, `protocol`), `format.rs`. Hook `KOVA_LSPDEBUG` untuk log protokol |
| Terminal dan Tinker | `term.rs` (ConPTY), `tinker.rs` dan `tinker/` (`launch`, `output`, `statements`) |
| Integrasi | `kova.rs` (project, workspace, tasks), `git.rs` (status file; dasar untuk Source Control v3.41) |
| Tes | `tests.rs` dan `*/tests.rs` |

Capability `editor.json` khusus jendela `editor-*` (antara lain izin menutup jendela).

## 5. Pola kerja khusus Kova Editor

1. Desain di artboard `WS-*` (S titik masuk, W workspace, E editor, F file, L LSP, K Kova dan rencana KE2 sampai KE4, A aksesibilitas) dan storyboard `SB-ED1` sampai `SB-ED4` di [docs/design/](design/README.md). Komponen di `C-Editor`.
2. Source Control v3.41: artboard `WS-K3` dan `SB-K3`, file tugas [v3.41-BE-source-control.md](tasks/v3.41-BE-source-control.md). Extensions v3.42: `WS-K4`, `SB-K4`, [v3.42-BF-extensions.md](tasks/v3.42-BF-extensions.md).
3. Semua operasi file divalidasi di Rust terhadap folder milik jendela; jangan menambah perintah yang menerima path bebas.
4. Teks UI bahasa Inggris, pintasan gaya VS Code. Fitur baru masuk palet dan menu bar (`menus.ts`) sekaligus.
5. Uji Windows dicatat di [kova-editor-spike.md](testing/kova-editor-spike.md) dan test case `TC-*` di [test-cases.md](testing/test-cases.md).
