# Demon Slayer Counterfeit

**Demon Slayer Counterfeit** adalah permainan aksi-petualangan dua dimensi bergaya *Sekiro* yang dibangun menggunakan Rust WebAssembly, peladen Rust Axum, basis data SQLite, WebGL2 serta HTML5 Canvas 2D, dan Web Audio API. Seluruh simulasi vektor, logika pertarungan taktis berbasis postur, kecerdasan buatan musuh, sistem cuaca dinamis, dan persistensi progres pemain dirancang terintegrasi di atas fondasi matematis Aljabar Linear.

| Atribut Proyek | Keterangan |
| :--- | :--- |
| **Mata Kuliah** | Aljabar Linear Praktikum — Kode `25TI2103` |
| **Penyusun** | Sulthan Faazaa Akbar Riyandoro — NIM `251524088`, Kelas `2C-D4` |
| **Jurusan** | Jurusan Teknik Komputer dan Informatika, Politeknik Negeri Bandung |
| **Cakupan Materi** | **Bab 3:** Vektor, hasil kali titik, proyeksi ortogonal, dan garis pandang<br>**Bab 4:** Determinan matriks dua kali dua, rentang bidang, kebebasan linear, dan koordinat dalam basis terurut<br>**Bab 5:** Rantai Markov, matriks transisi stokastik kolom, distribusi stasioner, dan pencuplikan stokastik |
| **Akun Uji Bawaan** | Username `DSC` · Kata sandi `0216` — tersimpan aman menggunakan hash Argon2id pada `server/game.db` |

---

## 1. Gambaran Umum dan Integrasi Aljabar Linear

Arsitektur simulasi memisahkan tanggung jawab secara tegas antara modul komputasi Rust WebAssembly pada `game_wasm`, peladen API dan basis data pada `server`, serta lapisan penyaji grafis WebGL2 dan audio pada `public`. Pendekatan ini memastikan seluruh perhitungan vektor, matriks, dan probabilitas berjalan secara deterministik dan presisi pada sisi klien maupun saat uji unit otomatis.

Tiga bab Aljabar Linear diterapkan langsung sebagai mekanika inti permainan:

1. **Bab 3 — Ruang Vektor Euclidean:** Menggerakkan karakter dan patroli musuh dengan vektor satuan ternormalisasi, meredam tumbukan dinding melalui proyeksi ortogonal, memodelkan inersia pada permukaan danau es, serta mengevaluasi garis pandang musuh melalui hasil kali titik dan ambang kosinus.
2. **Bab 4 — Determinan, Span, dan Basis Terurut:** Mengimplementasikan teka-teki segel jembatan keluar menggunakan jimat vektor `A`, `B`, `C`, dan `D`, menguji apakah dua kolom matriks membentuk basis ruang dua dimensi, serta menghitung koordinat target menggunakan Aturan Cramer sesuai urutan kolom yang dipilih.
3. **Bab 5 — Rantai Markov dan Matriks Transisi:** Menggerakkan transisi aksi bertarung musuh dua keadaan dan perubahan cuaca dinamis tiga keadaan melalui perkalian matriks stokastik kolom terhadap vektor distribusi, sekaligus menghitung distribusi stasioner dan melakukan pencuplikan aksi secara stokastik.

---

## 2. Struktur Direktori Proyek

Seluruh kode sumber, migrasi basis data, dan aset runtime tersusun mandiri dalam struktur berikut:

