# Panduan Penggunaan AryoMirror

**AryoMirror** adalah aplikasi Windows untuk menampilkan dan mengontrol layar HP Android langsung dari komputer (melalui kabel USB maupun Wi-Fi), lengkap dengan suara, rekaman layar MP4, screenshot, dan transfer file dua arah.

---

## 1. Instalasi di Komputer (Windows 10 / 11)

1. Jalankan file installer **`AryoMirror_0.1.0_x64-setup.exe`** dan ikuti proses instalasi sampai selesai.
2. Buka aplikasi **AryoMirror** dari ikon di Desktop atau Start Menu.
3. Di menu **Dashboard**, pastikan bagian **Engine & Renderer** bertuliskan **Ready** (ADB sudah otomatis tersedia di dalam aplikasi, tidak perlu instal tambahan).

---

## 2. Persiapan Awal di HP Android (Wajib Dilakukan Sekali)

Agar HP mengizinkan komputer mengakses layar dan file, aktifkan **USB Debugging**:

1. Buka **Pengaturan (Settings)** di HP -> masuk ke **Tentang Ponsel (About Phone)**.
2. Cari **Nomor Bentukan (Build Number)** — *(di HP Xiaomi, ketuk **MIUI/HyperOS Version**)*.
3. Ketuk **7 kali** berturut-turut sampai muncul tulisan *"Anda sekarang adalah pengembang!"*.
4. Kembali ke **Pengaturan** -> buka **Sistem / Pengaturan Tambahan** -> **Opsi Pengembang (Developer Options)**.
5. Aktifkan **USB Debugging**.
   - **Khusus HP Xiaomi / Redmi / POCO / OPPO / Vivo**: aktifkan juga opsi **USB Debugging (Security Settings)** / *Izinkan simulasi sentuhan* agar mouse dan keyboard PC bisa mengklik layar HP.

---

## 3. Cara Menghubungkan HP ke Komputer

### Cara A: Menggunakan Kabel USB (Paling Mudah & Stabil)
1. Colokkan HP ke komputer menggunakan kabel USB data (jika muncul pilihan mode USB di HP, pilih **Transfer File / MTP**, jangan *Hanya Mengisi Daya*).
2. Jika muncul pop-up **"Izinkan debugging USB?"** di layar HP:
   - Centang **Selalu izinkan dari komputer ini**, lalu tekan **Izinkan (Allow)**.
3. Di AryoMirror, buka menu **My Devices** -> klik **Scan USB Devices**.
4. Pastikan status perangkat berwarna hijau (**Authorized**), lalu klik tombol **Mirror**.

### Cara B: Tanpa Kabel (Lewat Wi-Fi)
Pastikan komputer dan HP terhubung ke **jaringan Wi-Fi yang sama**.

#### Opsi 1 — Wireless Debugging (Android 11 ke atas)
1. Di HP, buka **Opsi Pengembang** -> aktifkan **Wireless Debugging (Debugging Nirkabel)**, lalu ketuk tulisannya untuk masuk ke halaman detail.
2. **Jika baru pertama kali menghubungkan ke komputer ini**:
   - Di HP, ketuk **Pasangkan perangkat dengan kode (Pair device with pairing code)**. Akan muncul **IP:Port** dan **6 digit kode**.
   - Di AryoMirror, buka **My Devices** -> klik **Wireless ADB** -> pilih tab **Pair (Android 11+ Code)**.
   - Masukkan **IP**, **Pairing Port**, dan **6-Digit Pairing Code**, lalu klik **Pair Device**.
3. **Menghubungkan layar**:
   - Lihat **Alamat IP & Port utama** di halaman *Wireless Debugging* HP (angkanya berbeda dengan port pairing tadi).
   - Di AryoMirror tab **Connect (IP:Port)**, masukkan IP dan Port utama tersebut -> klik **Connect Device**.
4. Perangkat akan muncul dengan status **Authorized** -> klik **Mirror**.

#### Opsi 2 — Bantuan Kabel USB Sebentar (Untuk Semua Versi Android)
1. Sambungkan HP lewat kabel USB seperti **Cara A**.
2. Di kartu perangkat pada menu **My Devices**, klik tombol **TCP/IP 5555**.
3. Cabut kabel USB.
4. Klik **Wireless ADB** -> tab **Connect (IP:Port)** -> masukkan alamat IP Wi-Fi HP dan port **`5555`** -> klik **Connect Device**.

---

## 4. Menggunakan Layar Mirroring

Setelah masuk ke menu **Screen Mirroring**:

1. **Pilih Kualitas (Sebelum Mulai)**:
   - **Low Latency (720p • 2.5M)**: Paling cepat dan minim jeda, cocok untuk koneksi Wi-Fi.
   - **Balanced (1280p • 4M)**: Seimbang antara ketajaman gambar dan kecepatan (bawaan).
   - **High (1920p • 8M)**: Gambar paling tajam, cocok untuk kabel USB.
