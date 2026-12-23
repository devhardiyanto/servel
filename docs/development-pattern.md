# Pola pengembangan Kova

Dokumen ini melengkapi [AGENTS.md](../AGENTS.md). Bila keduanya berbeda, AGENTS.md yang berlaku. Ditulis untuk agent maupun manusia yang mengerjakan satu milestone dari awal sampai PR.

## 1. Sebelum coding

- Periksa `main` terbaru, PR terakhir, dan status CI.
- Periksa versi aplikasi saat ini (5 file versi, lihat AGENTS.md).
- Baca: AGENTS.md, ROADMAP.md, `docs/tasks/README.md`, file tugas milestone, `docs/design/artboards/`, `docs/testing/test-cases.md`, catatan rilis terakhir.
- Baca dokumen pengetahuan area yang disentuh: [kova.md](kova.md) (jendela utama), [kova-editor.md](kova-editor.md), [kova-database.md](kova-database.md).
- Untuk Kova Database, baca juga [kova-database.md](kova-database.md) (kondisi terkini, peta kode, sistem tampilan) dan [checklist artboard](tasks/kova-database-artboard-checklist.md).
- Pahami arsitektur dan alur bisnis yang ada, lalu audit implementasinya. Catat selisih antara kode, file tugas, dan artboard. Jangan menulis ulang fitur yang sudah ada.
- Buat branch dari `main` sesuai file tugas.
- Susun checklist dan rencana sebelum menulis kode.

## 2. Kerja paralel dengan subagent

Bila tersedia, pakai subagent untuk mempercepat.

| Peran | Tanggung jawab |
|---|---|
| Main agent | Arsitektur, koordinasi, kontrak frontend-backend, integrasi, review, regresi, docs, versi, PR |
| Frontend | Vue 3, TypeScript, UI, composable, interaksi, semua state UI, tes frontend; mengikuti design system dan artboard |
| Backend | Rust, perintah Tauri, filesystem, logika bisnis, validasi, error, tes backend; menjaga keamanan dan kompatibilitas data |
| QA (bila perlu) | Review terhadap acceptance criteria, regresi, edge case, selisih UX, hasil integrasi |

Aturan koordinasi:

- Tentukan kepemilikan file sebelum mulai. Dua agent tidak mengedit file yang sama.
- Sepakati kontrak IPC sebelum implementasi.
- Main agent bertanggung jawab atas hasil akhir.
- Jangan menjalankan build berat yang sama secara paralel.

## 3. Arsitektur kode (wajib)

- Maksimal 400 baris fisik per file kode, termasuk tes dan skrip. Jangan memadatkan kode untuk mengakali batas.
- Separation of concerns dan single responsibility. Hindari duplikasi logika dan circular dependency.
- Pertahankan backward compatibility. Jangan mengubah alur di luar cakupan tugas, dan jangan refaktor yang tidak relevan.

Frontend:

| Lapisan | Isi |
|---|---|
| Komponen Vue | Presentasi |
| Composable | State reaktif, lifecycle, efek samping, interaksi bisnis |
| `utils/` | Fungsi murni, dengan tes di sebelahnya |
| `types/` | Interface dan kontrak data |
| Lapisan API | Komunikasi dengan backend |

- Pakai komponen yang sudah ada. Jendela utama memakai `src/components/ui/` (`UiButton`, `UiInput`, `UiChip`, `UiMenu`, `UiSegmented`, `UiTable`, `UiStatusNotice`, `EmptyState`, dan lainnya). Kelas `kd-*`/`dq-*` milik Kova Database tidak dipakai untuk tata letak di jendela utama.
- Props dan emits bertipe. Hindari `any` dan type assertion yang tidak perlu.
- Bersihkan listener, watcher, timer, dan subscription. Tangani race condition dan respons basi.

Contoh struktur frontend:

```
src/components/FeaturePanel.vue, FeatureDialog.vue, FeatureToolbar.vue
src/composables/useFeature.ts, useFeatureActions.ts, useFeatureState.ts
src/types/feature.ts
src/utils/feature.ts, feature.test.ts
```

Backend:

- Pisahkan command handler dari logika bisnis, dan modul per domain.
- Tipe data eksplisit, error terstruktur. Hindari `panic` dan `unwrap` di jalur produksi.
- Pertahankan kompatibilitas IPC dan serde. Perhatikan concurrency, mutex, dan lifecycle proses.
- Daftarkan perintah baru di `src-tauri/src/ipc.rs`. Jangan menjalankan `cargo fmt`.

Contoh struktur backend:

```
src-tauri/src/feature/mod.rs, commands.rs, models.rs, validation.rs, operations.rs, tests.rs
```

Sesuaikan dengan kebutuhan nyata; jangan membuat abstraksi yang tidak diperlukan.

## 4. UI/UX dan kepatuhan desain

- Rujukan utama: `docs/design/artboards/`, diperiksa sampai detail terkecil.
- Pakai token desain dan komponen yang ada. Jangan membuat design system baru.
- Pertahankan tipografi, spasi, perataan, radius, warna, ikon, hierarki, dan ukuran komponen.
- Teks UI bahasa Inggris, tanpa emoji dan em dash.
- Responsif di jendela kecil dan besar, navigasi keyboard dan fokus benar, tooltip untuk teks terpotong, tidak ada overflow atau elemen tertutup.
- Setiap fitur mempertimbangkan state: default, memuat, kosong, berhasil, gagal, nonaktif, retry dan pemulihan, pembatalan, izin ditolak, offline (bila relevan).
- Jangan menampilkan berhasil sebelum operasi benar-benar berhasil. Jangan membuat tombol tanpa fungsi. Jangan memakai data mock di produksi.

