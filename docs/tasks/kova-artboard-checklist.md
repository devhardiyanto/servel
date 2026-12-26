# Checklist artboard Kova (jendela utama)

Hasil audit 25 Desember 2026 terhadap Kova v3.39.21. Setiap artboard digambar bersebelahan dengan aplikasi (Playwright, backend tiruan, data dan ukuran sama), lalu dibandingkan. Gambar pembandingnya ada di galeri audit milik pemilik. Artboard fitur yang belum dikerjakan (N-G) dan artboard "sebelum dan sesudah" (A4) tidak ikut.

Status: ✅ sesuai · 🟡 ada selisih yang belum dicatat sebagai keputusan · 🔵 hanya selisih yang disengaja · ⬜ belum bisa dicek. Kolom Penting dan Bug menghitung selisih di artboard itu saja; selisih yang berulang ada di tabel pertama.

Status di bawah adalah hasil audit v3.39.21. Yang sudah diperbaiki sejak itu: bug dan bagian berulang di [v3.40.0](v3.40.0-kova-parity.md), lalu Services, Runtimes, Logs, Settings, dan alur project di [v3.40.1](v3.40.1-kova-screens.md), lalu alat Laravel dan tab Database di [v3.40.2](v3.40.2-kova-tools.md). Status per artboard diperbarui saat ke-126 artboard dibandingkan ulang, setelah v3.40.2 terbit.

## Ringkasan

| Kelompok | Artboard | ✅ | 🟡 | 🔵 | ⬜ |
|---|---|---|---|---|---|
| Alur A: instal pertama | 9 | 1 | 8 | 0 | 0 |
| Alur B: project | 13 | 0 | 11 | 1 | 1 |
| Alur C: gagal start | 7 | 0 | 7 | 0 | 0 |
| Alur D: services | 5 | 0 | 5 | 0 | 0 |
| Alur E: runtimes | 8 | 0 | 8 | 0 | 0 |
| Alur F: update | 5 | 0 | 5 | 0 | 0 |
| Alur G: logs | 5 | 0 | 5 | 0 | 0 |
| Alur H: environment | 8 | 0 | 8 | 0 | 0 |
| Alur I: port | 1 | 0 | 1 | 0 | 0 |
| Alur J: custom service | 1 | 0 | 1 | 0 | 0 |
| Alur K: container | 1 | 0 | 1 | 0 | 0 |
| Alur L: WSL dan tool | 1 | 0 | 1 | 0 | 0 |
| Layar dan keadaan | 7 | 0 | 7 | 0 | 0 |
| Komponen UI | 6 | 0 | 6 | 0 | 0 |
| Fitur: dev server dan project baru | 6 | 0 | 6 | 0 | 0 |
| Fitur: Inspector | 5 | 0 | 5 | 0 | 0 |
| Fitur: Laravel log | 4 | 0 | 3 | 0 | 1 |
| Fitur: Artisan, Routes, Queue | 5 | 0 | 5 | 0 | 0 |
| Fitur: Profile | 3 | 0 | 3 | 0 | 0 |
| Fitur: tab Database | 10 | 0 | 10 | 0 | 0 |
| UX recovery | 16 | 7 | 9 | 0 | 0 |
| **Total** | **126** | **8** | **115** | **1** | **2** |

## Selisih yang berulang di banyak layar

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

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FA1 | First launch: checking engine | 🟡 berbeda |  |  | Tombol Check again (nonaktif) sudah tampil |
| FA2 | Engine ready | 🟡 berbeda |  |  | Engine terpakai diberi garis biru dan chip "in use"; Tombol Check again tampil saat semua beres |
| FA3 | Runtimes: mise not installed | 🟡 berbeda |  |  | Judul menyebut Python; Tombol Install mise tanpa ikon unduh |
| FA4 | Installing mise | 🟡 berbeda |  |  | Bar progres bergerak bolak-balik |
| FA5 | mise installed | ✅ sesuai |  |  | Selisih bersama: SHARED-onboarding-card, SHARED-tokens, SHARED-buttons. Isi, urutan dan teks sama; sisa selisih hanya gaya. |
| FA6 | First project | 🟡 berbeda |  |  | Ikon folder di area pilih folder tidak ada; Daftar framework bertambah |
| FA7 | Detection result | 🟡 berbeda |  |  | Kartu hasil deteksi abu-abu; Kolom Port lebih sempit; dan 1 lagi |
| FA8 | Projects: starting | 🟡 berbeda |  |  | Tombol "Starting…" abu-abu |
| FA9 | Projects: running | 🟡 berbeda |  |  | Toast muncul di atas bar tombol bawah |

