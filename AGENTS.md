# Pedoman untuk agent coding (Codex dan lainnya)

File ini dibaca otomatis oleh agent coding. Isinya aturan kerja di repo ini. Pola kerja lengkap per milestone (audit awal, subagent, state UI, quality gate, format PR dan laporan) ada di [docs/development-pattern.md](docs/development-pattern.md); arsitektur kode permanen (composable, modul Rust per domain, aturan refaktor) di [docs/coding-architecture.md](docs/coding-architecture.md). Daftar tugas ada di [docs/tasks/](docs/tasks/README.md); rencana jangka panjang di [ROADMAP.md](ROADMAP.md).

## Tentang project

Kova (dulu Servel) adalah aplikasi desktop **Tauri 2 (Rust) + Vue 3 + TypeScript** yang menjalankan lingkungan dev lokal: service di container, dev server project, versi runtime lewat mise, plus dua jendela terpisah: **Kova Editor** (`src/editor/`, `src-tauri/src/editor/`) dan **Kova Database** (`src/database/`, `src-tauri/src/db/`).

| Folder | Isi |
|---|---|
| `src/` | UI jendela utama (`App.vue`, `views/`, `components/`, `composables/`, `utils/`, `stores/`) |
| `src/editor/` | Kova Editor (CodeMirror 6, chunk sendiri, `?view=editor`) |
| `src/database/` | Kova Database (chunk sendiri, `?view=database`), kontrak backend di `api.ts` |
| `src-tauri/src/` | Backend Rust; perintah Tauri didaftarkan di `ipc.rs` (`generate_handler!`) |
| `src-tauri/src/db/` | Kova Database: `types.rs` dan `types/*.rs` adalah kontrak, sama persis dengan `src/database/api.ts` |
| `docs/releases/` | Catatan rilis per versi (`vX.Y.Z.md`) |
| `docs/testing/test-cases.md` | Test case manual per milestone (TC-xxx) |
| `docs/design/artboards/` | Ekspor artboard desain (HTML statis, buka di browser). Sumber kebenaran tata letak dan teks UI |
| `docs/tasks/` | Tugas per versi untuk dikerjakan agent |
| `docs/kova.md` | Kondisi terkini, fitur, dan peta kode jendela utama Kova |
| `docs/kova-editor.md` | Kondisi terkini, fitur, dan peta kode Kova Editor |
| `docs/kova-database.md` | Kondisi terkini, peta kode, dan sistem tampilan Kova Database. Baca sebelum mengerjakan Kova Database |
| `docs/tasks/kova-database-artboard-checklist.md` | Status 33 artboard Kova Database: dibangun, diaudit, selisih terbuka |

## Perintah

```bash
npm ci                                   # sekali
node --test scripts/check-lines.test.mjs
npm run check:lines                      # batas 400 baris tanpa pengecualian
npx vue-tsc --noEmit                     # type check
npm run build                            # vue-tsc + vite build
npm run test:unit                        # Vitest (src/**/*.test.ts)
node --test src/editor/tests/*.test.mjs  # tes Kova Editor
cd src-tauri && cargo test -- --test-threads=1
cd src-tauri && cargo clippy --all-targets
```

Semua perintah di atas harus lulus sebelum PR. CI (`.github/workflows/build.yml`) menjalankan yang sama plus build Windows/macOS/Linux.

Linux butuh `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libssl-dev` untuk build Rust.

## Alur kerja

1. Satu file tugas di `docs/tasks/` = satu versi = satu branch = satu PR ke `main`. Nama branch: `codex/<milestone>-<ringkas>`, misalnya `codex/bc-query`. Bila sesi agent sudah menetapkan branch (mis. `claude/...`), pakai branch itu.
   Patch kecil memakai nomor patch berikutnya (`v3.39.x`) dan file tugas berisi tabel temuan audit, bukan checklist; lihat `docs/tasks/v3.39.13-kova-database-data-query.md`.
