# Checklist artboard Kova (jendela utama)

Dibandingkan ulang 26 Desember 2026 terhadap v3.40.2: 207 pasangan gambar artboard dan aplikasi (Playwright, backend tiruan, 1200x760). Audit pertama dilakukan 25 Desember 2026 terhadap v3.39.21, dan hasilnya waktu itu 8 dari 126 sesuai.

Status: ✅ isi dan susunan sama · 🔵 berbeda karena keputusan · 🟡 masih ada selisih · ⬜ belum bisa dicek.

"Sesuai" bukan berarti sama per piksel. Semua layar punya bagian yang lebih baru dari desain: tab tambahan di panel project, New group, New project, Open…, dan tombol Commands. Canvas sudah diperbarui mengikutinya pada 26 Desember 2026, sehingga 10 layar yang tadinya "berbeda karena keputusan" kini sesuai. Papan `C-*` diperiksa lewat token dan kode, bukan digambar ulang.

Kolom **Dicek**: versi aplikasi saat layar terakhir dibandingkan dengan artboard-nya. Alur di aplikasi sungguhan dicatat terpisah di [test-cases.md](../testing/test-cases.md), lewat kolom Windows dan Linux.

## Ringkasan

| Kelompok | Artboard | ✅ | 🔵 | 🟡 | ⬜ |
|---|---|---|---|---|---|
| Alur A: instal pertama | 9 | 9 | 0 | 0 | 0 |
| Alur B: project | 13 | 10 | 1 | 1 | 1 |
| Alur C: gagal start | 7 | 7 | 0 | 0 | 0 |
| Alur D: services | 5 | 5 | 0 | 0 | 0 |
| Alur E: runtimes | 8 | 0 | 0 | 8 | 0 |
| Alur F: update | 5 | 5 | 0 | 0 | 0 |
| Alur G: logs | 5 | 5 | 0 | 0 | 0 |
| Alur H: environment | 8 | 8 | 0 | 0 | 0 |
| Alur I: port | 1 | 0 | 0 | 1 | 0 |
| Alur J: custom service | 1 | 0 | 0 | 1 | 0 |
| Alur K: container | 1 | 0 | 0 | 1 | 0 |
| Alur L: WSL dan tool | 1 | 0 | 0 | 1 | 0 |
| Layar dan keadaan | 7 | 2 | 0 | 5 | 0 |
| Komponen UI | 6 | 3 | 0 | 3 | 0 |
| Fitur: dev server dan project baru | 6 | 0 | 0 | 6 | 0 |
| Fitur: Inspector | 5 | 4 | 0 | 1 | 0 |
| Fitur: Laravel log | 4 | 1 | 0 | 2 | 1 |
| Fitur: Artisan, Routes, Queue | 5 | 3 | 0 | 2 | 0 |
| Fitur: Profile | 3 | 1 | 0 | 2 | 0 |
| Fitur: tab Database | 10 | 2 | 0 | 8 | 0 |
| UX recovery | 16 | 15 | 0 | 1 | 0 |
| **Total** | **126** | **80** | **1** | **43** | **2** |

## Selisih yang berulang (temuan audit v3.39.21, sudah dikerjakan di v3.40.0 sampai v3.40.2)

