# Kova (jendela utama): kondisi dan peta pengetahuan

Rujukan tetap untuk siapa pun yang melanjutkan jendela utama Kova dari sesi lain. Aturan umum ada di [AGENTS.md](../AGENTS.md), [coding-architecture.md](coding-architecture.md) dan [development-pattern.md](development-pattern.md). Dua jendela lain punya dokumen sendiri: [kova-editor.md](kova-editor.md) dan [kova-database.md](kova-database.md). Perbarui bagian 1 setiap kali rilis menyentuh jendela utama.

## 1. Kondisi sekarang

Diperbarui 22 Desember 2026, versi rilis terakhir v3.39.14.

| Hal | Status |
|---|---|
| Platform | Windows (utama, engine WSL containers / `wslc`), Linux (Docker Engine). macOS bisa dibuild tetapi belum pernah dijalankan |
| Fitur | Semua milestone A sampai S, fitur unggulan AQ sampai AW, AX, AZ, BA sudah di kode. Daftar lengkap di [ROADMAP.md](../ROADMAP.md) |
| Uji di perangkat | Sebagian besar baris [test-cases.md](testing/test-cases.md) masih ⬜. Prioritas: putaran test case di Windows dan Linux, restore `.sql` nyata, NVDA, pintasan WebView2, CLI di Linux/macOS, macOS |
| Belum diuji dengan sistem asli | Dumps dan Inspector di Windows, New project Laravel/Vue/Nuxt, Mail per project dengan Mailpit asli, Debug dengan Xdebug asli, project di WSL untuk New project 2, Mail, Debug |
| Keputusan pemilik yang terbuka | Ganti nama repo (lalu endpoint updater dan README), code signing |
| Batasan tetap | WSLC tanpa jaringan antar-container dan restart policy; dependensi project tidak dipasang otomatis; `php -S` / `artisan serve` satu request sekaligus di Windows; private key updater hilang berarti pengguna tidak bisa auto-update; RAM Kova di macOS tampil lebih kecil |
| Berikutnya | v3.41 (Kova Editor Source Control), v3.42 (extensions), v3.43 (Save as template, Buka di HP, Sleep idle). Lihat ROADMAP |

Nama: aplikasi bernama Kova sejak v3.0.0. Repo, bundle id `com.devhardiyanto.servel`, folder data, dan perintah `servel` tetap demi kompatibilitas sampai v4.0.

## 2. Fitur per area

| Area | Fitur | Rilis utama |
|---|---|---|
| Onboarding | Cek engine (WSL containers atau Docker), pasang mise satu klik lewat winget, project pertama | v2.x, v3.4, v3.8.2 |
| Projects | Daftar project dengan kelompok dan logo framework, deteksi framework dan port, Add project, New project dari template (Laravel dengan starter kit, Vue, Nuxt, Go, Python), Open dengan menyalakan project dan service dulu (Start on open), menu Open… (folder, `.code-workspace`, Recent) | v1.9, v3.4, v3.15, AT, AU, N-A1, N-A3 |
| Detail project | Tab Overview, Environment (Default dan environment bernama, edit sebagai baris atau `.env`, Add missing keys), Logs, Database, Dumps, Mail, Routes, Queue, Profile; proses tambahan per project; restart otomatis dengan batas | v3.9, v3.27, AR, AS, AV, N-A4, BA |
| Dev server | `php artisan serve`, `php artisan dev`, `composer run dev`, Vite, Nuxt, Go, Python; worker dan OPcache untuk PHP; health check saat lockfile berubah; port bentrok dengan nama proses dan PID | v2.2, v3.30, N-A2, N-A5, v3.18 |
| Container project | Mode Dockerfile/compose per project, baris Image di Overview | v3.20, audit 008 |
| Project di WSL | Project di dalam distro WSL, Runtimes di distro, Terminal here | v3.17, v3.21 |
| Services | MySQL, PostgreSQL, Redis, RabbitMQ, Mailpit, MongoDB dan lainnya di container; profil service per project; ganti port; custom service; menu ⋯ | v1.8, v3.5, v3.19, v3.23 |
| Runtimes | Versi PHP, Node, Go, Python lewat mise; ekstensi PHP dan unduhan PECL di Windows; Add tool | v1.7, v2.3, v2.6, v3.21 |
| Logs | Log project dan service dengan filter, Laravel log (level, entri digabung, frame vendor diringkas, link `kova://open`), path membuka baris kode | v2.4, v3.27, N-C1, N-C2 |
| Laravel tools | Artisan di palet dengan form dari signature, Route explorer, Queue dan Schedule | BA |
| Dumps dan Inspector | Tangkap `dump()`/`dd()` lewat `auto_prepend_file` milik Kova; Inspector per request (query, N+1, views, timeline, Replay), Profile request dengan flame graph | AQ, AR, AS, AZ |
| Mail dan Debug | Inbox per project dari satu Mailpit; Xdebug satu klik per project | AV, AW |
| Tray | Popup tray dengan banyak project, Start/Open dari tray, RAM | v3.6, v3.7, v3.14 |
| Shell | Nav rail, status bar dengan RAM, palet perintah (Ctrl K), toast, update dari dalam aplikasi, Settings (engine, service, runtime, sistem, Defender, Doctor, Kova Editor) | v2.1, v3.30 |
| CLI dan sistem | Perintah `kova` (start/stop/restart project), satu instance, deep link `kova://`, auto start, notifikasi crash, pengecualian Windows Defender, Doctor | v2.5, v3.2.1, v3.27, v3.30 |

