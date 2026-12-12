use argon2::{
    password_hash::{
        Error as PasswordError, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    },
    Argon2,
};
use axum::{
    extract::{DefaultBodyLimit, FromRequest, Multipart, Path as AxumPath, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::{io::AsyncWriteExt, sync::Semaphore};
use tower_http::services::ServeDir;

const SESSION_COOKIE: &str = "vector_valley_session";
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);

type ApiError = (StatusCode, Json<ErrRes>);

struct AppState {
    db: Mutex<Connection>,
    sessions: Mutex<HashMap<String, Session>>,
    auth_slots: Semaphore,
    public_dir: PathBuf,
    materials_dir: PathBuf,
}

struct Session {
    user_id: i64,
    expires_at: Instant,
}

#[derive(Deserialize)]
struct AuthReq {
    username: String,
    password: String,
}

/// [SPRINT 2 - BAB 4 - PERSISTENSI]: DTO item vektor tersimpan di tabel `player_vectors`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct PlayerVectorDto {
    item_id: String,
    vec_x: f32,
    vec_y: f32,
}

/// [SPRINT 3 - BAB 5 - PERSISTENSI]: DTO log giliran Markov di tabel `battle_logs`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct BattleLogDto {
    battle_id: String,
    turn_no: i64,
    enemy_action: String,
    prob_attack: f64,
    prob_defend: f64,
}

#[derive(Serialize)]
struct AuthRes {
    user_id: i64,
    username: String,
    pos_x: f32,
    pos_y: f32,
    map_id: String,
    spotted_count: i64,
    distance_walked: f64,
    demons_slain: i64,
    player_level: i64,
    player_exp: i64,
    stat_points: i64,
    skill_points: i64,
    highest_stage: i64,
    stats_json: String,
    skills_json: String,
    keybinds_json: String,
    // [SPRINT 2 - BAB 4]: Status segel jembatan & vektor jimat yang telah dikumpulkan
    bridge_open: bool,
    vectors: Vec<PlayerVectorDto>,
    // [SPRINT 3 - BAB 5]: Cuaca Markov, Will Power, support, player_catches & battle_logs
    current_weather: i64,
    will_power: i64,
    unlocked_supports_json: String,
    catches: Vec<i64>,
    battle_logs: Vec<BattleLogDto>,
}

#[derive(Serialize)]
struct ErrRes {
    error: String,
}

fn default_map_id() -> String {
    "mount_fujikasane".to_string()
}

fn default_one() -> i64 {
    1
}

fn default_json_obj() -> String {
    "{}".to_string()
}

fn default_json_arr() -> String {
    "[]".to_string()
}

#[derive(Clone, Debug, Deserialize)]
struct SaveReq {
    pos_x: f32,
    pos_y: f32,
    #[serde(default = "default_map_id")]
    map_id: String,
    #[serde(default)]
    spotted_count: i64,
    #[serde(default)]
    distance_walked: f64,
    #[serde(default)]
    demons_slain: i64,
    #[serde(default = "default_one")]
    player_level: i64,
    #[serde(default)]
    player_exp: i64,
    #[serde(default)]
    stat_points: i64,
    #[serde(default = "default_one")]
    skill_points: i64,
    #[serde(default = "default_one")]
    highest_stage: i64,
    #[serde(default = "default_json_obj")]
    stats_json: String,
    #[serde(default = "default_json_obj")]
    skills_json: String,
    #[serde(default = "default_json_obj")]
    keybinds_json: String,
    #[serde(default)]
    bridge_open: bool,
    #[serde(default)]
    current_weather: i64,
    #[serde(default)]
    will_power: i64,
    #[serde(default = "default_json_arr")]
    unlocked_supports_json: String,
    #[serde(default)]
    vectors: Option<Vec<PlayerVectorDto>>,
    #[serde(default)]
    catches: Option<Vec<i64>>,
    #[serde(default)]
    battle_logs: Option<Vec<BattleLogDto>>,
    #[serde(default)]
    replace_collections: bool,
}

#[derive(Serialize)]
struct SlotMeta {
    slot_id: i64,
    occupied: bool,
    location_name: String,
    ingame_time: String,
    objective: String,
    saved_at: String,
}

#[derive(Deserialize)]
struct SaveSlotReq {
    slot_id: i64,
    location_name: String,
    ingame_time: String,
    objective: String,
    #[serde(default)]
    saved_at: String,
    snapshot_json: String,
}

#[derive(Deserialize)]
struct LoadSlotReq {
    slot_id: i64,
}

#[derive(Serialize)]
struct LoadSlotRes {
    slot_id: i64,
    location_name: String,
    ingame_time: String,
    objective: String,
    saved_at: String,
    snapshot_json: String,
}

#[derive(Serialize)]
struct BattleLogRes {
    inserted: bool,
    total_logs: i64,
}

#[derive(Deserialize)]
struct CatchReq {
    catch_id: i64,
}

#[derive(Serialize)]
struct CatchRes {
    inserted: bool,
    catches: Vec<i64>,
}

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(ErrRes {
            error: message.into(),
        }),
    )
}

fn internal_error(error: impl std::fmt::Display) -> ApiError {
    eprintln!("{error}");
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Internal server error.",
    )
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, ApiError> {
    mutex.lock().map_err(internal_error)
}