```text
.
├── game_wasm/                          # Mesin simulasi permainan dan modul matematika Rust -> WebAssembly
│   ├── Cargo.toml                      # Manifest crate game_wasm dan dependensi serde / wasm-bindgen
│   ├── Cargo.lock                      # Pengunci versi dependensi kompilasi Rust yang konsisten
│   └── src/
│       ├── linalg.rs                   # Bab 3: normalisasi, dot product, proyeksi dinding, LOS + 3 uji unit
│       ├── basis.rs                    # Bab 4: determinan, uji span bidang, Aturan Cramer + 2 uji unit
│       ├── markov.rs                   # Bab 5: advance, stationary, pencuplikan stokastik + 4 uji unit
│       └── lib.rs                      # Simulasi utama permainan, pertarungan, AI, cuaca, jurus & peta hutan
├── migrations/                         # Berkas migrasi skema SQLite idempoten
│   ├── 01_init.sql                     # Skema awal tabel users dan player_saves
│   ├── 02_add_stats.sql                # Penambahan 11 kolom statistik, level, skill, dan keybinds_json
│   ├── 02b_player_vectors.sql          # Bab 4: tabel player_vectors dan kolom bridge_open
│   ├── 03_weather_and_battle.sql       # Bab 5: cuaca, will_power, player_catches, dan battle_logs
│   └── 04_save_slots.sql               # Tabel 20 slot penyimpanan manual per akun
├── server/                             # Peladen web Rust Axum dan lapisan persistensi SQLite
│   ├── Cargo.toml                      # Manifest crate server dengan Axum, Tokio, dan Rusqlite
│   ├── Cargo.lock                      # Pengunci versi dependensi peladen HTTP dan basis data
│   ├── game.db                         # Basis data SQLite dengan akun DSC ter-seed dan schema_migrations
│   └── src/
│       └── main.rs                     # Autentikasi Argon2id, migrasi idempoten, API simpan & sajian statis
├── public/                             # Antarmuka peramban WebGL2, Canvas 2D, dan Web Audio API
│   ├── index.html                      # Tata letak kanvas, HUD, pohon jurus, modal simpan, dan Developer Hub
│   ├── css/style.css                   # Lembar gaya piksel-art gelap berkontras tinggi
│   ├── assets/                         # Spritesheet karakter, potret Teoni, manifest audio & berkas suara
│   ├── shaders/                        # Shader GLSL bayangan 2D, refleksi air, darah instanced, dan bloom
│   ├── js/
│   │   ├── main.js                     # Pengendali loop 60 FPS, masukan pemain, dialog & panel Developer
│   │   ├── renderer.js                 # Penyaji grafis multi-pass WebGL2/Canvas 2D & overlay telemetri vektor
│   │   ├── audio.js                    # Pemutar audio hibrid berbasis manifest, spasial, dan cuaca
│   │   ├── focused_sense.js            # Mekanik ritme indra penciuman pada tombol T
│   │   ├── dialogue.js                 # Sistem dialog cerita dan adegan penutup fajar
│   │   ├── keybinds.js                 # Pengelola kontrol kustom tombol utama dan alternatif
│   │   ├── vector_preview.js           # Kanvas pratinjau kombinasi linear 2D untuk teka-teki Bab 4
│   │   ├── assets.js                   # Pemuat sprite piksel dan tekstur antarmuka
│   │   └── config.js                   # Konfigurasi stat, jurus Pernapasan Air & Hinokami Kagura
│   └── pkg/                            # Keluaran kompilasi wasm-pack untuk dimuat oleh public/js/main.js
└── README.md                           # Dokumentasi utama proyek dan referensi matematis
```

---

## 3. Prasyarat Perangkat dan Panduan Kompilasi

### Prasyarat Perangkat Lunak

Lingkungan pengembangan membutuhkan perangkat berikut terpasang pada sistem operasi:

- Kompilator **`rustc`** dan manajer paket **`cargo`** beserta rantai kompilasi C/C++ MSVC pada Windows
- Target kompilasi WebAssembly melalui perintah `rustup target add wasm32-unknown-unknown`
- Pengemas modul WebAssembly melalui perintah `cargo install wasm-pack`

### Langkah Kompilasi dan Menjalankan Aplikasi

Seluruh perintah dijalankan dari direktori akar proyek secara berurutan:

1. **Menjalankan seluruh uji unit Aljabar Linear:**

   ```bash
   cd game_wasm && cargo test --locked
   ```

   Pengujian akan mengeksekusi sembilan uji unit pada modul `linalg`, `basis`, dan `markov` hingga menghasilkan status `test result: ok. 9 passed; 0 failed`.

