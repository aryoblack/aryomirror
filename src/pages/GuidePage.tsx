import {
  BookOpen,
  CheckCircle2,
  ExternalLink,
  FolderKanban,
  Heart,
  HelpCircle,
  MonitorPlay,
  Smartphone,
  Usb,
  Video,
  Wifi,
} from "lucide-react";
import { openSupportUrl } from "../services/tauriClient";

export function GuidePage() {
  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-8">
      <div className="rounded-xl border border-[#0D9488]/40 bg-[#1E293B] p-5">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-[#0D9488]/20 text-[#14B8A6]">
            <BookOpen className="h-5 w-5" />
          </div>
          <div>
            <h3 className="text-base font-semibold text-[#F8FAFC]">
              Panduan Cepat AryoMirror
            </h3>
            <p className="text-xs text-[#94A3B8]">
              Ikuti langkah-langkah di bawah ini untuk menampilkan layar HP Android ke komputer, merekam video MP4, dan memindahkan file.
            </p>
          </div>
        </div>
      </div>

      <GuideSection
        icon={<Smartphone className="h-4 w-4 text-[#14B8A6]" />}
        title="1. Persiapan di HP Android (Wajib Dilakukan Sekali)"
      >
        <ol className="list-decimal space-y-1.5 pl-5 text-xs text-[#CBD5E1]">
          <li>
            Buka <strong>Pengaturan (Settings)</strong> di HP → <strong>Tentang Ponsel (About Phone)</strong>.
          </li>
          <li>
            Ketuk <strong>Nomor Bentukan (Build Number)</strong> sebanyak <strong>7 kali</strong> sampai muncul pesan{" "}
            <em>"Anda sekarang adalah pengembang"</em>. (Di HP Xiaomi, ketuk <strong>MIUI / HyperOS Version</strong>).
          </li>
          <li>
            Masuk ke <strong>Opsi Pengembang (Developer Options)</strong> → aktifkan <strong>USB Debugging</strong>.
          </li>
          <li>
            <strong>Khusus Xiaomi / OPPO / Vivo:</strong> aktifkan juga opsi{" "}
            <strong>USB Debugging (Security Settings)</strong> agar mouse dan keyboard komputer bisa mengklik layar HP.
          </li>
        </ol>
      </GuideSection>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <GuideSection
          icon={<Usb className="h-4 w-4 text-[#14B8A6]" />}
          title="2A. Koneksi Lewat Kabel USB"
        >
          <ol className="list-decimal space-y-1.5 pl-5 text-xs text-[#CBD5E1]">
            <li>Colokkan HP ke komputer dengan kabel data USB (pilih mode <strong>Transfer File / MTP</strong>).</li>
            <li>
              Jika muncul pop-up <em>"Izinkan debugging USB?"</em> di HP, centang <strong>Selalu izinkan</strong> lalu tekan <strong>Izinkan (Allow)</strong>.
            </li>
            <li>
              Buka menu <strong>My Devices</strong> → klik <strong>Scan USB Devices</strong>.
            </li>
            <li>
              Pastikan status berwarna hijau (<strong>Authorized</strong>), lalu klik tombol <strong>Mirror</strong>.
            </li>
          </ol>
        </GuideSection>

        <GuideSection
          icon={<Wifi className="h-4 w-4 text-[#14B8A6]" />}
          title="2B. Koneksi Tanpa Kabel (Wi-Fi)"
        >
          <ol className="list-decimal space-y-1.5 pl-5 text-xs text-[#CBD5E1]">
            <li>Pastikan HP dan komputer berada di jaringan <strong>Wi-Fi yang sama</strong>.</li>
            <li>
              Di HP (Android 11+), aktifkan <strong>Wireless Debugging</strong> di Opsi Pengembang.
            </li>
            <li>
              Jika baru pertama kali: ketuk <strong>Pair device with pairing code</strong> di HP, lalu masukkan IP, Pairing Port, dan kode 6 digit di{" "}
              <strong>My Devices → Wireless ADB → tab Pair</strong>.
            </li>
            <li>
              Setelah itu masuk ke tab <strong>Connect (IP:Port)</strong>, masukkan IP & Port utama dari halaman Wireless Debugging HP → klik <strong>Connect Device</strong>.
            </li>
          </ol>
        </GuideSection>
      </div>

      <GuideSection
        icon={<MonitorPlay className="h-4 w-4 text-[#14B8A6]" />}
        title="3. Mengontrol Layar & Merekam (Screen Mirroring)"
      >
        <ul className="space-y-2 text-xs text-[#CBD5E1]">
          <li className="flex items-start gap-2">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
            <span>
              <strong>Pilih Kualitas:</strong> Gunakan <strong>Low Latency (720p • 2.5M)</strong> untuk koneksi Wi-Fi paling responsif, atau <strong>Balanced / High</strong> untuk kabel USB.
            </span>
          </li>
          <li className="flex items-start gap-2">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
            <span>
              <strong>Mouse & Keyboard:</strong> Klik, geser, scroll roda mouse, dan ketik langsung dari keyboard PC. Tombol <strong>Back, Home, Recents, Vol+, Vol-, Rotate, Power</strong> tersedia di toolbar atas.
            </span>
          </li>
          <li className="flex items-start gap-2">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
            <span>
              <strong>Screenshot & Record MP4:</strong> Klik <strong>Screenshot</strong> (`.png`) atau <strong>Record</strong> (`.mp4` siap putar) lalu pilih folder penyimpanannya di Windows.
            </span>
          </li>
          <li className="flex items-start gap-2">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
            <span>
              <strong>Audio, Pin & Fullscreen:</strong> Klik <strong>Audio</strong> untuk mendengar suara HP di PC (Android 11+), <strong>Pin</strong> agar jendela selalu di atas, dan <strong>Full / F11</strong> untuk layar penuh.
            </span>
          </li>
          <li className="flex items-start gap-2">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
            <span>
              <strong>Drag & Drop:</strong> Tarik file `.apk` ke layar mirroring untuk langsung menginstalnya, atau tarik file biasa untuk mengirimkannya ke folder <code>/sdcard/Download</code>.
            </span>
          </li>
        </ul>
      </GuideSection>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <GuideSection
          icon={<FolderKanban className="h-4 w-4 text-[#14B8A6]" />}
          title="4. Transfer File (File Manager)"
        >
          <ul className="list-disc space-y-1.5 pl-5 text-xs text-[#CBD5E1]">
            <li>
              <strong>Kirim File ke HP:</strong> Klik <strong>Choose File</strong> (atau tarik file ke kotak upload) → klik <strong>Send to Device</strong>.
            </li>
            <li>
              <strong>Ambil 1 File dari HP:</strong> Klik <strong>Save As...</strong> di sebelah kanan file lalu pilih folder tujuan di PC.
            </li>
            <li>
              <strong>Ambil Banyak File (Checklist):</strong> Centang kotak di sebelah kiri beberapa file (atau <strong>Select All</strong>) → klik <strong>Save Selected</strong> → pilih folder tujuan.
            </li>
          </ul>
        </GuideSection>

        <GuideSection
          icon={<Video className="h-4 w-4 text-[#14B8A6]" />}
          title="5. Hasil Rekaman & Pembaruan Aplikasi"
        >
          <ul className="list-disc space-y-1.5 pl-5 text-xs text-[#CBD5E1]">
            <li>
              Semua hasil rekaman `.mp4` dan screenshot `.png` bisa dilihat di menu <strong>Recordings</strong>, lengkap dengan tombol <strong>Open Folder</strong> untuk membuka Windows Explorer.
            </li>
            <li>
              Untuk update otomatis dari GitHub Releases, masukkan nama repo GitHub Anda (contoh: <code>username/AryoMirror</code>) di menu <strong>Settings</strong> lalu klik <strong>Check for Updates</strong>.
            </li>
          </ul>
        </GuideSection>
      </div>

      <GuideSection
        icon={<HelpCircle className="h-4 w-4 text-[#14B8A6]" />}
        title="6. Solusi Masalah Umum"
      >
        <div className="grid grid-cols-1 gap-3 text-xs md:grid-cols-2">
          <div className="rounded-lg bg-[#0F172A]/70 p-3">
            <div className="font-semibold text-[#F8FAFC]">Status Unauthorized</div>
            <p className="mt-1 text-[#94A3B8]">
              Buka kunci layar HP, cabut-pasang kabel USB, lalu tekan <strong>Izinkan</strong> pada pop-up RSA debugging.
            </p>
          </div>
          <div className="rounded-lg bg-[#0F172A]/70 p-3">
            <div className="font-semibold text-[#F8FAFC]">Layar Tampil Tapi Tidak Bisa Diklik</div>
            <p className="mt-1 text-[#94A3B8]">
              Khusus Xiaomi/OPPO/Vivo, aktifkan <strong>USB Debugging (Security Settings)</strong> di Opsi Pengembang.
            </p>
          </div>
        </div>
      </GuideSection>

      <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-amber-500/30 bg-amber-500/10 p-5">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-amber-500/20 text-amber-300">
            <Heart className="h-5 w-5" />
          </div>
          <div>
            <h4 className="text-sm font-semibold text-[#F8FAFC]">
              Dukung Pengembangan AryoMirror
            </h4>
            <p className="text-xs text-[#CBD5E1]">
              Merasa terbantu dengan AryoMirror? Dukung pengembang melalui Saweria di{" "}
              <span className="font-mono text-amber-300">https://saweria.co/aryocoding</span>.
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={() => void openSupportUrl()}
          className="inline-flex items-center gap-2 rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-slate-950 transition-colors hover:bg-amber-400"
        >
          <span>Traktir di Saweria</span>
          <ExternalLink className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

function GuideSection({
  icon,
  title,
  children,
}: {
  icon: React.ReactNode;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <section className="rounded-xl border border-slate-800 bg-[#1E293B] p-5">
      <div className="mb-3 flex items-center gap-2">
        {icon}
        <h4 className="text-sm font-semibold text-[#F8FAFC]">{title}</h4>
      </div>
      {children}
    </section>
  );
}