| ID | Bagian | Selisih utama | Kode |
|---|---|---|---|
| SHARED-nav-rail | Navigasi kiri | Angka di menu Projects berarti hal lain; Kaki navigasi berbeda isi; Latar navigasi dan status bar lebih gelap dari isi layar | `src/components/shell/NavRail.vue:66` |
| SHARED-tokens | Warna dan font | Font teks kode berbeda (sedang); Panel dan kartu lebih abu-abu | `src/assets/styles/tokens.css:36` |
| SHARED-buttons | Gaya tombol | Tombol utama di panel dan kartu tampil sebagai garis, bukan blok warna (sedang); Tombol hapus/berhenti di dialog hanya bergaris merah (sedang); Tombol Start hijau, bukan biru; dan 1 lagi | `src/components/ui/UiButton.vue:83` |
| SHARED-toggle | Saklar | Saklar menyala terlihat redup | `src/components/ui/UiToggle.vue:48` |
| SHARED-banner | Kartu pesan (banner) | Ikon kartu info memakai panah unduh (sedang, bug); Tombol keluar dari kartu di panel sempit (sedang, bug) | `src/components/ui/UiBanner.vue:12` |
| SHARED-projects-header | Header layar Projects | Tombol Add project tinggal ikon folder saat panel detail terbuka (penting); Ikon Add project dan New project tertukar arti (sedang); Pencarian pindah ke baris kedua (sedang); dan 2 lagi | `src/views/ProjectsView.vue:172` |
| SHARED-project-card | Kartu project | Port hilang dari kartu saat panel detail terbuka (sedang); Nama environment aktif ikut hilang dari kartu; Status rata kanan; dan 2 lagi | `src/components/ProjectsPanel.css:106` |
| SHARED-detail-panel | Panel detail project | Recent output terdorong jauh ke bawah (penting); Overview memuat banyak bagian baru (sedang); Kepala panel ikut hilang saat di-scroll (sedang); dan 4 lagi | `src/components/ProjectDetail.vue:331` |
| SHARED-log-lines | Baris log (Recent output, tab Logs, layar Logs, Services) | Baris error tanpa latar merah (sedang); Nama sumber memakai kotak abu-abu (sedang); Isi log tidak sejajar dalam satu kolom (sedang); dan 2 lagi | `src/views/LogsViewer.css:131` |
| SHARED-dialog | Dialog dan form | Baris penjelas terpisah dari judul; "3001 is free" tidak hijau | `src/components/ui/UiModal.vue:67` |
| SHARED-menu | Menu titik tiga | Isi menu tanpa ikon | `src/components/ui/UiMenu.vue:142` |
| SHARED-drawer | Drawer Project settings | Tombol Cancel dan Save di kiri; Isi lebih panjang | `src/components/ui/UiDrawer.vue:65` |
| SHARED-services-list | Daftar Services | Kotak Logs memakan sepertiga layar (penting); Bentuk daftar berbeda: tabel dengan saklar, bukan kartu dengan tombol Start/Stop (sedang); Semua service tampil di setiap profil (sedang); dan 5 lagi | `src/views/Dashboard.vue:343` |
| SHARED-service-panel | Panel detail service | Panel lebih sempit (sedang); Panel lebih gelap dari daftar; Urutan dan letak tombol salin berbeda; dan 1 lagi | `src/views/Dashboard.vue:32` |
| SHARED-runtimes-layout | Tata letak Runtimes | Daftar versi berupa tabel, bukan kartu (sedang); Memilih versi untuk panel extension lewat dropdown (sedang); Chip project tidak ada; dan 5 lagi | `src/components/RuntimeTools.vue:271` |
| SHARED-logs-view | Layar Logs | Chip project tanpa titik status (sedang); Chip project di bawah kotak filter; Teks chip dan footer memakai font kode; dan 4 lagi | `src/views/LogsViewer.vue:162` |
| SHARED-onboarding-card | Kartu onboarding | Kartu sedikit lebih sempit dan jarak dalam lebih kecil; Langkah selesai memakai tanda centang | `src/views/Onboarding.css:29` |
| SHARED-small-window | Jendela sempit | Daftar Services tinggal 1-2 baris (penting, bug); Tombol Add project terpotong di layar kosong (sedang, bug); Header Projects pecah tiga baris (kecil, bug); dan 2 lagi | `src/views/Dashboard.vue:343` |
| SHARED-FONT-MONO (2) | Huruf data (path, port, log, kode) | Huruf data memakai Space Mono, bukan JetBrains Mono (sedang) | `src/assets/styles/tokens.css:36` |
| SHARED-BUTTON (2) | Gaya tombol | Tombol utama di panel detail dan banner memakai varian accent transparan, bukan biru penuh (sedang); Tombol Start berwarna hijau transparan (sedang); Tombol sekunder (quiet) punya garis tepi (sedang); dan 1 lagi | `src/components/ui/UiButton.vue:84` |
| SHARED-RAIL (2) | Navigasi kiri | Angka di Projects adalah jumlah project yang berjalan, desain menulis jumlah semua project; Kaki navigasi berisi tombol Commands Ctrl K, bukan versi dan engine; Lebar dan latar navigasi; dan 1 lagi | `src/components/shell/NavRail.vue:66` |
| SHARED-STATUSBAR (2) | Status bar | Isi dan ukuran bar bawah | `src/components/shell/StatusBar.vue:101` |
| SHARED-HEADER (2) | Header layar Projects | Tombol header menjadi ikon saja di lebar standar 1200px dengan panel detail terbuka (sedang); Ada Search, New group dan Open… di header | `src/views/ProjectsView.vue:273` |
| SHARED-CARD (2) | Kartu project di daftar | Port tidak tampil di daftar selama panel detail terbuka (sedang); Panel lebar memakai kartu biasa, bukan daftar ringkas (sedang); Tinggi kartu; dan 1 lagi | `src/components/ProjectsPanel.css:108` |
| SHARED-DETAIL (2) | Panel detail project | Lebar panel dibatasi 640px atau 60% jendela (penting); Overview memuat banyak bagian yang tidak ada di desain (sedang); Urutan dan jumlah tab (sedang); dan 1 lagi | `src/composables/usePanelWidth.ts:42` |
| SHARED-LOGTAIL (2) | Baris log | Kata dipotong di tengah saat baris log membungkus (sedang, bug); Baris error dan peringatan tanpa latar (sedang); Sumber log tampil sebagai kotak berwarna per service (sedang) | `src/components/LogTail.vue:102` |
| SHARED-SMALL (2) | Jendela 820x640 (dan 900x640, ukuran minimum aplikasi) | Tabel job, rincian route, judul request (penting, bug); Nama service terpotong menjadi "My…" dan "Pos…" (sedang, bug); Panel Database tergeser ke samping dan tombol Next terpotong (sedang, bug); dan 2 lagi | `src/components/QueuePanel.vue:291` |