### Pemeriksaan artboard sebelum push (wajib)

Keputusan pemilik 22 Desember 2026: pekerjaan UI tidak di-push sebelum terbukti sesuai artboard.

1. `python3 scripts/artboard-text.py <ID>` untuk teks tombol, label, dan bantuan yang belum ada. Ini saringan awal, bukan bukti.
2. Jalankan aplikasi dengan data yang sama persis dengan artboard, di ukuran layar artboard, lalu lihat kedua gambar **berdampingan**: tata letak, urutan, jarak, ikon, warna, teks, dan bagian yang hilang.
3. Jalankan alur di teks "Aksi" artboard, bukan hanya layar diamnya.
4. Ulangi di 820x640 tema terang.
5. Selisih yang tersisa ditulis di checklist: disengaja (dengan alasan) atau terbuka. PR menyebut artboard yang dibandingkan.

## 5. Alur bisnis dan keandalan

- Pahami alur pengguna dari awal sampai akhir, termasuk jalur gagal.
- Bedakan kegagalan save, start, restart, dan connect.
- Pertahankan input pengguna bila operasi gagal. Cegah submit ganda dan proses ganda.
- Cancel benar-benar membatalkan. Hide mempertahankan proses bila disyaratkan.
- Status frontend sesuai kondisi backend. Error menyebut penyebab dan langkah pemulihan.
- Jangan membuka browser sebelum server siap.
- Jaga konsistensi antar pintu masuk, dan periksa dampak ke modul lain.

## 6. Keamanan dan privasi

- Password tidak pernah plaintext; pakai keyring OS seperti implementasi yang ada.
- Secret tidak muncul di log atau pesan error.
- Jangan memakai nama perusahaan, project, kredensial, atau data pengguna sungguhan. Pakai fixture netral (`acme-shop`, `acme-api`).
- Query selalu berparameter. Pertahankan proteksi production.
- Jangan mengubah signing key, URL updater, identifier aplikasi, atau konfigurasi sensitif.

## 7. Pengujian dan quality gate

Jalankan semua perintah di AGENTS.md:

```bash
npm ci
node --test scripts/check-lines.test.mjs
npm run check:lines
npx vue-tsc --noEmit
npm run build
npm run test:unit
node --test src/editor/tests/*.test.mjs
cd src-tauri && cargo test -- --test-threads=1
cd src-tauri && cargo clippy --all-targets
git diff --check
```

- Unit test untuk logika baru, integration test dan uji interaksi UI bila memungkinkan, regresi untuk fitur yang ada.
- Review kontrak frontend-backend dan seluruh diff sebelum commit.
- Tes yang tidak bisa dijalankan tidak dilewati diam-diam: sebutkan perintah dan alasannya di PR, dan jangan klaim lulus.

## 8. Dokumentasi dan versi

- Centang tugas yang benar-benar selesai di file tugas dan ROADMAP.md. Perbarui `docs/tasks/README.md`.
- Tambah test case manual dan baris ringkasan di `docs/testing/test-cases.md`.
- Tulis `docs/releases/vX.Y.Z.md` dengan format rilis sebelumnya. Catatan rilis dan test case berbahasa Indonesia.
- Naikkan versi hanya lewat `scripts/bump-version.sh`, dan hanya untuk versi yang ditugaskan. Kelima file versi harus konsisten.
- Bila desain berubah, selaraskan artboard di Git dengan implementasi yang disepakati.
- Setelah pemilik merilis, perbarui status versi itu di `docs/tasks/README.md` dan bagian "Kondisi sekarang" di `docs/kova-database.md` (bila menyangkut Kova Database) di PR berikutnya.

## 9. Git dan pull request

- Satu milestone, satu versi, satu branch, satu PR, kecuali file tugas menentukan lain.
- Commit dipisah per tanggung jawab (refaktor, implementasi, tes, docs) bila memungkinkan.
- Tidak ada force push sembarangan, tidak mengubah file yang tidak relevan, tidak mencantumkan identitas AI di kode, commit (termasuk trailer `Co-Authored-By`), atau docs.
- Deskripsi PR: Summary, Scope, perubahan frontend, perubahan backend, perubahan kontrak IPC, hasil pengujian, regression testing, known limitations, checklist UAT manual.
- Periksa GitHub Actions setelah PR dibuat; bila gagal, cari penyebab dan perbaiki di PR yang sama.
- Jangan merge, jangan membuat tag, jangan menjalankan rilis. Pemilik repo yang melakukannya.

## 10. Komunikasi dan laporan

- Komunikasi dalam bahasa Indonesia, dengan update di setiap tahap penting.
- Kerjakan mandiri sampai selesai. Keputusan besar yang mengubah scope dijelaskan dulu.
- Laporkan hasil secara jujur dan terukur.

Laporan akhir berisi:

1. Branch dan URL PR.
2. Checklist pekerjaan.
3. Ringkasan perubahan.
4. Hasil pengujian dalam tabel.
5. Jumlah file di atas 400 baris.
6. Status CI.
7. Known limitations.
8. Skenario UAT untuk pemilik.
9. Milestone berikutnya.

Tunggu persetujuan pemilik sebelum melanjutkan ke milestone berikutnya.
