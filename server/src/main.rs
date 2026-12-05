use argon2::{
    password_hash::{
        Error as PasswordError, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    },
    Argon2,
};
use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    routing::post,
    Json, Router,
};
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;
use tower_http::services::ServeDir;

const SESSION_COOKIE: &str = "vector_valley_session";
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);

type ApiError = (StatusCode, Json<ErrRes>);

struct AppState {
    db: Mutex<Connection>,
    sessions: Mutex<HashMap<String, Session>>,
    auth_slots: Semaphore,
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

#[derive(Deserialize)]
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
}

fn api_error(status: StatusCode, message: &str) -> ApiError {
    (
        status,
        Json(ErrRes {
            error: message.to_string(),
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

/// Menjalankan migrasi 02_add_stats.sql secara idempoten dengan memeriksa
/// `pragma_table_info('player_saves')` sebelum mengeksekusi tiap perintah `ALTER TABLE`.
fn migrate_stats_02(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let migration_sql = include_str!("../../migrations/02_add_stats.sql");
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    for raw_stmt in migration_sql.split(';') {
        // Bersihkan komentar baris `--` dan spasi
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

        // Ekstrak nama kolom dari `ALTER TABLE player_saves ADD COLUMN <col_name> ...`
        let tokens: Vec<&str> = stmt.split_whitespace().collect();
        if tokens.len() >= 6
            && tokens[0].eq_ignore_ascii_case("ALTER")
            && tokens[1].eq_ignore_ascii_case("TABLE")
            && tokens[2].eq_ignore_ascii_case("player_saves")
            && tokens[3].eq_ignore_ascii_case("ADD")
            && tokens[4].eq_ignore_ascii_case("COLUMN")
        {
            let col_name = tokens[5].trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']');
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('player_saves') WHERE name = ?1)",
                [col_name],
                |row| row.get(0),
            )?;
            if !exists {
                tx.execute(stmt, [])?;
            }
        } else {
            tx.execute(stmt, [])?;
        }
    }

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

fn resolve_paths() -> (PathBuf, PathBuf) {
    if Path::new("../public").is_dir() {
        (PathBuf::from("game.db"), PathBuf::from("../public"))
    } else {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        (manifest_dir.join("game.db"), manifest_dir.join("../public"))
    }
}

#[tokio::main]
async fn main() {
    let (db_path, public_dir) = resolve_paths();
    let mut conn = Connection::open(&db_path).expect("Gagal membuka game.db");
    let init_sql = include_str!("../../migrations/01_init.sql");
    conn.execute_batch(init_sql)
        .expect("Gagal menjalankan migrasi SQLite 01_init.sql");
    migrate_passwords(&mut conn).expect("Gagal menjalankan migrasi kata sandi");
    migrate_stats_02(&mut conn).expect("Gagal menjalankan migrasi SQLite 02_add_stats.sql");
    seed_default_account(&mut conn).expect("Gagal melakukan seeding akun default DSC");

    let state = Arc::new(AppState {
        db: Mutex::new(conn),
        sessions: Mutex::new(HashMap::new()),
        auth_slots: Semaphore::new(2),
    });
    let app = Router::new()
        .route("/api/login", post(login_or_register))
        .route("/api/logout", post(logout))
        .route("/api/save", post(save_progress))
        .nest_service("/", ServeDir::new(&public_dir))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Database SQLite: {}", db_path.display());
    println!("Folder statis: {}", public_dir.display());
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

fn find_user(conn: &Connection, username: &str) -> rusqlite::Result<Option<(i64, String)>> {
    conn.query_row(
        "SELECT id, password_hash FROM users WHERE username = ?1",
        [username],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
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

    let res = conn
        .query_row(
            "SELECT pos_x, pos_y, map_id, spotted_count, distance_walked, demons_slain,
                    player_level, player_exp, stat_points, skill_points, highest_stage,
                    stats_json, skills_json, keybinds_json
             FROM player_saves WHERE user_id = ?1",
            [user_id],
            |row| {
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
                })
            },
        )
        .map_err(internal_error)?;

    Ok(res)
}

async fn login_or_register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AuthReq>,
) -> Result<(HeaderMap, Json<AuthRes>), ApiError> {
    if req.username.trim().is_empty() || req.password.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Username and password are required.",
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

async fn save_progress(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<SaveReq>,
) -> Result<&'static str, ApiError> {
    let user_id = {
        let sessions = lock(&state.sessions)?;
        session_token(&headers)
            .and_then(|token| sessions.get(token))
            .filter(|session| session.expires_at > Instant::now())
            .map(|session| session.user_id)
            .ok_or_else(|| {
                api_error(
                    StatusCode::UNAUTHORIZED,
                    "Session expired. Please sign in again.",
                )
            })?
    };
    let conn = lock(&state.db)?;
    let affected = conn
        .execute(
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
                 updated_at = CURRENT_TIMESTAMP
             WHERE user_id = ?15",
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
                user_id
            ],
        )
        .map_err(internal_error)?;
    if affected == 0 {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Save record not found for this account.",
        ));
    }
    Ok("OK")
}
