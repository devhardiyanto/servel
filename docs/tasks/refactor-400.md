# Batas 400 baris untuk seluruh kode Kova

Prioritas pertama sesudah v3.39.2. Perubahan struktur harus mempertahankan alur yang sudah ada. Rencana ini memisahkan pekerjaan tersebut dari perbaikan UX yang memang mengubah perilaku.

## Kriteria selesai

- [x] Inventaris awal di commit `1eaa938` dan tes pemeriksa panjang file.
- [ ] Cocokkan ulang dengan hasil merge #114 di main. Rekam hasil tes dan perilaku awal sebelum memindah kode.
- [ ] Selesaikan seluruh kelompok di bawah. Tiap kelompok boleh dibagi lagi menurut tanggung jawab dan risiko.
- [ ] Jalankan `npm run check:lines` tanpa argumen. Semua file harus lolos. Ganti langkah pembanding sementara di CI dengan pemeriksaan ketat.
- [ ] Jalankan semua uji AGENTS.md dan verifikasi ulang skenario desktop yang relevan di Windows, Linux dan macOS. Catat yang belum diuji dengan jelas.

### Cara mengukur

Hitung tiap baris fisik termasuk komentar, baris kosong, seluruh blok Vue dan baris terakhir tanpa newline. CRLF dan LF dihitung sama. Batas berlaku untuk kode aplikasi, backend, pengujian, CLI, installer, skrip, CSS, HTML, workflow dan simulasi desain. Dokumen Markdown, data fixture nonkode, aset biner, manifest JSON/TOML, lockfile, dependency dan hasil build yang diabaikan Git tidak masuk hitungan. Perbarui daftar tipe sumber di pemeriksa jika menambah bahasa baru.

| Perintah | Hasil |
|---|---|
| `npm run check:lines -- --report` | Daftar dari file terbesar. Tidak menggagalkan proses karena panjang file. |
| `npm run check:lines -- --base origin/main` | Selama migrasi, bandingkan dengan basis PR. File baru atau berganti nama maksimal 400. File lama yang lebih panjang hanya boleh tetap atau menyusut. |
| `npm run check:lines` | Target akhir. Gagal jika satu file pun lebih dari 400 baris. |

Gunakan acuan terbaru dari Git. Di CI acuan berasal dari SHA basis pull request atau commit sebelum push ke main. Tidak ada daftar pengecualian yang perlu dipelihara.

## Urutan refaktor dan kontrak yang harus tetap sama

| Urutan | Batas tanggung jawab | Verifikasi sebelum dan sesudah |
|---|---|---|
| 1 | Kova utama. Pisahkan penyimpanan konfigurasi dari pilihan profil dan lifecycle service. Pisahkan formulir onboarding, pencarian, filter log, kontrol tray dan tampilan pengaturan. | TC-A, B, D, E, F, G, T dan U. Periksa pemulihan konfigurasi, urutan perintah, loading, fokus, Esc, tab, empty state dan retry. |
| 2 | Project. Pisahkan state port, proses, draf environment, aksi simpan dan dialog dari komponen detail. | TC-C, H, I, P, AX. Bandingkan Cancel, Save, Discard, pindah project, konflik port, urutan start dan penghentian polling. |
| 3 | Backend utama dan CLI. Ekstrak parser serta tes lebih dulu, kemudian pengelolaan proses, WSL, konfigurasi dan bootstrap Tauri per domain. | TC-J, K, L2, R, W, L. Cocokkan nama IPC, argumen, event, exit code, stdout, nama file resource dan urutan shutdown. Uji distribusi CLI terpasang. |
| 4 | Kova Editor. Pisahkan tab, dokumen, watcher, navigasi simbol, perintah keyboard, workspace, LSP dan siklus hidup Tinker. | TC-AY dan tes editor. Verifikasi dua grup, undo, rename, fokus, hot exit, penutupan jendela dan pelepasan listener. |
| 5 | Kova Database. Pisahkan kontrak per domain, state sesi, grid, query dan dialog. Pertahankan jalur impor publik dan tipe JSON. | TC-BB, BC, BD, BH, BHU. Uji SQLite temporer, pembatalan query, transaksi, kunci production, override env dan keyring. |
| 6 | Integrasi, Inspector dan simulasi. Pisahkan pengambilan data, presentasi dan interaksi setiap layar. | TC-X, Y, AZ, BA. Bangun galeri, cocokkan interaksi lima simulasi dan pastikan resource PHP tetap tersedia di paket. |