## Alur A: instal pertama

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FA1 | First launch: checking engine | ✅ sesuai |  | v3.40.2 |
| FA2 | Engine ready | ✅ sesuai |  | v3.40.2 |
| FA3 | Runtimes: mise not installed | ✅ sesuai |  | v3.40.2 |
| FA4 | Installing mise | ✅ sesuai |  | v3.40.2 |
| FA5 | mise installed | ✅ sesuai |  | v3.40.2 |
| FA6 | First project | ✅ sesuai |  | v3.40.2 |
| FA7 | Detection result | ✅ sesuai |  | v3.40.2 |
| FA8 | Projects: starting | ✅ sesuai |  | v3.40.2 |
| FA9 | Projects: running | ✅ sesuai |  | v3.40.2 |

## Alur B: project

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FB1 | Projects | ✅ sesuai |  | v3.40.2 |
| FB2 | Choose folder | 🔵 disengaja | Dialog folder milik sistem operasi. | v3.40.2 |
| FB3 | Detecting | ✅ sesuai |  | v3.40.2 |
| FB4 | Detection result | ✅ sesuai |  | v3.40.2 |
| FB5 | Starting | ✅ sesuai |  | v3.40.2 |
| FB6 | Running | ✅ sesuai |  | v3.40.2 |
| FB7 | Opened in browser | ⬜ belum dicek | Browser dibuka di luar Kova. | v3.40.2 |
| FB8 | Framework detected | ✅ sesuai |  | v3.40.2 |
| FB9 | Project groups | ✅ sesuai |  | v3.40.2 |
| FB10 | New group | ✅ sesuai |  | v3.40.2 |
| FB11 | Reorder by drag | ✅ sesuai |  | v3.40.2 |
| FB12 | Click again to hide details | ✅ sesuai |  | v3.40.2 |
| FB13 | Folder already in Kova | 🟡 sisa kecil | Memakai dialog sendiri, bukan kartu di dalam Add project. | v3.40.2 |

## Alur C: gagal start

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FC1 | Project failed | ✅ sesuai |  | v3.40.2 |
| FC2 | See the error | ✅ sesuai |  | v3.40.2 |
| FC3 | View log | ✅ sesuai |  | v3.40.2 |
| FC4 | Fix environment | ✅ sesuai |  | v3.40.2 |
| FC5 | Restarting | ✅ sesuai |  | v3.40.2 |
| FC6 | Running again | ✅ sesuai |  | v3.40.2 |
| FC7 | Ended without listening | ✅ sesuai |  | v3.40.2 |

## Alur D: services

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FD1 | Services: all | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |
| FD2 | Profile Acme | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |
| FD3 | Services starting | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |
| FD4 | Connect panel | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |
| FD5 | Copied | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |

## Alur E: runtimes

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FE1 | Runtimes: PHP | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE2 | Installing | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE3 | Installed | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE4 | Version menu | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE5 | Use in project | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE6 | Enable intl | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE7 | Checking xdebug | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |
| FE8 | Rolled back | 🟡 sisa kecil | Daftar versi berupa tabel, dan panel extension berupa kartu. | v3.40.2 |

## Alur F: update

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FF1 | Update available | ✅ sesuai |  | v3.40.2 |
| FF2 | Downloading | ✅ sesuai |  | v3.40.2 |
| FF3 | Ready to restart | ✅ sesuai |  | v3.40.2 |
| FF4 | Updated | ✅ sesuai |  | v3.40.2 |
| FF5 | Update failed | ✅ sesuai |  | v3.40.2 |

## Alur G: logs

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FG1 | Logs: all sources | ✅ sesuai |  | v3.40.2 |
| FG2 | One source | ✅ sesuai |  | v3.40.2 |
| FG3 | Errors & warnings | ✅ sesuai |  | v3.40.2 |
| FG4 | Text filter & copy | ✅ sesuai |  | v3.40.2 |
| FG5 | Clear one source | ✅ sesuai |  | v3.40.2 |