## Alur B: project

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FB1 | Projects | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. L |
| FB2 | Choose folder | 🔵 sengaja |  |  | Dialog folder memakai dialog bawaan sistem |
| FB3 | Detecting | 🟡 berbeda |  | 1 | Spinner terpisah di atas teks "Detecting project type…" (kecil, bug); Kerangka form lebih pendek |
| FB4 | Detection result | 🟡 berbeda |  |  | Service profile tidak terisi sendiri (sedang); Susunan pilihan service; dan 2 lagi |
| FB5 | Starting | 🟡 berbeda |  |  | Tombol "Starting…" abu-abu |
| FB6 | Running | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. |
| FB7 | Opened in browser | ⬜ belum dicek |  |  | Browser luar tidak bisa digambar. Kode memanggil pembuka URL sistem untuk localhost:port (src/composables/openLocalhost.ts); layar Kova di belakangnya sama dengan FB6. |
| FB8 | Framework detected | 🟡 berbeda |  |  | Service profile tidak terisi sendiri (sedang) |
| FB9 | Project groups | 🟡 berbeda |  |  | Ungrouped tidak bisa dilipat (sedang); Hitungan "0 running" tidak ditulis; dan 2 lagi |
| FB10 | New group | 🟡 berbeda |  |  | Grup baru ditambahkan paling bawah; Keterangan di samping nama; dan 1 lagi |
| FB11 | Reorder by drag | 🟡 berbeda |  |  | Kartu asal meninggalkan ruang kosong |
| FB12 | Click again to hide details | 🟡 berbeda |  |  | Kartu tetap tersorot setelah panel ditutup; Strip service tidak terlihat |
| FB13 | Folder already in Kova | 🟡 berbeda |  |  | Dialog berbeda bentuk; Nama grup dan akibatnya tidak disebut |

## Alur C: gagal start

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FC1 | Project failed | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. |
| FC2 | See the error | 🟡 berbeda |  |  | Tombol utama di kartu error berbeda; Pilihan tombol Start ada dua |
| FC3 | View log | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-logs-view, SHARED-log-lines, SHARED-tokens, SHARED-buttons, SHARED-toggle. Tidak ada selisih khusus di luar selisih bersama. |
| FC4 | Fix environment | 🟡 berbeda |  |  | Kolom nama dan nilai sama lebar (sedang); Tip "Services › MySQL › Connect" tidak terlihat; dan 2 lagi |
| FC5 | Restarting | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. |
| FC6 | Running again | 🟡 berbeda |  |  | Toast menyebut localhost dan punya tombol Open |
| FC7 | Ended without listening | 🟡 berbeda | 1 |  | Tombol Edit command tidak ada (penting); Judul tidak menjelaskan masalah (sedang); dan 2 lagi |

## Alur D: services

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FD1 | Services: all | 🟡 berbeda |  |  | Profil "All" bukan bawaan |
| FD2 | Profile Acme | 🟡 berbeda |  |  | Status service mati ditulis dua cara |
| FD3 | Services starting | 🟡 berbeda |  |  | Ringkasan bawah tanpa "3 starting" |
| FD4 | Connect panel | 🟡 berbeda |  |  | Urutan nilai berbeda |
| FD5 | Copied | 🟡 berbeda |  |  | Toast menyebut service, bukan format |

## Alur E: runtimes

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FE1 | Runtimes: PHP | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-runtimes-layout, SHARED-tokens, SHARED-buttons, SHARED-toggle. Tidak ada selisih khusus di luar selisih bersama. |
| FE2 | Installing | 🟡 berbeda |  |  | Tidak ada bar progres (sedang); Judul memakai versi yang diketik |
| FE3 | Installed | 🟡 berbeda |  |  | Toast menyebut versi yang diketik; Panel extension langsung pindah ke versi baru |
| FE4 | Version menu | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-runtimes-layout, SHARED-tokens, SHARED-buttons, SHARED-toggle. Tidak ada selisih khusus di luar selisih bersama. Isi menu sama persis. |
| FE5 | Use in project | 🟡 berbeda |  |  | Dialog lebih lebar; Tautan Show all projects; dan 1 lagi |
| FE6 | Enable intl | 🟡 berbeda | 1 |  | Toast tidak punya tombol Restart (penting); Chip tetap "new" setelah dipakai project |
| FE7 | Checking xdebug | 🟡 berbeda |  |  | Berhasil menyalakan extension tidak terlihat (sedang); Saat memeriksa, saklar tetap tampil |
| FE8 | Rolled back | 🟡 berbeda | 1 |  | Kartu gagal muncul di bawah daftar, sebagian di luar layar (penting); Teks lebih panjang |

