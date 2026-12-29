# Checklist artboard Kova Editor

Dibandingkan 26 Desember 2026 terhadap v3.40.2: tiap artboard `WS-*` digambar di samping aplikasi (Playwright, backend tiruan, 1200x760), lalu beberapa layar di 900x600. Ini audit pertama. Bug AV-01 sampai AV-11 diperbaiki di [v3.40.3](v3.40.3-kova-editor-fixes.md); Statusnya dibandingkan ulang 26 Desember 2026 terhadap v3.40.4, dengan artboard yang sudah diperbarui.

Status: ✅ isi dan susunan sama · 🔵 berbeda karena keputusan atau bukan layar · 🟡 ada selisih · ⬜ belum dibangun.

Batas audit: backend dan language server ditiru, jadi yang dinilai adalah tampilan dan alur, bukan hasil Phpactor, terminal, atau Recycle Bin sungguhan. Sejak 26 Desember 2026 artboard E, F, L, S, dan W memakai shell KE1 (menu bar, command center, chip dev server) tanpa tombol jendela, karena bingkainya native. Jendela editor selalu gelap.

Kolom **Dicek**: versi aplikasi saat layar terakhir dibandingkan dengan artboard-nya. Alur di aplikasi sungguhan dicatat terpisah di [test-cases.md](../testing/test-cases.md), lewat kolom Windows dan Linux.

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

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-K1 | Shell lengkap | 🟡 | Sisa: daftar terminal di samping dan split, tab Logs dan Dumps, Outline di bawah Explorer, tombol mundur/maju, ikon Settings, serta branch git, dev server, dan Spaces di status bar | v3.40.4 |
| WS-K2 | Command center | ✅ | Tulisan petunjuk di kotak cari lebih pendek | v3.40.4 |
| WS-K3 | Source Control | ⬜ | Milestone v3.41 | v3.40.4 |
| WS-K4 | Extensions | ⬜ | Milestone v3.42 | v3.40.4 |
| WS-K5 | View Kova | 🟡 | Captured (Dumps, Mail, Health check, Tasks) dan masalah dari Inspector/Health check di Problems belum ada (tercatat di ROADMAP AY) | v3.40.4 |
| WS-K6 | Tinker | 🟡 | Artboard mengikuti keputusan v3.33 (scratch disimpan Kova). Sisa: teks bantuan awal terpotong di kiri karena kursor ditaruh di ujung baris panjang | v3.40.4 |
| WS-K7 | Tampilan kosong | ✅ | Ada tambahan nama folder | v3.40.4 |
| WS-K8 | Keadaan view baru | 🔵 | Tinker error dan dev server berhenti sesuai; empat potongan lain ikut K3 dan K4 | v3.40.4 |

### Editor (E)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-E1 | Jendela workspace | ✅ | Tombol Quick fix ada di kotak masalah; saran "Did you mean" hanya tampil bila server mengirimnya | v3.40.4 |
| WS-E2 | Quick Open | ✅ | Sesuai | v3.40.4 |
| WS-E3 | Search | ✅ | Yang dilewati adalah isi .gitignore, jadi kalimatnya menyebut itu. Lipat, centang, Replace all, dan Esc diuji ulang setelah review PR #145 | v3.40.4 |
| WS-E4 | Completion dan hover | ✅ | Sesuai | v3.40.4 |
| WS-E5 | Terminal | 🟡 | Kalimat environment (PHP/Node yang dipakai) tidak tampil | v3.40.4 |
| WS-E6 | Panel | 🟡 | Tab Logs tidak ada di panel; log project hanya 5 baris di view Kova | v3.40.4 |
| WS-E7 | Server berhenti, file besar | 🟡 | Kemajuan indexing language server tidak tampil di status bar | v3.40.4 |
| WS-E8 | Palet perintah | 🟡 | Restart semua project tidak ada; perintah tidak menyebut project tujuan | v3.40.4 |
| WS-E9 | Kosong, memuat, galat | 🟡 | Tiga potongan Language tools dan Tasks ikut W5 dan W6; jumlah file yang sudah dibaca saat mencari tidak tampil | v3.40.4 |
| WS-E10 | Logs ke baris kode | 🟡 | Berupa ikon kecil di ujung baris, bukan tautan bergaris bawah di path-nya | v3.40.4 |

