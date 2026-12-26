# Checklist artboard Kova Editor

Dibandingkan 26 Desember 2026 terhadap v3.40.2: tiap artboard `WS-*` digambar di samping aplikasi (Playwright, backend tiruan, 1200x760), lalu beberapa layar di 900x600. Ini audit pertama. Bug AV-01 sampai AV-11 diperbaiki di [v3.40.3](v3.40.3-kova-editor-fixes.md); selisih per artboard di bawah belum dihitung ulang.

Status: ✅ isi dan susunan sama · 🔵 berbeda karena keputusan atau bukan layar · 🟡 ada selisih · ⬜ belum dibangun.

Batas audit: backend dan language server ditiru, jadi yang dinilai adalah tampilan dan alur, bukan hasil Phpactor, terminal, atau Recycle Bin sungguhan. Artboard E, F, L, S, dan W digambar sebelum shell KE1 (menu bar, command center, chip dev server); selisih di bagian atas jendela itu tidak dihitung karena K1 yang berlaku. Tombol jendela Windows memakai bingkai native. Jendela editor selalu gelap.

## Ringkasan

| Kelompok | Artboard | ✅ | 🔵 | 🟡 | ⬜ |
|---|---|---|---|---|---|
| Shell dan panel Kova (K) | 8 | 1 | 2 | 3 | 2 |
| Editor (E) | 10 | 0 | 0 | 10 | 0 |
| File dan simpan (F) | 10 | 2 | 0 | 8 | 0 |
| Language server (L) | 2 | 0 | 0 | 2 | 0 |
| Aksesibilitas (A) | 1 | 0 | 0 | 1 | 0 |
| Titik masuk (S) | 7 | 0 | 1 | 6 | 0 |
| Workspace di jendela utama (W) | 10 | 0 | 1 | 6 | 3 |
| **Total** | **48** | **3** | **4** | **36** | **5** |

## Bug (terlepas dari desain), diperbaiki di v3.40.3

| ID | Tingkat | Bug | Kode |
|---|---|---|---|
| AV-01 | penting | Membuka atau berpindah file tidak membuka lokasinya di Explorer; baris yang aktif sering tidak terlihat | `useExplorerTree.ts` `reveal` tidak dipanggil saat file aktif berganti |
| AV-02 | penting | Workspace yang memuat folder induk dan anaknya: breadcrumb, Search, Problems, dan git memakai folder induk (`acme/source-code/acme-api/...`). Quick Open dan Search juga membaca folder anak dua kali | `rootOf` di `useEditorModel.ts` dan `Explorer.vue`, `reveal`, `fs.rs` `editor_index`, `search.rs` `editor_search` |
| AV-03 | penting | Dua file bernama sama dari folder berbeda tidak bisa dibedakan di tab | `EditorApp.vue` baris tab |
| AV-04 | sedang | Lampu quick fix menutupi nomor baris, dan muncul di atas terminal saat barisnya tertutup panel | `useEditorTools.ts` `updateBulb`, `.ke-bulb` |
| AV-05 | sedang | Quick Open `invctrl` menaruh `invoice.controller.ts` dan file test di atas `InvoiceController.php` | `fuzzy.ts` |
| AV-06 | penting | Konflik simpan tidak menampilkan perbedaannya; pengguna memilih Overwrite atau Use disk version tanpa melihat isinya | `EditorApp.vue`, `useEditorSave.ts` |
| AV-07 | penting | Dialog hapus tidak memberi tahu bahwa file itu punya perubahan yang belum disimpan | `useExplorerOperations.ts` |
| AV-08 | penting | Pratinjau rename: teks pengganti terpotong sehingga yang terlihat hanya teks lama, dan path panjang menimpa baris di bawahnya | `EditPreview.vue` |
| AV-09 | sedang | Panah kiri/kanan tidak memindahkan tab panel (Problems, Output, Terminal) | `EditorApp.vue` `.ke-ptabs` |
| AV-10 | kecil | Daftar folder di dialog Make a workspace tampil dengan bullet yang keluar dari dialog, dan kotak namanya berbingkai putih | `EditorApp.vue`, `editorLayout.css` |
| AV-11 | kecil | Kode dan terminal memakai Cascadia Mono, sedangkan font kode Kova JetBrains Mono | `theme.ts` `CODE_FONT` |

