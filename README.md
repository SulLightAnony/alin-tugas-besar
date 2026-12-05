# Demon Slayer Counterfeit 2.0 — Mount Fujikasane (Aljabar Linear Bab 3)

**Demon Slayer Counterfeit 2.0** adalah game aksi taktis *top-down pixel-art* berlatar ujian **Final Selection — Mount Fujikasane Forest** yang dibangun di atas starter kit **Vector Valley** untuk mata kuliah **Aljabar Linear Praktikum (`25TI2103`) — Bab 3: Ruang Vektor Euclidean** (*Elementary Linear Algebra*, Howard Anton).

Mesin simulasi dan matematika vektor berjalan sepenuhnya di **Rust + WebAssembly (WASM)**, dipadukan dengan pipeline **WebGL2 2D Raycasted Shadows, Volumetric Dawn Sunbeams, Persistent 10-Minute Blood Decals, & Emissive Bloom**, sintesis SFX prosedural **Web Audio API**, serta backend **Axum + SQLite (Argon2id)** dengan persistensi penuh profil, level skill, statistik rubrik, dan pengaturan kontrol *custom*.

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
- **6 Fungsi Wajib di `game_wasm/src/linalg.rs`**: `Vec2::dot`, `Vec2::norm`, `Vec2::normalize`, `Vec2::project_onto`, `Vec2::slide_along_wall`, dan `trainer_can_see` — seluruh 3 uji unit bawaan lulus 100% tanpa menyentuh blok `#[cfg(test)]`.
- **Fisika & Mekanik Berbasis Vektor di `game_wasm/src/lib.rs`**:
  - **Wall Sliding Collision (`Vec2::slide_along_wall`)**: meluncur halus sejajar rintangan padat (`Tile 1`) di seluruh hutan `128x128` tile (tebing wisteria, pohon pinus, dinding kuil dan rumah).
  - **Frozen Lake Physics (`Tile 2`)**: permukaan danau es mempertahankan momentum saat tombol dilepas dan menginterpolasi vektor kecepatan secara halus saat arah berubah.
  - **Demon Patrol, FOV & Reactive AI (`trainer_can_see`)**: iblis berpatroli dan mengintai dengan vektor arah satuan (`Vec2::normalize`), mengevaluasi deteksi garis pandang secara ketat (menambah `spotted_count`), serta mengevaluasi busur serangan *melee* dan *Stealth Red Thread*.
  - **Vector Debug Telemetry (`V` / `F3`)**: menampilkan panah vektor kecepatan $\mathbf{v}$, vektor bidik $\hat{\mathbf{a}}$, kerucut FOV iblis, normal dinding $\mathbf{n}$, $\text{proj}_{\mathbf{n}}(\mathbf{v})$, $\mathbf{v}_{\text{slide}}$, status *Active/Sleeping Buffer*, serta penghitung `spotted_count` dan `distance_walked`.
- **Migrasi SQLite Idempoten (`migrations/02_add_stats.sql`)**: mempertahankan `01_init.sql` utuh dan menambahkan 11 kolom progres (`spotted_count`, `distance_walked`, `demons_slain`, `player_level`, `player_exp`, `stat_points`, `skill_points`, `highest_stage`, `stats_json`, `skills_json`, `keybinds_json`) secara idempoten melalui pengecekan `pragma_table_info('player_saves')` di `server/src/main.rs`.