### File dan simpan (F)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-F1 | New file | ✅ | Sesuai | v3.40.4 |
| WS-F2 | Rename | ✅ | Pesan nama tidak sah tampil di tempat yang sama | v3.40.4 |
| WS-F3 | Hapus file | 🟡 | Tidak ada "Don't ask again" beserta pengaturannya | v3.40.4 |
| WS-F4 | Undo hapus | ✅ | Sesuai | v3.40.4 |
| WS-F5 | Pindah, nama bentrok | ✅ | Sesuai | v3.40.4 |
| WS-F6 | Tutup tab | ✅ | Lokasi file tidak disebut di dialog | v3.40.4 |
| WS-F7 | Konflik simpan | ✅ | Sesuai, ditambah Keep editing | v3.40.4 |
| WS-F8 | Berubah di luar | ✅ | Sesuai | v3.40.4 |
| WS-F9 | Hot exit | 🟡 | "Untitled-1" tidak ada karena Kova belum punya file tanpa nama. Save all dan Discard all diuji ulang setelah review PR #145 | v3.40.4 |
| WS-F10 | Simpan gagal | ✅ | Sesuai | v3.40.4 |

### Language server (L)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-L1 | Problems | ✅ | Sesuai | v3.40.4 |
| WS-L2 | Rename symbol | 🟡 | Nama ditanya lewat dialog, bukan di kode; centang hanya per file, bukan per perubahan | v3.40.4 |

### Aksesibilitas (A)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-A1 | Keyboard dan fokus | 🟡 | Ctrl Tab berpindah berurutan, bukan urutan terakhir dipakai | v3.40.4 |

### Titik masuk (S)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-S0 | Peluncuran pertama | ✅ | Sesuai. Artboard kini memuat Add project dan New project | v3.40.4 |
| WS-S1 | Buka folder/workspace | 🟡 | Tombol Open… tanpa bingkai dan ikon; menu tanpa ikon dan judul Recent | v3.40.4 |
| WS-S2 | Satu folder | ✅ | Sesuai | v3.40.4 |
| WS-S3 | Folder luar Kova, Recent | 🟡 | Tidak ada Open Recent di jendela editor (hanya di jendela utama) | v3.40.4 |
| WS-S4 | Tambah folder | 🟡 | Stack hasil deteksi tidak tampil; tidak ada "Remove folder from workspace" | v3.40.4 |
| WS-S5 | Show window | 🟡 | Tombolnya ada di grup dan panel project; baris "Editor: Open in the ... window" tidak ada | v3.40.4 |
| WS-S6 | Menutup editor | 🟡 | Pemberitahuan "2 unsaved files are kept" di Kova tidak ada | v3.40.4 |

### Workspace di jendela utama (W)

| Artboard | Isi | Status | Selisih | Dicek |
|---|---|---|---|---|
| WS-W1 | Workspace di Projects | 🟡 | Workspace tidak punya panel sendiri (sumber, language server, memori); yang tampil selalu project | v3.40.2 |
| WS-W2 | Import .code-workspace | 🟡 | Daftar biasa, bukan tabel; tidak ada hasil deteksi, status di Kova, Locate, dan Tasks | v3.40.2 |
| WS-W3 | Import gagal | 🟡 | Nomor baris dan kolom tidak ditulis di pesan; kartu error polos; "Import without it" untuk WSL tidak ada | v3.40.2 |
| WS-W4 | Settings, Editor | 🟡 | Tidak punya halaman sendiri, digabung di General; Confirm before Recycle Bin, Open last files, dan Large files tidak ada | v3.40.2 |
| WS-W5 | Language tools | ⬜ | Tidak ada layar pasang dan status alat; yang ada hanya "Copy install command" di status bar | v3.40.2 |
| WS-W6 | Tasks | ⬜ | Tidak ada tab Tasks; task bisa dijalankan dari palet editor | v3.40.2 |
| WS-W7 | Memori | ⬜ | RAM hanya teks di status bar, tidak bisa dibuka | v3.40.2 |
| WS-W8 | Target RAM | 🔵 | Papan rencana spike, bukan layar | v3.40.2 |
| WS-W9 | Workspace satu folder | 🟡 | Isi sama, tampilan ikut W2 | v3.40.2 |
| WS-W10 | What was applied | 🟡 | Ada di dalam pratinjau dan jendela editor; belum ada tautan dari Overview dan bentuknya bukan tabel | v3.40.2 |

## Usulan pembagian

1. **v3.40.3**: AV-01 sampai AV-11 (selesai).
2. **v3.40.4**: gaya bersama jendela editor (kartu pesan dengan judul, tab panel, ikon file di tab, popup completion dan hover, Quick Open, Search per folder, Problems) (selesai).
3. **v3.40.7**: layar workspace di jendela utama (W1, W2, W3, W9, W10), halaman Settings Editor (W4), Open Recent (S3).
4. Keputusan pemilik, karena berupa fitur baru: Logs dan Dumps di panel (E6, K1), Captured (K5), Language tools (W5), Tasks (W6), memori (W7), file tanpa nama (F9).