AV-01 sampai AV-03, AV-05, AV-09, dan AV-11 dipastikan lewat kode dan gambar. Pembacaan dua kali di AV-02 dibuktikan lewat tes Rust; tidak terjadi bila folder anak ada di `.gitignore` folder induk.

## Selisih per artboard

### Shell dan panel Kova (K)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-K1 | Shell lengkap | 🟡 | Terminal hanya satu daftar tab di baris sendiri, tanpa daftar samping dan split; tab panel huruf besar; belum ada tab Logs dan Dumps; Outline jadi view sendiri, bukan bagian bawah Explorer; tidak ada ikon di tab file; tidak ada tombol mundur/maju dan ikon Settings; branch git, dev server, dan Spaces tidak ada di status bar |
| WS-K2 | Command center | 🟡 | Baris prefix memakai label "Prefix" dan "Open" di kiri; tidak ada pembatas "recently opened", dan isinya hanya tab yang sedang terbuka; ikon file tidak ada; kotak pilihan menggelapkan seluruh jendela |
| WS-K3 | Source Control | ⬜ | Milestone v3.41 |
| WS-K4 | Extensions | ⬜ | Milestone v3.42 |
| WS-K5 | View Kova | 🟡 | Captured (Dumps, Mail, Health check, Tasks) dan masalah dari Inspector/Health check di Problems belum ada (tercatat di ROADMAP AY); spasi hilang di "Services· Acme"; nama service berwarna hijau |
| WS-K6 | Tinker | 🔵 | Scratch disimpan Kova, bukan file `scratch.php` (keputusan v3.33). Catatan kecil: teks bantuan awal terpotong di kiri karena kursor ditaruh di ujung baris panjang |
| WS-K7 | Tampilan kosong | ✅ | Ada tambahan nama folder |
| WS-K8 | Keadaan view baru | 🔵 | Tinker error dan dev server berhenti sesuai; empat potongan lain ikut K3 dan K4 |

### Editor (E)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-E1 | Jendela workspace | 🟡 | AV-01, AV-02, AV-03, AV-04; kotak error memakai tampilan bawaan CodeMirror (garis merah tebal), tanpa sumber, saran, dan tombol Quick fix |
| WS-E2 | Quick Open | 🟡 | AV-05; nama folder dan path tidak dipisah ke kanan; petunjuk prefix `>` `@` `:` tidak tampil saat mengetik |
| WS-E3 | Search | 🟡 | Hasil tidak dikelompokkan per folder; tidak ada kalimat folder yang dikecualikan dan "Search them too"; Replace tertutup lebih dulu |
| WS-E4 | Completion dan hover | 🟡 | Popup bawaan CodeMirror: rapat, tipe miring di sebelah nama, dan kotak dokumentasi menutupi Explorer |
| WS-E5 | Terminal | 🟡 | Kalimat environment (PHP/Node yang dipakai) tidak tampil; pemilih terminal berupa tab, bukan dropdown |
| WS-E6 | Panel | 🟡 | Tab Logs tidak ada di panel; log project hanya 5 baris di view Kova. Angka error dan warning digabung |
| WS-E7 | Server berhenti, file besar | 🟡 | Server berhenti hanya tampil sebagai teks di status bar, tanpa kartu, Restart, dan View log; progres indexing server tidak ada; kartu file besar tanpa judul dan "Open in Logs" |
| WS-E8 | Palet perintah | 🟡 | Restart semua project tidak ada; perintah tidak menyebut project tujuan |
| WS-E9 | Kosong, memuat, galat | 🟡 | "Searching..." tanpa jumlah file dan cara berhenti; tidak ada hasil tidak menyebut kata yang dicari; regex salah hanya memerahkan teks. Tiga potongan Language tools dan Tasks ikut W5 dan W6 |
| WS-E10 | Logs ke baris kode | 🟡 | Berupa ikon kecil di ujung baris, bukan tautan bergaris bawah di path-nya |

