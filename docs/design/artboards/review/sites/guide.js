const $ = (id) => document.getElementById(id)
const hints = {
  'KD-C7': 'Pilih sumber dan blok baris dengan seret atau Shift + klik. Lanjutkan dengan Choose type.',
  'KD-C8': 'Coba Override, lalu Review configuration untuk pengaturan jaringan dan penyimpanan.',
  'KD-C9': 'Edit connection langsung membuka pemetaan. Connect membuka workspace sesuai driver.',
  'KD-D5': 'Cari INV-004, ganti mode, lalu gunakan F3 atau Shift + F3. Replace hanya mengubah contoh lokal.',
  'KD-D6': 'Cari INV-0042, Credit atau mail dengan Enter. Coba Stop atau buka hasil invoices.',
}
const limits = {
  'KD-C7':
    'Tiga sumber contoh dan pemilihan blok tersedia. Daftar file project dan penyamaran oleh backend masih perlu diuji di aplikasi.',
  'KD-C8':
    'SSL dan SSH hanya pratinjau. Password memakai contoh tetap. Test connection mensimulasikan respons tanpa menghubungi server.',
  'KD-C9':
    'Nama, key dan mode production mengikuti pilihan di simulasi. Pengelompokan, migrasi dan penyimpanan permanen belum disimulasikan.',
  'KD-D5':
    'Pencarian teks dan penggantian berjalan pada kolom number dan status di sembilan baris contoh. Sintaks lanjutan dan transaksi SQL hanya ditampilkan di desain.',
  'KD-D6':
    'Pencarian dan Stop memakai empat grup contoh. Hasil invoices terhubung ke D5. Opsi pemindaian server dan konfirmasi production hanya dijelaskan di brief.',
}
