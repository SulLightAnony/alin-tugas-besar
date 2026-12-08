-- [SPRINT 2 - BAB 4 - MIGRASI]: Tabel item vektor jimat & status segel jembatan terbuka
CREATE TABLE IF NOT EXISTS player_vectors (
    user_id INTEGER NOT NULL,
    item_id TEXT NOT NULL,
    vec_x REAL NOT NULL,
    vec_y REAL NOT NULL,
    collected_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(user_id, item_id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);

ALTER TABLE player_saves ADD COLUMN bridge_open INTEGER NOT NULL DEFAULT 0;