2. Kerjakan tugas sesuai urutan di file itu. Centang (`- [x]`) item yang selesai di file tugas **dan** di ROADMAP.md bagian milestone yang sama.
3. Di PR yang sama:
   - naikkan versi: `scripts/bump-version.sh X.Y.Z` (mengubah 5 file: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock`);
   - tambah `docs/releases/vX.Y.Z.md` (format: lihat `docs/releases/v3.35.0.md`: judul, satu paragraf, `## Added` / `## Changed` / `## Fixed`, `## Batasan yang diketahui`, `## Catatan` dengan rentang TC);
   - tambah bagian test case baru di `docs/testing/test-cases.md` (lihat bagian `## BA · Laravel tools` untuk format; ID `TC-<milestone><n>`, untuk patch `TC-<area>-<awalan><n>` seperti `TC-KD-DQ1` atau `TC-UX42`) dan baris di tabel Ringkasan;
   - perbarui baris "Versi terbaru" di ROADMAP.md.
   Job CI `release-ready` gagal bila versi tidak sama di 5 file atau catatan rilis tidak ada.
4. PR direview (reviewer: Claude, lalu pemilik). Pemilik yang merge dan menjalankan rilis (Actions › release › Run workflow di `main`). Agent **tidak** merge, tidak membuat tag, tidak menjalankan workflow rilis.
   Job yang gagal dengan "The job was not acquired by Runner" tidak pernah mulai: mesin GitHub (biasanya macOS arm64) sedang habis, bukan kode yang salah. `retry-unstarted.yml` mengulangnya sendiri sampai lima kali. Bila perlu manual, pakai **Re-run jobs › Re-run failed jobs** di halaman run, bukan tombol ulang di halaman job: tombol itu hanya mengulang satu job, sehingga `updater-manifest` tetap dilewati. Publish draft rilis setelah `updater-manifest` hijau. Bila satu platform tetap kurang, pemilik menjalankan **Run workflow** di release dengan `tag` dan `target`: kode di tag itu dibangun ulang ke draft yang sama, tanpa merilis versi di `main`.
5. Deskripsi PR: ringkasan per item tugas, perintah uji yang dijalankan dengan hasilnya, apa yang belum diuji (mis. butuh Windows/macOS sungguhan atau server MySQL), dan perubahan kontrak/API bila ada.
6. Setelah rilis: perbarui status di `docs/tasks/README.md` dan bagian "Kondisi sekarang" di `docs/kova-database.md` (untuk patch Kova Database) di PR berikutnya.
7. **Sebelum push, setiap layar yang disentuh dibandingkan berdampingan dengan artboard-nya** (cara dan syaratnya di development-pattern.md §4). Selisih diperbaiki di PR yang sama atau dicatat di checklist sebagai selisih terbuka. "Sesuai" di checklist hanya boleh ditulis setelah perbandingan ini.
8. Perubahan tampilan dicek di browser sebelum PR (Playwright dengan IPC tiruan dan data netral). Yang tidak bisa dicek dengan cara itu ditulis di PR sebagai belum diuji.

## Aturan kode

- Batas seluruh kode adalah **400 baris fisik per file** termasuk komentar, baris kosong, template dan style Vue. Berlaku juga untuk tes, skrip dan CLI. Jangan memadatkan kode, menonaktifkan pemeriksaan, atau memecah file secara mekanis demi angka.
- CI menerapkan [batas 400 baris](docs/tasks/refactor-400.md) pada seluruh kode. Jalankan `npm run check:lines -- --report` untuk melihat file yang perlu dipecah.
- Jendela utama memakai komponen di `src/components/ui/` (mis. `UiButton`, `UiInput`, `UiTable`, `EmptyState`); kelas `kd-*`/`dq-*` milik Kova Database tidak dipakai untuk tata letak jendela utama.
- Kova Database memakai kelas bersama di `src/database/db.css` dan komponennya sendiri di `src/database/components/` (`Modal`, `ConfirmDialog`, `Icon`, `ErrorState`, `LockChip`, `DataGrid`), bukan `Ui*`. Rinciannya di [docs/kova-database.md](docs/kova-database.md).
- File yang sudah di atas 370 baris dipecah dulu (commit refaktor terpisah, perilaku tetap) sebelum ditambah fitur.
- Vue memakai komponen anak untuk bagian UI, composable untuk state reaktif dan efek yang memiliki satu tanggung jawab, serta fungsi murni untuk transformasi. Pertahankan lingkup state, urutan efek dan cleanup. Rust memakai modul domain dengan antarmuka eksplisit. Pisahkan refaktor dari perubahan perilaku.

- **Jangan jalankan `cargo fmt`** dan jangan memformat ulang file yang tidak diubah. Ikuti gaya kode di sekitarnya.
- Komentar kode boleh bahasa Indonesia seperti kode yang ada. **Teks UI dalam bahasa Inggris**: kalimat biasa dan spesifik, tanpa em dash (—), tanpa emoji, tanpa kata pemasaran ("seamless", "powerful", "revolutionary"), tanpa tombol yang tidak berfungsi. Fitur yang belum ada: sembunyikan, atau nonaktif dengan tooltip "Coming in a later version".
- Warna, spasi, radius dari token di `src/assets/styles/tokens.css`. Jangan menambah gradien, glow, atau warna baru tanpa alasan.
- Setiap layar punya keadaan kosong, memuat, dan gagal. Bisa dipakai penuh dengan keyboard, fokus terlihat, role ARIA yang benar.
- Logika murni dipisah ke modul TS/Rust kecil dengan unit test. Uji yang baru wajib untuk parser, pembuat SQL, dan konversi data. Di Kova Database fungsi murni diletakkan di `src/database/<nama>.ts` dengan `<nama>.test.ts` di sebelahnya.
- Field baru di kontrak IPC atau data tersimpan memakai `#[serde(default)]` atau `Option` supaya klien dan data lama tetap terbaca.
- Angka di UI diformat `en-US`, sesuai teks UI berbahasa Inggris.
- Perintah Tauri baru: daftarkan di `ipc.rs`; error dikembalikan terstruktur (`DbError` di Kova Database, `String` di tempat lain mengikuti modul itu).
- Kova Database: nilai SQL **selalu** lewat parameter, tidak pernah disambung ke string; identifier dikutip per dialek. Password hanya di keyring OS (crate `keyring`), tidak pernah di file, log, atau dikirim ke UI. Koneksi `production` menolak tulis kecuali dibuka lewat kunci berbatas waktu (`db/lock.rs`).
- Perubahan kontrak `src/database/api.ts` harus sama persis dengan `src-tauri/src/db/types.rs` (nama field camelCase di JSON).

## Privasi dan larangan

- **Jangan pernah menulis nama klien, perusahaan, atau project milik pengguna sungguhan** di kode, fixture, test, docs, screenshot, atau contoh. Pakai nama netral: `acme-shop`, `acme-api`, `shop-web`, `analytics`, `billing-worker`, `docs-site`, `go-search-api`; path contoh `/home/dev/...` atau `C:\Users\dev\...`. Bundle id `com.devhardiyanto.servel` boleh muncul.
- Jangan membuat atau mengubah kunci privat updater, signing, atau secret CI.
- Jangan menambah identifier model AI atau nama tool AI ke kode, commit, atau docs. Ini termasuk trailer commit seperti `Co-Authored-By: <model>` atau tautan sesi agent: pesan commit berisi perubahan saja. Aturan ini berlaku walau tool agent menyarankan baris atribusi (keputusan pemilik, 19 Desember 2026).
- Jangan mengubah nama repo, URL updater, atau `identifier` di `tauri.conf.json`.
- File lokal yang ada di `.gitignore` (mis. `anti-slop/`) jangan di-commit.

## Rujukan desain

Artboard di `docs/design/artboards/<ID>.html` (mis. `KD-Q1.html`) dibuka langsung di browser; CSS ada di folder yang sama. Teks "Aksi" di bawah tiap artboard menjelaskan interaksi; angka di layar hanya contoh. Storyboard alur: `SB-*.html`. Bila desain dan file tugas berbeda, ikuti file tugas dan catat bedanya di PR.