### Fitur Permainan 2.0 (Mount Fujikasane — 00:00 hingga 06:00)
- **Seamless Open-World `128x128` Forest (`8x8` Chunks)**: langsung masuk dari layar Login ke Hutan Mount Fujikasane tanpa menu hub; dilengkapi 3 bangunan yang dapat dimasuki (*smooth roof fade*), 3-layer parallax (`0.85x` / `1.0x` / `1.22x`), 16 lentera dinamis, 8 herba penyembuh, dan buffer logika aktif yang menjaga performa stabil 60 FPS.
- **Tactical Posture, Parry & Execution Combat**: Light (`1.0x`), Heavy (`2.5x`), Dash-Light (`1.5x`), Dash-Heavy (`3.0x`), Lock-On (`MMB`/`Tab`), Guard/Block berbasis rasio `ATK/DEF`, `0.30s` **Perfect Parry** dengan `50ms` hit-stop, kilau telegraf khusus malam hari (`< 05:00`), **Clean Decapitation** (`0.25x` slow-motion + `1.22x` camera zoom + crimson grade), **Neck-Cutting Struggle** (spam klik tanpa slow-motion), serta **Stealth Red Thread** melengkung menghindari dinding & kerucut FOV.
- **05:00 Teoni Boss Duel**: pertarungan murni 1v1 melawan **Teoni, the Hand Demon** dengan 4 pola serangan unik (*Multi-Arm Flurry Barrage*, *Subterranean Extending Arm Grab*, *Dual-Palm Crushing Slam*, *Sweeping Tentacle-Arm Whip*) dan jam tertahan di `05:59` hingga Teoni dikalahkan untuk memicu fajar `06:00`.
- **English Story Dialogue Engine**: efek *typewriter*, 1-klik selesai / klik kedua lanjut, tahan klik `>= 0.6s` dengan cincin progres *skip*, tombol *Auto-Next*, jeda jam otomatis, dan pertukaran *emotion portrait* otomatis (`opening`, `teoni`, `victory`).
- **5 Stat Lore-Accurate, Skill Tree `Lv. 1 -> Lv. 5` & Hinokami Kagura Morph**: *Olfactory Sense*, *Swordsmanship*, *Total Concentration*, *Footwork*, dan *Steel Body*; seluruh 8 Breathing Skills dapat ditingkatkan hingga `Lv. 5` ditambah pasif **Breath Endurance** (`Lv. 0 -> Lv. 5`). Mengaktifkan **Hinokami Kagura (`R`)** mengubah seluruh serangan dasar DAN ke-6 Active Skills terpasang menjadi jurus Sun Breathing (*Clear Blue Sky*, *Raging Sun*, *Burning Bones, Summer Sun*, *Fire Wheel*, *Solar Heat Haze*, *Beneficent Radiance*) dengan Burn DoT, `+40% ATK_skill`, serta cahaya api dinamis.
- **Customizable Main + Alternative Keybinds**: seluruh aksi kontrol dapat diubah ke tombol keyboard atau tombol mouse dan tersimpan lokal serta ke kolom `keybinds_json` SQLite.

---

## 2. Struktur Proyek

```text
.
├── migrations/
│   ├── 01_init.sql             # Skema SQLite awal (users, player_saves — tidak diubah)
│   └── 02_add_stats.sql        # Migrasi 11 kolom progres, skill, dan keybinds_json
├── game_wasm/
│   ├── Cargo.toml
│   └── src/
│       ├── linalg.rs           # 6 fungsi vektor Bab 3 & 3 unit test asli (tidak diubah)
│       └── lib.rs              # Engine Demon Slayer Counterfeit 2.0 (WASM)
├── server/
│   ├── Cargo.toml
│   ├── game.db                 # Basis data SQLite terverifikasi (akun DSC / 0216)
│   └── src/
│       └── main.rs             # Backend Axum + Argon2id + migrasi idempoten
├── public/
│   ├── index.html              # Antarmuka 16:9 pixel-art, HUD, Dialogue, Modals
│   ├── css/style.css           # Styling retro pixel-art (tanpa border-radius/blur)
│   ├── assets/manifest.json    # Manifest drop-in spritesheet 32x32, tileset 16x16, portraits 48x48
│   ├── shaders/
│   │   ├── lighting.frag.glsl  # WebGL2 2D Raycasted Shadows & Dynamic Point Lights
│   │   └── post.frag.glsl      # WebGL2 Emissive Bloom, Night-to-Dawn Beams & Crimson Grade
│   ├── js/
│   │   ├── config.js           # Registry 5 Stat, 8 Skill + Sun Morphs, Breath Endurance, Support Corps
│   │   ├── keybinds.js         # Customizable Main + Alternative Keybind Manager
│   │   ├── assets.js           # AssetManager + Pixel-Art Sprite & Emotion Portrait Generator
│   │   ├── dialogue.js         # English Dialogue Engine (Typewriter, Hold-Skip, Auto-Next)
│   │   ├── audio.js            # Procedural Web Audio Retro SFX Synthesizer
│   │   ├── renderer.js         # Multi-pass WebGL2 Renderer, 1024-Slot Blood Ring Buffer & Debug Overlay
│   │   └── main.js             # Controller Login, 60 FPS Loop, Input, Dialogue & Modals
│   └── pkg/                    # Output kompilasi wasm-pack
└── docs/                       # Panduan instalasi, Jobsheet Bab 3 & Master Design Roadmap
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
Buka **`http://localhost:3000`** di peramban PC. Masuk menggunakan akun default **`DSC`** / **`0216`** (atau buat akun baru) untuk langsung masuk ke Hutan Mount Fujikasane pada `00:00`.