## Alur F: update

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FF1 | Update available | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. K |
| FF2 | Downloading | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. K |
| FF3 | Ready to restart | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. K |
| FF4 | Updated | 🟡 berbeda |  |  | Susunan kata toast |
| FF5 | Update failed | 🟡 berbeda |  | 1 | Kalimat error menempel tanpa titik (sedang, bug) |

## Alur G: logs

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FG1 | Logs: all sources | 🟡 berbeda |  |  | Nama sumber tidak seragam |
| FG2 | One source | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-logs-view, SHARED-log-lines, SHARED-tokens, SHARED-buttons, SHARED-toggle. Tidak ada selisih khusus di luar selisih bersama. |
| FG3 | Errors & warnings | 🟡 berbeda |  |  | Footer |
| FG4 | Text filter & copy | 🟡 berbeda |  | 1 | Salah bentuk jamak (kecil, bug); Kata yang cocok disorot |
| FG5 | Clear one source | 🟡 berbeda |  |  | Teks setelah Clear menyesatkan (sedang); Badge dan tombol setelah Clear |

## Alur H: environment

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FH1 | Environments | 🟡 berbeda |  |  | Kolom nama dan nilai sama lebar (sedang); Susunan baris atas |
| FH2 | New environment | 🟡 berbeda |  |  | Nama project tidak disebut |
| FH3 | Override per tenant | 🟡 berbeda |  |  | Kolom nama dan nilai sama lebar (sedang); Baris dibagi dua kelompok |
| FH4 | Paste bulk / Edit as .env | 🟡 berbeda | 1 | 1 | Ringkasan tambah/ganti/lewati tidak muncul saat menyimpan dari mode teks (penting, bug); Save memindahkan ke tampilan baris; dan 1 lagi |
| FH5 | Switch while running | 🟡 berbeda |  |  | Tombol Restart di bawah teks |
| FH6 | Running with tenant-b | 🟡 berbeda |  |  | Letak baris Environment di Overview |
| FH7 | Unsaved changes | 🟡 berbeda |  |  | Tombol dialog kecil dan Save tidak menonjol (sedang); Jumlah variabel yang berubah tidak disebut |
| FH8 | Help behind ? | 🟡 berbeda |  |  | Selisih bersama: SHARED-nav-rail, SHARED-projects-header, SHARED-project-card, SHARED-detail-panel, SHARED-log-lines, SHARED-tokens, SHARED-buttons. Tidak ada selisih khusus di luar selisih bersama. I |

## Alur I: port

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FI-Port | Port (11 layar I1-I11) | 🟡 berbeda | 1 | 1 | I1: project yang gagal start tetap ditulis "stopped" (penting); I4: kartu "Port changed to 3002" tidak ada (sedang); dan 7 lagi |

## Alur J: custom service

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FJ-Services | Custom service dan menu ⋯ (8 layar J1-J8) | 🟡 berbeda |  |  | J3: nilai yang ditampilkan untuk custom service (sedang); J3: service baru perlu dicari dengan scroll (sedang); dan 4 lagi |

## Alur K: container

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FK-Container | Project container mode (7 layar K1-K7) | 🟡 berbeda | 1 |  | K2: output build dan bar progres tidak terlihat (penting); K2/K4: kartu menulis starting dan exited (1) (sedang); dan 8 lagi |

## Alur L: WSL dan tool

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| FL-Wsl | Runtimes di WSL (8 layar L1-L8) | 🟡 berbeda |  |  | Panel kanan "Go on Windows / Go in Ubuntu-24.04" tidak ada (sedang); L4: toast tanpa "Use in project…" (sedang); dan 7 lagi |