## Alur H: environment

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FH1 | Environments | ✅ sesuai |  | v3.40.2 |
| FH2 | New environment | ✅ sesuai |  | v3.40.2 |
| FH3 | Override per tenant | ✅ sesuai |  | v3.40.2 |
| FH4 | Paste bulk / Edit as .env | ✅ sesuai |  | v3.40.2 |
| FH5 | Switch while running | ✅ sesuai |  | v3.40.2 |
| FH6 | Running with tenant-b | ✅ sesuai |  | v3.40.2 |
| FH7 | Unsaved changes | ✅ sesuai |  | v3.40.2 |
| FH8 | Help behind ? | ✅ sesuai |  | v3.40.2 |

## Alur I: port

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FI-Port | Port (11 layar I1-I11) | 🟡 sisa kecil | Waktu mulai program, pratinjau nilai koneksi, dan keterangan di bawah Terminal here. | v3.40.2 |

## Alur J: custom service

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FJ-Services | Custom service dan menu ⋯ (8 layar J1-J8) | 🟡 sisa kecil | Ukuran volume. Form Add service masih perlu digulir. | v3.40.2 |

## Alur K: container

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FK-Container | Project container mode (7 layar K1-K7) | 🟡 sisa kecil | Rebuild, saklar rebuild, tombol di tab Logs, dan kartu Use Kova's. | v3.40.2 |

## Alur L: WSL dan tool

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| FL-Wsl | Runtimes di WSL (8 layar L1-L8) | 🟡 sisa kecil | Panel kartu, Version manager di bawah, dan pilihan Both. | v3.40.2 |

## Layar dan keadaan

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| S-Projects | Projects, 6 keadaan | 🟡 sisa kecil | Kartu config rusak sempit; kerangka memuat tanpa panel. | v3.40.2 |
| S-Services | Services, 6 keadaan | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tabel dengan saklar. | v3.40.2 |
| S-Runtimes | Runtimes, 6 keadaan | 🟡 sisa kecil | Keadaan kosong tidak memuat isian versi; tab hilang saat mise belum ada. | v3.40.2 |
| S-Logs | Logs, 4 keadaan | ✅ sesuai | Artboard digambar ulang 26 Des 2026: keadaan memuat diganti satu project. | v3.40.2 |
| S-Settings | Settings, 4 keadaan | 🟡 sisa kecil | Lebih banyak bagian daripada desain; tidak ada kerangka memuat. | v3.40.2 |
| S-Onboarding | Onboarding, 6 keadaan | 🟡 sisa kecil | Keluaran winget saat gagal. | v3.40.2 |
| S-Overlays | Modal, menu, drawer, palet (8 keadaan) | 🟡 sisa kecil | Nama program pemilik port di Add project. | v3.40.2 |

## Komponen UI

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| C-Tokens | Tokens | ✅ sesuai |  | v3.40.2 |
| C-Controls | Controls | ✅ sesuai |  | v3.40.2 |
| C-Patterns | Patterns | ✅ sesuai |  | v3.40.2 |
| C-A11y | Tray, title bar & accessibility | 🟡 sisa kecil | Cincin fokus navigasi di dalam tombol. | v3.40.2 |
| C-TrayPlan | Tray popup v3.15 | 🟡 sisa kecil | Judul grup dan kolom pencarian di tray. | v3.40.2 |
| C-KovaNew | Komponen fitur Kova | 🟡 sisa kecil | Explain sebagai alur, dan ukuran langkah bernomor. | v3.40.2 |

## Fitur: dev server dan project baru

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-A1 | New project: Laravel dengan starter kit | 🟡 sisa kecil | Isian masih satu kolom dan perlu digulir. | v3.40.2 |
| N-A2 | Project dibuat, perintah dev: php artisan dev | 🟡 sisa kecil | Hasil tampil di dialog, bukan di panel project. | v3.40.2 |
| N-A3 | Start on open | 🟡 sisa kecil | Saklar Start on open per project. | v3.40.2 |
| N-A4 | Self-healing: restart otomatis | 🟡 sisa kecil | Restart after a crash berada di tab Data. | v3.40.2 |
| N-A5 | Port bentrok dan Health check | 🟡 sisa kecil | Health check berada di bawah data project. | v3.40.2 |
| N-A6 | State: memuat, gagal, batas restart, offline | 🟡 sisa kecil | Kalimat tentang hitungan yang direset. | v3.40.2 |

## Fitur: Inspector

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-B1 | Inspector: query lambat, duplikat, N+1 | ✅ sesuai |  | v3.40.2 |
| N-B2 | Only slow + tab Views | 🟡 sisa kecil | Waktu render per view tidak diukur. | v3.40.2 |
| N-B3 | Request timeline, Replay, Copy as curl | ✅ sesuai |  | v3.40.2 |
| N-B4 | Replay POST: konfirmasi dulu | ✅ sesuai |  | v3.40.2 |
| N-B5 | State Inspector | ✅ sesuai |  | v3.40.2 |

