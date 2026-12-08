-- [SPRINT 2 & 3 - SAVE SLOTS]: 20-Slot Save/Load/Reset per akun pengguna
CREATE TABLE IF NOT EXISTS save_slots (
    user_id INTEGER NOT NULL,
    slot_id INTEGER NOT NULL CHECK(slot_id BETWEEN 1 AND 20),
    location_name TEXT NOT NULL,
    ingame_time TEXT NOT NULL,
    objective TEXT NOT NULL,
    saved_at TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    PRIMARY KEY (user_id, slot_id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);