/// [SPRINT 1 - BAB 3 - AUTH]: Argon2id password hashing for user accounts.
fn hash_password(password: &str) -> Result<String, PasswordError> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn migrate_passwords(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    conn.pragma_update(None, "secure_delete", true)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let legacy = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('users') WHERE name = 'password')",
        [],
        |row| row.get::<_, bool>(0),
    )?;
    if legacy {
        tx.execute_batch("ALTER TABLE users RENAME COLUMN password TO password_hash;")?;
        let accounts = {
            let mut stmt = tx.prepare("SELECT id, password_hash FROM users")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for (id, password) in accounts {
            let hash = hash_password(&password).map_err(|error| error.to_string())?;
            tx.execute(
                "UPDATE users SET password_hash = ?1 WHERE id = ?2",
                params![hash, id],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// [SPRINT 2 & 3 - MIGRASI IDEMPOTEN]: Menjalankan file migrasi SQL secara idempoten dengan
/// melacak di `schema_migrations` DAN memeriksa `pragma_table_info` sebelum `ALTER TABLE ... ADD COLUMN`.
fn run_idempotent_migration(
    conn: &mut Connection,
    migration_name: &str,
    migration_sql: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            name TEXT PRIMARY KEY,
            applied_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );",
    )?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    for raw_stmt in migration_sql.split(';') {
        let cleaned: String = raw_stmt
            .lines()
            .map(|line| {
                if let Some(idx) = line.find("--") {
                    &line[..idx]
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let stmt = cleaned.trim();
        if stmt.is_empty() {
            continue;
        }

        let tokens: Vec<&str> = stmt.split_whitespace().collect();
        if tokens.len() >= 6
            && tokens[0].eq_ignore_ascii_case("ALTER")
            && tokens[1].eq_ignore_ascii_case("TABLE")
            && tokens[3].eq_ignore_ascii_case("ADD")
            && tokens[4].eq_ignore_ascii_case("COLUMN")
        {
            let table_name =
                tokens[2].trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']');
            let col_name =
                tokens[5].trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']');
            let pragma_sql = format!(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('{}') WHERE name = ?1)",
                table_name.replace('\'', "''")
            );
            let exists: bool = tx.query_row(&pragma_sql, [col_name], |row| row.get(0))?;
            if !exists {
                tx.execute(stmt, [])?;
            }
        } else {
            tx.execute(stmt, [])?;
        }
    }

    tx.execute(
        "INSERT OR IGNORE INTO schema_migrations (name) VALUES (?1)",
        [migration_name],
    )?;
    tx.commit()?;
    Ok(())
}

/// Membuat akun default Demon Slayer Corps (`DSC` / `0216`) jika belum tersedia di basis data.
fn seed_default_account(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    if find_user(conn, "DSC")?.is_none() {
        let hash = hash_password("0216").map_err(|error| error.to_string())?;
        conn.execute(
            "INSERT INTO users (username, password_hash) VALUES (?1, ?2) ON CONFLICT(username) DO NOTHING",
            params!["DSC", hash],
        )?;
        if let Some((user_id, _)) = find_user(conn, "DSC")? {
            conn.execute(
                "INSERT OR IGNORE INTO player_saves (user_id, map_id) VALUES (?1, 'mount_fujikasane')",
                [user_id],
            )?;
        }
        println!("Seeded default Corps account 'DSC' (Argon2id).");
    }
    Ok(())
}

fn resolve_paths() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    if Path::new("../public").is_dir() {
        (
            PathBuf::from("game.db"),
            PathBuf::from("../public"),
            PathBuf::from("../studio"),
            PathBuf::from("../materials"),
        )
    } else {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        (
            manifest_dir.join("game.db"),
            manifest_dir.join("../public"),
            manifest_dir.join("../studio"),
            manifest_dir.join("../materials"),
        )
    }
}

#[tokio::main]
async fn main() {
    let (db_path, public_dir, studio_dir, materials_dir) = resolve_paths();
    let mut conn = Connection::open(&db_path).expect("Gagal membuka game.db");
    // Enable WAL mode & busy timeout for crisp non-blocking concurrent SQLite persistence
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;")
        .expect("Gagal mengkonfigurasi PRAGMA SQLite");

    run_idempotent_migration(&mut conn, "01_init.sql", include_str!("../../migrations/01_init.sql"))
        .expect("Gagal menjalankan migrasi SQLite 01_init.sql");
    migrate_passwords(&mut conn).expect("Gagal menjalankan migrasi kata sandi");
    run_idempotent_migration(
        &mut conn,
        "02_add_stats.sql",
        include_str!("../../migrations/02_add_stats.sql"),
    )
    .expect("Gagal menjalankan migrasi SQLite 02_add_stats.sql");
    // [SPRINT 2 - BAB 4 - MIGRASI]: player_vectors + player_saves.bridge_open
    run_idempotent_migration(
        &mut conn,
        "02b_player_vectors.sql",
        include_str!("../../migrations/02b_player_vectors.sql"),
    )
    .expect("Gagal menjalankan migrasi SQLite 02b_player_vectors.sql");
    // [SPRINT 3 - BAB 5 - MIGRASI]: current_weather, will_power, unlocked_supports_json, player_catches, battle_logs
    run_idempotent_migration(
        &mut conn,
        "03_weather_and_battle.sql",
        include_str!("../../migrations/03_weather_and_battle.sql"),
    )
    .expect("Gagal menjalankan migrasi SQLite 03_weather_and_battle.sql");
    // 20-Slot Save/Load/Reset table
    run_idempotent_migration(
        &mut conn,
        "04_save_slots.sql",
        include_str!("../../migrations/04_save_slots.sql"),
    )
    .expect("Gagal menjalankan migrasi SQLite 04_save_slots.sql");

    seed_default_account(&mut conn).expect("Gagal melakukan seeding akun default DSC");

    let state = Arc::new(AppState {
        db: Mutex::new(conn),
        sessions: Mutex::new(HashMap::new()),
        auth_slots: Semaphore::new(2),
        public_dir: public_dir.clone(),
        materials_dir: materials_dir.clone(),
    });
    let app = Router::new()
        .route("/api/login", post(login_or_register))
        .route("/api/logout", post(logout))
        .route("/api/save", post(save_progress))
        .route("/api/slots", get(list_save_slots))
        .route("/api/slots/save", post(save_to_slot))
        .route("/api/slots/load", post(load_from_slot))
        .route("/api/slots/:slot_id", delete(delete_save_slot))
        .route("/api/battle_logs", post(log_battle_turn))
        .route("/api/catches", post(record_catch))
        // Demon Slayer Studio — Sound Master API (local audio workstation persistence)
        .route("/api/studio/audio", get(studio_get_audio))
        .route(
            "/api/studio/audio/upload",
            post(studio_upload_or_copy_audio).layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route(
            "/api/studio/audio/save",
            post(studio_save_audio_manifest).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route(
            "/api/studio/dialogue",
            get(studio_get_dialogue)
                .post(studio_save_dialogue)
                .layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route(
            "/api/studio/portrait",
            post(studio_upload_portrait).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .nest_service("/studio", ServeDir::new(&studio_dir))
        .nest_service("/", ServeDir::new(&public_dir))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Database SQLite: {}", db_path.display());
    println!("Folder statis: {}", public_dir.display());
    println!("Demon Slayer Studio: http://localhost:3000/studio/");
    println!("Demon Slayer Counterfeit berjalan di http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(name, value)| (name == SESSION_COOKIE).then_some(value))
}

fn require_user_id(state: &AppState, headers: &HeaderMap) -> Result<i64, ApiError> {
    let sessions = lock(&state.sessions)?;
    session_token(headers)
        .and_then(|token| sessions.get(token))
        .filter(|session| session.expires_at > Instant::now())
        .map(|session| session.user_id)
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "Session expired. Please sign in again.",
            )
        })
}

fn find_user(conn: &Connection, username: &str) -> rusqlite::Result<Option<(i64, String)>> {
    conn.query_row(
        "SELECT id, password_hash FROM users WHERE username = ?1",
        [username],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

fn load_user_vectors(conn: &Connection, user_id: i64) -> rusqlite::Result<Vec<PlayerVectorDto>> {
    let mut stmt = conn.prepare(
        "SELECT item_id, vec_x, vec_y FROM player_vectors WHERE user_id = ?1 ORDER BY item_id ASC",
    )?;
    let rows = stmt.query_map([user_id], |row| {
        Ok(PlayerVectorDto {
            item_id: row.get(0)?,
            vec_x: row.get(1)?,
            vec_y: row.get(2)?,
        })
    })?;
    rows.collect()
}

fn load_user_catches(conn: &Connection, user_id: i64) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT catch_id FROM player_catches WHERE user_id = ?1 ORDER BY catch_id ASC",
    )?;
    let rows = stmt.query_map([user_id], |row| row.get(0))?;
    rows.collect()
}

fn load_recent_battle_logs(conn: &Connection, user_id: i64) -> rusqlite::Result<Vec<BattleLogDto>> {
    let mut stmt = conn.prepare(
        "SELECT battle_id, turn_no, enemy_action, prob_attack, prob_defend
         FROM battle_logs
         WHERE user_id = ?1
         ORDER BY id DESC
         LIMIT 25",
    )?;
    let rows = stmt.query_map([user_id], |row| {
        Ok(BattleLogDto {
            battle_id: row.get(0)?,
            turn_no: row.get(1)?,
            enemy_action: row.get(2)?,
            prob_attack: row.get(3)?,
            prob_defend: row.get(4)?,
        })
    })?;
    rows.collect()
}

/// Sinkronkan state aktif pemain ke tabel kanonik (`player_saves`, `player_vectors`, `player_catches`, `battle_logs`).
fn sync_canonical_state(tx: &Transaction<'_>, user_id: i64, req: &SaveReq) -> rusqlite::Result<usize> {
    let affected = tx.execute(
        "UPDATE player_saves
         SET pos_x = ?1,
             pos_y = ?2,
             map_id = ?3,
             spotted_count = ?4,
             distance_walked = ?5,
             demons_slain = ?6,
             player_level = ?7,
             player_exp = ?8,
             stat_points = ?9,
             skill_points = ?10,
             highest_stage = ?11,
             stats_json = ?12,
             skills_json = ?13,
             keybinds_json = ?14,
             bridge_open = ?15,
             current_weather = ?16,
             will_power = ?17,
             unlocked_supports_json = ?18,
             updated_at = CURRENT_TIMESTAMP
         WHERE user_id = ?19",
        params![
            req.pos_x,
            req.pos_y,
            req.map_id,
            req.spotted_count,
            req.distance_walked,
            req.demons_slain,
            req.player_level,
            req.player_exp,
            req.stat_points,
            req.skill_points,
            req.highest_stage,
            req.stats_json,
            req.skills_json,
            req.keybinds_json,
            if req.bridge_open { 1i64 } else { 0i64 },
            req.current_weather.clamp(0, 2),
            req.will_power.clamp(0, 1000),
            req.unlocked_supports_json,
            user_id
        ],
    )?;

    // [SPRINT 2 - BAB 4 - PERSISTENSI]: Simpan vektor jimat secara idempoten (UNIQUE(user_id, item_id))
    if let Some(ref vectors) = req.vectors {
        if req.replace_collections {
            tx.execute("DELETE FROM player_vectors WHERE user_id = ?1", [user_id])?;
        }
        for v in vectors {
            tx.execute(
                "INSERT OR IGNORE INTO player_vectors (user_id, item_id, vec_x, vec_y)
                 VALUES (?1, ?2, ?3, ?4)",
                params![user_id, v.item_id, v.vec_x, v.vec_y],
            )?;
        }
    }

    // [SPRINT 3 - BAB 5 - PERSISTENSI]: Simpan player_catches secara idempoten (UNIQUE(user_id, catch_id))
    if let Some(ref catches) = req.catches {
        if req.replace_collections {
            tx.execute("DELETE FROM player_catches WHERE user_id = ?1", [user_id])?;
        }
        for &cid in catches {
            if (1..=3).contains(&cid) {
                tx.execute(
                    "INSERT OR IGNORE INTO player_catches (user_id, catch_id) VALUES (?1, ?2)",
                    params![user_id, cid],
                )?;
            }
        }
    }

    // [SPRINT 3 - BAB 5 - PERSISTENSI]: Simpan battle_logs secara idempoten (UNIQUE(user_id, battle_id, turn_no))
    if let Some(ref logs) = req.battle_logs {
        for log in logs {
            if !log.battle_id.is_empty() && log.turn_no > 0 {
                tx.execute(
                    "INSERT OR IGNORE INTO battle_logs
                     (user_id, battle_id, turn_no, enemy_action, prob_attack, prob_defend)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        user_id,
                        log.battle_id,
                        log.turn_no,
                        log.enemy_action,
                        log.prob_attack,
                        log.prob_defend
                    ],
                )?;
            }
        }
    }

    Ok(affected)
}

fn authenticate(db: &Mutex<Connection>, req: AuthReq) -> Result<AuthRes, ApiError> {
    let username = req.username.trim();
    let existing = {
        let conn = lock(db)?;
        find_user(&conn, username).map_err(internal_error)?
    };
    let (user_id, stored_hash) = match existing {
        Some(user) => user,
        None => {
            let hash = hash_password(&req.password).map_err(internal_error)?;
            let conn = lock(db)?;
            conn.execute(
                "INSERT INTO users (username, password_hash) VALUES (?1, ?2) ON CONFLICT(username) DO NOTHING",
                params![username, hash],
            )
            .map_err(internal_error)?;
            find_user(&conn, username)
                .map_err(internal_error)?
                .ok_or_else(|| internal_error("Akun tidak ditemukan setelah registrasi"))?
        }
    };
    let parsed_hash = PasswordHash::new(&stored_hash).map_err(internal_error)?;
    match Argon2::default().verify_password(req.password.as_bytes(), &parsed_hash) {
        Ok(()) => (),
        Err(PasswordError::Password) => {
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "Incorrect password for this account.",
            ))
        }
        Err(error) => return Err(internal_error(error)),
    }

    let conn = lock(db)?;
    conn.execute(
        "INSERT OR IGNORE INTO player_saves (user_id, map_id) VALUES (?1, 'mount_fujikasane')",
        [user_id],
    )
    .map_err(internal_error)?;

    let vectors = load_user_vectors(&conn, user_id).map_err(internal_error)?;
    let catches = load_user_catches(&conn, user_id).map_err(internal_error)?;
    let battle_logs = load_recent_battle_logs(&conn, user_id).map_err(internal_error)?;

    let res = conn
        .query_row(
            "SELECT pos_x, pos_y, map_id, spotted_count, distance_walked, demons_slain,
                    player_level, player_exp, stat_points, skill_points, highest_stage,
                    stats_json, skills_json, keybinds_json,
                    bridge_open, current_weather, will_power, unlocked_supports_json
             FROM player_saves WHERE user_id = ?1",
            [user_id],
            |row| {
                let bridge_open_int: i64 = row.get(14)?;
                Ok(AuthRes {
                    user_id,
                    username: username.to_string(),
                    pos_x: row.get(0)?,
                    pos_y: row.get(1)?,
                    map_id: row.get(2)?,
                    spotted_count: row.get(3)?,
                    distance_walked: row.get(4)?,
                    demons_slain: row.get(5)?,
                    player_level: row.get(6)?,
                    player_exp: row.get(7)?,
                    stat_points: row.get(8)?,
                    skill_points: row.get(9)?,
                    highest_stage: row.get(10)?,
                    stats_json: row.get(11)?,
                    skills_json: row.get(12)?,
                    keybinds_json: row.get(13)?,
                    bridge_open: bridge_open_int != 0,
                    vectors: vectors.clone(),
                    current_weather: row.get(15)?,
                    will_power: row.get(16)?,
                    unlocked_supports_json: row.get(17)?,
                    catches: catches.clone(),
                    battle_logs: battle_logs.clone(),
                })
            },
        )
        .map_err(internal_error)?;

    Ok(res)
}