## Layar dan keadaan

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| S-Projects | Projects, 6 keadaan | 🟡 berbeda | 1 | 1 | Error config: path file dan Open folder tidak pernah muncul (penting, bug); Memuat: jendela kosong total (sedang); dan 4 lagi |
| S-Services | Services, 6 keadaan | 🟡 berbeda |  | 2 | Memuat: kerangka baris tidak terlihat (sedang, bug); Port bentrok: pesan ganda dan status "stopped" (sedang); dan 3 lagi |
| S-Runtimes | Runtimes, 6 keadaan | 🟡 berbeda |  |  | mise belum ada: judul dan tab hilang (sedang); Kosong: isian versi terpisah dari pesan kosong; dan 3 lagi |
| S-Logs | Logs, 4 keadaan | 🟡 berbeda |  |  | Memuat: tidak ada kerangka; Kosong: tombol Start kecil dan hanya garis; dan 1 lagi |
| S-Settings | Settings, 4 keadaan | 🟡 berbeda | 1 | 1 | Container engine dan Command line jauh di bawah (penting); Kolom tidak seimbang (sedang); dan 7 lagi |
| S-Onboarding | Onboarding, 6 keadaan | 🟡 berbeda |  |  | Keadaan 3: teks baris WSL pecah dua baris; Keadaan 3: tautan WSL releases; dan 2 lagi |
| S-Overlays | Modal, menu, drawer, palet (8 keadaan) | 🟡 berbeda | 1 | 1 | Port bentrok: Save dan Save & start tetap bisa diklik (penting); Port bentrok: program pemakai port tidak disebut (sedang); dan 6 lagi |

## Komponen UI

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| C-Tokens | Tokens | 🟡 berbeda |  |  | Token font data (sedang); Token warna sumber log (sedang); dan 12 lagi |
| C-Controls | Controls | 🟡 berbeda |  |  | Toggle menyala warnanya redup (sedang); Tombol quiet bergaris (sedang); dan 6 lagi |
| C-Patterns | Patterns | 🟡 berbeda |  | 2 | Ikon banner info (sedang, bug); Palet perintah (sedang); dan 5 lagi |
| C-A11y | Tray, title bar & accessibility | 🟡 berbeda |  |  | Panah atas/bawah tidak memindah pilihan di daftar project (sedang); Teks minimum 12px (sedang); dan 3 lagi |
| C-TrayPlan | Tray popup v3.15 | 🟡 berbeda |  |  | Judul grup; Kolom Find a project; dan 3 lagi |
| C-KovaNew | Komponen fitur Kova | 🟡 berbeda |  |  | Label method kecil dan tidak berwarna untuk GET (sedang); Chip penanda (slow, N+1) (sedang); dan 9 lagi |

## Fitur: dev server dan project baru

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-A1 | New project: Laravel dengan starter kit | 🟡 berbeda |  |  | Pilihan starter kit tersembunyi di bawah isian lain (sedang); Kartu Livewire turun ke baris kedua (sedang); dan 3 lagi |
| N-A2 | Project dibuat, perintah dev: php artisan dev | 🟡 berbeda |  |  | Setelah dibuat, hasil tampil di dialog, bukan di panel project (sedang); Penjelasan perintah dev dan tautan Edit command tidak ada (sedang); dan 2 lagi |
| N-A3 | Start on open | 🟡 berbeda |  |  | Service digabung dalam satu langkah (sedang); Recent output tidak terlihat saat menunggu (sedang); dan 3 lagi |
| N-A4 | Self-healing: restart otomatis | 🟡 berbeda | 1 |  | Panel Redis tidak menjelaskan bahwa service baru saja mati (penting); Jumlah restart tidak tampil di daftar (sedang); dan 4 lagi |
| N-A5 | Port bentrok dan Health check | 🟡 berbeda |  | 1 | Status project tidak menyebut port bentrok (sedang); Health check berada di bawah data project; dan 5 lagi |
| N-A6 | State: memuat, gagal, batas restart, offline | 🟡 berbeda | 1 |  | Pesan offline berada di luar layar (penting); Dua kartu error untuk satu kejadian saat restart berhenti (sedang); dan 4 lagi |

## Fitur: Inspector

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-B1 | Inspector: query lambat, duplikat, N+1 | 🟡 berbeda | 2 | 1 | Query N+1 yang sama ditulis satu per satu (penting); Judul request pecah per huruf di panel bawaan (penting, bug); dan 5 lagi |
| N-B2 | Only slow + tab Views | 🟡 berbeda |  |  | Isi data view (sedang); Tab Dumps di dalam request (sedang); dan 2 lagi |
| N-B3 | Request timeline, Replay, Copy as curl | 🟡 berbeda |  |  | Sumbu waktu dan keterangan warna tidak ada (sedang); Baris Request dan Controller tidak ada (sedang); dan 4 lagi |
| N-B4 | Replay POST: konfirmasi dulu | 🟡 berbeda |  |  | Catatan 419 sebagai teks biasa; Tombol Replay POST |
| N-B5 | State Inspector | 🟡 berbeda |  |  | Keadaan kosong tampil sebagai kotak putus-putus kecil (sedang); Saat penerima baru mulai, layar tetap bilang belum ada request (sedang); dan 2 lagi |

