# Demon Slayer Counterfeit — Proyek Aljabar Linear (Bab 3: Ruang Vektor Euclidean)

**Demon Slayer Counterfeit** adalah game aksi *rogue-like manual melee* bergaya *20 Minutes Till Dawn* yang dikembangkan dari starter kit **Vector Valley** untuk mata kuliah **Aljabar Linear Praktikum (`25TI2103`) — Bab 3: Ruang Vektor Euclidean** (*Elementary Linear Algebra*, Howard Anton).

Game ini berjalan di peramban menggunakan **Rust + WebAssembly (WASM)** untuk simulasi dan matematika vektor, **WebGL2 2D Raycasted Shadows & Bloom Shaders** untuk rendering piksel (*pixel art* `16x16` tile / `32x32` karakter), **Web Audio API** untuk SFX prosedural, serta **Axum + SQLite (Argon2id)** di sisi server untuk persistensi progres pemain.

| Atribut | Keterangan |
| :--- | :--- |
| **Mata Kuliah** | Aljabar Linear (Praktikum) / *Linear Algebra (Practicum)* |
| **Kode / SKS / Sifat** | `25TI2103` • 1 SKS • Wajib • Semester III (Kelompok: Multimedia) |
| **Program Studi / Jurusan** | Sarjana Terapan (D4) Teknik Informatika — Teknik Komputer & Informatika |
| **Mahasiswa** | Sulthan Faazaa Akbar Riyandoro (`251524088`) |
| **Akun Default Ter-Seed** | Username: **`DSC`** • Password: **`0216`** *(tersimpan aman dengan hash Argon2id di `server/game.db`)* |

---

## 1. Fitur Utama

### Kepatuhan Rubrik Aljabar Linear (Bab 3)
- **6 Fungsi Wajib di `game_wasm/src/linalg.rs`**: `Vec2::dot`, `Vec2::norm`, `Vec2::normalize`, `Vec2::project_onto`, `Vec2::slide_along_wall`, dan `trainer_can_see` — seluruh 3 uji unit bawaan lulus 100% tanpa mengubah blok `#[cfg(test)]`.
- **Fisika & Mekanik Berbasis Vektor di `game_wasm/src/lib.rs`**:
  - *Wall Sliding Collision* (`Vec2::slide_along_wall`) pada dinding kuil, batu, dan pohon pinus (`Tile 1`).
  - *Frozen Mist / Ice Ground* (`Tile 2`): mempertahankan momentum dan menginterpolasi vektor kecepatan.
  - *Blood Demon Gust / Wind Zone* (`Tile 3`): penjumlahan vektor gaya dorong konstan $\mathbf{w} = (w_x, w_y)$.
  - *Demon Patrol & Line-of-Sight* (`trainer_can_see`): iblis berpatroli mengikuti vektor arah ternormalisasi, mendeteksi Tanjiro dalam kerucut pandang (menampilkan tanda **`!`** merah dan menambah `spotted_count`).
  - *Manual 3-Swing Sword Cone* (`trainer_can_see` + Dot Product), *Opening Thread* (*Sukima no Ito*) critical finisher, dan *Olfactory Sense* directional scent vectors.
  - **Vector Debug Overlay + Live Math HUD (`V`)**: menampilkan panah vektor $\mathbf{v}$, $\hat{\mathbf{a}}$, kerucut FOV iblis, medan vektor angin $\mathbf{w}$, normal dinding $\mathbf{n}$, $\text{proj}_{\mathbf{n}}(\mathbf{v})$, dan $\mathbf{v}_{\text{slide}}$ secara *real-time*.
- **Migrasi SQLite Idempoten (`migrations/02_add_stats.sql`)**: menambah 10 kolom statistik & progres (`spotted_count`, `distance_walked`, `demons_slain`, `player_level`, `player_exp`, `stat_points`, `skill_points`, `highest_stage`, `stats_json`, `skills_json`) dengan pengecekan `pragma_table_info('player_saves')` di `server/src/main.rs` agar server aman di-restart berkali-kali.

### Gameplay & Pipeline Visual/Audio
- **Stage 1 Playable — *Moonlit Forest: Survive Until Dawn*** (Timer 03:00 dengan 4 gelombang Stalker, Feral, dan Brute Demon) + Hub Level Select untuk Stage 1–10.
- **5 Stat Lore-Accurate** (*Olfactory Sense, Swordsmanship, Total Concentration, Agility, Willpower*) & **Skill Tree 2 Cabang** (*8 Breathing Skills*: Water Breathing Form I–X + Hinokami Kagura: Dance, maksimal 3 terpasang di `Q`, `E`, `R`) + tab *Support Corps (Coming Soon)*.
- **WebGL2 Multi-Pass 2D Pipeline**: *2D Raycasted Shadows* dari *occluder map* dinding, cahaya titik dinamis (lentera kuil, aura Nichirin/Water/Hinokami), *Emissive Bloom*, dan gradasi warna malam ke fajar (*Night-to-Dawn*).
- **Modular Drop-In Asset System (`public/assets/manifest.json`)**: standar grid terkunci `32x32` karakter/iblis dan `16x16` *tile*; cukup jatuhkan berkas PNG ke `public/assets/` untuk langsung mengganti *placeholder pixel art* prosedural tanpa mengubah kode.

---

## 2. Struktur Proyek