/// [SPRINT 1 - BAB 3 - AUTH]: POST /api/login — Argon2id login/registration with HttpOnly session cookie.
async fn login_or_register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AuthReq>,
) -> Result<(HeaderMap, Json<AuthRes>), ApiError> {
    let trimmed_user = req.username.trim();
    if trimmed_user.is_empty() || trimmed_user.len() > 64 || req.password.is_empty() || req.password.len() > 128 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Valid username (1–64 chars) and password are required.",
        ));
    }
    let auth_state = Arc::clone(&state);
    let response = tokio::task::spawn_blocking(move || {
        let _permit = auth_state.auth_slots.try_acquire().map_err(|_| {
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Server busy. Please retry sign-in.",
            )
        })?;
        authenticate(&auth_state.db, req)
    })
    .await
    .map_err(internal_error)??;

    let mut random = [0; 32];
    OsRng.try_fill_bytes(&mut random).map_err(internal_error)?;
    let token = SaltString::encode_b64(&random)
        .map_err(internal_error)?
        .to_string();
    let mut response_headers = HeaderMap::new();
    let cookie = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        SESSION_TTL.as_secs(),
    );
    response_headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(internal_error)?,
    );
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));

    let mut sessions = lock(&state.sessions)?;
    let now = Instant::now();
    sessions.retain(|_, session| session.expires_at > now);
    if let Some(previous) = session_token(&headers) {
        sessions.remove(previous);
    }
    sessions.insert(
        token,
        Session {
            user_id: response.user_id,
            expires_at: now + SESSION_TTL,
        },
    );
    Ok((response_headers, Json(response)))
}