### Aturan ekstraksi

1. Tulis tes karakterisasi untuk perilaku yang akan dipindah. Bandingkan input, urutan IPC, respons, perubahan state dan fokus sebelum serta sesudah. Kegagalan yang sudah diketahui dicatat terpisah.
2. Komponen induk mengatur komposisi layar. Bagian UI memakai props dan emits bertipe. Composable mengelola state atau efek per tanggung jawab. Fungsi murni ditempatkan di modul biasa. Hindari objek konteks raksasa dan ketergantungan melingkar.
3. Pertahankan state bersama pada lingkup yang sama. State per tab, per project atau per jendela tetap terisolasi. Pasang dan lepas watcher, listener serta timer tepat sekali. Periksa respons lama setelah berpindah project.
4. Contoh pada ProjectDetail. Ekstrak transformasi baris env dan validasi sebagai fungsi murni, kemudian pindahkan draf beserta deteksi perubahan ke `useEnvironmentDraft`. Panel Environment hanya merender data dan meneruskan aksi. Pastikan Save yang gagal tetap menahan navigasi.
5. Di Rust gunakan modul domain, visibilitas minimum dan ekspor ulang jika dibutuhkan untuk kompatibilitas. Pertahankan nama perintah Tauri, serde, batas mutex, dukungan platform dan urutan I/O. Verifikasi resource CLI/PHP sebelum dipecah.
6. Dilarang memadatkan baris, membuat file bernomor tanpa tanggung jawab, menyisipkan potongan teks kode atau menghapus validasi dan tes untuk lolos hitungan. Jangan menjalankan cargo fmt.

## Inventaris awal

66 file kode melebihi batas. Daftar ini adalah snapshot untuk pembagian kerja. Hasil pemeriksa pada commit yang sedang dikerjakan menjadi acuan progres.

### 1. Kova utama (9)

- [ ] `src/views/Settings.vue` (1304)
- [ ] `src/views/LogsViewer.vue` (770)
- [ ] `src/views/Onboarding.vue` (685)
- [ ] `src/views/Dashboard.vue` (680)
- [ ] `src/views/TrayPopup.vue` (629)
- [ ] `src/components/RuntimeTools.vue` (558)
- [ ] `src/composables/useServices.ts` (537)
- [ ] `src/components/PhpExtensionsPanel.vue` (478)
- [ ] `src/composables/useConfig.ts` (463)

### 2. Project (4)

- [ ] `src/components/ProjectDetail.vue` (1304)
- [ ] `src/components/ProjectsPanel.vue` (540)
- [ ] `src/components/ProjectDialogs.vue` (428)
- [ ] `src/components/NewProjectModal.vue` (401)

### 3. Backend utama dan CLI (19)

- [ ] `src-tauri/src/mise.rs` (1553)
- [ ] `src-tauri/src/sites/process.rs` (1521)
- [ ] `src-tauri/src/runtime/wslc.rs` (1213)
- [ ] `src-tauri/src/commands/config.rs` (1201)
- [ ] `src-tauri/src/scaffold.rs` (970)
- [ ] `src-tauri/src/sites/detect.rs` (927)
- [ ] `src-tauri/src/sites/container.rs` (909)
- [ ] `src-tauri/src/php_ext.rs` (843)
- [ ] `src-tauri/src/lib.rs` (824)
- [ ] `assets/cli/servel.ps1` (752)
- [ ] `src-tauri/src/commands/util.rs` (672)
- [ ] `src-tauri/src/sites/workers.rs` (634)
- [ ] `src-tauri/src/control.rs` (602)
- [ ] `src-tauri/src/tray.rs` (602)
- [ ] `src-tauri/src/doctor.rs` (583)
- [ ] `src-tauri/src/commands/services.rs` (507)
- [ ] `src-tauri/src/runtime/mod.rs` (447)
- [ ] `src-tauri/src/commands/stats.rs` (438)
- [ ] `src-tauri/src/open_in.rs` (415)

### 4. Kova Editor (6)