## Fitur: Laravel log

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-C1 | Logs: sumber Laravel log | 🟡 berbeda | 1 | 1 | Tidak bisa mencari teks di Laravel log (penting); Follow, Copy dan Clear view tidak ada (sedang); dan 6 lagi |
| N-C2 | Error page Laravel: link file membuka Kova | ⬜ belum dicek |  |  | Artboard ini menggambar browser dan dialog izin browser, bukan layar Kova, jadi tidak bisa ditampilkan dengan backend tiruan. Dari kode: src-tauri/src/dumps/inspector.php:26 mengisi app.editor = kova  |
| N-C3 | Kova Editor terbuka di baris error | 🟡 berbeda |  |  | Penjelasan error tidak tampil di baris kode (sedang); Baris tujuan hampir tidak menonjol (sedang); dan 2 lagi |
| N-C4 | State: log belum ada, besar, link ditolak | 🟡 berbeda |  | 1 | Log belum ada; File harian; dan 3 lagi |

## Fitur: Artisan, Routes, Queue

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-D1 | Artisan di command palette | 🟡 berbeda |  | 1 | Nama perintah memakai huruf biasa, penjelasan huruf data (sedang); Ctrl Enter menjalankan tanpa opsi (sedang); dan 3 lagi |
| N-D2 | Form Artisan dari signature | 🟡 berbeda |  |  | Dialog di tengah, bukan panel samping (sedang); Opsi mengalir tanpa kolom; dan 3 lagi |
| N-D3 | Route explorer | 🟡 berbeda |  | 1 | Label method (sedang); Teks rincian keluar dari panel di jendela sempit (sedang, bug); dan 2 lagi |
| N-D4 | Queue & Schedule | 🟡 berbeda | 2 | 3 | Nama job tidak terbaca (penting, bug); Retry dan Forget keluar dari panel bawaan (penting, bug); dan 7 lagi |
| N-D5 | State: artisan, boot gagal, antrean kosong, sync | 🟡 berbeda |  |  | Banner QUEUE_CONNECTION=sync biru dengan ikon unduh (sedang); Membaca daftar artisan tanpa penanda memuat; dan 2 lagi |

## Fitur: Profile

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-E1 | Profile request: rekam satu request | 🟡 berbeda |  |  | Langkah bernomor tidak ada (sedang); Filter hilang saat menunggu; dan 3 lagi |
| N-E2 | Hasil profile: fungsi teratas | 🟡 berbeda |  | 1 | Hasil berada di bawah form rekam (sedang); Saran yang menghubungkan ke Inspector (sedang); dan 3 lagi |
| N-E3 | State Profile | 🟡 berbeda |  |  | Gagal: jalan keluar (sedang); Memasang tanpa kemajuan; dan 1 lagi |

## Fitur: tab Database

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| N-F1 | Database: koneksi tertaut dan data tabel | 🟡 berbeda | 2 | 1 | Nomor baris tabel menutupi tombol bawah panel (penting, bug); Tabel hanya mendapat 6 baris (penting); dan 4 lagi |
| N-F2 | Edit langsung, review SQL | 🟡 berbeda | 1 | 1 | Nomor baris tabel menutupi tombol bawah panel (penting, bug); Undo last apply (sedang); dan 3 lagi |
| N-F3 | Query: tab per project, autocomplete | 🟡 berbeda | 1 |  | Tab query bernama per project (penting); Hasil query di luar layar (sedang); dan 3 lagi |
| N-F4 | EXPLAIN dari query Inspector | 🟡 berbeda | 1 |  | Penjelasan dan saran tidak terlihat (penting); Asal query tidak disebut (sedang); dan 2 lagi |
| N-F5 | Structure: perubahan skema jadi migration | 🟡 berbeda |  |  | Pratinjau migration tidak berdampingan dengan form index (sedang); Rujukan foreign key; dan 2 lagi |
| N-F6 | Redis: key, tipe, TTL | 🟡 berbeda |  |  | Saran cache:clear tidak ada (sedang); Nama key terpotong (sedang); dan 1 lagi |
| N-F7 | MongoDB: dokumen dengan filter JSON | 🟡 berbeda |  |  | Kartu dokumen tanpa kepala (sedang); Daftar koleksi menjadi pilihan; dan 1 lagi |
| N-F8 | Keadaan Database | 🟡 berbeda | 1 |  | MySQL berhenti: tidak ada jalan untuk menyalakannya (penting); Host remote tidak menjawab (sedang); dan 4 lagi |
| N-F9 | Pindah koneksi dan menu ⋯ | 🟡 berbeda |  |  | Teks "This host is outside Kova." memakai huruf data |
| N-F10 | Database remote: baca saja sampai diizinkan | 🟡 berbeda | 1 | 1 | Nomor baris tabel menutupi tombol bawah panel (penting, bug); Dialog lebih lebar dan tombolnya redup (sedang); dan 1 lagi |