async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(HeaderMap, &'static str), ApiError> {
    if let Some(token) = session_token(&headers) {
        let mut sessions = lock(&state.sessions)?;
        sessions.remove(token);
    }
    let mut response_headers = HeaderMap::new();
    let cookie = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0");
    response_headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(internal_error)?,
    );
    Ok((response_headers, "OK"))
}

/// [SPRINT 1, 2 & 3 - PERSISTENSI]: POST /api/save — Saves player_saves, player_vectors, player_catches & battle_logs.
async fn save_progress(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<SaveReq>,
) -> Result<&'static str, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    let mut conn = lock(&state.db)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal_error)?;
    let affected = sync_canonical_state(&tx, user_id, &req).map_err(internal_error)?;
    if affected == 0 {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Save record not found for this account.",
        ));
    }
    tx.commit().map_err(internal_error)?;
    Ok("OK")
}

/// GET /api/slots — Mengembalikan daftar lengkap 20 slot penyimpanan (terisi + kosong) untuk akun aktif.
async fn list_save_slots(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<SlotMeta>>, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    let conn = lock(&state.db)?;
    let mut existing: HashMap<i64, SlotMeta> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT slot_id, location_name, ingame_time, objective, saved_at
                 FROM save_slots
                 WHERE user_id = ?1",
            )
            .map_err(internal_error)?;
        let rows = stmt
            .query_map([user_id], |row| {
                Ok(SlotMeta {
                    slot_id: row.get(0)?,
                    occupied: true,
                    location_name: row.get(1)?,
                    ingame_time: row.get(2)?,
                    objective: row.get(3)?,
                    saved_at: row.get(4)?,
                })
            })
            .map_err(internal_error)?;
        for row in rows {
            let meta = row.map_err(internal_error)?;
            existing.insert(meta.slot_id, meta);
        }
    }

    let mut slots = Vec::with_capacity(20);
    for id in 1..=20 {
        if let Some(meta) = existing.remove(&id) {
            slots.push(meta);
        } else {
            slots.push(SlotMeta {
                slot_id: id,
                occupied: false,
                location_name: String::new(),
                ingame_time: String::new(),
                objective: String::new(),
                saved_at: String::new(),
            });
        }
    }
    Ok(Json(slots))
}