## 3. Peta kode frontend (`src/`)

| Lapisan | File |
|---|---|
| Shell | `App.vue`, `main.ts`, `components/shell/` (`NavRail`, `StatusBar`, `UpdatePopover`, `AutoStartNotice`, `KovaMark`), `components/CommandPalette.vue`, `components/ui/ToastHost.vue` |
| Layar | `views/ProjectsView.vue` dan `components/ProjectsPanel.vue`, `views/Dashboard.vue` (Services), `views/LogsViewer.vue`, `views/Settings.vue` dengan `components/settings/`, `views/Onboarding.vue`, `views/TrayPopup.vue` |
| Detail project | `ProjectDetail.vue` (penghubung) dengan `useProjectOverview`, `useProjectEnvironment`, `useProjectTabs`; panel `ProjectEnvironment`, `ProjectDatabasePanel`, `DumpsPanel`, `InspectorPanel`, `MailPanel`, `RoutesPanel`, `QueuePanel`, `ProfilePanel`, `ProcessesPanel`, `LaravelLogPanel`, `DebugSection`, `DoctorSection`, `SpeedSection` |
| Aksi project | `useProjectActions` (start/stop/restart/open), `useProjectRuntime` (status proses), `useOpenOutcome` dan `openClaim` (hasil Open, satu Open per project), `useAutoRestart`, `useRestartLimits`, `useScaffoldJob` dan `useNewProjectChecks` (New project), `useProjectContainers`, `useProjectReorder` |
| Services dan runtime | `useServices`, `useServiceMenu`, `useServiceSettings`, `serviceStatus`, `useRuntimeInstall`, `useRuntimeLocation`, `useDistroTools`, `useToolInstallActions`, `usePhpExtensions` |
| Engine dan setup | `useEngineStatus`, `useEngineRecovery`, `useEngineSettings`, `useSetupEngine`, `useSetupMise`, `usePrereq` |
| Config | `useConfig` dan `configWriter` (antrean tulis config, satu penulis), `useUnsavedGuard` |
| Logs | `useLogs`, `useLogFilters`, `useLogFocus`, `useLogCopy`, `utils/logBuffer`, `logParts`, `logColors`, `laravelLogText` |
| Lain-lain | `useUpdateCheck`, `useAutoStart`, `useTrayProjects`, `useStatusAnnouncer` (ARIA live), `useToast`, `useArtisan`, `useDumps`, `useProfileRecorder`, `useInspectorPreferences`, `useEditorEntry` (tombol Open in Kova Editor) |
| Logika murni dengan tes | `utils/` (`envMerge`, `openOutcome`, `restartLimit`, `ram`, `tabFit`, `updateProgress`, `webviewGuards`, `artisan`, `inspector`, `profile`, `laravelTools`, `features`), `composables/*.test.ts` |
| Tipe | `types/config.ts`, `mise.ts`, `service.ts`, `prereq.ts`, `version.ts`, `navigation.ts` |
| Komponen UI | `components/ui/` (`UiButton`, `UiInput`, `UiModal`, `UiDrawer`, `UiMenu`, `UiSegmented`, `UiTabs`, `UiTable`, `UiToggle`, `UiChip`, `UiBanner`, `UiStatusNotice`, `EmptyState`, `SkeletonBox`, `StatusDot`, `PanelSplitter`, logo framework dan service) |
| Gaya | `assets/styles/tokens.css` (token warna, ukuran teks, radius, spasi, motion), `base.css`, CSS per layar besar (`ProjectDetail.css`, `ProjectsPanel.css`, `Dashboard.css`, dst.) |

