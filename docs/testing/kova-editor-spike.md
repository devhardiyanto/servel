# Kova Editor · checklist spike

Spike = prototipe yang tidak dirilis. Tujuannya menjawab satu pertanyaan sebelum MVP dibangun: apakah Kova Editor (Tauri + CodeMirror 6) benar-benar lebih hemat RAM dari VS Code dan tetap enak dipakai di Windows. Hasilnya keputusan **lanjut** atau **evaluasi ulang** (target ada di canvas, papan W8).

## Cara menyalakan

1. Pasang build dari CI pull request spike (artifact `servel-windows-*`), bukan dari rilis.
2. Settings › About › Diagnostics › **Kova Editor (Experimental)** → nyalakan. Settings › About › Editor muncul setelahnya.
3. Buka detail project → tombol **Kova Editor** di bawah panel.

## Language server (spike 2, MVP 3)

Server dipasang sendiri; Kova tidak mengunduhnya. Kova mencarinya di PATH:

| Bahasa | Program | Pasang |
|---|---|---|
| PHP | `phpactor` bila ada di PATH, selain itu `intelephense` | `npm install -g intelephense` (fitur gratis saja, tanpa licence key; Kova tidak pernah mengirim licence key). Phpactor tidak mendukung Windows native, jadi di Windows praktis Intelephense |
| TypeScript, JavaScript | `vtsls` | `npm install -g @vtsls/language-server` |
| Vue | `vue-language-server` dan `vtsls` | `npm install -g @vue/language-server @vtsls/language-server` |
| Go | `gopls` | `go install golang.org/x/tools/gopls@latest` |

Bila server tidak ada, editor tetap jalan; status bar menulis "Install Intelephense for PHP" (nama program sesuai bahasa). Klik status bar: Retry, View log, Copy install command. Output server masuk ke Logs Kova dengan sumber `LSP php`, `LSP vue`, dan seterusnya, dan ke panel Output di editor (Ctrl Shift U). Cache index Intelephense disimpan di folder data Kova (`language-servers/intelephense`), bukan di project.

Hook diagnosis `KOVA_LSPDEBUG` (keputusan M12: dipertahankan): jalankan Kova dengan env `KOVA_LSPDEBUG=1` (PowerShell: `$env:KOVA_LSPDEBUG=1; & "C:\Program Files\Kova\kova.exe"`), lalu tiap request dari server (`workspace/configuration`, `client/registerCapability`, dan seterusnya) ditulis ke Logs Kova. Dipakai saat server macet di Windows untuk melihat request apa yang belum dijawab. Tanpa env ini tidak ada biaya.

Sudah dibuktikan di Linux dengan server asli (test `cargo test vue_hybrid single_server -- --ignored`): file `.vue` mendapat error TypeScript dari vtsls dan completion di template lewat relay `tsserver/request`; jalur satu server (vtsls untuk `.ts`) meneruskan diagnostics dan completion. Phpactor belum diuji dengan server asli.

## Status per tahap