2. Klik **Start Mirroring**.
3. **Kontrol Langsung dari PC**:
   - **Klik & Geser Mouse**: Sama seperti menyentuh dan menggeser layar HP.
   - **Scroll Mouse**: Menggulir halaman ke atas/bawah.
   - **Keyboard PC**: Langsung mengetik ke kolom teks di HP; tombol *Enter*, *Backspace*, *Esc*, dan *Panah* juga berfungsi.
4. **Tombol di Toolbar Atas**:
   - **Back / Home / Recents / Vol+ / Vol- / Rotate / Power**: Tombol navigasi & fisik HP.
   - **Screenshot**: Mengambil tangkapan layar `.png` dan memilih lokasi simpannya di PC.
   - **Record / Stop Rec**: Merekam layar HP menjadi video **`.mp4`** siap putar (bisa langsung dipilih mau disimpan di folder mana).
   - **Audio / Muted**: Membisukan atau menyalakan suara HP yang diteruskan ke speaker PC *(khusus Android 11+)*.
   - **Pin**: Membuat jendela AryoMirror selalu berada di atas aplikasi lain (*Always on Top*).
   - **Full**: Layar penuh agar tampilan lebih lega (tekan **`F11`** atau **`Esc`** untuk keluar).
   - **Sync & Paste**: Ketik/tempel teks di kotak bawah toolbar lalu klik **Sync & Paste** untuk langsung mengirim dan menempelkannya ke HP.
5. **Tarik & Lepas (Drag-and-Drop)**:
   - Tarik file dari Windows Explorer langsung ke layar HP:
     - Jika file **`.apk`**, aplikasi otomatis diinstal ke HP.
     - Jika file lain (foto/dokumen/video), otomatis dikirim ke folder **`Download`** di HP.

---

## 5. Mengelola & Memindahkan File (File Manager)

Menu **File Manager** memudahkan pindah file antara HP dan komputer tanpa ribet:

1. **Melihat File di HP**:
   - Saat dibuka, perangkat yang terhubung otomatis terpilih dan folder `/sdcard` langsung terbuka.
   - Gunakan tombol pintasan (**Internal**, **Downloads**, **Camera (DCIM)**, **Documents**) atau klik folder untuk masuk, dan **Up** untuk kembali ke folder sebelumnya.
2. **Mengirim File dari PC ke HP**:
   - Klik **Choose File** (atau tarik file langsung ke kotak upload) -> klik **Send to Device**.
   - Jika yang dipilih/ditarik adalah file **`.apk`**, aplikasi otomatis terinstal ke HP.
3. **Mengambil 1 File dari HP ke PC**:
   - Klik tombol **Save As...** di sebelah kanan file -> pilih folder penyimpanan di komputer Anda.
4. **Mengambil Banyak File Sekaligus (Checklist)**:
   - Centang kotak di sebelah kiri file yang ingin diambil (atau centang **Select All** untuk memilih semua file di folder tersebut).
   - Klik tombol **Save Selected** di kanan atas daftar -> pilih satu folder tujuan di Windows -> semua file yang dicentang akan otomatis tersimpan ke sana.
5. **Membuka Folder Hasil Unduhan**:
   - Di tabel **Recent Transfers** di bagian bawah, klik langsung tulisan path komputer (*PC Path*) untuk membuka Windows Explorer ke file tersebut.

---

## 6. Menu Lainnya

- **Recordings**: Menampilkan daftar semua rekaman video `.mp4` dan screenshot `.png` yang pernah dibuat. Klik **Open Folder** untuk langsung membuka lokasi file di Windows Explorer, atau ikon tempat sampah untuk menghapusnya.
- **History**: Menampilkan riwayat kapan saja perangkat terhubung beserta durasi mirroring (**Mirroring History**), serta catatan teknis (**Diagnostic Logs**) jika diperlukan untuk pengecekan.
- **Settings**: Pengaturan path ADB manual (jika ingin memakai `adb.exe` lain) dan preferensi default.

---

## 7. Mengatasi Masalah Umum

| Masalah | Solusi |
| :--- | :--- |
| **HP muncul dengan status `Unauthorized`** | Buka kunci layar HP, cabut lalu colok ulang kabel USB, dan tekan **Izinkan (Allow)** pada pop-up *Allow USB debugging*. |
| **HP tidak muncul saat klik Scan USB Devices** | Pastikan kabel mendukung transfer data (bukan kabel charger saja), mode USB di HP diset ke **File Transfer (MTP)**, dan **USB Debugging** sudah aktif. |
| **Layar HP tampil tapi tidak bisa diklik dari PC** | Khusus HP Xiaomi/OPPO/Vivo, aktifkan opsi **USB Debugging (Security Settings)** di dalam *Developer Options*. |
| **Suara HP tidak terdengar di PC** | Fitur penerusan suara (*Audio Forwarding*) hanya didukung oleh **Android 11 ke atas**, dan pastikan tombol **Audio** tidak dalam posisi *Muted*. |
| **Mirroring lewat Wi-Fi terasa patah-patah / delay** | Sebelum klik **Start Mirroring**, ubah pilihan kualitas ke **Low Latency (720p • 2.5M)** atau gunakan kabel USB. |
