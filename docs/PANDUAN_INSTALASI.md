# Panduan Instalasi Prasyarat - Vector Valley

Sebelum mulai mengerjakan **Starter Kit Bab 3 (Vector Valley)**, pastikan seluruh perangkat lunak wajib di bawah ini sudah terpasang di laptopmu.

---

## Ringkasan Prasyarat

| Kategori | Nama Perangkat Lunak | Status | Kegunaan |
| :--- | :--- | :--- | :--- |
| **Build Tools C/C++** | MSVC Build Tools (Windows) / Xcode CLT (macOS) / `build-essential` (Linux) | **Wajib** | Penautan program Rust dan kompilasi SQLite dengan fitur `bundled` pada `rusqlite` |
| **Toolchain Rust** | **Rustup (`rustc` & `cargo`)** | **Wajib** | Menjalankan uji dengan `cargo test` dan server dengan `cargo run` |
| **Target Kompilasi** | **`wasm32-unknown-unknown`** (via `rustup`) | **Wajib** | Target kompilasi kode Rust menjadi WebAssembly (`.wasm`) |
| **Pengemas WASM** | **`wasm-pack`** | **Wajib** | Mengemas hasil kompilasi Rust menjadi modul JavaScript dan WASM untuk peramban |
| **Kontrol Versi** | **Git** | **Wajib** | `git clone https://github.com/kyeiki/25ti2103-alin.git` (pengumpulan & penilaian via Microsoft Teams) |
| **Peramban** | Chrome / Edge / Firefox / Safari versi terbaru | **Wajib** | Menjalankan game WebAssembly di `http://localhost:3000` |
| **Editor Kode** | **VS Code** + ekstensi `rust-analyzer` | **Disarankan** | Pelengkapan otomatis, pemeriksaan tipe data, dan deteksi kesalahan Rust |
| **Penampil Basis Data** | **DB Browser for SQLite** (atau ekstensi VS Code *SQLite Viewer*) | **Opsional** | Memeriksa isi tabel `users` dan `player_saves` di `server/game.db` |

> **Komponen yang tidak perlu diunduh secara manual**
> - **SQLite:** SQLite dikompilasi secara otomatis karena server memakai `rusqlite` dengan fitur `bundled`.
> - **Node.js / npm:** Server Axum menyajikan `public/index.html` langsung ke peramban.
> - **Pustaka Rust (`axum`, `tokio`, `wasm-bindgen`, `serde`, `rusqlite`) & `wasm-opt`:** Akan diunduh otomatis oleh Cargo dan `wasm-pack` saat kompilasi pertama. **Pastikan koneksi internet aktif.**

---

## Panduan Instalasi per Sistem Operasi

### 1. Windows (10 / 11 - 64-bit)