### Kontrol Default (Dapat Dikustomisasi Main + Alt di Menu Pause `Esc`)
- **`W/A/S/D` atau Panah**: Gerak 8 arah ternormalisasi
- **`LMB` / `J`**: Light Attack (`1.0x`), Execution saat musuh *Posture Broken*, atau spam *Neck-Cutting Struggle*
- **`RMB` / `K`**: Heavy Attack (`2.5x`, atau `3.0x` pasca-Dash)
- **`F` / `Shift`**: Context Guard & `0.30s` Perfect Parry (juga memanen Herba jika berada di dekatnya dan aman)
- **`E`**: Interaksi khusus Herba / Pintu
- **`Space` / `L`**: Breathing Dash (*i-frames*)
- **`MMB` / `Tab`**: Lock-On Target Toggle
- **`1` / `Q` & `2` / `C`**: Active Breathing Skills • **`R` / `3`**: Ultimate Skill (`100%` ULT)
- **`I` / `U`**: Character Stats & Breathing Skill Tree (`Lv. 1 -> Lv. 5`)
- **`V` / `F3`**: Toggle Linear Algebra Vector Debug Overlay & Live Math Telemetry
- **`Esc` / `P`**: Pause Menu, Pengaturan Keybinds, & Save ke SQLite

---

## 4. Penjelasan Modifikasi Vektor Bab 3 — Isian 5.1

Proyek Demon Slayer Counterfeit 2.0 mengimplementasikan tiga opsi modifikasi vektor Bab 3 secara terpadu di dalam `game_wasm/src/lib.rs` beserta lapisan visualisasi di `public/js/renderer.js` dan `public/js/assets.js`, yaitu Opsi 2 NPC Patroli, Opsi 3 Custom Map dan Obstacle, serta Opsi 4 Visualisasi Vektor dan Sprite. Pada Opsi 2, setiap iblis berpatroli antar dua titik koordinat dengan memperbarui vektor arah satuan melalui `Vec2::normalize`, memisahkan posisi antar iblis melalui penjumlahan vektor repulsi sesuai Bab 3.1 Howard Anton, serta memanfaatkan fungsi `trainer_can_see` berlandaskan norma Euclidean dan hasil kali titik Bab 3.2 untuk kerucut penglihatan iblis, evaluasi busur tebasan pedang Nichirin, hingga perhitungan jalur lengkung Stealth Red Thread yang menghindari dinding dan bidang pandang musuh. Pada Opsi 3, peta arena diperluas menjadi hutan terbuka Mount Fujikasane berukuran 128 kali 128 tile yang terbagi dalam 8 kali 8 chunk aktif dengan rintangan dinding padat Tile 1, permukaan danau beku Tile 2 yang mempertahankan momentum serta menginterpolasi vektor kecepatan saat pemain berbelok, serta tiga bangunan kayu Tile 5 yang dapat dimasuki dengan atap memudar otomatis, sedangkan seluruh tabrakan pemain maupun iblis terhadap dinding diredam melalui proyeksi ortogonal `Vec2::project_onto` dan `Vec2::slide_along_wall` sesuai Bab 3.3. Pada Opsi 4, seluruh vektor aktif seperti kecepatan pemain, arah bidik ternormalisasi, kerucut bidang pandang iblis, panah aroma musuh, proyeksi tabrakan dinding, dan garis Stealth Red Thread divisualisasikan secara waktu nyata melalui tombol `V` atau `F3` bersama sistem muat spritesheet 16x16 dan 32x32, potret emosi 48x48, serta shader WebGL2 2D Raycasted Shadows yang seluruhnya telah terverifikasi lulus uji unit `cargo test`, kompilasi `wasm-pack`, dan persistensi ganda di `server/game.db`.
