-- Migrasi 02: Menambahkan kolom statistik Aljabar Linear & progres Demon Slayer Counterfeit
ALTER TABLE player_saves ADD COLUMN spotted_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN distance_walked REAL NOT NULL DEFAULT 0.0;
ALTER TABLE player_saves ADD COLUMN demons_slain INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN player_level INTEGER NOT NULL DEFAULT 1;
ALTER TABLE player_saves ADD COLUMN player_exp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN stat_points INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_saves ADD COLUMN skill_points INTEGER NOT NULL DEFAULT 1;
ALTER TABLE player_saves ADD COLUMN highest_stage INTEGER NOT NULL DEFAULT 1;
ALTER TABLE player_saves ADD COLUMN stats_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE player_saves ADD COLUMN skills_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE player_saves ADD COLUMN keybinds_json TEXT NOT NULL DEFAULT '{}';