## UX recovery

| Artboard | Isi | Status | Penting | Bug | Selisih utama |
|---|---|---|---|---|---|
| K-UX01 | Save & start | 🟡 berbeda | 2 | 2 | Gagal menyimpan project tidak memberi pesan apa pun (penting, bug); Saat menyimpan dan menyalakan, dialog menulis folder sudah dipakai (penting, bug); dan 1 lagi |
| K-UX02 | Onboarding · Retry | ✅ sesuai |  |  | Artboard K-UX adalah simulasi alur dengan tampilan sederhana, jadi yang dibandingkan isi, keadaan dan aksi, bukan ukuran. "Could not save setup" dengan penyebab dan Retry ada. Kalimat "Your project is |
| K-UX03 | Open localhost | ✅ sesuai |  |  | Kalimat dan urutan tombol |
| K-UX04 | Service · Change port | 🟡 berbeda |  | 2 | Setelah gagal, kolom masih menulis "6380 is free" (sedang, bug); Gagal menyimpan memunculkan tiga pesan (kecil, bug); dan 1 lagi |
| K-UX05 | Project group · Search | 🟡 berbeda | 1 | 1 | Tombol grup terdorong keluar daftar di jendela 900px (penting, bug); Stop all ada di menu ⋯; dan 1 lagi |
| K-UX06 | Onboarding · Copy | ✅ sesuai |  |  | Artboard K-UX adalah simulasi alur dengan tampilan sederhana, jadi yang dibandingkan isi, keadaan dan aksi, bukan ukuran. Berhasil dan ditolak tampil sebagai toast. |
| K-UX07 | View log · Service | ✅ sesuai |  | 1 | Toast tetap menutupi Export logs setelah View log (kecil, bug) |
| K-UX08 | Open project · Recovery | ✅ sesuai |  |  | Kalimat gagal server |
| K-UX09 | Auto-restart · Limit | 🟡 berbeda |  |  | Dua kartu dengan tombol yang sama untuk project (sedang); Angka berbeda (sedang); dan 1 lagi |
| K-UX10 | New project · Background | 🟡 berbeda |  |  | Gagal: tidak ada Retry (sedang) |
| K-UX11 | Tray & Projects | 🟡 berbeda |  |  | Project yang tidak menjawab tidak bisa diklik (sedang); Tray tidak menampilkan langkah dan tombol perbaikan; dan 1 lagi |
| K-UX12 | Laravel · Large logs | 🟡 berbeda |  |  | Log kosong; Hanya error yang tampil saat dibuka |
| K-UX13 | Projects · Narrow detail panel | 🟡 berbeda |  | 1 | Label tombol bawah tidak tampil di panel 640px (sedang, bug); Tombol Open, Stop, Restart |
| K-UX14 | Projects · Routes list | ✅ sesuai |  |  | Label HEAD tidak berwarna; Kepala rincian: URI jadi biru saat dibuka |
| K-UX15 | Kova Database · Redis databases | 🟡 berbeda |  |  | Tab Keys dan Console; Database kosong |
| K-UX16 | Kova Database · Column filter | ✅ sesuai |  |  | Artboard K-UX adalah simulasi alur dengan tampilan sederhana, jadi yang dibandingkan isi, keadaan dan aksi, bukan ukuran. Digambar di tab Database project; komponennya sama dengan jendela Kova Databas |

## Komponen yang diukur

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