2. **Mengompilasi modul Rust ke WebAssembly:**

   ```bash
   cd game_wasm && wasm-pack build --target web --out-dir ../public/pkg
   ```

   Proses ini menghasilkan berkas biner `.wasm` beserta pengikat JavaScript di dalam `public/pkg/`.

3. **Menjalankan peladen HTTP Axum dan basis data SQLite:**

   ```bash
   cd server && cargo run --locked
   ```

   Peladen menerapkan migrasi SQLite secara otomatis, menyiapkan akun `DSC`, dan melayani aplikasi pada port `3000`.

4. **Membuka aplikasi di peramban:**

   Akses alamat `http://localhost:3000`, kemudian masuk menggunakan akun uji bawaan dengan username `DSC` dan kata sandi `0216` atau daftarkan akun baru melalui layar autentikasi.

---

## 4. Penjelasan Matriks dan Implementasi Aljabar Linear

### Bab 3 — Vektor, Proyeksi Ortogonal, dan Garis Pandang pada `game_wasm/src/linalg.rs`

Seluruh pergerakan entitas di dalam dunia permainan mengandalkan aritmetika vektor dua dimensi `Vec2` untuk menjamin arah dan kecepatan yang konsisten:

- **Normalisasi Vektor Satuan melalui `Vec2::normalize`:** Mengubah vektor arah bidik, vektor gerak delapan arah pemain, dan vektor patroli musuh menjadi vektor satuan `v_hat = v / ||v||`. Apabila panjang vektor kurang dari `10^-6`, fungsi mengembalikan vektor nol `[0, 0]` agar pembagian dengan nol tidak terjadi.
- **Pergeseran Dinding via Proyeksi Ortogonal melalui `Vec2::project_onto` dan `Vec2::slide_along_wall`:** Ketika lintasan karakter menyentuh dinding padat bertipe `Tile 1`, komponen kecepatan yang tegak lurus masuk ke dinding diproyeksikan ke normal dinding `n`, lalu dikurangkan dari kecepatan awal sehingga entitas meluncur sejajar permukaan rintangan:

  ```text
  proj_n dari v = [v . n / n . n] * n
  v_slide       = v - proj_n dari v
  ```

- **Simulasi Gesekan Rendah pada Danau Es `Tile 2`:** Saat karakter berjalan di atas ubin danau es, momentum vektor kecepatan sebelumnya tetap dipertahankan ketika tombol gerak dilepas, sedangkan arah baru diinterpolasikan secara bertahap menuju vektor masukan ternormalisasi.
- **Deteksi Kerucut Pandang Musuh melalui `trainer_can_see`:** Menguji jarak Euclidean `||d|| <= range` dan membandingkan hasil kali titik antara vektor arah ke pemain ternormalisasi `d_hat` dan vektor arah hadap musuh ternormalisasi `f_hat` terhadap ambang kosinus setengah sudut pandang:

  ```text
  d_hat . f_hat >= cos [fov_degrees * 0.5]
  ```

### Bab 4 — Determinan, Rentang Bidang, dan Basis Terurut pada `game_wasm/src/basis.rs`

Mekanik segel kabut jembatan utara memvalidasi apakah pasangan vektor yang dipilih pemain mampu membentuk basis penuh bagi ruang dua dimensi `R^2` dan mencapai vektor target `t = [4, 2]`:

- **Matriks Kolom Dua Kali Dua dan Determinan melalui `basis::determinant`:** Dua vektor `a` dan `b` disusun sebagai kolom matriks `B = [a b]`, dan determinannya dihitung sebagai `det B = a_x * b_y - a_y * b_x`.
- **Uji Kebebasan Linear dan Rentang Bidang melalui `basis::spans_plane`:** Mengembalikan `true` apabila `|det B| > 10^-6`. Jika determinan mendekati atau sama dengan nol, kedua kolom saling sejajar sehingga gagal merentang seluruh bidang `R^2`.
- **Penyelesaian Koordinat Basis Terurut via Aturan Cramer melalui `basis::coordinates_in_basis`:** Menyelesaikan sistem persamaan linear `B * c = t`, yaitu `c_1 * a + c_2 * b = t`, dengan rumus:

  ```text
  c_1 = det [t b] / det [a b]
  c_2 = det [a t] / det [a b]
  ```