/// POST /api/slots/save — Simpan snapshot penuh ke slot 1..20 sekaligus sinkronkan tabel kanonik SQLite.
async fn save_to_slot(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<SaveSlotReq>,
) -> Result<Json<SlotMeta>, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    if !(1..=20).contains(&req.slot_id) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Slot ID must be between 1 and 20.",
        ));
    }
    if req.snapshot_json.len() > 2_000_000 {
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Save snapshot payload is too large.",
        ));
    }
    let mut conn = lock(&state.db)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal_error)?;

    let saved_at = if req.saved_at.trim().is_empty() {
        tx.query_row("SELECT datetime('now', 'localtime')", [], |row| {
            row.get::<_, String>(0)
        })
        .map_err(internal_error)?
    } else {
        req.saved_at.trim().to_string()
    };

    tx.execute(
        "INSERT INTO save_slots (user_id, slot_id, location_name, ingame_time, objective, saved_at, snapshot_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(user_id, slot_id) DO UPDATE SET
            location_name = excluded.location_name,
            ingame_time = excluded.ingame_time,
            objective = excluded.objective,
            saved_at = excluded.saved_at,
            snapshot_json = excluded.snapshot_json",
        params![
            user_id,
            req.slot_id,
            req.location_name,
            req.ingame_time,
            req.objective,
            saved_at,
            req.snapshot_json
        ],
    )
    .map_err(internal_error)?;

    // Sinkronkan snapshot ke tabel kanonik aktif (`player_saves`, `player_vectors`, `player_catches`, `battle_logs`)
    if let Ok(mut parsed) = serde_json::from_str::<SaveReq>(&req.snapshot_json) {
        parsed.replace_collections = true;
        sync_canonical_state(&tx, user_id, &parsed).map_err(internal_error)?;
    }

    tx.commit().map_err(internal_error)?;
    Ok(Json(SlotMeta {
        slot_id: req.slot_id,
        occupied: true,
        location_name: req.location_name,
        ingame_time: req.ingame_time,
        objective: req.objective,
        saved_at,
    }))
}

/// POST /api/slots/load — Muat snapshot penuh dari slot 1..20 dan pulihkan tabel kanonik aktif di SQLite.
async fn load_from_slot(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoadSlotReq>,
) -> Result<Json<LoadSlotRes>, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    if !(1..=20).contains(&req.slot_id) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Slot ID must be between 1 and 20.",
        ));
    }
    let mut conn = lock(&state.db)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal_error)?;

    let row_opt = tx
        .query_row(
            "SELECT location_name, ingame_time, objective, saved_at, snapshot_json
             FROM save_slots
             WHERE user_id = ?1 AND slot_id = ?2",
            params![user_id, req.slot_id],
            |row| {
                Ok(LoadSlotRes {
                    slot_id: req.slot_id,
                    location_name: row.get(0)?,
                    ingame_time: row.get(1)?,
                    objective: row.get(2)?,
                    saved_at: row.get(3)?,
                    snapshot_json: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(internal_error)?;

    let Some(res) = row_opt else {
        return Err(api_error(StatusCode::NOT_FOUND, "Save slot is empty."));
    };

    if let Ok(mut parsed) = serde_json::from_str::<SaveReq>(&res.snapshot_json) {
        parsed.replace_collections = true;
        sync_canonical_state(&tx, user_id, &parsed).map_err(internal_error)?;
    }
    tx.commit().map_err(internal_error)?;

    Ok(Json(res))
}

/// DELETE /api/slots/:slot_id — Hapus satu slot penyimpanan tanpa memengaruhi slot lain atau progres aktif.
async fn delete_save_slot(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(slot_id): AxumPath<i64>,
) -> Result<&'static str, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    if !(1..=20).contains(&slot_id) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Slot ID must be between 1 and 20.",
        ));
    }
    let conn = lock(&state.db)?;
    conn.execute(
        "DELETE FROM save_slots WHERE user_id = ?1 AND slot_id = ?2",
        params![user_id, slot_id],
    )
    .map_err(internal_error)?;
    Ok("OK")
}

/// [SPRINT 3 - BAB 5 - PERSISTENSI]: POST /api/battle_logs — Catat giliran duel secara idempoten.
async fn log_battle_turn(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<BattleLogDto>,
) -> Result<Json<BattleLogRes>, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    if req.battle_id.trim().is_empty() || req.turn_no <= 0 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Valid battle_id and positive turn_no are required.",
        ));
    }
    let conn = lock(&state.db)?;
    let inserted = conn
        .execute(
            "INSERT OR IGNORE INTO battle_logs
             (user_id, battle_id, turn_no, enemy_action, prob_attack, prob_defend)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                user_id,
                req.battle_id.trim(),
                req.turn_no,
                req.enemy_action,
                req.prob_attack,
                req.prob_defend
            ],
        )
        .map_err(internal_error)?
        > 0;
    let total_logs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM battle_logs WHERE user_id = ?1",
            [user_id],
            |row| row.get(0),
        )
        .map_err(internal_error)?;
    Ok(Json(BattleLogRes {
        inserted,
        total_logs,
    }))
}