## 4. Peta kode backend (`src-tauri/src/`)

| Domain | Modul |
|---|---|
| Pintu masuk | `main.rs`, `lib.rs`, `startup.rs`, `ipc.rs` (semua perintah Tauri), `shutdown.rs` |
| Config dan perintah umum | `commands/` (`config`, `services`, `service_actions`, `compose`, `php`, `node`, `prereq`, `stats`, `util` dengan `lock_or_recover`) |
| Project dan dev server | `sites/` (`detect`, `process`, `workers`, `container`, `open`, `open_services`), `heal.rs` (self-healing), `speed.rs`, `port_owner.rs` |
| Engine container | `runtime/` (`wslc`, `docker`, `readiness`, `restore`, `follow`), `wsl.rs` |
| Runtime versi | `mise.rs` dan `mise/` (`overview`, `process`, `selection`, `winget`, `wsl`, `context`), `php_ext.rs` dan `php_ext/`, `pecl.rs` |
| New project | `scaffold.rs`, `scaffold/` (`templates`, `services`) |
| Laravel | `artisan.rs`, `laravel_tools/` (`routes`, `queue`), `laravel_log.rs`, `dumps/` (prepend, receiver, Inspector, replay), `profile/`, `mail.rs`, `debug.rs` |
| Sistem | `tray.rs`, `tray_popup.rs`, `tray/projects.rs`, `updater.rs` (+ `updater/reopen.rs`), `autostart.rs`, `notify.rs`, `deeplink.rs`, `control.rs` dan `control/` (satu instance, protokol CLI), `cli_install.rs`, `defender.rs`, `doctor.rs` dan `doctor/`, `open_in.rs` |
| Jendela lain | `editor/` (Kova Editor), `db/` (Kova Database) |

## 5. Data dan file milik Kova

- Config pengguna: `config.json` di folder data aplikasi (Windows `%APPDATA%\com.devhardiyanto.servel\`). Ditulis lewat satu antrean (`configWriter`, v3.39.8) supaya tidak ada tulis yang saling menimpa.
- Environment project: Default dan environment bernama disimpan Kova, menang atas `.env` project untuk nama yang sama; file project tidak diubah.
- File PHP milik Kova (prepend Dumps, provider Inspector, `php.ini` tambahan untuk Xdebug dan profiler) disuntikkan lewat env proses, bukan dengan mengubah project.
- CLI: `assets/cli/bin/` (`kova`, `kova.cmd`, `servel`, `servel.cmd`) dan `assets/cli/kova.sh`; perintah `servel` tetap ada sampai v4.0.

## 6. Pola kerja khusus jendela utama

1. Pakai komponen `src/components/ui/`; jangan memakai kelas `kd-*` milik Kova Database.
2. Hasil operasi selalu dipisah per jenis kegagalan (save, start, restart, connect), dan Retry tidak menulis ulang config (pola K-UX01 sampai K-UX12, artboard di `docs/design/artboards/K-UX*.html`).
3. Desain: artboard `S-*`, `FA*` sampai `FL-*`, `N-*`, `K-UX*` dan storyboard `SB-K*` di [docs/design/](design/README.md). Artboard yang memakai prototipe `App` hanya lengkap di canvas.
4. Test case manual: kelompok `TC-UX*`, `TC-A*` dst. di [test-cases.md](testing/test-cases.md).