Empat jimat vektor yang tersebar di hutan adalah `A = [1, 2]`, `B = [2, 4]`, `C = [1, 1]`, dan `D = [1, -1]`:

- **Pasangan Dependen `[A B]`:** Matriks memiliki elemen kolom pertama `[1, 2]` dan kolom kedua `[2, 4]`, menghasilkan `det [A B] = 1 * 4 - 2 * 2 = 0`. Nilai nol ini muncul karena `B = 2 * A` merupakan kelipatan skalar langsung dari `A`. Akibatnya, seluruh kombinasi linear `c_1 * A + c_2 * B` hanya menelusuri satu garis satu dimensi melalui titik asal dan gagal menjangkau target `t = [4, 2]`.
- **Basis Valid `[C D]`:** Matriks tersusun dari kolom pertama `C = [1, 1]` dan kolom kedua `D = [1, -1]`, menghasilkan `det [C D] = 1 * -1 - 1 * 1 = -2 != 0`. Sistem `c_1 + c_2 = 4` dan `c_1 - c_2 = 2` menghasilkan koordinat tunggal `c_1 = 3` dan `c_2 = 1`, sebab `3 * C + 1 * D = [4, 2]`.
- **Pertukaran Urutan Kolom `[D C]`:** Menukar kolom pertama menjadi `D` dan kolom kedua menjadi `C` mengubah determinan menjadi `det [D C] = 1 * 1 - -1 * 1 = 2`, sekaligus membalik representasi koordinat target menjadi `c'_1 = 1` dan `c'_2 = 3`. Titik fisik target `[4, 2]` pada bidang `R^2` tetap tidak berpindah, sementara urutan skalar pengali berubah mengikuti urutan kolom basis.

### Bab 5 — Rantai Markov dan Matriks Transisi pada `game_wasm/src/markov.rs`

Seluruh matriks transisi menggunakan konvensi **stokastik kolom** dengan pengindeksan `transition[tujuan][asal]`, di mana setiap kolom merepresentasikan tepat satu keadaan asal dan jumlah seluruh peluang pada setiap kolom wajib bernilai tepat `1,0`. Distribusi peluang keadaan berevolusi satu langkah melalui `x_k+1 = P * x_k` pada fungsi `markov::advance`, distribusi stasioner `P * pi = pi` untuk nilai eigen `lambda = 1` dihitung pada fungsi `markov::stationary`, dan realisasi keadaan diskret dipilih terhadap jumlah peluang kumulatif pada fungsi `markov::sample`.

1. **Matriks Transisi Aksi Musuh Dua Kali Dua — `ENEMY_TRANSITION`:**

   Digunakan untuk memodelkan kecenderungan taktis musuh antara dua keadaan berurutan, yaitu `Attack` pada indeks 0 dan `Defend` pada indeks 1:

   ```text
                Asal: Attack   Asal: Defend
   Tujuan Attack   [  0.80         0.30  ]
   Tujuan Defend   [  0.20         0.70  ]

   Jumlah kolom: kolom pertama 0.80 + 0.20 = 1.00; kolom kedua 0.30 + 0.70 = 1.00
   Distribusi stasioner teoretis: pi = [0.60, 0.40] dengan P * pi = pi
   ```

   Dimulai dari vektor keadaan awal `x_0 = [1, 0]` saat musuh berstatus `Attack`, perkalian pertama menghasilkan `x_1 = [0.80, 0.20]` dan perkalian kedua menghasilkan `x_2 = [0.70, 0.30]`, sebelum akhirnya konvergen mendekati distribusi stasioner `pi = [0.60, 0.40]`.