- [ ] `src/editor/EditorApp.vue` (2068)
- [ ] `src-tauri/src/editor/tinker.rs` (1013)
- [ ] `src-tauri/src/editor/lsp.rs` (952)
- [ ] `src/editor/Explorer.vue` (673)
- [ ] `src/editor/lsp.ts` (485)
- [ ] `src-tauri/src/editor/mod.rs` (426)

### 5. Kova Database (21)

- [ ] `src-tauri/src/db/types.rs` (879)
- [ ] `src-tauri/src/db/schema_diff.rs` (797)
- [ ] `src-tauri/src/db/session.rs` (756)
- [ ] `src-tauri/src/db/commands.rs` (755)
- [ ] `src-tauri/src/db/sql.rs` (676)
- [ ] `src-tauri/src/db/env_link.rs` (625)
- [ ] `src/database/components/TableTab.vue` (550)
- [ ] `src-tauri/src/db/tabular.rs` (549)
- [ ] `src/database/store.ts` (542)
- [ ] `src-tauri/src/db/catalog.rs` (532)
- [ ] `src/database/components/QueryTab.vue` (503)
- [ ] `src-tauri/src/db/data_move.rs` (502)
- [ ] `src-tauri/src/db/mongo_browser.rs` (480)
- [ ] `src/components/ProjectDatabasePanel.vue` (478)
- [ ] `src/database/components/ConnectionTree.vue` (459)
- [ ] `src/database/DatabaseApp.vue` (438)
- [ ] `src/database/api.ts` (437)
- [ ] `src-tauri/src/db/sqlite_tests.rs` (426)
- [ ] `src/database/components/ConnectionForm.vue` (413)
- [ ] `src-tauri/src/db/query.rs` (404)
- [ ] `src-tauri/src/db/project_commands.rs` (402)

### 6. Integrasi dan simulasi (7)

- [ ] `src-tauri/src/profile/mod.rs` (997)
- [ ] `src-tauri/src/dumps/mod.rs` (771)
- [ ] `src-tauri/src/laravel_tools/queue.rs` (513)
- [ ] `docs/design/artboards/review/demo.js` (487)
- [ ] `src/components/ProfilePanel.vue` (457)
- [ ] `src-tauri/src/dumps/inspector.php` (444)
- [ ] `src/components/InspectorPanel.vue` (406)

## Setelah refaktor

Kedua patch UX berikut sudah disetujui untuk Kova utama. Nomor versi mengikuti urutan rilis aktual. Kerjakan pada PR terpisah setelah alur lama terverifikasi.

### Target v3.39.3 · Status dan hasil operasi

- [ ] UX-01. Simulasikan penyimpanan berhasil dan start gagal. Project tetap ada, pesan menjelaskan hasil keduanya dan menawarkan langkah pemulihan.
- [ ] UX-02. Tunggu penyimpanan onboarding. Saat gagal, pertahankan isian dan izinkan Retry. Buka ulang aplikasi setelah sukses.
- [ ] UX-03. Open localhost pada server yang tidak merespons menawarkan pemeriksaan dan port alternatif sebelum membuka browser.
- [ ] UX-04. Bedakan port tersimpan dari restart berhasil. Periksa kegagalan stop, konflik port dan kegagalan start.
- [ ] UX-05. Saat pencarian aktif, tampilkan cakupan dan jumlah project terdampak Start all dan Stop all sebelum aksi.
- [ ] UX-06. Copy di onboarding memberi konfirmasi yang terlihat dan terbaca pembaca layar.
- [ ] UX-07. View log dari notifikasi service memilih tab service terkait. Pertahankan perilaku untuk project.

### Target v3.39.4 · Pemulihan dan konsistensi

- [ ] UX-08. Tampilkan tahap gagal saat membuka project, penyebab dan tindakan berikutnya.
- [ ] UX-09. Saat batas restart tercapai, tampilkan error terakhir dan pilihan start manual.
- [ ] UX-10. Hide saat New project berjalan tetap mempertahankan pekerjaan dan progres. Cancel tetap membatalkan.
- [ ] UX-11. Cocokkan status, informasi kegagalan dan pemulihan antara Tray dan Projects.
- [ ] UX-12. Perjelas batas dan navigasi log besar sesuai N-C4. Cocokkan N-A6, N-C4, storyboard dan simulasi sebelum lanjut ke milestone berikutnya.