## Fitur: Laravel log

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-C1 | Logs: sumber Laravel log | 🟡 sisa kecil | URL request dan jumlah error di chip. | v3.40.2 |
| N-C2 | Error page Laravel: link file membuka Kova | ⬜ belum dicek | Halaman error Laravel di browser. | v3.40.2 |
| N-C3 | Kova Editor terbuka di baris error | 🟡 sisa kecil | Berada di Kova Editor (v3.40.3). | v3.40.2 |
| N-C4 | State: log belum ada, besar, link ditolak | ✅ sesuai |  | v3.40.2 |

## Fitur: Artisan, Routes, Queue

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-D1 | Artisan di command palette | ✅ sesuai |  | v3.40.2 |
| N-D2 | Form Artisan dari signature | ✅ sesuai |  | v3.40.2 |
| N-D3 | Route explorer | ✅ sesuai | Artboard digambar ulang 26 Des 2026 mengikuti K-UX14. | v3.40.2 |
| N-D4 | Queue & Schedule | 🟡 sisa kecil | Pending, Last run, dan scheduler. | v3.40.2 |
| N-D5 | State: artisan, boot gagal, antrean kosong, sync | 🟡 sisa kecil | Tombol sync hanya membuka Environment. | v3.40.2 |

## Fitur: Profile

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-E1 | Profile request: rekam satu request | 🟡 sisa kecil | Daftar extension PHP. | v3.40.2 |
| N-E2 | Hasil profile: fungsi teratas | ✅ sesuai |  | v3.40.2 |
| N-E3 | State Profile | 🟡 sisa kecil | Kemajuan pemasangan dan pilihan versi PHP lain. | v3.40.2 |

## Fitur: tab Database

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| N-F1 | Database: koneksi tertaut dan data tabel | 🟡 sisa kecil | Panel tidak selebar layar; filter belum berupa chip. | v3.40.5 |
| N-F2 | Edit langsung, review SQL | 🟡 sisa kecil | Kata di dialog dan Undo last apply. | v3.40.2 |
| N-F3 | Query: tab per project, autocomplete | 🟡 sisa kecil | Tab query bernama dan menu Export. | v3.40.2 |
| N-F4 | EXPLAIN dari query Inspector | 🟡 sisa kecil | Alur kiri ke kanan, asal request, dan baris index. | v3.40.2 |
| N-F5 | Structure: perubahan skema jadi migration | 🟡 sisa kecil | Pratinjau migration di samping form. | v3.40.2 |
| N-F6 | Redis: key, tipe, TTL | 🟡 sisa kecil | Ukuran dan TTL di daftar, saran cache:clear. | v3.40.2 |
| N-F7 | MongoDB: dokumen dengan filter JSON | 🟡 sisa kecil | Daftar koleksi di kiri dan kartu dokumen ringkas. | v3.40.2 |
| N-F8 | Keadaan Database | 🟡 sisa kecil | Dialog query tulis dan sel yang gagal. | v3.40.2 |
| N-F9 | Pindah koneksi dan menu ⋯ | ✅ sesuai | Daftar semua koneksi kembali di v3.40.5. Di v3.40.2 sempat menjadi dropdown dan keliru ditandai sesuai. | v3.40.5 |
| N-F10 | Database remote: baca saja sampai diizinkan | ✅ sesuai |  | v3.40.2 |

## UX recovery

| Artboard | Isi | Status | Sisa selisih | Dicek |
|---|---|---|---|---|
| K-UX01 | Save & start | ✅ sesuai |  | v3.40.2 |
| K-UX02 | Onboarding · Retry | ✅ sesuai |  | v3.40.2 |
| K-UX03 | Open localhost | ✅ sesuai |  | v3.40.2 |
| K-UX04 | Service · Change port | ✅ sesuai |  | v3.40.2 |
| K-UX05 | Project group · Search | ✅ sesuai | Artboard digambar ulang 26 Des 2026: Stop all di menu titik tiga. | v3.40.2 |
| K-UX06 | Onboarding · Copy | ✅ sesuai |  | v3.40.2 |
| K-UX07 | View log · Service | ✅ sesuai |  | v3.40.2 |
| K-UX08 | Open project · Recovery | ✅ sesuai |  | v3.40.2 |
| K-UX09 | Auto-restart · Limit | ✅ sesuai |  | v3.40.2 |
| K-UX10 | New project · Background | 🟡 sisa kecil | Retry setelah gagal. | v3.40.2 |
| K-UX11 | Tray & Projects | ✅ sesuai |  | v3.40.2 |
| K-UX12 | Laravel · Large logs | ✅ sesuai |  | v3.40.2 |
| K-UX13 | Projects · Narrow detail panel | ✅ sesuai | Artboard digambar ulang 26 Des 2026: tombol di baris sendiri. | v3.40.2 |
| K-UX14 | Projects · Routes list | ✅ sesuai |  | v3.40.2 |
| K-UX15 | Kova Database · Redis databases | ✅ sesuai |  | v3.40.2 |
| K-UX16 | Kova Database · Column filter | ✅ sesuai |  | v3.40.2 |