2. **Matriks Transisi Cuaca Dinamis Tiga Kali Tiga — `WEATHER_TRANSITION`:**

   Digunakan untuk memodelkan perubahan cuaca Mount Fujikasane secara otomatis setiap setengah hari dalam permainan, yakni pada pukul `00:00` dan `12:00`, meliputi keadaan `Clear` pada indeks 0, `Foggy` pada indeks 1, dan `Rain` pada indeks 2:

   ```text
                 Asal: Clear   Asal: Foggy   Asal: Rain
   Tujuan Clear   [  0.70         0.25          0.10  ]
   Tujuan Foggy   [  0.25         0.50          0.35  ]
   Tujuan Rain    [  0.05         0.25          0.55  ]

   Jumlah kolom:
   - Kolom Clear : 0.70 + 0.25 + 0.05 = 1.00
   - Kolom Foggy : 0.25 + 0.50 + 0.25 = 1.00
   - Kolom Rain  : 0.10 + 0.35 + 0.55 = 1.00
   ```

---

## 5. Skema Basis Data SQLite dan Persistensi Idempoten

Peladen `server/src/main.rs` menjalankan fungsi `run_idempotent_migration` setiap kali aplikasi dinyalakan. Sebelum mengeksekusi perintah `ALTER TABLE ... ADD COLUMN`, peladen memeriksa metadata tabel melalui `pragma_table_info` dan mencatat setiap berkas migrasi yang selesai ke dalam `schema_migrations` menggunakan `INSERT OR IGNORE`, sehingga restart peladen berulang tidak pernah memicu galat duplikasi kolom maupun kehilangan progres pemain.

| Nama Tabel | Kolom Utama dan Peran | Konstrain Keunikan dan Idempotensi |
| :--- | :--- | :--- |
| `users` | Kredensial akun berupa `id`, `username`, dan `password_hash` berbasis Argon2id | `UNIQUE` pada kolom `username` |
| `player_saves` | Posisi `pos_x` dan `pos_y`, statistik `stats_json`, `skills_json`, `keybinds_json`, status segel `bridge_open`, cuaca aktif `current_weather`, `will_power`, dan `unlocked_supports_json` | Kunci utama pada kolom `user_id` merujuk `users` kolom `id` |
| `player_vectors` | Koleksi jimat vektor Bab 4 per akun berupa `user_id`, `item_id`, `vec_x`, `vec_y`, dan `collected_at` | Konstrain unik komposit pada pasangan `user_id` dan `item_id` bersama `INSERT OR IGNORE` guna mencegah duplikasi item per akun |
| `player_catches` | Koleksi esensi iblis Bab 5 berupa `user_id`, `catch_id`, dan `caught_at`, hanya dicatat ketika target masih hidup dengan `0 < HP <= 50%` HP maksimum | Konstrain unik komposit pada pasangan `user_id` dan `catch_id` bersama `INSERT OR IGNORE` |
| `battle_logs` | Riwayat giliran Markov duel berupa `id`, `user_id`, `battle_id`, `turn_no`, `enemy_action`, `prob_attack`, `prob_defend`, dan `created_at` | Konstrain unik komposit pada kombinasi `user_id`, `battle_id`, dan `turn_no` dipadukan dengan `INSERT OR IGNORE` sehingga permintaan simpan berulang diabaikan aman tanpa menambah baris ganda |
| `save_slots` | Hingga 20 slot simpan manual per akun berisi `user_id`, `slot_id`, `location_name`, `ingame_time`, `objective`, `saved_at`, dan `snapshot_json` | Kunci utama gabungan pada `user_id` dan `slot_id` dengan batas nilai slot `1` hingga `20` |
| `schema_migrations` | Catatan nama berkas migrasi terapan berupa `name` dan `applied_at` mencakup `01_init.sql`, `02_add_stats.sql`, `02b_player_vectors.sql`, `03_weather_and_battle.sql`, dan `04_save_slots.sql` | Kunci utama pada `name` dengan `INSERT OR IGNORE` |