/// [SPRINT 3 - BAB 5 - PERSISTENSI]: POST /api/catches — Catat penangkapan HP <= 50% secara idempoten.
async fn record_catch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CatchReq>,
) -> Result<Json<CatchRes>, ApiError> {
    let user_id = require_user_id(&state, &headers)?;
    if !(1..=3).contains(&req.catch_id) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "catch_id must be 1, 2, or 3.",
        ));
    }
    let conn = lock(&state.db)?;
    let inserted = conn
        .execute(
            "INSERT OR IGNORE INTO player_catches (user_id, catch_id) VALUES (?1, ?2)",
            params![user_id, req.catch_id],
        )
        .map_err(internal_error)?
        > 0;
    let catches = load_user_catches(&conn, user_id).map_err(internal_error)?;
    Ok(Json(CatchRes { inserted, catches }))
}

// =============================================================================
// DEMON SLAYER STUDIO — SOUND MASTER API (READ-ONLY ./materials/, WRITES public/assets/audio/)
// =============================================================================

#[derive(Serialize)]
struct StudioAudioFileEntry {
    name: String,
    path: String,
    #[serde(rename = "sizeBytes")]
    size_bytes: u64,
}

#[derive(Serialize)]
struct StudioAudioRes {
    manifest: serde_json::Value,
    #[serde(rename = "publicFiles")]
    public_files: Vec<StudioAudioFileEntry>,
    #[serde(rename = "materialsFiles")]
    materials_files: Vec<StudioAudioFileEntry>,
}

#[derive(Deserialize)]
struct StudioUploadReq {
    source: String, // "upload" | "materials"
    #[serde(default)]
    filename: String,
    #[serde(default)]
    materials_file: String,
    #[serde(default)]
    data_base64: String,
}

#[derive(Serialize)]
struct StudioUploadRes {
    ok: bool,
    name: String,
    path: String,
    #[serde(rename = "sizeBytes")]
    size_bytes: u64,
}

#[derive(Deserialize)]
struct StudioSaveReq {
    manifest: serde_json::Value,
}

#[derive(Serialize)]
struct StudioSaveRes {
    ok: bool,
    path: String,
}

fn is_allowed_audio_ext(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".wav")
        || lower.ends_with(".mp3")
        || lower.ends_with(".ogg")
        || lower.ends_with(".flac")
        || lower.ends_with(".m4a")
        || lower.ends_with(".webm")
}

fn sanitize_audio_filename(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 140
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Invalid audio filename.",
        ));
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.starts_with('.') || !is_allowed_audio_ext(&cleaned) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Only .wav, .mp3, .ogg, .flac, .m4a, and .webm audio files are supported.",
        ));
    }
    Ok(cleaned)
}

fn decode_base64_bytes(input: &str) -> Result<Vec<u8>, ApiError> {
    let mut vals = Vec::with_capacity(input.len());
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => {
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "Invalid base64 audio payload.",
                ))
            }
        };
        vals.push(v);
    }
    if !vals.len().is_multiple_of(4) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Truncated base64 audio payload.",
        ));
    }
    let mut out = Vec::with_capacity((vals.len() / 4) * 3);
    for chunk in vals.as_chunks::<4>().0 {
        if chunk[0] == 64 || chunk[1] == 64 {
            return Err(api_error(StatusCode::BAD_REQUEST, "Malformed base64 padding."));
        }
        let b0 = (chunk[0] << 2) | (chunk[1] >> 4);
        out.push(b0);
        if chunk[2] != 64 {
            let b1 = ((chunk[1] & 0x0f) << 4) | (chunk[2] >> 2);
            out.push(b1);
            if chunk[3] != 64 {
                let b2 = ((chunk[2] & 0x03) << 6) | chunk[3];
                out.push(b2);
            }
        }
    }
    Ok(out)
}

fn collect_audio_dir(dir: &Path, url_prefix: &str) -> Vec<StudioAudioFileEntry> {
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return items;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name_os) = path.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().to_string();
        if !is_allowed_audio_ext(&name) {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let rel = if url_prefix.is_empty() {
            name.clone()
        } else {
            format!("{url_prefix}/{name}")
        };
        items.push(StudioAudioFileEntry {
            name,
            path: rel,
            size_bytes,
        });
    }
    items.sort_by_key(|a| a.name.to_ascii_lowercase());
    items
}

fn contains_forbidden_materials_ref(val: &serde_json::Value) -> bool {
    match val {
        serde_json::Value::String(s) => {
            let low = s.to_ascii_lowercase();
            low.contains("materials/")
                || low.contains("materials\\")
                || low.contains("../")
                || low.contains("..\\")
                || low.trim() == ".."
        }
        serde_json::Value::Array(arr) => arr.iter().any(contains_forbidden_materials_ref),
        serde_json::Value::Object(map) => map.values().any(contains_forbidden_materials_ref),
        _ => false,
    }
}

/// GET /api/studio/audio — Returns public/assets/audio/manifest.json, public audio library & read-only materials audio list.
async fn studio_get_audio(State(state): State<Arc<AppState>>) -> Result<Json<StudioAudioRes>, ApiError> {
    let audio_root = state.public_dir.join("assets").join("audio");
    let files_dir = audio_root.join("files");
    let manifest_path = audio_root.join("manifest.json");
    let materials_audio_dir = state.materials_dir.join("assets").join("audio");

    let _ = fs::create_dir_all(&files_dir);

    let manifest = if let Ok(raw) = fs::read_to_string(&manifest_path) {
        serde_json::from_str::<serde_json::Value>(&raw).unwrap_or_else(|_| serde_json::json!({ "version": "2.0", "events": {} }))
    } else {
        serde_json::json!({ "version": "2.0", "events": {} })
    };

    let public_files = collect_audio_dir(&files_dir, "assets/audio/files");
    let materials_files = collect_audio_dir(&materials_audio_dir, "");

    Ok(Json(StudioAudioRes {
        manifest,
        public_files,
        materials_files,
    }))
}

