-- [SPRINT 3 - BAB 5 - MIGRASI]: Cuaca Rantai Markov, Will Power, Support Unlock, player_catches & battle_logs idempoten
ALTER TABLE player_saves ADD COLUMN current_weather INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN will_power INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN unlocked_supports_json TEXT NOT NULL DEFAULT '[]';

CREATE TABLE IF NOT EXISTS player_catches (
    user_id INTEGER NOT NULL,
    catch_id INTEGER NOT NULL,
    caught_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(user_id, catch_id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE IF NOT EXISTS battle_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    battle_id TEXT NOT NULL,
    turn_no INTEGER NOT NULL,
    enemy_action TEXT NOT NULL,
    prob_attack REAL NOT NULL,
    prob_defend REAL NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(user_id, battle_id, turn_no),
    FOREIGN KEY (user_id) REFERENCES users(id)
);