## Komponen yang diukur (v3.39.21)

175 pengukuran, 80 sama dan 95 berbeda. Yang berbeda dan bukan detail kecil:

| Komponen | Desain | Aplikasi |
|---|---|---|
| Token font data | JetBrains Mono | Space Mono |
| Token warna sumber log | project / service / app (3 warna) | 13 warna per service + abu untuk project |
| Button primary md: beda radius, warna teks, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) |
| Button primary disabled: beda radius, warna teks, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) · opacity 0.5 |
| Button primary loading: beda radius, warna teks, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) · opacity 0.5 |
| Button primary sm: beda padding samping, warna teks, warna garis | tinggi 26 · padding 0/9 · radius 6 · 12px/500 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) | tinggi 26 · padding 0/10 · radius 6 · 12px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) |
| Button quiet md: beda radius, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(0, 0, 0, 0) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.12) |
| Button quiet disabled: beda radius, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(0, 0, 0, 0) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.12) · opacity 0.5 |
| Button quiet loading: beda radius, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(0, 0, 0, 0) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.12) · opacity 0.5 |
| Button quiet sm: beda padding samping, warna garis | tinggi 26 · padding 0/9 · radius 6 · 12px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(0, 0, 0, 0) | tinggi 26 · padding 0/10 · radius 6 · 12px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.12) |
| Button danger md: beda radius, latar, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(0, 0, 0, 0) · garis rgba(241, 154, 154, 0.45) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.12) · garis rgba(241, 154, 154, 0.42) |
| Button danger disabled: beda radius, latar, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(0, 0, 0, 0) · garis rgba(241, 154, 154, 0.45) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.12) · garis rgba(241, 154, 154, 0.42) · opacity 0.5 |
| Button danger loading: beda radius, warna teks, latar, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(42, 15, 15) · latar rgb(241, 154, 154) · garis rgba(0, 0, 0, 0) · opacity 0.45 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.12) · garis rgba(241, 154, 154, 0.42) · opacity 0.5 |
| Button danger sm: beda padding samping, latar, warna garis | tinggi 26 · padding 0/9 · radius 6 · 12px/500 · teks rgb(241, 154, 154) · latar rgba(0, 0, 0, 0) · garis rgba(241, 154, 154, 0.45) | tinggi 26 · padding 0/10 · radius 6 · 12px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.12) · garis rgba(241, 154, 154, 0.42) |
| Button accent md: varian ini tidak ada di papan komponen | - | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(124, 199, 232) · latar rgba(124, 199, 232, 0.12) · garis rgba(124, 199, 232, 0.42) |
| Button success md: varian ini tidak ada di papan komponen | - | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(127, 214, 164) · latar rgba(127, 214, 164, 0.12) · garis rgba(127, 214, 164, 0.42) |
| Toggle off: beda radius, latar, warna garis | tinggi 20 · padding 0/0 · radius 10 · 13.3333px/400 · teks rgb(0, 0, 0) · latar rgb(48, 53, 63) · garis rgba(255, 255, 255, 0.14) | tinggi 20 · padding 0/0 · radius 12 · 13.3333px/400 · teks rgb(255, 255, 255) · latar rgb(42, 45, 52) · garis rgba(255, 255, 255, 0.07) |
| Toggle on: beda radius, latar, warna garis | tinggi 20 · padding 0/0 · radius 10 · 13.3333px/400 · teks rgb(0, 0, 0) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) | tinggi 20 · padding 0/0 · radius 12 · 13.3333px/400 · teks rgb(255, 255, 255) · latar rgba(124, 199, 232, 0.35) · garis rgba(124, 199, 232, 0.6) |
| Toggle disabled: beda radius, latar, opacity, warna garis | tinggi 20 · padding 0/0 · radius 10 · 13.3333px/400 · teks rgba(16, 16, 16, 0.3) · latar rgb(48, 53, 63) · garis rgba(255, 255, 255, 0.14) · opacity 0.45 | tinggi 20 · padding 0/0 · radius 12 · 13.3333px/400 · teks rgba(255, 255, 255, 0.3) · latar rgb(42, 45, 52) · garis rgba(255, 255, 255, 0.07) · opacity 0.6 |
| Button primary hover: beda radius, warna teks, latar, opacity, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(14, 26, 33) · latar rgb(138, 208, 240) · garis rgba(0, 0, 0, 0) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) · opacity 0.88 |
| Button quiet hover: beda radius, latar, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(233, 234, 238) · latar rgb(38, 42, 50) · garis rgba(0, 0, 0, 0) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(233, 234, 238) · latar rgba(233, 234, 238, 0.05) · garis rgba(255, 255, 255, 0.12) |
| Button danger hover: beda radius, latar, warna garis | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.1) · garis rgba(241, 154, 154, 0.45) | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.22) · garis rgba(241, 154, 154, 0.65) |
| Button primary focus: beda radius, warna teks, warna garis, jarak cincin fokus | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) · cincin 2px offset 2 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(22, 23, 27) · latar rgb(124, 199, 232) · garis rgb(124, 199, 232) · cincin 2px offset 1 |
| Button quiet focus: beda radius, warna garis, jarak cincin fokus | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(0, 0, 0, 0) · cincin 2px offset 2 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.12) · cincin 2px offset 1 |
| Button danger focus: beda radius, warna teks, latar, warna garis, jarak cincin fokus | tinggi 32 · padding 0/12 · radius 6 · 13px/500 · teks rgb(42, 15, 15) · latar rgb(241, 154, 154) · garis rgba(0, 0, 0, 0) · cincin 2px offset 2 | tinggi 32 · padding 0/12 · radius 8 · 13px/500 · teks rgb(241, 154, 154) · latar rgba(241, 154, 154, 0.12) · garis rgba(241, 154, 154, 0.42) · cincin 2px offset 1 |
| Toggle focus: beda radius, latar, warna garis, jarak cincin fokus | tinggi 20 · padding 0/0 · radius 10 · 13.3333px/400 · teks rgb(0, 0, 0) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) · cincin 2px offset 2 | tinggi 20 · padding 0/0 · radius 12 · 13.3333px/400 · teks rgb(255, 255, 255) · latar rgba(124, 199, 232, 0.35) · garis rgba(124, 199, 232, 0.6) · cincin 2px offset 1 |
| Status bar: beda tinggi, padding samping, warna teks, latar | tinggi 28 · padding 0/12 · radius 0 · 12px/400 · teks rgb(162, 166, 178) · latar rgb(21, 23, 27) · garis rgba(255, 255, 255, 0.08) | tinggi 26 · padding 0/16 · radius 0 · 12px/400 · teks rgb(146, 151, 164) · latar rgb(17, 18, 22) · garis rgba(255, 255, 255, 0.07) |
| Toast aksi: beda padding samping, latar | tinggi 26 · padding 0/9 · radius 6 · 12px/500 · teks rgb(233, 234, 238) · latar rgb(38, 42, 50) · garis rgba(255, 255, 255, 0.14) | tinggi 26 · padding 0/10 · radius 6 · 12px/500 · teks rgb(233, 234, 238) · latar rgb(48, 53, 63) · garis rgba(255, 255, 255, 0.12) |
| Palet item aktif: beda tinggi, padding atas, latar | tinggi 40 · padding 0/12 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(48, 53, 63) | tinggi 34.8 · padding 8/12 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(42, 45, 52) |
| Palet item: beda tinggi, padding atas, warna teks | tinggi 40 · padding 0/12 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgba(0, 0, 0, 0) | tinggi 34.8 · padding 8/12 · radius 8 · 13px/400 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) |
| Baris log error: beda tinggi, padding atas, padding samping, latar | tinggi 22.4 · padding 1/16 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(241, 154, 154, 0.08) | tinggi 20.8 · padding 0/0 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(0, 0, 0, 0) |
| Baris log warn: beda tinggi, padding atas, padding samping, latar | tinggi 22.4 · padding 1/16 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(240, 198, 116, 0.06) | tinggi 20.8 · padding 0/0 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(0, 0, 0, 0) |
| Baris log sumber: beda padding atas, padding samping, radius, tebal huruf, warna teks, latar, garis atas, garis bawah | tinggi 20.4 · padding 0/0 · radius 0 · 12px/400 · teks rgb(111, 195, 234) · latar rgba(0, 0, 0, 0) | tinggi 20.8 · padding 1/6 · radius 6 · 12px/600 · teks rgb(161, 161, 170) · latar rgba(161, 161, 170, 0.05) · garis rgba(161, 161, 170, 0.2) |
| Baris service: beda padding atas, padding samping, radius, ukuran huruf, latar, garis atas, garis bawah | tinggi 52 · padding 0/8 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(28, 31, 37) · garis rgba(255, 255, 255, 0.08) | tinggi 52.7 · padding 7/16 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(124, 199, 232, 0.05) |
| Tray cari: beda radius, latar, warna garis | tinggi 28 · padding 0/8 · radius 6 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(21, 23, 27) · garis rgba(255, 255, 255, 0.14) | tinggi 28 · padding 0/8 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(42, 45, 52) · garis rgba(255, 255, 255, 0.07) |
| Label method: beda padding atas, padding samping, ukuran huruf, warna teks, warna garis | tinggi 20 · padding 0/6 · radius 4 · 11px/600 · teks rgb(127, 214, 164) · latar rgba(0, 0, 0, 0) · garis rgba(127, 214, 164, 0.4) | tinggi 19 · padding 1/5 · radius 4 · 10px/600 · teks rgb(233, 234, 238) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.07) |
| Chip N+1: beda tinggi, padding atas, padding samping, radius, ukuran huruf, latar, warna garis | tinggi 22 · padding 0/8 · radius 6 · 12px/400 · teks rgb(240, 198, 116) · latar rgba(240, 198, 116, 0.08) · garis rgba(240, 198, 116, 0.35) | tinggi 18.5 · padding 1/6 · radius 999 · 10px/400 · teks rgb(240, 198, 116) · latar rgba(0, 0, 0, 0) · garis rgba(240, 198, 116, 0.5) |
| Query bertanda: beda padding atas, padding samping, radius, latar, garis atas | tinggi 77 · padding 7/12 · radius 0 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(240, 198, 116, 0.05) · garis rgba(255, 255, 255, 0.08) | tinggi 48.8 · padding 6/8 · radius 6 · 12px/400 · teks rgb(233, 234, 238) · latar rgba(0, 0, 0, 0) · garis rgba(240, 198, 116, 0.5) |
| Saran query: beda tinggi, padding atas, padding samping, radius, warna teks, latar, garis atas, garis bawah | tinggi 30 · padding 6/8 · radius 6 · 12px/400 · teks rgb(233, 234, 238) · latar rgb(38, 42, 50) · garis rgba(255, 255, 255, 0.14) | tinggi 17.4 · padding 0/0 · radius 0 · 12px/400 · teks rgb(240, 198, 116) · latar rgba(0, 0, 0, 0) |
| Kartu kit: beda tinggi, padding atas, padding samping, latar, warna garis | tinggi 62.2 · padding 10/12 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgb(21, 23, 27) · garis rgba(255, 255, 255, 0.14) | tinggi 77.3 · padding 8/10 · radius 8 · 13px/400 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.07) |
| Kartu kit terpilih: beda tinggi, padding atas, padding samping, latar | tinggi 62.2 · padding 10/12 · radius 8 · 13px/400 · teks rgb(233, 234, 238) · latar rgba(111, 195, 234, 0.07) · garis rgb(111, 195, 234) | tinggi 77.3 · padding 8/10 · radius 8 · 13px/400 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgb(124, 199, 232) · cincin 2px offset 1 |
| Langkah selesai: beda tinggi, ukuran huruf, latar, warna garis | tinggi 22 · padding 0/0 · radius 50% · 12px/600 · teks rgb(127, 214, 164) · latar rgba(127, 214, 164, 0.15) · garis rgba(0, 0, 0, 0) | tinggi 20 · padding 0/0 · radius 50% · 11px/600 · teks rgb(127, 214, 164) · latar rgba(0, 0, 0, 0) · garis rgb(127, 214, 164) |
| Langkah aktif: beda tinggi, ukuran huruf, warna teks, latar, warna garis | tinggi 22 · padding 0/0 · radius 50% · 12px/600 · teks rgb(14, 26, 33) · latar rgb(111, 195, 234) · garis rgba(0, 0, 0, 0) | tinggi 20 · padding 0/0 · radius 50% · 11px/600 · teks rgb(124, 199, 232) · latar rgba(0, 0, 0, 0) · garis rgb(124, 199, 232) |
| Langkah menunggu: beda tinggi, ukuran huruf, warna garis | tinggi 22 · padding 0/0 · radius 50% · 12px/600 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.14) | tinggi 20 · padding 0/0 · radius 50% · 11px/600 · teks rgb(162, 166, 178) · latar rgba(0, 0, 0, 0) · garis rgba(255, 255, 255, 0.07) |
| Tombol danger solid (konfirmasi hapus) | latar #f19a9a penuh, teks #2a0f0f | tidak ada; Remove project tampil merah transparan 12% |
| Ikon banner info | lingkaran dengan i | panah unduh ke bawah, untuk semua banner info |
| Daftar project ringkas | kartu 40px: titik, nama, port | belum ada |
