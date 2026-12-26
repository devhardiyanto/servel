# Checklist artboard Kova Editor

Dibandingkan 26 Desember 2026 terhadap v3.40.2: tiap artboard `WS-*` digambar di samping aplikasi (Playwright, backend tiruan, 1200x760), lalu beberapa layar di 900x600. Ini audit pertama. Bug AV-01 sampai AV-11 diperbaiki di [v3.40.3](v3.40.3-kova-editor-fixes.md); Statusnya dibandingkan ulang 26 Desember 2026 terhadap v3.40.4, dengan artboard yang sudah diperbarui.

Status: ✅ isi dan susunan sama · 🔵 berbeda karena keputusan atau bukan layar · 🟡 ada selisih · ⬜ belum dibangun.

Batas audit: backend dan language server ditiru, jadi yang dinilai adalah tampilan dan alur, bukan hasil Phpactor, terminal, atau Recycle Bin sungguhan. Sejak 26 Desember 2026 artboard E, F, L, S, dan W memakai shell KE1 (menu bar, command center, chip dev server) tanpa tombol jendela, karena bingkainya native. Jendela editor selalu gelap.

## Ringkasan

| Kelompok | Artboard | ✅ | 🔵 | 🟡 | ⬜ |
|---|---|---|---|---|---|
| Shell dan panel Kova (K) | 8 | 2 | 1 | 3 | 2 |
| Editor (E) | 10 | 4 | 0 | 6 | 0 |
| File dan simpan (F) | 10 | 8 | 0 | 2 | 0 |
| Language server (L) | 2 | 1 | 0 | 1 | 0 |
| Aksesibilitas (A) | 1 | 0 | 0 | 1 | 0 |
| Titik masuk (S) | 7 | 2 | 0 | 5 | 0 |
| Workspace di jendela utama (W) | 10 | 0 | 1 | 6 | 3 |
| **Total** | **48** | **17** | **2** | **24** | **5** |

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
| WS-K1 | Shell lengkap | 🟡 | Sisa: daftar terminal di samping dan split, tab Logs dan Dumps, Outline di bawah Explorer, tombol mundur/maju, ikon Settings, serta branch git, dev server, dan Spaces di status bar |
| WS-K2 | Command center | ✅ | Tulisan petunjuk di kotak cari lebih pendek |
| WS-K3 | Source Control | ⬜ | Milestone v3.41 |
| WS-K4 | Extensions | ⬜ | Milestone v3.42 |
| WS-K5 | View Kova | 🟡 | Captured (Dumps, Mail, Health check, Tasks) dan masalah dari Inspector/Health check di Problems belum ada (tercatat di ROADMAP AY) |
| WS-K6 | Tinker | 🟡 | Artboard mengikuti keputusan v3.33 (scratch disimpan Kova). Sisa: teks bantuan awal terpotong di kiri karena kursor ditaruh di ujung baris panjang |
| WS-K7 | Tampilan kosong | ✅ | Ada tambahan nama folder |
| WS-K8 | Keadaan view baru | 🔵 | Tinker error dan dev server berhenti sesuai; empat potongan lain ikut K3 dan K4 |

### Editor (E)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-E1 | Jendela workspace | ✅ | Tombol Quick fix ada di kotak masalah; saran "Did you mean" hanya tampil bila server mengirimnya |
| WS-E2 | Quick Open | ✅ | Sesuai |
| WS-E3 | Search | ✅ | Yang dilewati adalah isi .gitignore, jadi kalimatnya menyebut itu. Lipat, centang, Replace all, dan Esc diuji ulang setelah review PR #145 |
| WS-E4 | Completion dan hover | ✅ | Sesuai |
| WS-E5 | Terminal | 🟡 | Kalimat environment (PHP/Node yang dipakai) tidak tampil |
| WS-E6 | Panel | 🟡 | Tab Logs tidak ada di panel; log project hanya 5 baris di view Kova |
| WS-E7 | Server berhenti, file besar | 🟡 | Kemajuan indexing language server tidak tampil di status bar |
| WS-E8 | Palet perintah | 🟡 | Restart semua project tidak ada; perintah tidak menyebut project tujuan |
| WS-E9 | Kosong, memuat, galat | 🟡 | Tiga potongan Language tools dan Tasks ikut W5 dan W6; jumlah file yang sudah dibaca saat mencari tidak tampil |
| WS-E10 | Logs ke baris kode | 🟡 | Berupa ikon kecil di ujung baris, bukan tautan bergaris bawah di path-nya |

### File dan simpan (F)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-F1 | New file | ✅ | Sesuai |
| WS-F2 | Rename | ✅ | Pesan nama tidak sah tampil di tempat yang sama |
| WS-F3 | Hapus file | 🟡 | Tidak ada "Don't ask again" beserta pengaturannya |
| WS-F4 | Undo hapus | ✅ | Sesuai |
| WS-F5 | Pindah, nama bentrok | ✅ | Sesuai |
| WS-F6 | Tutup tab | ✅ | Lokasi file tidak disebut di dialog |
| WS-F7 | Konflik simpan | ✅ | Sesuai, ditambah Keep editing |
| WS-F8 | Berubah di luar | ✅ | Sesuai |
| WS-F9 | Hot exit | 🟡 | "Untitled-1" tidak ada karena Kova belum punya file tanpa nama. Save all dan Discard all diuji ulang setelah review PR #145 |
| WS-F10 | Simpan gagal | ✅ | Sesuai |

### Language server (L)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-L1 | Problems | ✅ | Sesuai |
| WS-L2 | Rename symbol | 🟡 | Nama ditanya lewat dialog, bukan di kode; centang hanya per file, bukan per perubahan |

### Aksesibilitas (A)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-A1 | Keyboard dan fokus | 🟡 | Ctrl Tab berpindah berurutan, bukan urutan terakhir dipakai |

### Titik masuk (S)

| Artboard | Isi | Status | Selisih |
|---|---|---|---|
| WS-S0 | Peluncuran pertama | ✅ | Sesuai. Artboard kini memuat Add project dan New project |
| WS-S1 | Buka folder/workspace | 🟡 | Tombol Open… tanpa bingkai dan ikon; menu tanpa ikon dan judul Recent |
| WS-S2 | Satu folder | ✅ | Sesuai |
| WS-S3 | Folder luar Kova, Recent | 🟡 | Tidak ada Open Recent di jendela editor (hanya di jendela utama) |
| WS-S4 | Tambah folder | 🟡 | Stack hasil deteksi tidak tampil; tidak ada "Remove folder from workspace" |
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
2. **v3.40.4**: gaya bersama jendela editor (kartu pesan dengan judul, tab panel, ikon file di tab, popup completion dan hover, Quick Open, Search per folder, Problems) (selesai).
3. **v3.40.5**: layar workspace di jendela utama (W1, W2, W3, W9, W10), halaman Settings Editor (W4), Open Recent (S3).
4. Keputusan pemilik, karena berupa fitur baru: Logs dan Dumps di panel (E6, K1), Captured (K5), Language tools (W5), Tasks (W6), memori (W7), file tanpa nama (F9).