### File dan simpan (F)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-F1 | New file | 🟡 | Petunjuk "Enter creates, Esc cancels" dan `a/b.php` tidak tampil; ikon file tidak ada |
| WS-F2 | Rename | ✅ | Pesan nama tidak sah tampil di tempat yang sama |
| WS-F3 | Hapus file | 🟡 | AV-07; tidak ada "Don't ask again" beserta pengaturannya |
| WS-F4 | Undo hapus | 🟡 | Tombol Undo tanpa Ctrl Z dan tanpa tombol tutup |
| WS-F5 | Pindah, nama bentrok | 🟡 | Replace memakai tombol utama biru, bukan merah; nama folder ikut salah karena AV-02 |
| WS-F6 | Tutup tab | ✅ | Lokasi file tidak disebut di dialog |
| WS-F7 | Konflik simpan | 🟡 | AV-06; Overwrite bukan tombol utama |
| WS-F8 | Berubah di luar | 🟡 | Kartu tanpa judul terpisah dan tombol Close |
| WS-F9 | Hot exit | 🟡 | Satu kartu per file, tanpa Save all dan Discard all; "Untitled-1" tidak ada karena Kova belum punya file tanpa nama |
| WS-F10 | Simpan gagal | 🟡 | Isi sama, tetapi judul dan penjelasan jadi satu kalimat dan kartu tanpa ikon |

### Language server (L)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-L1 | Problems | 🟡 | Posisi `[Ln, Col]` menempel ke pesan, bukan di kanan; angka gabungan; kotak filter di baris sendiri |
| WS-L2 | Rename symbol | 🟡 | AV-08; nama ditanya lewat dialog, bukan di kode; centang hanya per file, bukan per perubahan |

### Aksesibilitas (A)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-A1 | Keyboard dan fokus | 🟡 | AV-09; Ctrl Tab berpindah berurutan, bukan urutan terakhir dipakai |

### Titik masuk (S)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-S0 | Peluncuran pertama | 🔵 | Open folder dan Import ada; Add project dan New project ditambah |
| WS-S1 | Buka folder/workspace | 🟡 | Tombol Open… tanpa bingkai dan ikon; menu tanpa ikon dan judul Recent |
| WS-S2 | Satu folder | 🟡 | AV-01; "Add folder to workspace…" hanya ikon di header Explorer |
| WS-S3 | Folder luar Kova, Recent | 🟡 | Tidak ada Open Recent di jendela editor (hanya di jendela utama) |
| WS-S4 | Tambah folder | 🟡 | AV-10; stack hasil deteksi tidak tampil; tidak ada "Remove folder from workspace" |
| WS-S5 | Show window | 🟡 | Tombolnya ada di grup dan panel project; baris "Editor: Open in the ... window" tidak ada |
| WS-S6 | Menutup editor | 🟡 | Pemberitahuan "2 unsaved files are kept" di Kova tidak ada |

### Workspace di jendela utama (W)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-W1 | Workspace di Projects | 🟡 | Workspace tidak punya panel sendiri (sumber, language server, memori); yang tampil selalu project |
| WS-W2 | Import .code-workspace | 🟡 | Daftar biasa, bukan tabel; tidak ada hasil deteksi, status di Kova, Locate, dan Tasks |
| WS-W3 | Import gagal | 🟡 | Nomor baris dan kolom tidak ditulis di pesan; kartu error polos; "Import without it" untuk WSL tidak ada |
| WS-W4 | Settings, Editor | 🟡 | Tidak punya halaman sendiri, digabung di General; Confirm before Recycle Bin, Open last files, dan Large files tidak ada |
| WS-W5 | Language tools | ⬜ | Tidak ada layar pasang dan status alat; yang ada hanya "Copy install command" di status bar |
| WS-W6 | Tasks | ⬜ | Tidak ada tab Tasks; task bisa dijalankan dari palet editor |
| WS-W7 | Memori | ⬜ | RAM hanya teks di status bar, tidak bisa dibuka |
| WS-W8 | Target RAM | 🔵 | Papan rencana spike, bukan layar |
| WS-W9 | Workspace satu folder | 🟡 | Isi sama, tampilan ikut W2 |
| WS-W10 | What was applied | 🟡 | Ada di dalam pratinjau dan jendela editor; belum ada tautan dari Overview dan bentuknya bukan tabel |

## Usulan pembagian

1. **v3.40.3**: AV-01 sampai AV-11 (selesai).
2. **v3.40.4**: gaya bersama jendela editor (kartu pesan dengan judul, tab panel, ikon file di tab, popup completion dan hover, Quick Open, Search per folder, Problems).
3. **v3.40.5**: layar workspace di jendela utama (W1, W2, W3, W9, W10), halaman Settings Editor (W4), Open Recent (S3).
4. Keputusan pemilik, karena berupa fitur baru: Logs dan Dumps di panel (E6, K1), Captured (K5), Language tools (W5), Tasks (W6), memori (W7), file tanpa nama (F9).