/// POST /api/studio/audio/upload — Streams multipart audio files (up to 240 MB),
/// OR decodes JSON base64 upload, OR COPIES read-only file from ./materials/assets/audio/ into public/assets/audio/files/.
async fn studio_upload_or_copy_audio(
    State(state): State<Arc<AppState>>,
    request: Request,
) -> Result<Json<StudioUploadRes>, ApiError> {
    const MAX_UPLOAD_BYTES: usize = 240 * 1024 * 1024;
    let files_dir = state.public_dir.join("assets").join("audio").join("files");
    fs::create_dir_all(&files_dir).map_err(internal_error)?;

    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if content_type.starts_with("multipart/form-data") {
        let mut multipart = Multipart::from_request(request, &state)
            .await
            .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Invalid multipart upload: {e}")))?;

        while let Some(mut field) = multipart
            .next_field()
            .await
            .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Multipart read error: {e}")))?
        {
            let fname_opt = field.file_name().map(|s| s.to_string());
            let Some(raw_filename) = fname_opt else {
                continue;
            };
            let safe_name = sanitize_audio_filename(&raw_filename)?;
            let tmp_path = files_dir.join(format!(".upload_{safe_name}.tmp"));
            let dst_path = files_dir.join(&safe_name);

            let mut out = tokio::fs::File::create(&tmp_path)
                .await
                .map_err(internal_error)?;
            let mut total: usize = 0;

            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Upload stream interrupted: {e}")))?
            {
                total = total.saturating_add(chunk.len());
                if total > MAX_UPLOAD_BYTES {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err(api_error(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "Audio file exceeds 240 MB upload limit.",
                    ));
                }
                out.write_all(&chunk).await.map_err(internal_error)?;
            }
            out.flush().await.map_err(internal_error)?;
            drop(out);

            if total == 0 {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "Uploaded audio file is empty (0 bytes).",
                ));
            }
            tokio::fs::rename(&tmp_path, &dst_path)
                .await
                .map_err(internal_error)?;

            return Ok(Json(StudioUploadRes {
                ok: true,
                path: format!("assets/audio/files/{safe_name}"),
                name: safe_name,
                size_bytes: total as u64,
            }));
        }

        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No audio file field found in multipart payload.",
        ));
    }

    let Json(req) = Json::<StudioUploadReq>::from_request(request, &state)
        .await
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Invalid upload JSON payload: {e}")))?;

    if req.source.eq_ignore_ascii_case("materials") {
        // STRICT READ-ONLY: validate filename strictly inside materials/assets/audio/ and COPY into public/assets/audio/files/
        let raw_name = req.materials_file.trim();
        if raw_name.is_empty()
            || raw_name.contains("..")
            || raw_name.contains('/')
            || raw_name.contains('\\')
            || raw_name.contains('\0')
            || !is_allowed_audio_ext(raw_name)
        {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "Invalid materials audio filename.",
            ));
        }
        let mat_dir = state.materials_dir.join("assets").join("audio");
        let src_path = mat_dir.join(raw_name);
        if !src_path.is_file() {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "Selected audio file was not found in materials/assets/audio/.",
            ));
        }
        let canon_dir = fs::canonicalize(&mat_dir).map_err(internal_error)?;
        let canon_src = fs::canonicalize(&src_path).map_err(internal_error)?;
        if !canon_src.starts_with(&canon_dir) {
            return Err(api_error(StatusCode::FORBIDDEN, "Path outside materials audio folder."));
        }
        let safe_name = sanitize_audio_filename(raw_name)?;
        let dst_path = files_dir.join(&safe_name);
        let copied = fs::copy(&canon_src, &dst_path).map_err(internal_error)?;
        return Ok(Json(StudioUploadRes {
            ok: true,
            path: format!("assets/audio/files/{safe_name}"),
            name: safe_name,
            size_bytes: copied,
        }));
    }

    if req.source.eq_ignore_ascii_case("upload") {
        let safe_name = sanitize_audio_filename(&req.filename)?;
        let b64 = match req.data_base64.split_once(',') {
            Some((_, payload)) => payload,
            None => req.data_base64.as_str(),
        };
        let bytes = decode_base64_bytes(b64)?;
        if bytes.is_empty() || bytes.len() > MAX_UPLOAD_BYTES {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "Audio file must be between 1 byte and 240 MB.",
            ));
        }
        let dst_path = files_dir.join(&safe_name);
        fs::write(&dst_path, &bytes).map_err(internal_error)?;
        return Ok(Json(StudioUploadRes {
            ok: true,
            path: format!("assets/audio/files/{safe_name}"),
            name: safe_name,
            size_bytes: bytes.len() as u64,
        }));
    }

    Err(api_error(
        StatusCode::BAD_REQUEST,
        "Unknown upload source. Expected multipart form-data, 'upload', or 'materials'.",
    ))
}

/// POST /api/studio/audio/save — Persists Sound Master manifest cleanly to public/assets/audio/manifest.json.
async fn studio_save_audio_manifest(
    State(state): State<Arc<AppState>>,
    Json(req): Json<StudioSaveReq>,
) -> Result<Json<StudioSaveRes>, ApiError> {
    if !req.manifest.is_object() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Manifest payload must be a JSON object.",
        ));
    }
    if contains_forbidden_materials_ref(&req.manifest) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Manifest must never reference materials/ or parent traversal paths.",
        ));
    }
    let audio_root = state.public_dir.join("assets").join("audio");
    fs::create_dir_all(&audio_root).map_err(internal_error)?;
    let manifest_path = audio_root.join("manifest.json");
    let tmp_path = audio_root.join("manifest.json.tmp");
    let pretty = serde_json::to_string_pretty(&req.manifest).map_err(internal_error)?;
    fs::write(&tmp_path, pretty).map_err(internal_error)?;
    fs::rename(&tmp_path, &manifest_path).map_err(internal_error)?;
    Ok(Json(StudioSaveRes {
        ok: true,
        path: "assets/audio/manifest.json".to_string(),
    }))
}

fn read_dialogue_manifest_value(public_dir: &Path) -> serde_json::Value {
    let dialogue_path = public_dir.join("assets").join("dialogue.json");
    if let Ok(raw) = fs::read_to_string(&dialogue_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if val.is_object() {
                return val;
            }
        }
    }
    serde_json::json!({
        "version": "1.0",
        "expressions": [],
        "lines": []
    })
}

fn write_dialogue_manifest_value(
    public_dir: &Path,
    val: &serde_json::Value,
) -> Result<(), ApiError> {
    if !val.is_object() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Dialogue payload must be a JSON object.",
        ));
    }
    if contains_forbidden_materials_ref(val) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Dialogue manifest must never reference materials/ or parent traversal paths.",
        ));
    }
    let assets_dir = public_dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(internal_error)?;
    let target = assets_dir.join("dialogue.json");
    let tmp = assets_dir.join("dialogue.json.tmp");
    let pretty = serde_json::to_string_pretty(val).map_err(internal_error)?;
    fs::write(&tmp, pretty).map_err(internal_error)?;
    fs::rename(&tmp, &target).map_err(internal_error)?;
    Ok(())
}