#### Langkah 1 - Microsoft C++ Build Tools (Wajib)
Rust di Windows dan pustaka `rusqlite` (`bundled`) membutuhkan linker MSVC dan Windows SDK.
1. Unduh **Build Tools for Visual Studio**: [visualstudio.microsoft.com/visual-cpp-build-tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
2. Jalankan installer, lalu centang beban kerja **"Desktop development with C++"** *(pastikan Windows 10/11 SDK ikut tercentang di panel kanan)*.
3. Klik **Install** dan tunggu hingga pemasangan selesai *(perlu ruang penyimpanan sekitar 4-6 GB)*.

*(Tips: Jika kamu langsung menjalankan `rustup-init.exe` sebelum memasang Build Tools, installer Rust akan menawarkan pemasangan Visual Studio C++ Build Tools secara otomatis).*

#### Langkah 2 - Rust & Cargo (`rustup`)
1. Unduh `rustup-init.exe` (64-bit) dari [rustup.rs](https://rustup.rs/).
2. Jalankan `rustup-init.exe`, lalu tekan `Enter` untuk memilih opsi default (**`1) Proceed with standard installation`**).
3. Setelah selesai, **tutup dan buka ulang Terminal** (PowerShell / Command Prompt / Git Bash).

#### Langkah 3 - Target WASM & `wasm-pack`
Buka terminal baru lalu jalankan:
```powershell
rustup target add wasm32-unknown-unknown
```
Lalu pasang **`wasm-pack`** (pilih salah satu cara):
- **Cara A (Installer resmi, cara tercepat):** Unduh dan jalankan `wasm-pack-init.exe` dari halaman resmi [wasm-bindgen.github.io/wasm-pack/installer/](https://wasm-bindgen.github.io/wasm-pack/installer/).
- **Cara B (Kompilasi melalui Cargo, sekitar 2-5 menit):**
  ```powershell
  cargo install wasm-pack
  ```

#### Langkah 4 - Git
Unduh dan pasang **Git for Windows** dari [git-scm.com/downloads](https://git-scm.com/downloads) (otomatis menyertakan **Git Bash**).

---

### 2. macOS (Apple Silicon M1/M2/M3/M4 & Intel)

1. **Xcode Command Line Tools (Wajib):**
   ```bash
   xcode-select --install
   ```
2. **Rust & Cargo (`rustup`):**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
   Pilih opsi `1` (default), lalu muat ulang `PATH`:
   ```bash
   source "$HOME/.cargo/env"
   ```
3. **Target WASM & `wasm-pack`:**
   ```bash
   rustup target add wasm32-unknown-unknown
   curl https://wasm-bindgen.github.io/wasm-pack/installer/init.sh -sSf | sh
   ```
   *(Jika `init.sh` gagal karena arsitektur atau jaringan, gunakan `cargo install wasm-pack`)*.
4. **Git:** Biasanya sudah ikut terpasang bersama Xcode Command Line Tools (`git --version`), atau bisa diunduh di [git-scm.com/downloads](https://git-scm.com/downloads).

---

### 3. Linux (Ubuntu / Debian & WSL2)

1. **Kompilator C dan Dependensi Sistem (Wajib):**
   ```bash
   sudo apt update
   sudo apt install -y build-essential pkg-config curl git
   ```
   *(Jika nantinya memilih `cargo install wasm-pack` dari kode sumber, tambahkan juga `libssl-dev` pada perintah `apt install` di atas).*
2. **Rust & Cargo (`rustup`):**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source "$HOME/.cargo/env"
   ```
3. **Target WASM & `wasm-pack`:**
   ```bash
   rustup target add wasm32-unknown-unknown
   curl https://wasm-bindgen.github.io/wasm-pack/installer/init.sh -sSf | sh
   ```
   *(Alternatif untuk mengompilasi lewat Cargo: `cargo install wasm-pack`)*.

---

## Perangkat Lunak Tambahan

1. **Visual Studio Code:** [code.visualstudio.com](https://code.visualstudio.com/)
   - Buka menu **Extensions** (`Ctrl+Shift+X` / `Cmd+Shift+X`), lalu pasang:
     - **rust-analyzer** (`rust-lang.rust-analyzer`) - membantu memeriksa kesalahan dan tipe data Rust sebelum kompilasi.
     - **SQLite Viewer** (`qwtel.sqlite-viewer`) - melihat isi berkas `server/game.db` langsung di VS Code.
2. **DB Browser for SQLite:** [sqlitebrowser.org/dl](https://sqlitebrowser.org/dl/)
   - Aplikasi GUI ringan untuk membuka berkas `server/game.db` dan memverifikasi hasil migrasi tabel `player_saves`.

---

## Verifikasi Instalasi

Buka **terminal baru**, lalu jalankan perintah berikut untuk memastikan semua komponen siap dipakai:

```bash
git --version
rustc --version
cargo --version
rustup target list --installed
wasm-pack --version
```

**Keluaran yang diharapkan**
- `git`, `rustc`, `cargo`, dan `wasm-pack` masing-masing menampilkan nomor versi tanpa kesalahan.
- `rustup target list --installed` menampilkan `wasm32-unknown-unknown` di dalam daftarnya.

---

## Pemeriksaan Awal Proyek

Cargo memerlukan koneksi internet untuk mengunduh dependensi saat pemeriksaan pertama. Jalankan perintah berikut untuk memeriksa kedua paket Rust.

```bash
git clone https://github.com/kyeiki/25ti2103-alin.git
cd 25ti2103-alin/game_wasm
cargo check --tests

cd ../server
cargo check
```

Jika kedua perintah `cargo check` selesai tanpa kesalahan, lingkungan kerjamu sudah siap untuk mulai mengisi `game_wasm/src/linalg.rs`.

---

## Pemecahan Masalah Umum

- **`'cargo'` atau `'wasm-pack'` tidak dikenali di terminal:**
  Tutup semua jendela terminal dan VS Code, lalu buka lagi agar `PATH` terbaru terbaca. Di Windows pastikan folder `%USERPROFILE%\.cargo\bin` ada; di macOS/Linux pastikan `~/.cargo/bin` ada di `$PATH`.
- **Error `linker 'link.exe' not found` saat `cargo test` atau `cargo run` di Windows:**
  **Microsoft C++ Build Tools** belum terpasang atau beban kerja **"Desktop development with C++"** belum dicentang saat instalasi Visual Studio Build Tools.
- **Pesan `WASM belum dikompilasi.` saat membuka `http://localhost:3000`:**
  Pastikan modul WASM tersedia di folder `public/pkg/` dengan menjalankan perintah berikut dari folder utama proyek.
  ```bash
  cd game_wasm
  wasm-pack build --target web --out-dir ../public/pkg
  ```
- **Pesan `Eksekusi WASM terhenti.` di bawah area permainan:**
  Pesan ini dapat muncul jika masih ada fungsi bertanda `todo!()` di `game_wasm/src/linalg.rs`. Lengkapi keenam fungsi dan pastikan semua uji unit lulus dengan `cargo test`, lalu jalankan ulang `wasm-pack build`.