---

## 6. Kontrol Permainan dan Menu Verifikasi Pengembang

### Kontrol Utama Permainan

Seluruh kontrol dapat disesuaikan ulang untuk tombol utama maupun alternatif pada menu `ESC -> Settings -> Keybinds` dan tersinkronisasi ke basis data melalui kolom `keybinds_json`:

| Aksi Permainan | Tombol Utama | Tombol Alternatif | Fungsi |
| :--- | :--- | :--- | :--- |
| **Bergerak** | `W`, `A`, `S`, `D` | Tombol Panah | Pergerakan delapan arah dengan normalisasi vektor satuan |
| **Serangan Ringan dan Eksekusi** | Klik Kiri Mouse | `J` | Kombo tiga tebasan cepat, eksekusi saat postur musuh pecah, serta adu tebas leher |
| **Serangan Berat** | Klik Kanan Mouse | `K` | Kombo tebasan berat bermomentum tinggi serta serangan berat pasca-*dash* |
| **Parry, Bertahan, dan Interaksi** | `F` | `Shift` atau `E` | Ketuk singkat untuk *Perfect Parry*, tahan untuk bertahan, dan tekan dekat herba, pintu, atau segel jembatan untuk berinteraksi |
| **Breathing Dash** | `Space` | `Q` | Meluncur cepat berkecepatan tinggi dengan *invulnerability frames* |
| **Jurus Pernapasan dan Ultimate** | `1`, `2`, `R` | `Z`, `X`, `C` | Jurus aktif Pernapasan Air slot 1 dan 2, serta jurus puncak `R` saat pengukur ULT penuh |
| **Focused Sense** | `T` lalu Panah Kiri, Bawah, Kanan | — | Memusatkan indra penciuman mengikuti ritme pulsa untuk melacak arah objektif |
| **Kunci Target** | Klik Tengah Mouse | `Tab` | Mengunci bidikan pada musuh terdekat di sekitar kursor |
| **Status dan Pohon Jurus** | `I` | `U` | Membuka panel statistik, peningkatan level jurus, dan sekutu Support Corps |
| **Menu Jeda dan Simpan** | `ESC` | `P` | Mengakses lanjut permainan, penyimpanan 20 slot, pengaturan, serta menu pengembang |

### Menu Verifikasi Pengembang pada `ESC -> Developer`

Panel **Developer** di dalam menu jeda `ESC` menyediakan perangkat pengujian terpadu untuk seluruh tiga bab Aljabar Linear tanpa mengganggu alur permainan normal:

1. **Mode Pengembang Bab 4 — Teka-Teki Segel Jembatan Vektor:** Mengaktifkan sakelar *Developer Mode* agar interaksi di jembatan keluar bagian utara membuka panel penyusunan matriks basis `[v_1 v_2]`, menampilkan pratinjau kombinasi linear dua dimensi terhadap target `[4, 2]`, memunculkan jimat vektor untuk dikumpulkan, atau mereset status `bridge_open` guna menguji ulang penyelesaian basis dan pertukaran urutan kolom.
2. **Telemetri Vektor Bab 3 pada Tombol `V` atau `F3`:** Menampilkan panah vektor kecepatan `v`, arah bidik ternormalisasi `a_hat`, kerucut bidang pandang musuh, vektor normal dinding, vektor hasil proyeksi `v_slide`, serta pencacah `spotted_count` dan jarak tempuh secara langsung di atas kanvas permainan.
3. **Panel Uji Rantai Markov Bab 5:** Memeriksa matriks transisi cuaca tiga kali tiga serta menguji langkah transisi setengah hari secara manual, memeriksa matriks aksi musuh dua kali dua `ENEMY_TRANSITION`, memicu langkah giliran `markov::advance`, menghitung dan memverifikasi residu konvergensi `P * pi = pi`, serta menguji aturan penangkapan `0 < HP <= 50%` dan penyisipan idempoten ke `battle_logs`.