fn sanitize_slug(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let collapsed: String = cleaned
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if collapsed.is_empty() {
        fallback.to_string()
    } else {
        collapsed.chars().take(64).collect()
    }
}

fn is_allowed_image_ext(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Some("png")
    } else if lower.ends_with(".webp") {
        Some("webp")
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("jpg")
    } else {
        None
    }
}

#[derive(Serialize)]
struct StudioPortraitRes {
    ok: bool,
    expression: serde_json::Value,
}

/// GET /api/studio/dialogue — Returns public/assets/dialogue.json.
async fn studio_get_dialogue(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(read_dialogue_manifest_value(&state.public_dir)))
}

/// POST /api/studio/dialogue — Validates and atomically persists public/assets/dialogue.json.
async fn studio_save_dialogue(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<StudioSaveRes>, ApiError> {
    let target_obj = if let Some(inner) = payload.get("manifest") {
        if inner.is_object() {
            inner.clone()
        } else {
            payload
        }
    } else {
        payload
    };
    write_dialogue_manifest_value(&state.public_dir, &target_obj)?;
    Ok(Json(StudioSaveRes {
        ok: true,
        path: "assets/dialogue.json".to_string(),
    }))
}

/// POST /api/studio/portrait — Accepts PNG/WebP/JPG expression upload, stores safely in public/assets/portraits/,
/// and registers the expression inside public/assets/dialogue.json.
async fn studio_upload_portrait(
    State(state): State<Arc<AppState>>,
    request: Request,
) -> Result<Json<StudioPortraitRes>, ApiError> {
    const MAX_PORTRAIT_BYTES: usize = 12 * 1024 * 1024;
    let mut character_raw = String::from("Tanjiro Kamado");
    let mut label_raw = String::new();
    let mut key_raw = String::new();
    let mut orig_filename = String::new();
    let mut img_bytes: Vec<u8> = Vec::new();

    let mut multipart = Multipart::from_request(request, &state)
        .await
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Invalid portrait multipart upload: {e}")))?;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Multipart field error: {e}")))?
    {
        let field_name = field.name().unwrap_or("").to_string();
        if let Some(fname) = field.file_name().map(|s| s.to_string()) {
            orig_filename = fname;
            let mut total = 0usize;
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| api_error(StatusCode::BAD_REQUEST, format!("Portrait upload error: {e}")))?
            {
                total = total.saturating_add(chunk.len());
                if total > MAX_PORTRAIT_BYTES {
                    return Err(api_error(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "Portrait image exceeds 12 MB limit.",
                    ));
                }
                img_bytes.extend_from_slice(&chunk);
            }
        } else if let Ok(text) = field.text().await {
            match field_name.as_str() {
                "character" => character_raw = text,
                "label" => label_raw = text,
                "key" => key_raw = text,
                _ => {}
            }
        }
    }

    if img_bytes.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No portrait image uploaded.",
        ));
    }
    let ext = is_allowed_image_ext(&orig_filename).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "Only .png, .webp, and .jpg/.jpeg portrait images are supported.",
        )
    })?;

    let char_clean = if character_raw.trim().is_empty() {
        "Custom Character".to_string()
    } else {
        character_raw.trim().to_string()
    };
    let char_dir_slug = {
        let low = char_clean.to_ascii_lowercase();
        if low.contains("tanjiro") {
            "tanjiro".to_string()
        } else if low.contains("teoni") {
            "teoni".to_string()
        } else {
            sanitize_slug(&char_clean, "custom")
        }
    };

    let key_slug = if key_raw.trim().is_empty() {
        let label_slug = sanitize_slug(&label_raw, &sanitize_slug(&orig_filename, "custom_expr"));
        if label_slug.starts_with(&format!("{char_dir_slug}_")) {
            label_slug
        } else {
            format!("{char_dir_slug}_{label_slug}")
        }
    } else {
        sanitize_slug(&key_raw, "custom_expr")
    };

    let final_label = if label_raw.trim().is_empty() {
        key_slug.replace('_', " ")
    } else {
        label_raw.trim().to_string()
    };

    let file_stem = sanitize_slug(
        key_slug.strip_prefix(&format!("{char_dir_slug}_")).unwrap_or(&key_slug),
        "expression",
    );
    let safe_filename = format!("{file_stem}.{ext}");

    let portraits_root = state.public_dir.join("assets").join("portraits");
    let char_dir = portraits_root.join(&char_dir_slug);
    fs::create_dir_all(&char_dir).map_err(internal_error)?;
    let dst_path = char_dir.join(&safe_filename);
    fs::write(&dst_path, &img_bytes).map_err(internal_error)?;

    let rel_image_path = format!("assets/portraits/{char_dir_slug}/{safe_filename}");
    let new_expr = serde_json::json!({
        "key": key_slug,
        "label": final_label,
        "character": char_clean,
        "imagePath": rel_image_path,
    });

    // Register or update the expression directly inside public/assets/dialogue.json
    let mut dialogue_doc = read_dialogue_manifest_value(&state.public_dir);
    if !dialogue_doc.is_object() {
        dialogue_doc = serde_json::json!({ "version": "1.0", "expressions": [], "lines": [] });
    }
    if let Some(obj) = dialogue_doc.as_object_mut() {
        let expr_arr = obj
            .entry("expressions")
            .or_insert_with(|| serde_json::json!([]));
        if let Some(list) = expr_arr.as_array_mut() {
            if let Some(existing) = list.iter_mut().find(|item| {
                item.get("key").and_then(|v| v.as_str()) == Some(&key_slug)
            }) {
                *existing = new_expr.clone();
            } else {
                list.push(new_expr.clone());
            }
        }
    }
    write_dialogue_manifest_value(&state.public_dir, &dialogue_doc)?;

    Ok(Json(StudioPortraitRes {
        ok: true,
        expression: new_expr,
    }))
}