| Tahap | Isi | Uji |
|---|---|---|
| Spike 1 | Jendela editor per folder, Explorer, tab dengan preview, CodeMirror 6, simpan atomik dengan deteksi konflik, file berubah/terhapus di disk, Quick Open (Ctrl P), palet (Ctrl Shift P), pintasan browser WebView2 dimatikan | S1, S4 (sebagian), S5, S6 (tanpa LSP), S8, S12 |
| Spike 2 | Jembatan LSP di Rust: satu server per bahasa (Phpactor, vtsls, gopls), Vue dengan dua server digabung, request server dijawab Kova; diagnostics, completion, hover, F12 | S6 (dengan LSP), S9, S11 |
| Spike 3 | Terminal PowerShell (ConPTY, Ctrl `), pulih saat WebView2 crash dengan cadangan file belum disimpan, seret file dari Explorer Windows, versi WebView2 (palet › Kova: About Kova Editor) | S2, S3, S4, S7, S10 |

## Temuan dari uji Windows

- **Gaya CodeMirror tidak termuat di build rilis** (nomor baris berbaris ke bawah, kode jatuh ke dasar jendela). Sebab: Tauri menambahkan nonce ke `style-src`, dan browser mengabaikan `'unsafe-inline'` bila ada nonce, sehingga tag `<style>` dari CodeMirror dan xterm.js diblokir. Perbaikan: `dangerousDisableAssetCspModification: ["style-src"]` di `tauri.conf.json`; `script-src` tetap memakai nonce/hash. Direproduksi dan diverifikasi di Chromium dengan header CSP yang sama.

## Uji (isi kolom Hasil)

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| S1 | Pintasan | Di editor: Ctrl F, Ctrl H, Ctrl D, Ctrl G, Ctrl P, Ctrl Shift P, Ctrl W, Ctrl S, Alt ↑/↓, Ctrl /, F5, Ctrl R, F12, Alt ← | Semua menjalankan perintah editor atau tidak terjadi apa-apa. Tidak ada UI browser (cari di halaman, cetak, muat ulang, devtools) | ⬜ |
| S2 | Crash WebView2 | Ketik di sebuah file tanpa menyimpan, tunggu 2 detik. Task Manager › Details › akhiri `msedgewebview2.exe` yang paling besar memorinya (renderer) | Jendela dimuat ulang sendiri kurang dari 3 detik, tab kembali dengan banner "Unsaved changes … are back". Bila semua `msedgewebview2.exe` diakhiri, jendela editor dibuka ulang (jendela utama Kova belum dipulihkan di spike) | ⬜ |
| S3 | IME | Microsoft IME Jepang, Pinyin, Korea di file teks | Tidak ada huruf ganda atau hilang (spike 3) | ⬜ |
| S4 | Seret | Seret file dari Windows Explorer ke editor; seret teks yang dipilih di dalam editor | File dari folder ini terbuka sebagai tab; file dari luar ditolak dengan pesan. Catat apakah seret teks di dalam editor masih jalan (penangan drop Tauri bisa mematikannya) | ⬜ |
| S5 | Buka/tutup | Buka dan tutup jendela editor 20 kali dari detail project | Tidak ada jendela putih, tidak macet; jendela utama tetap hidup | ⬜ |
| S6 | RAM | Lihat bagian RAM di bawah | Angka tercatat | ⬜ |
| S7 | Versi WebView2 | Di editor: Ctrl Shift P › Kova: About Kova Editor | Versi tercatat | ⬜ |
| S8 | Clipboard dan akhir baris | Salin/tempel teks besar (sekitar 10 MB); buka file CRLF, edit, simpan, cek dengan `git diff` | Isi utuh; file tetap CRLF | ⬜ |
| S9 | Vue | File `.vue`: error TypeScript di `<script setup>`, completion di template dan script, F12 ke komponen lain | Ketiganya jalan; tidak ada error dobel | ⬜ |
| S10 | Terminal | Ctrl ` → `php artisan`, `npm run dev` lalu Ctrl C, warna (`git log --oneline --graph --color`), pilih teks lalu Ctrl C (menyalin), Ctrl V, ubah ukuran jendela, Ctrl Shift ` (terminal kedua), tutup jendela editor saat `npm run dev` jalan | Output dan warna benar; Ctrl C menghentikan perintah; tidak ada proses `node` yang tertinggal setelah jendela ditutup | ⬜ |
| S11 | Phpactor | Project Laravel: completion setelah `->`, hover, F12 ke class lain, error di status bar | Completion pertama tidak lebih lambat dari VS Code; F12 membuka file lain sebagai tab | ⬜ |
| S12 | Folder besar | Ctrl P di project dengan `vendor` dan `node_modules` | Daftar file muncul kurang dari 2 detik; `vendor` dan `node_modules` ikut .gitignore | ⬜ |

Tambahan untuk spike 1:

- Simpan saat file sudah diubah program lain (mis. `git checkout` di terminal) → banner "changed on disk" dengan Overwrite with mine / Use disk version, bukan menimpa diam-diam.
- Hapus file dari terminal lalu kembali ke jendela editor → nama tab dicoret, Save to restore menulis ulang.
- File lebih dari 5 MB (mis. `storage/logs/laravel.log`) → terbuka tanpa highlight, jendela tetap lancar.
- ~~Menutup jendela editor dengan file belum disimpan → dialog Save / Don't save / Cancel.~~ Diganti hot exit di MVP 1 (lihat M1-6).

## MVP (uji Windows, isi kolom Hasil)

Kode MVP diuji di Linux (Rust: `cargo test`; fungsi TS murni: `node --test "src/editor/tests/*.test.mjs"`; tampilan di Chromium dengan mock perintah Tauri). Semua baris di bawah belum diuji di Windows.

### MVP 1 · file dan folder

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| M1-1 | Buat | Explorer › tombol New file, ketik `app/Support/Helper.php`, Enter. Lalu New folder | Folder perantara dibuat, file terbuka sebagai tab. Nama dengan `?` atau titik di akhir ditolak dengan pesan di bawah input | ✅ |
| M1-2 | Rename | Pilih file yang sedang terbuka (belum disimpan), F2, ganti nama, Enter. Ulangi untuk folder yang berisi file terbuka | Tab ikut nama/path baru, isi yang belum disimpan tetap ada. Ganti huruf saja (`user.php` → `User.php`) berhasil | ✅ |
| M1-3 | Pindah | Seret file ke folder lain di Explorer; Ctrl X lalu Ctrl V; Ctrl C lalu Ctrl V (salinan bernama `nama copy.ext`) | File pindah/tersalin, tab ikut. Esc saat menyeret membatalkan | ✅ |
| M1-4 | Hapus | Pilih file, Delete › Move to Recycle Bin. Klik Undo di toast, atau Ctrl Z di Explorer | File ada di Recycle Bin Windows; Undo mengembalikannya ke tempat semula; tab yang terbuka menampilkan banner "deleted" lalu hilang setelah undo | ✅ |
| M1-5 | Undo Explorer | Rename, pindah, buat file, lalu Ctrl Z beberapa kali di Explorer | Tiap Ctrl Z membalik satu operasi (file baru dipindah ke Recycle Bin) | ✅ |
| M1-6 | Hot exit | Ketik di dua file tanpa menyimpan, tutup jendela editor (X). Buka lagi folder yang sama | Tidak ada dialog saat menutup. Saat dibuka lagi, tab yang sama kembali dengan isi yang belum disimpan dan banner "Unsaved changes … are back" | ✅ |
| M1-7 | Tutup satu tab | Ubah file, Ctrl W | Dialog Save / Don't save / Cancel | ✅ |
| M1-8 | Watcher | Di terminal: `git checkout -- file`, `del file`, `mkdir x`, `echo a > b.txt` | Explorer berubah dalam 1 detik tanpa fokus ulang; tab tanpa perubahan dimuat ulang; tab yang diubah dapat banner. Perubahan di `vendor` dan `node_modules` tidak membebani (CPU Kova tetap rendah saat `composer install`) | ✅ |
| M1-9 | Encoding | Buka file UTF-16 LE (mis. dari PowerShell 5 `"x" > a.txt`), file Windows-1252 dengan `é`, simpan, cek dengan editor heksa / `git diff` | Status bar menulis UTF-16 LE / Western (Windows 1252); byte tetap sama setelah simpan. Klik encoding di status bar › Reopen with Encoding dan Save with Encoding jalan. Karakter yang tidak ada di Windows-1252 ditolak dengan pesan, file tidak rusak | ✅ |
| M1-10 | Batas folder | Rename lewat input ke `..\x`, salin folder ke dalam dirinya | Ditolak dengan pesan | ✅ |

Catatan MVP 1:
- Undo hapus memakai Recycle Bin Windows (crate `trash`). Di macOS undo tidak tersedia (pesan menyuruh memulihkan dari Trash).
- Watcher: Windows memakai satu watch rekursif (ReadDirectoryChangesW); event dari `.git`, `node_modules`, `vendor` dibuang. Linux mendaftarkan watch per folder kecuali tiga folder itu (maks. 8.000 folder).
- File tanpa BOM yang bukan UTF-8 valid dibuka sebagai Windows-1252.

### MVP 2 · buka dan cari

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| M2-1 | Quick Open | Ctrl P: `user`, `UserCon:12`, `>save`, `:40:5`. Ctrl Shift O (atau Ctrl P lalu `@`) di file PHP/TS | File terbuka di baris itu; `@` menampilkan class/method dari language server; tanpa server muncul pesan, bukan daftar kosong diam | ✅ |
| M2-2 | Search | Ctrl Shift F di project Laravel: kata biasa, Aa (Alt C), kata utuh (Alt W), regex `function\s+\w+` (Alt R), include `*.php`, exclude `tests/**` | Hasil muncul bertahap kurang dari 2 detik; `vendor`/`node_modules` yang ada di .gitignore dilewati; regex salah menampilkan pesan | ✅ |
| M2-3 | Replace | Ctrl Shift H, isi Replace, hilangkan centang satu file dan satu baris, Replace all › Replace. Regex `(\w+)Controller` → `$1Handler` | Hanya yang dicentang berubah. File terbuka berubah di editor (belum disimpan, Ctrl Z membatalkan); file lain ditulis dengan encoding dan akhir baris aslinya | ✅ |
| M2-4 | Split | Ctrl \, Ctrl 1, Ctrl 2; menu tab › Move to Other Group; tutup semua tab di satu grup | File pindah ke grup sebelah; satu file hanya tampil di satu grup; grup kosong tertutup saat tab terakhirnya ditutup; tata letak dua grup kembali setelah jendela dibuka lagi | ✅ |
| M2-5 | Breadcrumbs | Pindahkan kursor ke dalam method; klik nama folder di breadcrumbs; klik nama simbol | Simbol ikut posisi kursor; klik folder membuka Explorer di folder itu; klik simbol melompat ke deklarasinya | ✅ |

Catatan MVP 2:
- Search memakai crate ripgrep (`ignore`, `grep-searcher`) di dalam Kova, bukan program `rg`. Batas 20.000 hasil.
- Split: satu file hanya terbuka di satu grup (Ctrl \ memindahkan, bukan menggandakan). Menampilkan file yang sama di dua grup butuh sinkron dua dokumen dan dua sesi LSP; ditunda sampai diminta.

### MVP 3 · LSP lengkap

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| M3-1 | Intelephense | `npm install -g intelephense` (tanpa Phpactor), buka project Laravel, file PHP: completion, hover, F12, diagnostics | Status bar "PHP: Intelephense"; fitur jalan tanpa licence key; tidak ada folder cache baru di project | ✅ |
| M3-2 | Tanpa server | Uninstall Intelephense, buka file PHP | Status bar "Install Intelephense for PHP"; klik › Copy install command; pasang; Retry menyalakan server tanpa menutup jendela | ✅ |
| M3-3 | Problems | Buat error di dua file, tutup salah satu tab, Ctrl Shift M | Panel Problems mengelompokkan per file, filter jalan, klik membuka file di posisinya; hitungan di status bar sama | ✅ |
| M3-4 | Rename | F2 di nama class yang dipakai di file lain › nama baru › Enter | Pratinjau per file dengan baris lama/baru; hilangkan centang satu file › Apply: hanya file yang dicentang berubah; file terbuka belum disimpan, file lain langsung ditulis | ✅ |
| M3-5 | Code action | Kursor di baris dengan diagnostic: lampu muncul di kiri; Ctrl . › pilih aksi | Aksi diterapkan (termasuk aksi yang memakai `workspace/applyEdit` dari server) | ✅ |
| M3-6 | Format on save | Settings › Editor › Format on save. Project dengan Pint di `vendor/bin`: ubah spasi, Ctrl S. Project tanpa Pint: sama. File TS: sama | PHP: Pint (lalu PHP-CS-Fixer, lalu phpcbf) merapikan file setelah disimpan, kursor tetap; tanpa formatter project: format dari LSP; TS: format dari vtsls. Shift Alt F memformat tanpa menyimpan | ✅ |
| M3-7 | Supervisor | Task Manager › akhiri proses `node` milik Intelephense | Status bar "Restarting…", server hidup lagi dalam beberapa detik, diagnostics kembali. Setelah 5 crash dalam 3 menit berhenti dengan pesan dan tombol Restart | ✅ |
| M3-8 | View log | Klik status bar › View log | Panel Output menampilkan stderr server; Clear mengosongkan | ✅ |

Catatan MVP 3:
- "Language tools" di detail project jendela utama belum dibuat (opsional; ProjectDetail sedang dikerjakan paralel).
- Operasi file di WorkspaceEdit (create/rename/delete file) belum didukung; pratinjau dan toast menyebut jumlah yang dilewati.
- Formatter PHP dijalankan sebagai `php vendor/bin/<formatter> <file>` dengan PHP dari mise project bila ada, selain itu `php` di PATH.

### MVP 4 · workspace dan Kova

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| M4-1 | Grup sebagai workspace | Kelompokkan 2 project di Projects. Di editor: palet › Workspaces: Open Kova Project Group… › pilih grup › Open | Jendela baru "Nama (Workspace)": Explorer menampilkan dua folder; Ctrl P, search, Problems, terminal jalan di kedua folder; project WSL dan folder yang hilang ditulis "Skipped" | ✅ |
| M4-2 | `.code-workspace` | Palet › Workspaces: Import .code-workspace (Preview)… › pilih file berisi `folders` relatif, komentar, dan `settings` | Preview menampilkan folder dan "Not applied: settings"; Open membuka workspace; file tidak diubah | ✅ |
| M4-3 | Tasks | Palet › Tasks: Run Task… di project Laravel + Vite | Daftar berisi script `package.json` (npm/pnpm/yarn/bun sesuai lockfile), script `composer.json` (tanpa hook pre/post), dan perintah project Kova (`{port}` terganti). Task berjalan di terminal baru bernama task itu, di folder yang benar | ✅ |
| M4-4 | Logs ke editor | Buat error PHP (`throw new Exception`) di project Laravel yang dijalankan Kova; buka Logs | Baris dengan `…\User.php:12` atau `on line 12` punya tombol kecil; klik membuka Kova Editor di file dan baris itu (jendela baru atau jendela yang sudah ada). Path relatif dari Vite (`src/App.vue:12:5`) ikut folder project | ✅ |
| M4-5 | Settings › Editor | Settings › About › Editor (tampil bila Kova Editor menyala): ubah ukuran huruf, tab size, word wrap, format on save, auto save. Juga palet › Preferences: Editor Settings (Ctrl ,) | Jendela editor yang terbuka langsung berubah (termasuk terminal); auto save "after a short delay" menyimpan sekitar 1 detik setelah berhenti mengetik; "when focus leaves" menyimpan saat pindah tab atau jendela | ✅ |

Catatan MVP 4:
- Pindah atau salin file antar folder workspace yang berbeda ditolak dengan pesan (belum didukung).
- Workspace memakai satu language server per bahasa untuk semua folder (folder pertama sebagai `rootUri`, semua folder di `workspaceFolders`).
- Pengaturan editor disimpan di localStorage jendela Kova, bukan di config.

### MVP 5 · rapikan

| No | Uji | Cara | Lulus bila | Hasil |
|---|---|---|---|---|
| M5-1 | Keadaan kosong/galat | Tutup semua tab; buka folder kosong; buka jendela editor yang foldernya sudah dihapus | Grup kosong menampilkan tombol Open a file, Run a command, New file, Terminal; folder kosong menulis petunjuk di Explorer; jendela tanpa folder menampilkan dialog dengan Show Kova | ✅ |
| M5-2 | Keyboard | Tanpa mouse: F6 / Shift F6 berpindah side bar › editor › panel; di strip tab panah kiri/kanan, Home/End, Delete; Tab di dialog tidak keluar dari dialog; menu konteks dengan Shift F10 di Explorer | Semua bagian bisa dicapai dan dipakai; cincin fokus terlihat di tiap kontrol | ✅ |
| M5-3 | Pembaca layar | Narrator: Explorer, tab, Quick Open, Problems, dialog | Nama dan peran terbaca (tree, tab, combobox/listbox, dialog), status "unsaved" pada tab terbaca | ✅ |
| M5-4 | Terminal | Dobel klik nama terminal (atau F2) › ganti nama; tombol kotak (Kill) saat `npm run dev` jalan; menu konteks › Clear | Nama berubah; Kill menghentikan proses (tidak ada `node` tertinggal) tapi output tetap terbaca; Close menutup tab | ✅ |

Catatan MVP 5: label Experimental dan saklar Settings › About › Diagnostics › Kova Editor (Experimental) tetap ada. Pemilik memutuskan kapan dihapus setelah uji Windows.

## RAM (S6)

Angka "Kova" di status bar jendela utama sudah mencakup jendela editor, language server, dan terminal (semuanya proses anak Kova).


Ukur dengan angka RAM di status bar Kova (private working set, sama dengan Task Manager) dan Task Manager untuk VS Code (jumlah semua proses `Code.exe`).

| Skenario | VS Code | Kova + editor |
|---|---|---|
| Jendela kosong (tanpa folder) | | |
| Project Laravel, 5 file terbuka, tunggu 10 menit | | |
| Workspace terbesar, 5 file per stack, tunggu 10 menit | | |
| File 5.000 baris, mengetik 1 menit | | |

Spike 1 belum menjalankan language server, jadi bandingkan dulu dengan VS Code yang extension-nya dimatikan (`code --disable-extensions`). Perbandingan dengan extension (Intelephense, Vue) setelah spike 2.

## Keputusan setelah spike

Isi tabel RAM dan kolom Hasil, lalu kirimkan. Keputusan **lanjut ke MVP** bila: RAM Kova + editor + language server lebih hemat secara nyata dari VS Code dengan extension yang setara (target W8: sekitar 50%), S1, S2, S5, S9, S10, S11 lulus, dan tidak ada temuan yang memaksa ganti arah (mis. IME rusak di S3). Bila tidak, arah dievaluasi ulang sebelum MVP dibangun.