```text
.
├── migrations/
│   ├── 01_init.sql             # Skema SQLite awal (users, player_saves)
│   └── 02_add_stats.sql        # Migrasi kolom statistik & progres Demon Slayer
├── game_wasm/
│   ├── Cargo.toml
│   └── src/
│       ├── linalg.rs           # 6 fungsi vektor Bab 3 & 3 unit test asli
│       └── lib.rs              # Engine Demon Slayer Counterfeit (WASM)
├── server/
│   ├── Cargo.toml
│   ├── game.db                 # Basis data SQLite terverifikasi (akun DSC / 0216)
│   └── src/
│       └── main.rs             # Backend Axum + Argon2id + migrasi idempoten
├── public/
│   ├── index.html              # Antarmuka 16:9 Taisho dark fantasy
│   ├── css/style.css           # Styling HUD, Hub, Character & Skill Tree Modal
│   ├── assets/manifest.json    # Manifest drop-in spritesheet 32x32 & tileset 16x16
│   ├── shaders/
│   │   ├── lighting.frag.glsl  # WebGL2 2D Raycasted Shadows & Dynamic Point Lights
│   │   └── post.frag.glsl      # WebGL2 Emissive Bloom & Night-to-Dawn Grading
│   ├── js/
│   │   ├── config.js           # Registry Level 1-10, 5 Stat, 8 Skill, Support Preview
│   │   ├── assets.js           # AssetManager + Pixel-Art Placeholder Generator
│   │   ├── audio.js            # Procedural Web Audio Retro SFX Synthesizer
│   │   ├── renderer.js         # Multi-pass WebGL2 Renderer + Vector Debug Overlay
│   │   └── main.js             # Controller Login, Hub, Loop Game, Input & Modal
│   └── pkg/                    # Output kompilasi wasm-pack
└── docs/                       # Panduan instalasi & Jobsheet Bab 3
```

---

## 3. Cara Menjalankan Proyek

### Langkah 1: Uji Unit Matematika Vektor (`cargo test`)
```bash
cd game_wasm
cargo test
```
Pastikan seluruh uji unit lulus (`test result: ok. 3 passed; 0 failed`).

### Langkah 2: Kompilasi ke WebAssembly (`wasm-pack`)
```bash
wasm-pack build --target web --out-dir ../public/pkg
```

### Langkah 3: Jalankan Server Axum + SQLite
```bash
cd ../server
cargo run
```
Buka **`http://localhost:3000`** di peramban PC. Masuk menggunakan akun default **`DSC`** / **`0216`** (atau buat akun baru), lalu pilih **Stage 1: Moonlit Forest**.

### Kontrol Permainan (PC)
- **`W/A/S/D` atau Panah**: Gerak 8 arah (ternormalisasi)
- **Mouse**: Arahkan pedang Nichirin 360°
- **Klik Kiri / Tahan LMB (atau `J`)**: 3-Swing Manual Nichirin Combo (klik sesuai ritme memberi bonus presisi)
- **`Space` / `Shift`**: Breathing Dash (*i-frames*)
- **`Q` / `E`**: Active Breathing Skills • **`R`**: Ultimate Skill (100% ULT)
- **`C` / `Tab`**: Character Stats & Breathing Skill Tree Modal (otomatis menjeda game)
- **`V`**: Toggle Linear Algebra Vector Debug Overlay & Live Math Telemetry HUD
- **`Esc`**: Pause Menu & Save ke SQLite

---

## 4. Penjelasan Modifikasi Vektor Bab 3 (Untuk Jobsheet Isian 5.1)

Pada proyek **Demon Slayer Counterfeit**, seluruh empat opsi tantangan vektor Bab 3 diintegrasikan ke dalam mekanik survival *rogue-like* di `game_wasm/src/lib.rs` dan divisualisasikan langsung melalui overlay tombol **`V`**. Mekanik pergerakan menerapkan normalisasi vektor input dan arah bidik kursor ($\hat{\mathbf{u}} = \mathbf{u}/\|\mathbf{u}\|$), interpolasi inersia di *Frozen Mist* (`Tile 2`), penjumlahan vektor gaya dorong konstan $\mathbf{v}' = \mathbf{v} + \mathbf{w}$ pada *Blood Demon Gust* (`Tile 3`), serta *wall sliding collision* menggunakan proyeksi ortogonal $\mathbf{v}_{\text{slide}} = \mathbf{v} - \text{proj}_{\mathbf{n}}(\mathbf{v})$ pada rintangan kuil dan pohon (`Tile 1`). Patroli iblis, deteksi *Line-of-Sight* (tanda **`!`** merah), dan area tebasan kipas manual pedang Nichirin dihitung menggunakan norma Euclidean $\|\mathbf{d}\|$ dan hasil kali titik $\hat{\mathbf{d}} \cdot \hat{\mathbf{f}} \ge \cos(\text{FOV}/2)$ melalui fungsi `trainer_can_see`, dilengkapi vektor target *Opening Thread* ($\mathbf{d} = \mathbf{p}_{\text{demon}} - \mathbf{p}_{\text{tanjiro}}$) untuk serangan *Critical Finisher*. Seluruh vektor aktif ($\mathbf{v}$, $\hat{\mathbf{a}}$, kerucut FOV, medan angin $\mathbf{w}$, $\mathbf{n}$, $\text{proj}_{\mathbf{n}}(\mathbf{v})$, dan $\mathbf{v}_{\text{slide}}$) beserta metrik `spotted_count` dan `distance_walked` telah diuji lulus unit test `cargo test`, terkompilasi ke WebAssembly, dan tersimpan secara persisten di SQLite (`server/game.db`).
