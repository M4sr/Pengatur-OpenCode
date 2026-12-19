# Pengatur OpenCode

Aplikasi native **Bahasa Indonesia** untuk mengatur provider, model, dan API key
[OpenCode](https://opencode.ai) secara all-in-one — tanpa berkas perantara,
tanpa mengedit JSON manual. Tersedia untuk **Linux Mint** dan **Windows**.

![Tampilan terang](docs/tampilan-terang.png)
![Tampilan gelap](docs/tampilan-gelap.png)

## Fitur

- **Deteksi otomatis** saat dibuka: lokasi konfigurasi OpenCode, format
  OpenCode 1 (V1) atau 2 (V2), provider + model terpasang, API key lama
  (tersamar), key tersimpan dari `/connect`, model default/kecil, versi
  OpenCode, status Node.js, dan OpenCode-Unlimited bila terpasang.
- **12 preset provider**: Inferway, OpenAI, OpenRouter, DeepSeek, Groq,
  Together, Mistral, xAI, Ollama lokal, LM Studio lokal, CLIProxyAPI, Kustom.
- **Provider kustom bebas**: tombol *Tambah Provider* (nama, ID, base URL,
  nama env key, petunjuk), bisa disimpan sebagai preset pribadi, diedit,
  dan dihapus. Provider kustom yang sudah ada di konfigurasi ikut terdeteksi.
- **Satu tombol Terapkan**: tempel API key → ambil model otomatis dari
  provider (tanpa CORS) → centang model + tandai default/kecil → konfigurasi
  ditulis langsung, provider lain utuh, berkas lama dicadangkan otomatis
  (`*.cadangan-<detik>`), lalu uji chat sekali dengan diagnosis manusiawi.
- **Ganti key bersih**: key lama dengan nama env yang sama diganti tepat satu
  baris/entri — termasuk key tersimpan `/connect` (`auth.json` / `auth list`)
  yang menang atas environment variable, dan snapshot OpenCode-Unlimited yang
  bisa memulihkan key lama. Tombol *Cabut* menghapus provider beserta key-nya.
- **Mode kompatibilitas model guest**: untuk Inferway otomatis menyala —
  variant reasoning OpenCode 2 dimatikan supaya model guest/gratis tidak
  menolak kontrol (`The requested control is not supported for this guest model`).
  Provider kustom punya saklarnya sendiri.
- **OpenCode-Unlimited**: terdeteksi (plugin, identity/shim, snapshot, watcher,
  proxy), snapshot dinetralkan saat Terapkan/Cabut, dan tombol
  *Nonaktifkan Unlimited sementara* mencari Node.js sendiri di semua lokasi
  umum (nvm/volta/fnm/mise/asdf/scoop/Chocolatey/Program Files) atau
  menonaktifkannya secara native bila Node tidak ada — data tidak dihapus.
- UI premium ungu terang/gelap, badge versi selalu terlihat, dashboard status,
  langkah terpandu 1-2-3, pencarian provider, riwayat penerapan + cadangan,
  panel Tentang dan panduan di dalam aplikasi.

API key hanya disimpan di komputermu (Linux: `~/.bashrc`; Windows: registry
`HKCU\Environment`) dan tidak dikirim ke mana pun selain provider pilihanmu
saat ambil model/uji chat.

## Pasang

Unduh dari halaman [Releases](../../releases):

- **Windows**: `Pengatur-OpenCode-<versi>-x64-setup.exe` — installer NSIS
  per-pengguna, tanpa hak admin; WebView2 diunduh otomatis bila belum ada.
  Installer belum ditandatangani digital, jadi SmartScreen mungkin muncul:
  klik *More info* → *Run anyway*.
- **Linux Mint**: `Pengatur-OpenCode-<versi>-amd64.deb` — klik dua kali →
  *Install Package*, lalu cari **Pengatur OpenCode** di menu aplikasi.

## Cara pakai

1. Buka aplikasi — deteksi otomatis berjalan.
2. Pilih provider (preset atau *Tambah Provider* untuk kustom).
3. Tempel API key, tekan *Ambil Model Otomatis*, centang model,
   tandai model default dan model kecil.
4. Tekan **Terapkan ke OpenCode**.
5. Buka terminal baru (Windows: PowerShell/CMD baru supaya env registry
   terbaca), jalankan `opencode`, ketik `/models`.

Ganti key provider terpasang: di panel deteksi tekan *Ganti key / model*,
tempel key baru, Terapkan — key lama terganti bersih di semua tempat.

## Lokasi berkas yang dibaca/ditulis

| | Linux Mint | Windows |
|---|---|---|
| Konfigurasi OpenCode | `~/.config/opencode/` | `%USERPROFILE%\.config\opencode\` (cadangan `%APPDATA%\opencode\`) |
| `auth.json` | `~/.local/share/opencode/` | `%USERPROFILE%\.local\share\opencode\` (cadangan `%LOCALAPPDATA%\opencode\`) |
| API key (env) | `~/.bashrc` (+`~/.profile`) | registry `HKCU\Environment` |
| Preset kustom + riwayat | `~/.config/pengatur-opencode/` | `%USERPROFILE%\.config\pengatur-opencode\` |

## Bangun dari sumber

Butuh Rust stable dan dependensi Tauri 2 untuk platformmu.

```bash
# Tes backend
cd src-tauri && cargo test

# Linux Mint (.deb)
cargo build --release && cd .. && bash kemas.sh

# Windows (installer NSIS, di mesin Windows)
npx --yes @tauri-apps/cli@^2 build --bundles nsis
```

Rilis resmi dibangun otomatis oleh GitHub Actions
(`.github/workflows/release.yml`) setiap tag `v*`: job Linux membuat `.deb`,
job Windows membuat installer NSIS, lalu keduanya dilampirkan ke GitHub Release.

## Lisensi

[MIT](LICENSE)
