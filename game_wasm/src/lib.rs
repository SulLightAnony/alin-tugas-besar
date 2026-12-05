mod linalg;

use linalg::{trainer_can_see, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use wasm_bindgen::prelude::*;

pub const TILE_SIZE: f32 = 16.0;
pub const CHUNK_TILES: usize = 16;
pub const CHUNKS_X: usize = 8;
pub const CHUNKS_Y: usize = 8;
pub const MAP_W: usize = CHUNK_TILES * CHUNKS_X; // 128 tiles
pub const MAP_H: usize = CHUNK_TILES * CHUNKS_Y; // 128 tiles
pub const WORLD_W: f32 = MAP_W as f32 * TILE_SIZE; // 2048.0 px
pub const WORLD_H: f32 = MAP_H as f32 * TILE_SIZE; // 2048.0 px
pub const VIEW_W: f32 = 480.0;
pub const VIEW_H: f32 = 270.0;
pub const ACTIVE_LOGIC_MARGIN: f32 = 320.0;

// Input bitmask
const BTN_UP: u8 = 1 << 0;
const BTN_DOWN: u8 = 1 << 1;
const BTN_LEFT: u8 = 1 << 2;
const BTN_RIGHT: u8 = 1 << 3;

// Tile IDs (Wind Zone / Tile 3 permanently removed per 2.0 Master Design)
const TILE_GRASS: u8 = 0;
const TILE_WALL: u8 = 1; // Trees, cliffs, boulders, building perimeter walls
const TILE_ICE: u8 = 2; // Frozen Lake (momentum + smooth velocity interpolation)
const TILE_PATH: u8 = 4; // Dirt trails & Wisteria Torii clearing
const TILE_FLOOR: u8 = 5; // Enterable building wooden plank interior

// Facing directions (4-way sprite grid)
const DIR_DOWN: u8 = 0;
const DIR_UP: u8 = 1;
const DIR_LEFT: u8 = 2;
const DIR_RIGHT: u8 = 3;

// 4 Enemy Archetypes (Section 6.1)
const DEMON_NORMAL: u8 = 0; // Wanderer
const DEMON_SWIFT: u8 = 1; // Feral Stalker (high AGI, long-range i-frame dash)
const DEMON_BRUTE: u8 = 2; // Iron-Hide Brute (high DEF & ATK)
const DEMON_TEONI: u8 = 3; // Boss: Teoni / Hand Demon

// 3 Ambient Encounter Personalities (Section 6.2)
const PERS_AMBUSHER: u8 = 0; // Lunges from shadows with directional `!`
const PERS_WATCHER: u8 = 1; // Motionless until player crosses trainer_can_see cone
const PERS_PATROL: u8 = 2; // Unaware patrol -> eligible for Stealth Red Thread

// Demon AI states
const AI_PATROL: u8 = 0;
const AI_WATCH: u8 = 1;
const AI_CHASE: u8 = 2;
const AI_WINDUP: u8 = 3;
const AI_LUNGE: u8 = 4;
const AI_RECOVER: u8 = 5;
const AI_DASH: u8 = 6; // Invulnerable evade/flank dash
const AI_STUNNED: u8 = 7; // Posture Broken (3.0s stun + Execution window)

// Teoni Boss 4 Lore-Accurate Unique Attacks (Section 6.1)
const TEONI_ATK_NONE: u8 = 0;
const TEONI_ATK_FLURRY: u8 = 1; // 4-hit rapid alternating Multi-Arm Flurry Barrage
const TEONI_ATK_BURROW_GRAB: u8 = 2; // Subterranean Extending Arm Grab (hazard circles)
const TEONI_ATK_CRUSH_SLAM: u8 = 3; // Dual-Palm Crushing Slam (high-ATK AoE shockwave)
const TEONI_ATK_WHIP: u8 = 4; // Sweeping Tentacle-Arm Whip (180-degree sweeping arc)

// Clock: 1 real second = 1 in-game minute (00:00 -> 06:00 = 360.0 minutes)
const DAWN_START_MIN: f32 = 270.0; // 04:30
const TEONI_TRIGGER_MIN: f32 = 300.0; // 05:00 (Daytime threshold; Teoni spawns)
const BOSS_HOLD_MIN: f32 = 359.0; // 05:59 cap while Teoni is alive
const SUNRISE_TARGET_MIN: f32 = 360.0; // 06:00

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E3779B97F4A7C15 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct PlayerStats {
    #[serde(default)]
    pub olfactory: u32,
    #[serde(default)]
    pub swordsmanship: u32,
    #[serde(default)]
    pub concentration: u32,
    #[serde(default)]
    pub agility: u32,
    #[serde(default)]
    pub willpower: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillLoadout {
    #[serde(default = "default_unlocked_skills")]
    pub unlocked: Vec<u8>,
    #[serde(default = "default_skill_levels")]
    pub levels: BTreeMap<u8, u8>, // 1..=8 => Lv 1..=5; 9 (Breath Endurance) => Lv 0..=5
    #[serde(default = "default_equip_1")]
    pub equip_q: Option<u8>,
    #[serde(default)]
    pub equip_e: Option<u8>,
    #[serde(default)]
    pub equip_r: Option<u8>,
}

fn default_unlocked_skills() -> Vec<u8> {
    vec![1]
}

fn default_skill_levels() -> BTreeMap<u8, u8> {
    let mut m = BTreeMap::new();
    m.insert(1, 1);
    m
}

fn default_equip_1() -> Option<u8> {
    Some(1)
}

impl Default for SkillLoadout {
    fn default() -> Self {
        Self {
            unlocked: vec![1],
            levels: default_skill_levels(),
            equip_q: Some(1),
            equip_e: None,
            equip_r: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistData {
    pub pos_x: f32,
    pub pos_y: f32,
    pub map_id: String,
    pub spotted_count: u64,
    pub distance_walked: f64,
    pub demons_slain: u64,
    pub player_level: u32,
    pub player_exp: u32,
    pub stat_points: u32,
    pub skill_points: u32,
    pub highest_stage: u32,
    pub stats_json: String,
    pub skills_json: String,
    #[serde(default = "default_json_obj")]
    pub keybinds_json: String,
}

fn default_json_obj() -> String {
    "{}".to_string()
}

#[derive(Clone, Debug, Serialize)]
struct Building {
    id: u8,
    name: String,
    interior_x: f32,
    interior_y: f32,
    interior_w: f32,
    interior_h: f32,
    roof_x: f32,
    roof_y: f32,
    roof_w: f32,
    roof_h: f32,
    roof_alpha: f32,
}

#[derive(Clone, Debug, Serialize)]
struct Lantern {
    x: f32,
    y: f32,
    kind: u8, // 0 = Stone Lantern, 1 = Wisteria Lantern
}

#[derive(Clone, Debug, Serialize)]
struct CanopyProp {
    x: f32,
    y: f32,
    radius: f32,
    kind: u8, // 0 = Pine, 1 = Wisteria
}

#[derive(Clone, Debug, Serialize)]
struct MedicinalHerb {
    id: u32,
    x: f32,
    y: f32,
    active: bool,
    respawn_timer: f32,
}

#[derive(Clone, Debug, Serialize)]
struct HazardZone {
    x: f32,
    y: f32,
    radius: f32,
    timer: f32,
    max_timer: f32,
    erupted_timer: f32,
    damage: f32,
    posture_mult: f32,
    kind: u8, // 0 = Teoni Subterranean Arm Grab, 1 = Teoni Dual-Palm Crushing Slam
    source_demon_id: u32,
    resolved: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
struct StruggleState {
    active: bool,
    demon_id: u32,
    progress: f32,
    delta_def: f32,
    delta_click: f32,
    push_rate: f32,
    win_damage: f32,
    loss_damage: f32,
    from_skill: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
struct StealthThread {
    active: bool,
    demon_id: u32,
    points: Vec<[f32; 2]>,
    corridor_width: f32,
    in_kill_range: bool,
}

#[derive(Clone, Debug)]
struct Demon {
    id: u32,
    kind: u8,
    personality: u8,
    pos: Vec2,
    vel: Vec2,
    dir: Vec2,
    facing: u8,
    hp: f32,
    max_hp: f32,
    posture: f32,
    max_posture: f32,
    atk: f32,
    def: f32,
    agi: f32,
    speed: f32,
    radius: f32,
    damage: f32,
    sight_range: f32,
    sight_fov: f32,
    ai_state: u8,
    state_timer: f32,
    windup_total: f32,
    stun_timer: f32,
    posture_regen_delay: f32,
    dash_timer: f32,
    dash_cd: f32,
    dash_dir: Vec2,
    iframe_timer: f32,
    attack_hit_applied: bool,
    attack_posture_mult: f32,
    teoni_attack: u8,
    teoni_flurry_left: u8,
    teoni_next_atk_idx: u8,
    patrol_a: Vec2,
    patrol_b: Vec2,
    patrol_to_b: bool,
    spotted_player: bool,
    seeing_player: bool,
    alert_timer: f32,
    opening_thread_timer: f32,
    hurt_flash: f32,
    burn_timer: f32,
    burn_tick: f32,
    slow_timer: f32,
    lunge_dir: Vec2,
    last_hit_dir: Vec2,
    anim_time: f32,
    wheel_hit_cooldown: f32,
    stealth_seed: f32,
    asleep: bool,
}

#[derive(Clone, Debug)]
struct ExpOrb {
    pos: Vec2,
    vel: Vec2,
    value: u32,
    age: f32,
}

#[derive(Clone, Debug, Serialize)]
struct SlashVfx {
    pos: Vec2,
    dir: Vec2,
    radius: f32,
    fov_deg: f32,
    combo_step: u8,
    element: u8, // 0 = steel, 1 = water, 2 = fire, 3 = heavy crimson, 4 = boss tentacle whip
    timer: f32,
    duration: f32,
}

#[derive(Clone, Debug)]
struct Projectile {
    pos: Vec2,
    vel: Vec2,
    radius: f32,
    damage: f32,
    element: u8,
    life: f32,
    hit_ids: Vec<u32>,
}

#[derive(Clone, Debug, Serialize)]
struct Particle {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    color: [u8; 4],
    emissive: bool,
    life: f32,
    max_life: f32,
}

#[derive(Clone, Debug, Serialize)]
struct FloatingText {
    pos: Vec2,
    text: String,
    color: String,
    life: f32,
    max_life: f32,
    large: bool,
}

#[derive(Clone, Debug, Serialize)]
struct AfterImage {
    pos: Vec2,
    facing: u8,
    alpha: f32,
    is_fire: bool,
}

#[derive(Clone, Debug, Serialize)]
struct RingVfx {
    pos: Vec2,
    radius: f32,
    max_radius: f32,
    color: [u8; 4],
    life: f32,
    max_life: f32,
}

#[derive(Clone, Debug, Serialize)]
struct ScentIndicator {
    dir_x: f32,
    dir_y: f32,
    dist: f32,
    kind: u8,
    opening_thread: bool,
}

#[derive(Clone, Debug, Serialize)]
struct LightEmit {
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    intensity: f32,
}

#[derive(Clone, Debug)]
struct PendingTide {
    timer: f32,
    wave_index: u8,
}

#[derive(Clone, Debug, Serialize)]
struct TelemetrySnapshot {
    player_vel: [f32; 2],
    player_speed: f32,
    aim_dir: [f32; 2],
    current_tile: u8,
    nearest_demon_dist: f32,
    nearest_demon_dot: f32,
    nearest_demon_cos_threshold: f32,
    nearest_demon_in_los: bool,
    wall_contact_active: bool,
    last_wall_normal: [f32; 2],
    last_wall_proj: [f32; 2],
    last_wall_slide: [f32; 2],
    active_opening_threads: usize,
    active_demons: usize,
    sleeping_demons: usize,
    spotted_count: u64,
    distance_walked: f64,
}

#[derive(Clone, Debug, Serialize)]
struct RenderDemon {
    id: u32,
    kind: u8,
    personality: u8,
    x: f32,
    y: f32,
    dir_x: f32,
    dir_y: f32,
    facing: u8,
    hp: f32,
    max_hp: f32,
    posture: f32,
    max_posture: f32,
    sight_range: f32,
    sight_fov: f32,
    ai_state: u8,
    stun_timer: f32,
    dashing: bool,
    telegraph_glint: bool, // Strictly Night-Only (00:00 - 04:59) <= 0.30s before strike!
    teoni_attack: u8,
    spotted_player: bool,
    seeing_player: bool,
    alert_timer: f32,
    opening_thread_timer: f32,
    hurt_flash: f32,
    burning: bool,
    slowed: bool,
    anim_time: f32,
}

#[derive(Clone, Debug, Serialize)]
struct BossRenderInfo {
    id: u32,
    name: String,
    hp: f32,
    max_hp: f32,
    posture: f32,
    max_posture: f32,
    stunned: bool,
    attack: u8,
}

#[derive(Clone, Debug, Serialize)]
struct RenderState {
    // Camera, Zoom & Clock
    cam_x: f32,
    cam_y: f32,
    cam_zoom: f32,
    cam_focus_x: f32,
    cam_focus_y: f32,
    cinematic_grade: f32,
    shake_x: f32,
    shake_y: f32,
    hit_flash: f32,
    game_minutes: f32,
    clock_hour: u8,
    clock_min: u8,
    dawn_progress: f32,
    objective: String,
    stage_status: u8, // 0 = playing, 1 = dawn_victory, 2 = fallen
    paused: bool,
    level_up_banner: f32,
    boss_banner: f32,

    // Player
    player_x: f32,
    player_y: f32,
    player_facing: u8,
    player_moving: bool,
    player_anim: f32,
    aim_x: f32,
    aim_y: f32,
    hp: f32,
    max_hp: f32,
    sp: f32,
    max_sp: f32,
    posture: f32,
    max_posture: f32,
    player_stun_timer: f32,
    guarding: bool,
    parry_active: bool,
    ult: f32,
    has_light_item: bool,
    dash_timer: f32,
    iframe_timer: f32,
    hurt_flash: f32,
    combo_step: u8,
    rhythm_ready: bool,
    lock_on_id: Option<u32>,
    nearby_herb_id: Option<u32>,
    executable_demon_id: Option<u32>,
    water_wheel_active: bool,
    flowing_dance_timer: f32,
    whirlpool_timer: f32,
    constant_flux_timer: f32,
    constant_flux_angle: f32,
    hinokami_timer: f32,
    hinokami_max_duration: f32,
    is_spotted: bool,

    // Phase 2 Combat Systems
    struggle: StruggleState,
    stealth_thread: StealthThread,
    boss: Option<BossRenderInfo>,
    camp_timer: f32,

    // Progression & Cooldowns
    player_level: u32,
    player_exp: u32,
    exp_to_next: u32,
    stat_points: u32,
    skill_points: u32,
    demons_slain: u64,
    run_kills: u32,
    highest_stage: u32,
    stats: PlayerStats,
    skills: SkillLoadout,
    cd_q: f32,
    cd_q_max: f32,
    cd_e: f32,
    cd_e_max: f32,
    cd_dash: f32,
    cd_dash_max: f32,

    // World Layers & Entities
    building_alphas: Vec<f32>,
    herbs: Vec<MedicinalHerb>,
    hazards: Vec<HazardZone>,
    demons: Vec<RenderDemon>,
    minimap_enemies: Vec<[f32; 4]>,
    orbs: Vec<[f32; 3]>,
    slashes: Vec<SlashVfx>,
    projectiles: Vec<[f32; 5]>,
    particles: Vec<Particle>,
    texts: Vec<FloatingText>,
    afterimages: Vec<AfterImage>,
    rings: Vec<RingVfx>,
    scents: Vec<ScentIndicator>,
    lights: Vec<LightEmit>,
    blood_events: Vec<[f32; 6]>,
    sfx: Vec<String>,
    telemetry: TelemetrySnapshot,
}

#[derive(Clone, Debug, Serialize)]
struct MapInitData {
    width: usize,
    height: usize,
    chunk_tiles: usize,
    tile_size: f32,
    tiles: Vec<u8>,
    buildings: Vec<Building>,
    lanterns: Vec<Lantern>,
    canopies: Vec<CanopyProp>,
    torii: [f32; 2],
    frozen_lake_center: [f32; 2],
}

fn generate_fujikasane_forest() -> (
    Vec<u8>,
    Vec<Building>,
    Vec<Lantern>,
    Vec<CanopyProp>,
    Vec<MedicinalHerb>,
    [f32; 2],
    [f32; 2],
) {
    let mut tiles = vec![TILE_GRASS; MAP_W * MAP_H];
    let mut rng = Rng::new(0xF011_CA5A_1280);

    let set = |grid: &mut [u8], x: usize, y: usize, v: u8| {
        if x < MAP_W && y < MAP_H {
            grid[y * MAP_W + x] = v;
        }
    };

    // 1. Thick Mountain Perimeter Cliff / Forest Border (3 tiles thick)
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            if x < 3 || y < 3 || x >= MAP_W - 3 || y >= MAP_H - 3 {
                set(&mut tiles, x, y, TILE_WALL);
            }
        }
    }

    // 2. Organic Pine & Boulder Groves scattered across Mount Fujikasane
    for _ in 0..235 {
        let gx = rng.range(7.0, (MAP_W - 8) as f32) as usize;
        let gy = rng.range(7.0, (MAP_H - 8) as f32) as usize;
        let w = (rng.next_u64() % 3 + 2) as usize;
        let h = (rng.next_u64() % 3 + 2) as usize;
        for dy in 0..h {
            for dx in 0..w {
                if (dx == 0 || dx == w - 1) && (dy == 0 || dy == h - 1) && rng.next_f32() < 0.45 {
                    continue;
                }
                set(&mut tiles, gx + dx, gy + dy, TILE_WALL);
            }
        }
    }

    // 3. Carve Winding Dirt Trails & Central Wisteria Torii Clearing (center = 64, 68)
    let carve_circle = |grid: &mut [u8], cx: i32, cy: i32, r: i32, tile_id: u8| {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    let tx = cx + dx;
                    let ty = cy + dy;
                    if tx >= 4 && ty >= 4 && tx < (MAP_W - 4) as i32 && ty < (MAP_H - 4) as i32 {
                        grid[ty as usize * MAP_W + tx as usize] = tile_id;
                    }
                }
            }
        }
    };

    let carve_path = |grid: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, half_w: i32| {
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2).max(1);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let sway = (t * PI * 2.0).sin() * 2.5;
            let px = (x0 as f32 + (x1 - x0) as f32 * t + sway) as i32;
            let py = (y0 as f32 + (y1 - y0) as f32 * t) as i32;
            carve_circle(grid, px, py, half_w, TILE_PATH);
        }
    };

    carve_circle(&mut tiles, 64, 68, 9, TILE_PATH);
    carve_circle(&mut tiles, 64, 62, 6, TILE_PATH);
    carve_path(&mut tiles, 64, 68, 45, 44, 2);
    carve_path(&mut tiles, 64, 68, 42, 74, 2);
    carve_path(&mut tiles, 64, 68, 90, 66, 2);
    carve_path(&mut tiles, 64, 68, 80, 92, 2);
    carve_path(&mut tiles, 64, 60, 64, 22, 2);
    carve_path(&mut tiles, 64, 74, 60, 108, 2);

    // 4. Large Frozen Lake Landmark (Tile 2 — Momentum & Velocity Interpolation)
    let lake_cx = 44i32;
    let lake_cy = 36i32;
    for dy in -12..=12 {
        for dx in -16..=16 {
            let nx = dx as f32 / 15.0;
            let ny = dy as f32 / 11.0;
            let ripple = ((dx as f32 * 0.35).sin() * (dy as f32 * 0.4).cos()) * 0.12;
            if nx * nx + ny * ny + ripple <= 1.0 {
                let tx = (lake_cx + dx) as usize;
                let ty = (lake_cy + dy) as usize;
                if tx >= 5 && ty >= 5 && tx < MAP_W - 5 && ty < MAP_H - 5 {
                    set(&mut tiles, tx, ty, TILE_ICE);
                }
            }
        }
    }
    for dy in -1..=1 {
        for dx in -1..=1 {
            set(&mut tiles, (lake_cx + dx) as usize, (lake_cy + dy) as usize, TILE_WALL);
        }
    }
    carve_circle(&mut tiles, lake_cx + 10, lake_cy + 10, 4, TILE_PATH);

    // 5. Three Enterable Forest Structures with Roof Fade AABBs
    let mut buildings = Vec::new();
    let building_specs: &[(u8, &str, usize, usize, usize, usize)] = &[
        (1, "Woodcutter's Hut", 37, 65, 10, 8),
        (2, "Ruined Mountain Shrine", 84, 56, 12, 9),
        (3, "Wisteria Guardhouse", 76, 84, 10, 8),
    ];

    for &(id, name, bx, by, bw, bh) in building_specs {
        for y in (by.saturating_sub(2))..=(by + bh + 1).min(MAP_H - 4) {
            for x in (bx.saturating_sub(2))..=(bx + bw + 1).min(MAP_W - 4) {
                if tiles[y * MAP_W + x] == TILE_WALL {
                    tiles[y * MAP_W + x] = TILE_GRASS;
                }
            }
        }
        for dy in 0..bh {
            for dx in 0..bw {
                let tx = bx + dx;
                let ty = by + dy;
                let is_border = dx == 0 || dx == bw - 1 || dy == 0 || dy == bh - 1;
                set(&mut tiles, tx, ty, if is_border { TILE_WALL } else { TILE_FLOOR });
            }
        }
        let door_x = bx + bw / 2 - 1;
        set(&mut tiles, door_x, by + bh - 1, TILE_FLOOR);
        set(&mut tiles, door_x + 1, by + bh - 1, TILE_FLOOR);
        set(&mut tiles, door_x, by + bh, TILE_PATH);
        set(&mut tiles, door_x + 1, by + bh, TILE_PATH);

        let side_y = by + bh / 2 - 1;
        let side_x = if bx < 64 { bx + bw - 1 } else { bx };
        set(&mut tiles, side_x, side_y, TILE_FLOOR);
        set(&mut tiles, side_x, side_y + 1, TILE_FLOOR);

        buildings.push(Building {
            id,
            name: name.to_string(),
            interior_x: (bx + 1) as f32 * TILE_SIZE,
            interior_y: (by + 1) as f32 * TILE_SIZE,
            interior_w: (bw - 2) as f32 * TILE_SIZE,
            interior_h: (bh - 2) as f32 * TILE_SIZE,
            roof_x: bx as f32 * TILE_SIZE,
            roof_y: by as f32 * TILE_SIZE,
            roof_w: bw as f32 * TILE_SIZE,
            roof_h: bh as f32 * TILE_SIZE,
            roof_alpha: 1.0,
        });
    }

    // 6. Central Wisteria Torii Gate Pillars
    set(&mut tiles, 62, 62, TILE_WALL);
    set(&mut tiles, 66, 62, TILE_WALL);
    let torii = [64.5 * TILE_SIZE, 62.5 * TILE_SIZE];

    // 7. Stone & Wisteria Lanterns
    let lanterns = vec![
        Lantern { x: 61.5 * TILE_SIZE, y: 64.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 67.5 * TILE_SIZE, y: 64.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 60.5 * TILE_SIZE, y: 71.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 68.5 * TILE_SIZE, y: 71.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 54.5 * TILE_SIZE, y: 54.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 46.5 * TILE_SIZE, y: 47.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 35.5 * TILE_SIZE, y: 44.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 54.5 * TILE_SIZE, y: 31.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 41.5 * TILE_SIZE, y: 74.0 * TILE_SIZE, kind: 0 },
        Lantern { x: 42.0 * TILE_SIZE, y: 68.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 89.5 * TILE_SIZE, y: 66.0 * TILE_SIZE, kind: 0 },
        Lantern { x: 89.5 * TILE_SIZE, y: 60.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 80.5 * TILE_SIZE, y: 93.0 * TILE_SIZE, kind: 0 },
        Lantern { x: 81.0 * TILE_SIZE, y: 87.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 64.5 * TILE_SIZE, y: 28.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 57.5 * TILE_SIZE, y: 102.5 * TILE_SIZE, kind: 1 },
    ];

    // 8. Medicinal Forest Herbs at Landmarks (Section 6.3)
    let herb_coords: &[(f32, f32)] = &[
        (60.5, 67.5), // West of Central Torii Clearing
        (41.5, 69.5), // Inside Woodcutter's Hut
        (53.5, 48.5), // Frozen Lake South Shore
        (33.5, 39.5), // Frozen Lake West Glade
        (89.5, 59.5), // Inside Ruined Mountain Shrine
        (81.5, 88.5), // Inside Wisteria Guardhouse
        (64.5, 31.5), // Northern Wisteria Grove
        (58.5, 98.5), // Southern Forest Path
    ];
    let mut herbs = Vec::new();
    for (idx, &(hx, hy)) in herb_coords.iter().enumerate() {
        let tx = hx as usize;
        let ty = hy as usize;
        if tiles[ty * MAP_W + tx] == TILE_WALL {
            set(&mut tiles, tx, ty, TILE_GRASS);
        }
        herbs.push(MedicinalHerb {
            id: (idx + 1) as u32,
            x: hx * TILE_SIZE,
            y: hy * TILE_SIZE,
            active: true,
            respawn_timer: 0.0,
        });
    }

    // 9. Layer 3 Overhead Tree Canopies (1.22x Parallax)
    let mut canopies = Vec::new();
    for _ in 0..95 {
        let cx = rng.range(80.0, WORLD_W - 80.0);
        let cy = rng.range(80.0, WORLD_H - 80.0);
        let d_lake = Vec2::new(cx, cy)
            .sub(Vec2::new(lake_cx as f32 * TILE_SIZE, lake_cy as f32 * TILE_SIZE))
            .norm();
        if d_lake < 190.0 {
            continue;
        }
        let over_building = buildings.iter().any(|b| {
            cx >= b.roof_x - 32.0
                && cx <= b.roof_x + b.roof_w + 32.0
                && cy >= b.roof_y - 32.0
                && cy <= b.roof_y + b.roof_h + 32.0
        });
        if over_building {
            continue;
        }
        let d_spawn = Vec2::new(cx, cy).sub(Vec2::new(64.0 * TILE_SIZE, 68.0 * TILE_SIZE)).norm();
        if d_spawn < 110.0 {
            continue;
        }
        canopies.push(CanopyProp {
            x: cx,
            y: cy,
            radius: rng.range(26.0, 44.0),
            kind: if rng.next_f32() < 0.28 { 1 } else { 0 },
        });
    }

    let lake_center = [lake_cx as f32 * TILE_SIZE, lake_cy as f32 * TILE_SIZE];
    (tiles, buildings, lanterns, canopies, herbs, torii, lake_center)
}

fn is_solid_tiles(tiles: &[u8], px: f32, py: f32) -> bool {
    if px < TILE_SIZE * 2.0
        || py < TILE_SIZE * 2.0
        || px >= WORLD_W - TILE_SIZE * 2.0
        || py >= WORLD_H - TILE_SIZE * 2.0
    {
        return true;
    }
    let tx = (px.floor() as i32).div_euclid(TILE_SIZE as i32).clamp(0, (MAP_W - 1) as i32) as usize;
    let ty = (py.floor() as i32).div_euclid(TILE_SIZE as i32).clamp(0, (MAP_H - 1) as i32) as usize;
    tiles[ty * MAP_W + tx] == TILE_WALL
}

fn hits_wall_tiles(tiles: &[u8], cx: f32, cy: f32) -> bool {
    let half = 6.0;
    is_solid_tiles(tiles, cx - half, cy - half)
        || is_solid_tiles(tiles, cx + half, cy - half)
        || is_solid_tiles(tiles, cx - half, cy + half)
        || is_solid_tiles(tiles, cx + half, cy + half)
}

fn point_to_segment_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b.sub(a);
    let len_sq = ab.dot(ab);
    if len_sq < 1e-6 {
        return p.sub(a).norm();
    }
    let t = (p.sub(a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a.add(ab.scale(t));
    p.sub(proj).norm()
}

fn skill_prereq(skill_id: u8) -> Option<u8> {
    match skill_id {
        1 => None,
        2 => Some(1),
        3 => Some(2),
        7 => Some(3),
        4 => Some(1),
        5 => Some(4),
        6 => Some(5),
        8 => Some(6),
        _ => None,
    }
}

fn is_ultimate_skill(skill_id: u8) -> bool {
    skill_id == 7 || skill_id == 8
}

fn skill_sp_cost(skill_id: u8) -> f32 {
    match skill_id {
        1 => 18.0,
        2 => 22.0,
        3 => 28.0,
        4 => 24.0,
        5 => 30.0,
        6 => 34.0,
        _ => 0.0,
    }
}

fn skill_base_cd(skill_id: u8) -> f32 {
    match skill_id {
        1 => 3.4,
        2 => 4.8,
        3 => 8.5,
        4 => 5.2,
        5 => 7.2,
        6 => 7.8,
        _ => 1.0,
    }
}

fn skill_atk_multiplier(skill_id: u8) -> f32 {
    match skill_id {
        1 => 2.25,
        2 => 2.05,
        3 => 1.75,
        4 => 2.40,
        5 => 2.55,
        6 => 3.10,
        7 => 2.80,
        8 => 3.40,
        _ => 1.50,
    }
}

#[wasm_bindgen]
pub struct GameEngine {
    // Seamless 128x128 Open World
    tiles: Vec<u8>,
    buildings: Vec<Building>,
    lanterns: Vec<Lantern>,
    canopies: Vec<CanopyProp>,
    herbs: Vec<MedicinalHerb>,
    torii: [f32; 2],
    frozen_lake_center: [f32; 2],
    rng: Rng,
    map_id: String,

    // Legacy compatibility buffer
    legacy_buffer: Vec<u8>,

    // Player physics & state
    player_pos: Vec2,
    player_vel: Vec2,
    player_facing: u8,
    player_anim: f32,
    aim_dir: Vec2,
    mouse_world: Vec2,
    input_mask: u8,
    attack_held: bool,
    attack_just_pressed: bool,
    heavy_held: bool,
    heavy_just_pressed: bool,
    guard_held: bool,
    guard_just_pressed: bool,
    parry_window_timer: f32,
    parry_cooldown: f32,
    player_stun_timer: f32,

    hp: f32,
    sp: f32,
    posture: f32,
    ult: f32,
    has_light_item: bool,
    dash_timer: f32,
    dash_attack_window: f32,
    dash_dir: Vec2,
    cd_dash: f32,
    iframe_timer: f32,
    hurt_flash: f32,
    combo_step: u8,
    heavy_combo_step: u8,
    attack_timer: f32,
    combo_reset_timer: f32,
    rhythm_window_timer: f32,
    lock_on_id: Option<u32>,

    // Active Skills & Cooldowns
    cd_q: f32,
    cd_q_max: f32,
    cd_e: f32,
    cd_e_max: f32,
    water_wheel_timer: f32,
    water_wheel_dir: Vec2,
    flowing_dance_timer: f32,
    pending_tides: Vec<PendingTide>,
    whirlpool_timer: f32,
    whirlpool_burst_done: bool,
    constant_flux_timer: f32,
    constant_flux_tick: f32,
    constant_flux_hits: u32,
    constant_flux_angle: f32,
    hinokami_timer: f32,

    // Phase 2 Cinematic, Struggle, Stealth, Anti-Camping & Teoni Boss
    cinematic_timer: f32,
    cam_zoom: f32,
    cam_focus: Vec2,
    cinematic_grade: f32,
    struggle: StruggleState,
    stealth_thread: StealthThread,
    camp_anchor: Vec2,
    camp_timer: f32,
    anti_camp_waves: u32,
    teoni_spawned: bool,
    teoni_defeated: bool,
    boss_banner: f32,

    // Progression & SQLite stats
    spotted: bool,
    spotted_count: u64,
    distance_walked: f64,
    demons_slain: u64,
    run_kills: u32,
    player_level: u32,
    player_exp: u32,
    stat_points: u32,
    skill_points: u32,
    highest_stage: u32,
    stats: PlayerStats,
    skills: SkillLoadout,
    keybinds_json: String,

    // Dynamic Clock & World Loop
    game_minutes: f32,
    spawn_timer: f32,
    stage_status: u8,
    paused: bool,
    hit_stop_timer: f32,
    screen_shake: f32,
    hit_flash: f32,
    level_up_banner: f32,
    elapsed: f32,

    // Entities & VFX
    next_demon_id: u32,
    demons: Vec<Demon>,
    hazards: Vec<HazardZone>,
    orbs: Vec<ExpOrb>,
    slashes: Vec<SlashVfx>,
    projectiles: Vec<Projectile>,
    particles: Vec<Particle>,
    texts: Vec<FloatingText>,
    afterimages: Vec<AfterImage>,
    rings: Vec<RingVfx>,
    blood_events: Vec<[f32; 6]>,
    sfx_queue: Vec<String>,
    pending_blood: Vec<[f32; 6]>,
    pending_sfx: Vec<String>,

    // Camera
    cam_pos: Vec2,

    // Linear Algebra Telemetry
    last_wall_normal: Vec2,
    last_wall_proj: Vec2,
    last_wall_slide: Vec2,
    wall_contact_timer: f32,
}

#[wasm_bindgen]
impl GameEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(pos_x: f32, pos_y: f32) -> Self {
        let (tiles, buildings, lanterns, canopies, herbs, torii, frozen_lake_center) =
            generate_fujikasane_forest();
        let spawn = Vec2::new(64.0 * TILE_SIZE, 68.0 * TILE_SIZE);

        let mut engine = Self {
            tiles,
            buildings,
            lanterns,
            canopies,
            herbs,
            torii,
            frozen_lake_center,
            rng: Rng::new(0xD3A0_51A7_E216),
            map_id: "mount_fujikasane".to_string(),
            legacy_buffer: vec![0; 240 * 160 * 4],
            player_pos: spawn,
            player_vel: Vec2::new(0.0, 0.0),
            player_facing: DIR_DOWN,
            player_anim: 0.0,
            aim_dir: Vec2::new(0.0, -1.0),
            mouse_world: Vec2::new(spawn.x, spawn.y - 48.0),
            input_mask: 0,
            attack_held: false,
            attack_just_pressed: false,
            heavy_held: false,
            heavy_just_pressed: false,
            guard_held: false,
            guard_just_pressed: false,
            parry_window_timer: 0.0,
            parry_cooldown: 0.0,
            player_stun_timer: 0.0,
            hp: 100.0,
            sp: 100.0,
            posture: 10.0,
            ult: 20.0,
            has_light_item: false,
            dash_timer: 0.0,
            dash_attack_window: 0.0,
            dash_dir: Vec2::new(0.0, -1.0),
            cd_dash: 0.0,
            iframe_timer: 0.0,
            hurt_flash: 0.0,
            combo_step: 0,
            heavy_combo_step: 0,
            attack_timer: 0.0,
            combo_reset_timer: 0.0,
            rhythm_window_timer: 0.0,
            lock_on_id: None,
            cd_q: 0.0,
            cd_q_max: 3.4,
            cd_e: 0.0,
            cd_e_max: 4.8,
            water_wheel_timer: 0.0,
            water_wheel_dir: Vec2::new(1.0, 0.0),
            flowing_dance_timer: 0.0,
            pending_tides: Vec::new(),
            whirlpool_timer: 0.0,
            whirlpool_burst_done: false,
            constant_flux_timer: 0.0,
            constant_flux_tick: 0.0,
            constant_flux_hits: 0,
            constant_flux_angle: 0.0,
            hinokami_timer: 0.0,
            cinematic_timer: 0.0,
            cam_zoom: 1.0,
            cam_focus: spawn,
            cinematic_grade: 0.0,
            struggle: StruggleState::default(),
            stealth_thread: StealthThread::default(),
            camp_anchor: spawn,
            camp_timer: 0.0,
            anti_camp_waves: 0,
            teoni_spawned: false,
            teoni_defeated: false,
            boss_banner: 0.0,
            spotted: false,
            spotted_count: 0,
            distance_walked: 0.0,
            demons_slain: 0,
            run_kills: 0,
            player_level: 1,
            player_exp: 0,
            stat_points: 0,
            skill_points: 1,
            highest_stage: 1,
            stats: PlayerStats::default(),
            skills: SkillLoadout::default(),
            keybinds_json: "{}".to_string(),
            game_minutes: 0.0,
            spawn_timer: 4.0,
            stage_status: 0,
            paused: false,
            hit_stop_timer: 0.0,
            screen_shake: 0.0,
            hit_flash: 0.0,
            level_up_banner: 0.0,
            elapsed: 0.0,
            next_demon_id: 1,
            demons: Vec::new(),
            hazards: Vec::new(),
            orbs: Vec::new(),
            slashes: Vec::new(),
            projectiles: Vec::new(),
            particles: Vec::new(),
            texts: Vec::new(),
            afterimages: Vec::new(),
            rings: Vec::new(),
            blood_events: Vec::new(),
            sfx_queue: Vec::new(),
            pending_blood: Vec::new(),
            pending_sfx: Vec::new(),
            cam_pos: Vec2::new(spawn.x - VIEW_W * 0.5, spawn.y - VIEW_H * 0.5),
            last_wall_normal: Vec2::new(0.0, 0.0),
            last_wall_proj: Vec2::new(0.0, 0.0),
            last_wall_slide: Vec2::new(0.0, 0.0),
            wall_contact_timer: 0.0,
        };

        if pos_x > 48.0
            && pos_y > 48.0
            && pos_x < WORLD_W - 48.0
            && pos_y < WORLD_H - 48.0
            && !((pos_x - 32.0).abs() < 0.5 && (pos_y - 112.0).abs() < 0.5)
            && !engine.hits_wall(pos_x, pos_y)
        {
            engine.player_pos = Vec2::new(pos_x, pos_y);
            engine.camp_anchor = engine.player_pos;
            engine.cam_focus = engine.player_pos;
        }
        engine.snap_camera();
        engine
    }

    pub fn load_profile_json(&mut self, json: &str) {
        if let Ok(data) = serde_json::from_str::<PersistData>(json) {
            let from_fujikasane = data.map_id == "mount_fujikasane";
            self.map_id = "mount_fujikasane".to_string();
            self.spotted_count = data.spotted_count;
            self.distance_walked = data.distance_walked;
            self.demons_slain = data.demons_slain;
            self.player_level = data.player_level.max(1);
            self.player_exp = data.player_exp;
            self.stat_points = data.stat_points;
            self.skill_points = data.skill_points;
            self.highest_stage = data.highest_stage.max(1);
            if !data.keybinds_json.is_empty() {
                self.keybinds_json = data.keybinds_json;
            }

            if let Ok(parsed_stats) = serde_json::from_str::<PlayerStats>(&data.stats_json) {
                self.stats = parsed_stats;
            }
            if let Ok(parsed_skills) = serde_json::from_str::<SkillLoadout>(&data.skills_json) {
                let mut sk = parsed_skills;
                if !sk.unlocked.contains(&1) {
                    sk.unlocked.push(1);
                }
                for &sid in &sk.unlocked {
                    sk.levels.entry(sid).or_insert(1);
                }
                if sk.equip_q.is_none() && sk.equip_e != Some(1) {
                    sk.equip_q = Some(1);
                }
                self.skills = sk;
            }

            let is_starter_default =
                (data.pos_x - 32.0).abs() < 0.5 && (data.pos_y - 112.0).abs() < 0.5;
            if from_fujikasane
                && !is_starter_default
                && data.pos_x > 48.0
                && data.pos_y > 48.0
                && data.pos_x < WORLD_W - 48.0
                && data.pos_y < WORLD_H - 48.0
                && !self.hits_wall(data.pos_x, data.pos_y)
            {
                self.player_pos = Vec2::new(data.pos_x, data.pos_y);
            } else {
                self.player_pos = Vec2::new(64.0 * TILE_SIZE, 68.0 * TILE_SIZE);
            }

            self.camp_anchor = self.player_pos;
            self.hp = self.max_hp();
            self.sp = self.max_sp();
            self.posture = 10.0;
            self.snap_camera();
        }
    }

    pub fn set_keybinds_json(&mut self, json: &str) {
        self.keybinds_json = json.to_string();
    }

    pub fn get_save_payload_json(&self) -> String {
        let payload = PersistData {
            pos_x: self.player_pos.x,
            pos_y: self.player_pos.y,
            map_id: self.map_id.clone(),
            spotted_count: self.spotted_count,
            distance_walked: (self.distance_walked * 100.0).round() / 100.0,
            demons_slain: self.demons_slain,
            player_level: self.player_level,
            player_exp: self.player_exp,
            stat_points: self.stat_points,
            skill_points: self.skill_points,
            highest_stage: self.highest_stage,
            stats_json: serde_json::to_string(&self.stats).unwrap_or_else(|_| "{}".to_string()),
            skills_json: serde_json::to_string(&self.skills).unwrap_or_else(|_| "{}".to_string()),
            keybinds_json: self.keybinds_json.clone(),
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn get_map_init_json(&self) -> String {
        let data = MapInitData {
            width: MAP_W,
            height: MAP_H,
            chunk_tiles: CHUNK_TILES,
            tile_size: TILE_SIZE,
            tiles: self.tiles.clone(),
            buildings: self.buildings.clone(),
            lanterns: self.lanterns.clone(),
            canopies: self.canopies.clone(),
            torii: self.torii,
            frozen_lake_center: self.frozen_lake_center,
        };
        serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn start_world(&mut self, keep_saved_pos: bool) {
        self.map_id = "mount_fujikasane".to_string();
        if !keep_saved_pos || self.hits_wall(self.player_pos.x, self.player_pos.y) {
            self.player_pos = Vec2::new(64.0 * TILE_SIZE, 68.0 * TILE_SIZE);
        }
        self.player_vel = Vec2::new(0.0, 0.0);
        self.hp = self.max_hp();
        self.sp = self.max_sp();
        self.posture = 10.0;
        self.ult = 20.0;
        self.has_light_item = false;
        self.dash_timer = 0.0;
        self.dash_attack_window = 0.0;
        self.cd_dash = 0.0;
        self.iframe_timer = 0.5;
        self.hurt_flash = 0.0;
        self.combo_step = 0;
        self.heavy_combo_step = 0;
        self.attack_timer = 0.0;
        self.combo_reset_timer = 0.0;
        self.rhythm_window_timer = 0.0;
        self.guard_held = false;
        self.guard_just_pressed = false;
        self.parry_window_timer = 0.0;
        self.parry_cooldown = 0.0;
        self.player_stun_timer = 0.0;
        self.lock_on_id = None;
        self.cd_q = 0.0;
        self.cd_e = 0.0;
        self.water_wheel_timer = 0.0;
        self.flowing_dance_timer = 0.0;
        self.pending_tides.clear();
        self.whirlpool_timer = 0.0;
        self.constant_flux_timer = 0.0;
        self.hinokami_timer = 0.0;
        self.cinematic_timer = 0.0;
        self.cam_zoom = 1.0;
        self.cam_focus = self.player_pos;
        self.cinematic_grade = 0.0;
        self.struggle = StruggleState::default();
        self.stealth_thread = StealthThread::default();
        self.camp_anchor = self.player_pos;
        self.camp_timer = 0.0;
        self.anti_camp_waves = 0;
        self.teoni_spawned = false;
        self.teoni_defeated = false;
        self.boss_banner = 0.0;
        self.game_minutes = 0.0;
        self.spawn_timer = 6.0;
        self.stage_status = 0;
        self.paused = false;
        self.hit_stop_timer = 0.0;
        self.screen_shake = 0.0;
        self.hit_flash = 0.0;
        self.level_up_banner = 0.0;
        self.run_kills = 0;
        self.spotted = false;
        self.demons.clear();
        self.hazards.clear();
        self.orbs.clear();
        self.slashes.clear();
        self.projectiles.clear();
        self.particles.clear();
        self.texts.clear();
        self.afterimages.clear();
        self.rings.clear();
        self.blood_events.clear();
        self.sfx_queue.clear();
        self.pending_blood.clear();
        self.pending_sfx.clear();
        for b in &mut self.buildings {
            b.roof_alpha = 1.0;
        }
        for h in &mut self.herbs {
            h.active = true;
            h.respawn_timer = 0.0;
        }
        self.snap_camera();

        // Populate Mount Fujikasane Forest with 3 encounter personalities (Ambusher, Watcher, Unaware Patrol)
        let world_patrols: &[(u8, u8, (f32, f32), (f32, f32))] = &[
            // Near Central Torii & North Trail
            (DEMON_NORMAL, PERS_PATROL, (56.0, 56.0), (49.0, 50.0)),
            (DEMON_NORMAL, PERS_WATCHER, (74.0, 62.0), (80.0, 62.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (64.0, 48.0), (64.0, 38.0)),
            // Near Woodcutter's Hut (West)
            (DEMON_NORMAL, PERS_PATROL, (49.0, 72.0), (42.0, 75.0)),
            (DEMON_SWIFT, PERS_PATROL, (34.0, 62.0), (34.0, 52.0)),
            (DEMON_BRUTE, PERS_WATCHER, (32.0, 75.0), (38.0, 82.0)),
            // Near Frozen Lake Shore (NW)
            (DEMON_NORMAL, PERS_PATROL, (54.0, 40.0), (56.0, 30.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (44.0, 48.0), (34.0, 46.0)),
            (DEMON_BRUTE, PERS_PATROL, (44.0, 23.0), (54.0, 24.0)),
            // Near Ruined Mountain Shrine (East)
            (DEMON_NORMAL, PERS_WATCHER, (82.0, 65.0), (96.0, 65.0)),
            (DEMON_BRUTE, PERS_PATROL, (90.0, 72.0), (84.0, 78.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (96.0, 52.0), (88.0, 46.0)),
            // Near Wisteria Guardhouse (SE)
            (DEMON_NORMAL, PERS_PATROL, (72.0, 86.0), (72.0, 96.0)),
            (DEMON_SWIFT, PERS_PATROL, (88.0, 92.0), (94.0, 84.0)),
            // Southern Valley & Northern Ridge
            (DEMON_NORMAL, PERS_PATROL, (60.0, 92.0), (54.0, 102.0)),
            (DEMON_BRUTE, PERS_WATCHER, (64.0, 25.0), (74.0, 25.0)),
        ];

        for &(kind, pers, (ax, ay), (bx, by)) in world_patrols {
            let p1 = Vec2::new(ax * TILE_SIZE, ay * TILE_SIZE);
            let p2 = Vec2::new(bx * TILE_SIZE, by * TILE_SIZE);
            if !self.hits_wall(p1.x, p1.y) {
                self.spawn_demon_at(kind, pers, p1, p2);
            }
        }
    }

    pub fn start_stage(&mut self, _stage_id: u32, keep_saved_pos: bool) {
        self.start_world(keep_saved_pos);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.input_mask = 0;
            self.attack_held = false;
            self.attack_just_pressed = false;
            self.heavy_held = false;
            self.heavy_just_pressed = false;
            self.guard_held = false;
            self.guard_just_pressed = false;
        }
    }

    pub fn set_game_minutes(&mut self, minutes: f32) {
        self.game_minutes = minutes.clamp(0.0, SUNRISE_TARGET_MIN);
    }

    pub fn set_ult(&mut self, val: f32) {
        self.ult = val.clamp(0.0, 100.0);
    }

    pub fn get_hinokami_duration(&self) -> f32 {
        self.hinokami_duration()
    }

    pub fn set_player_position(&mut self, x: f32, y: f32) {
        let cx = x.clamp(48.0, WORLD_W - 48.0);
        let cy = y.clamp(48.0, WORLD_H - 48.0);
        if !self.hits_wall(cx, cy) {
            self.player_pos = Vec2::new(cx, cy);
            self.camp_anchor = self.player_pos;
            self.snap_camera();
        }
    }

    pub fn set_input(&mut self, mask: u8) {
        self.input_mask = mask;
    }

    pub fn set_mouse_world(&mut self, wx: f32, wy: f32) {
        self.mouse_world = Vec2::new(wx, wy);
        if self.lock_on_id.is_none() {
            let d = self.mouse_world.sub(self.player_pos);
            if d.norm() > 1e-4 {
                self.aim_dir = d.normalize();
            }
        }
    }

    pub fn set_attack_state(&mut self, held: bool, just_pressed: bool) {
        self.attack_held = held;
        if just_pressed {
            self.attack_just_pressed = true;
            // Neck-Cutting Struggle spam-click clash (Section 5.4)
            if self.struggle.active && !self.paused && self.stage_status == 0 {
                self.handle_struggle_click();
            }
        }
    }

    pub fn set_heavy_attack_state(&mut self, held: bool, just_pressed: bool) {
        self.heavy_held = held;
        if just_pressed {
            self.heavy_just_pressed = true;
        }
    }

    pub fn set_guard_state(&mut self, held: bool, just_pressed: bool) {
        self.guard_held = held;
        if just_pressed {
            self.guard_just_pressed = true;
            self.try_open_parry_window();
        }
    }

    /// Context-aware F key (Section 4): prioritizes Parrying incoming threat > Consuming nearby Herb (when injured) > Block/Parry
    pub fn trigger_context_f(&mut self, held: bool, just_pressed: bool) {
        if self.paused || self.stage_status != 0 {
            return;
        }
        if just_pressed {
            let imminent_threat = self.has_imminent_enemy_attack();
            if !imminent_threat && self.hp < self.max_hp() - 0.5 && self.find_nearby_herb().is_some() {
                if self.trigger_interact() {
                    return;
                }
            }
        }
        self.set_guard_state(held, just_pressed);
    }

    pub fn trigger_interact(&mut self) -> bool {
        if self.paused || self.stage_status != 0 || self.struggle.active || self.player_stun_timer > 0.0 {
            return false;
        }
        let Some(herb_idx) = self.find_nearby_herb() else {
            return false;
        };
        let max_hp = self.max_hp();
        let heal = (max_hp * 0.45).round();
        self.hp = (self.hp + heal).min(max_hp);
        let h_pos = Vec2::new(self.herbs[herb_idx].x, self.herbs[herb_idx].y);
        self.herbs[herb_idx].active = false;
        self.herbs[herb_idx].respawn_timer = 90.0;
        self.pending_sfx.push("herb_heal".to_string());
        self.push_text(
            h_pos.add(Vec2::new(0.0, -16.0)),
            &format!("+{} HP HERB", heal as i32),
            "#5ce09e",
            true,
        );
        self.rings.push(RingVfx {
            pos: self.player_pos,
            radius: 4.0,
            max_radius: 34.0,
            color: [92, 224, 158, 230],
            life: 0.32,
            max_life: 0.32,
        });
        for _ in 0..14 {
            let a = self.rng.range(0.0, PI * 2.0);
            let spd = self.rng.range(18.0, 58.0);
            self.particles.push(Particle {
                pos: h_pos,
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - 24.0),
                size: 2.2,
                color: [110, 240, 175, 255],
                emissive: true,
                life: 0.48,
                max_life: 0.48,
            });
        }
        true
    }

    /// Lock-On Toggle (Section 5.5 — MMB / Tab)
    pub fn toggle_lock_on(&mut self) {
        if self.paused || self.stage_status != 0 {
            return;
        }
        if self.lock_on_id.is_some() {
            self.lock_on_id = None;
            self.pending_sfx.push("ui_back".to_string());
            return;
        }
        // Pick active demon closest to mouse cursor within 360 px of Tanjiro
        let mut best_id = None;
        let mut best_score = f32::MAX;
        for d in &self.demons {
            if d.asleep {
                continue;
            }
            let dist_player = d.pos.sub(self.player_pos).norm();
            if dist_player > 360.0 {
                continue;
            }
            let dist_mouse = d.pos.sub(self.mouse_world).norm();
            let score = dist_mouse + dist_player * 0.25;
            if score < best_score {
                best_score = score;
                best_id = Some(d.id);
            }
        }
        if let Some(id) = best_id {
            self.lock_on_id = Some(id);
            self.pending_sfx.push("lock_on".to_string());
        }
    }

    pub fn trigger_dash(&mut self) {
        if self.paused || self.stage_status != 0 || self.struggle.active || self.player_stun_timer > 0.0 {
            return;
        }
        // Neutral-state rule: cannot dash mid-attack or mid-dash
        if self.attack_timer > 0.0 || self.dash_timer > 0.0 || self.water_wheel_timer > 0.0 {
            return;
        }
        let sp_cost = 16.0;
        if self.cd_dash > 0.0 || self.sp < sp_cost {
            return;
        }
        self.sp -= sp_cost;
        self.guard_held = false;
        self.parry_window_timer = 0.0;

        let input = self.read_input_vec();
        self.dash_dir = if input.norm() > 0.0 {
            input.normalize()
        } else {
            self.aim_dir.normalize()
        };
        if self.dash_dir.norm() < 1e-4 {
            self.dash_dir = Vec2::new(1.0, 0.0);
        }
        self.dash_timer = 0.18;
        self.dash_attack_window = 0.36; // Enables Dash-Light (1.5x) & Dash-Heavy (3.0x)
        self.cd_dash = (0.62 * self.cdr_mult()).max(0.32);
        self.iframe_timer = self
            .iframe_timer
            .max(0.24 + self.stats.agility as f32 * 0.015);
        self.pending_sfx.push("dodge".to_string());

        let near_danger = self
            .demons
            .iter()
            .any(|d| !d.asleep && d.pos.sub(self.player_pos).norm() <= 44.0);
        if near_danger {
            self.add_ult(6.5);
            self.push_text(
                self.player_pos.add(Vec2::new(0.0, -18.0)),
                "EVADE +ULT",
                "#73daca",
                false,
            );
        }

        for _ in 0..8 {
            let jitter = Vec2::new(self.rng.range(-45.0, 45.0), self.rng.range(-45.0, 45.0));
            let v = self.dash_dir.scale(-70.0).add(jitter);
            self.particles.push(Particle {
                pos: self.player_pos,
                vel: v,
                size: 2.0,
                color: [120, 220, 255, 220],
                emissive: true,
                life: 0.25,
                max_life: 0.25,
            });
        }
    }

    pub fn trigger_skill_slot(&mut self, slot: u8) {
        if self.paused || self.stage_status != 0 || self.struggle.active || self.player_stun_timer > 0.0 {
            return;
        }
        let skill_id = match slot {
            0 => self.skills.equip_q,
            1 => self.skills.equip_e,
            2 => self.skills.equip_r,
            _ => None,
        };
        let Some(id) = skill_id else {
            return;
        };

        if slot == 2 {
            if !is_ultimate_skill(id) || self.ult < 100.0 {
                return;
            }
            self.ult = 0.0;
            self.execute_skill(id);
        } else {
            let cd = if slot == 0 { self.cd_q } else { self.cd_e };
            let cost = self.skill_sp_cost_for(id);
            if cd > 0.0 || self.sp < cost {
                return;
            }
            self.sp -= cost;
            let full_cd = self.skill_cd_for(id);
            if slot == 0 {
                self.cd_q = full_cd;
                self.cd_q_max = full_cd;
            } else {
                self.cd_e = full_cd;
                self.cd_e_max = full_cd;
            }
            self.execute_skill(id);
        }
    }

    pub fn allocate_stat(&mut self, stat_idx: u8) -> bool {
        if self.stat_points == 0 {
            return false;
        }
        match stat_idx {
            0 => self.stats.olfactory += 1,
            1 => self.stats.swordsmanship += 1,
            2 => {
                self.stats.concentration += 1;
                self.sp = (self.sp + 15.0).min(self.max_sp());
            }
            3 => self.stats.agility += 1,
            4 => {
                self.stats.willpower += 1;
                self.hp = (self.hp + 18.0).min(self.max_hp());
            }
            _ => return false,
        }
        self.stat_points -= 1;
        self.pending_sfx.push("ui_upgrade".to_string());
        true
    }

    pub fn unlock_skill(&mut self, skill_id: u8) -> bool {
        if !(1..=8).contains(&skill_id) || self.skill_points == 0 {
            return false;
        }
        if self.skills.unlocked.contains(&skill_id) {
            return false;
        }
        if let Some(req) = skill_prereq(skill_id) {
            if !self.skills.unlocked.contains(&req) {
                return false;
            }
        }
        self.skill_points -= 1;
        self.skills.unlocked.push(skill_id);
        self.skills.unlocked.sort();
        self.skills.levels.insert(skill_id, 1);

        if is_ultimate_skill(skill_id) {
            if self.skills.equip_r.is_none() {
                self.skills.equip_r = Some(skill_id);
            }
        } else if self.skills.equip_q.is_none() {
            self.skills.equip_q = Some(skill_id);
        } else if self.skills.equip_e.is_none() {
            self.skills.equip_e = Some(skill_id);
        }

        self.pending_sfx.push("level_up".to_string());
        true
    }

    /// Upgrade an unlocked Breathing Art (Lv. 1 -> Lv. 5) or Breath Endurance mastery (ID 9, Lv. 0 -> Lv. 5)
    pub fn upgrade_skill(&mut self, skill_id: u8) -> bool {
        if self.skill_points == 0 {
            return false;
        }
        if skill_id == 9 {
            let cur = self.breath_endurance_level();
            if cur >= 5 {
                return false;
            }
            self.skill_points -= 1;
            self.skills.levels.insert(9, cur + 1);
            self.pending_sfx.push("ui_upgrade".to_string());
            return true;
        }
        if !(1..=8).contains(&skill_id) || !self.skills.unlocked.contains(&skill_id) {
            return false;
        }
        let cur = self.skill_level(skill_id);
        if cur >= 5 {
            return false;
        }
        self.skill_points -= 1;
        self.skills.levels.insert(skill_id, cur + 1);
        self.pending_sfx.push("ui_upgrade".to_string());
        true
    }

    pub fn equip_skill(&mut self, skill_id: u8, slot: u8) -> bool {
        if !self.skills.unlocked.contains(&skill_id) {
            return false;
        }
        if slot == 2 {
            if !is_ultimate_skill(skill_id) {
                return false;
            }
            self.skills.equip_r = Some(skill_id);
            self.pending_sfx.push("ui_upgrade".to_string());
            return true;
        }
        if is_ultimate_skill(skill_id) {
            return false;
        }
        match slot {
            0 => {
                if self.skills.equip_e == Some(skill_id) {
                    self.skills.equip_e = self.skills.equip_q;
                }
                self.skills.equip_q = Some(skill_id);
            }
            1 => {
                if self.skills.equip_q == Some(skill_id) {
                    self.skills.equip_q = self.skills.equip_e;
                }
                self.skills.equip_e = Some(skill_id);
            }
            _ => return false,
        }
        self.pending_sfx.push("ui_upgrade".to_string());
        true
    }

    pub fn step(&mut self, dt_raw: f32) {
        self.step_inner(dt_raw);
        self.sfx_queue = std::mem::take(&mut self.pending_sfx);
        self.blood_events = std::mem::take(&mut self.pending_blood);
    }

    fn step_inner(&mut self, dt_raw: f32) {
        let real_dt = dt_raw.clamp(0.001, 0.05);

        if self.paused {
            self.attack_just_pressed = false;
            self.heavy_just_pressed = false;
            self.guard_just_pressed = false;
            return;
        }

        self.elapsed += real_dt;
        self.level_up_banner = (self.level_up_banner - real_dt).max(0.0);
        self.boss_banner = (self.boss_banner - real_dt).max(0.0);
        self.hit_flash = (self.hit_flash - real_dt).max(0.0);
        self.screen_shake = (self.screen_shake - real_dt * 18.0).max(0.0);
        self.wall_contact_timer = (self.wall_contact_timer - real_dt).max(0.0);

        // Smooth camera zoom & cinematic color grading
        let target_zoom = if self.cinematic_timer > 0.0 || self.struggle.active {
            1.22
        } else {
            1.0
        };
        let target_grade = if self.cinematic_timer > 0.0 || self.struggle.active {
            1.0
        } else {
            0.0
        };
        let zoom_rate = (7.5 * real_dt).min(1.0);
        self.cam_zoom += (target_zoom - self.cam_zoom) * zoom_rate;
        self.cinematic_grade += (target_grade - self.cinematic_grade) * zoom_rate;

        // Micro hit-stop (50ms on Perfect Parry / Execution impact)
        // Preserve buffered player click/parry inputs across hit-stop so follow-up executions feel ultra-responsive!
        if self.hit_stop_timer > 0.0 {
            self.hit_stop_timer = (self.hit_stop_timer - real_dt).max(0.0);
            self.update_vfx(real_dt * 0.25);
            return;
        }

        if self.stage_status != 0 {
            self.update_vfx(real_dt);
            self.attack_just_pressed = false;
            self.heavy_just_pressed = false;
            self.guard_just_pressed = false;
            return;
        }

        // Active Neck-Cutting Struggle (NO slow-motion, NO time limit, sustained low-freq camera rumble!)
        if self.struggle.active {
            self.update_struggle(real_dt);
            self.update_vfx(real_dt);
            self.update_camera(real_dt);
            self.attack_just_pressed = false;
            self.heavy_just_pressed = false;
            self.guard_just_pressed = false;
            return;
        }

        // Clean Decapitation Slow-Motion (0.25x time scale!)
        let dt = if self.cinematic_timer > 0.0 {
            self.cinematic_timer = (self.cinematic_timer - real_dt).max(0.0);
            real_dt * 0.25
        } else {
            real_dt
        };

        // Dynamic Clock: 1 real sec = 1 in-game minute
        // Holds at 05:59 while Teoni Boss Battle is underway (Section 3.4 & 6.1)
        let clock_cap = if self.teoni_spawned && !self.teoni_defeated {
            BOSS_HOLD_MIN
        } else {
            SUNRISE_TARGET_MIN
        };
        self.game_minutes = (self.game_minutes + dt).min(clock_cap);

        // Trigger Teoni Boss Battle automatically at 05:00 wherever Tanjiro stands!
        if self.game_minutes >= TEONI_TRIGGER_MIN && !self.teoni_spawned {
            self.spawn_teoni_boss();
        }
        // Sunrise 06:00 Dawn Victory once Teoni is defeated!
        if self.teoni_defeated && self.game_minutes >= SUNRISE_TARGET_MIN {
            self.stage_status = 1;
            self.highest_stage = self.highest_stage.max(2);
            self.hit_flash = 0.45;
            self.pending_sfx.push("dawn_victory".to_string());
            return;
        }

        // Lock-On target validation & Aim Vector update (Section 5.5)
        self.update_lock_on_and_aim();

        // Player timers & resources
        self.iframe_timer = (self.iframe_timer - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        self.cd_dash = (self.cd_dash - dt).max(0.0);
        self.dash_attack_window = (self.dash_attack_window - dt).max(0.0);
        self.cd_q = (self.cd_q - dt).max(0.0);
        self.cd_e = (self.cd_e - dt).max(0.0);
        self.attack_timer = (self.attack_timer - dt).max(0.0);
        self.combo_reset_timer = (self.combo_reset_timer - dt).max(0.0);
        self.rhythm_window_timer = (self.rhythm_window_timer - dt).max(0.0);
        self.parry_window_timer = (self.parry_window_timer - dt).max(0.0);
        self.parry_cooldown = (self.parry_cooldown - dt).max(0.0);
        if self.player_stun_timer > 0.0 {
            self.player_stun_timer = (self.player_stun_timer - dt).max(0.0);
            if self.player_stun_timer <= 0.0 && self.posture <= 0.1 {
                self.posture = 5.0; // Restore half posture when recovering from 3.0s stun
            }
        }
        if self.combo_reset_timer <= 0.0 {
            self.combo_step = 0;
            self.heavy_combo_step = 0;
        }

        let sp_regen = 16.0 + self.stats.concentration as f32 * 2.8;
        self.sp = (self.sp + sp_regen * dt).min(self.max_sp());

        // Strict Passive Posture Recovery Rule (Section 5.2):
        // Recovers ONLY when standing still or walking; CANCELLED during attacking, dashing, blocking, stunned, or hit!
        let can_recover_posture = self.attack_timer <= 0.0
            && self.dash_timer <= 0.0
            && self.water_wheel_timer <= 0.0
            && !self.guard_held
            && self.parry_window_timer <= 0.0
            && self.player_stun_timer <= 0.0
            && self.hurt_flash <= 0.0
            && !self.struggle.active;
        if can_recover_posture {
            self.posture = (self.posture + 1.5 * dt).min(10.0);
        }

        // 1. Movement & Wall Slide + Frozen Lake Momentum
        self.update_player_movement(dt);

        // 2. Enterable Building Roof Fade (1.0 -> 0.10 over 0.2s)
        self.update_building_roofs(dt);

        // 3. Herb Respawn Timers
        for h in &mut self.herbs {
            if !h.active {
                h.respawn_timer -= dt;
                if h.respawn_timer <= 0.0 {
                    h.active = true;
                }
            }
        }

        // 4. Stealth Red Thread Corridor Tracking (Section 5.6 — regular unaware demons only)
        self.update_stealth_thread();

        // 5. Player Combat Kit (Light/Heavy/Dash-Light/Dash-Heavy + Stealth & Posture Executions)
        self.update_manual_combat();
        self.update_active_skills(dt);
        self.update_projectiles(dt);

        // 6. Teoni Hazard Zones (Subterranean Arm Grab & Crushing Slam)
        self.update_hazards(dt);

        // 7. Ambient Forest Spawner (1-demon early cap / 2-demon late cap) & 40s Anti-Camping
        self.update_spawner_and_anti_camp(dt);

        // 8. Demon AI (Active Logic Buffer + Night-Only Telegraph Glint + Teoni 4 Unique Moves)
        self.update_demons(dt);

        // 9. EXP Orbs, VFX & Camera
        self.update_orbs(dt);
        self.update_vfx(dt);
        self.update_camera(real_dt);

        self.attack_just_pressed = false;
        self.heavy_just_pressed = false;
        self.guard_just_pressed = false;
    }

    pub fn update(&mut self) {
        self.step(1.0 / 60.0);
    }

    pub fn get_render_state_json(&self) -> String {
        let (shake_x, shake_y) = if self.struggle.active {
            // Low-frequency sustained rumble during Neck-Cutting Struggle (Section 5.4)
            (
                (self.elapsed * 26.0).sin() * 2.2,
                (self.elapsed * 21.0).cos() * 1.9,
            )
        } else if self.screen_shake > 0.1 {
            (
                (self.elapsed * 95.0).sin() * self.screen_shake,
                (self.elapsed * 117.0).cos() * self.screen_shake,
            )
        } else {
            (0.0, 0.0)
        };

        let total_mins = self.game_minutes.floor() as u32;
        let clock_hour = ((total_mins / 60) % 24) as u8;
        let clock_min = (total_mins % 60) as u8;
        let dawn_progress =
            ((self.game_minutes - DAWN_START_MIN) / (SUNRISE_TARGET_MIN - DAWN_START_MIN))
                .clamp(0.0, 1.0);

        let objective = if self.teoni_defeated {
            "Survive Until Sunrise (06:00)".to_string()
        } else if self.game_minutes >= TEONI_TRIGGER_MIN || self.teoni_spawned {
            "Defeat Teoni, the Hand Demon".to_string()
        } else {
            "Survive Until Dawn (00:00 - 06:00)".to_string()
        };

        // Visual Frustum Bounds (Viewport + 2-tile safety margin = 32px)
        let vis_min_x = self.cam_pos.x - 32.0;
        let vis_max_x = self.cam_pos.x + VIEW_W + 32.0;
        let vis_min_y = self.cam_pos.y - 32.0;
        let vis_max_y = self.cam_pos.y + VIEW_H + 32.0;

        let is_night = self.game_minutes < TEONI_TRIGGER_MIN; // Strictly 00:00 - 04:59!
        let olf_radius = 220.0 + self.stats.olfactory as f32 * 40.0;
        let mut scents = Vec::new();
        let mut nearest_dist = f32::MAX;
        let mut nearest_dot = 0.0;
        let mut nearest_cos_thresh = 0.0;
        let mut nearest_los = false;
        let mut active_threads = 0usize;
        let mut active_demons = 0usize;
        let mut sleeping_demons = 0usize;
        let mut boss_info = None;

        let mut demon_list = Vec::new();
        let mut minimap_enemies = Vec::new();
        let mut lights = Vec::with_capacity(20);

        // NO default player light aura! Strictly gated behind has_light_item or Hinokami Kagura!
        if self.hinokami_timer > 0.0 {
            lights.push(LightEmit {
                x: self.player_pos.x,
                y: self.player_pos.y - 6.0,
                radius: 175.0 + (self.elapsed * 14.0).sin() * 10.0,
                r: 1.0,
                g: 0.45,
                b: 0.12,
                intensity: 1.45,
            });
        } else if self.has_light_item {
            lights.push(LightEmit {
                x: self.player_pos.x,
                y: self.player_pos.y - 6.0,
                radius: 130.0 + (self.elapsed * 9.0).sin() * 5.0,
                r: 1.0,
                g: 0.62,
                b: 0.25,
                intensity: 1.05,
            });
        }

        // Frustum-culled Stone & Wisteria Lantern lights
        for (i, l) in self.lanterns.iter().enumerate() {
            if lights.len() >= 18 {
                break;
            }
            let base_rad = if l.kind == 0 { 132.0 } else { 118.0 };
            if l.x + base_rad < self.cam_pos.x
                || l.x - base_rad > self.cam_pos.x + VIEW_W
                || l.y + base_rad < self.cam_pos.y
                || l.y - base_rad > self.cam_pos.y + VIEW_H
            {
                continue;
            }
            let flick = 1.0 + (self.elapsed * (8.5 + i as f32 * 1.3)).sin() * 0.06;
            if l.kind == 0 {
                lights.push(LightEmit {
                    x: l.x,
                    y: l.y,
                    radius: base_rad * flick,
                    r: 1.0,
                    g: 0.60,
                    b: 0.24,
                    intensity: 1.05 * flick,
                });
            } else {
                lights.push(LightEmit {
                    x: l.x,
                    y: l.y,
                    radius: base_rad * flick,
                    r: 0.72,
                    g: 0.56,
                    b: 1.0,
                    intensity: 0.85 * flick,
                });
            }
        }

        for s in &self.slashes {
            if lights.len() >= 20 {
                break;
            }
            let p = s.pos.add(s.dir.scale(s.radius * 0.45));
            let (r, g, b) = match s.element {
                2 => (1.0, 0.44, 0.14),
                3 => (0.95, 0.24, 0.30),
                1 => (0.28, 0.85, 1.0),
                _ => (0.55, 0.82, 0.96),
            };
            lights.push(LightEmit {
                x: p.x,
                y: p.y,
                radius: s.radius * 1.35,
                r,
                g,
                b,
                intensity: (s.timer / s.duration) * 0.75,
            });
        }

        for d in &self.demons {
            if d.kind == DEMON_TEONI {
                boss_info = Some(BossRenderInfo {
                    id: d.id,
                    name: "TEONI — THE HAND DEMON".to_string(),
                    hp: d.hp,
                    max_hp: d.max_hp,
                    posture: d.posture,
                    max_posture: d.max_posture,
                    stunned: d.ai_state == AI_STUNNED,
                    attack: d.teoni_attack,
                });
            }
            if d.asleep {
                sleeping_demons += 1;
            } else {
                active_demons += 1;
            }
            if d.opening_thread_timer > 0.0 || d.ai_state == AI_STUNNED {
                active_threads += 1;
            }

            let to_player = self.player_pos.sub(d.pos);
            let dist = to_player.norm();
            if !d.asleep && dist < nearest_dist {
                nearest_dist = dist;
                nearest_dot = if dist > 1e-6 {
                    to_player.normalize().dot(d.dir.normalize())
                } else {
                    1.0
                };
                nearest_cos_thresh = (d.sight_fov * 0.5 * PI / 180.0).cos();
                nearest_los = d.seeing_player;
            }

            if dist <= 440.0 || d.kind == DEMON_TEONI {
                minimap_enemies.push([
                    d.pos.x,
                    d.pos.y,
                    if d.spotted_player || d.seeing_player || d.kind == DEMON_TEONI {
                        1.0
                    } else {
                        0.0
                    },
                    d.kind as f32,
                ]);
            }

            if !d.asleep && dist <= olf_radius && (dist > 78.0 || d.ai_state == AI_STUNNED) {
                let dir_to_demon = d.pos.sub(self.player_pos).normalize();
                scents.push(ScentIndicator {
                    dir_x: dir_to_demon.x,
                    dir_y: dir_to_demon.y,
                    dist,
                    kind: d.kind,
                    opening_thread: d.ai_state == AI_STUNNED || d.opening_thread_timer > 0.0,
                });
            }

            // Night-Only Telegraph Glint (Section 5.2): ONLY < 05:00 when <= 0.30s before strike impact!
            let telegraph_glint = is_night && d.ai_state == AI_WINDUP && d.state_timer <= 0.30;

            if d.pos.x >= vis_min_x
                && d.pos.x <= vis_max_x
                && d.pos.y >= vis_min_y
                && d.pos.y <= vis_max_y
            {
                demon_list.push(RenderDemon {
                    id: d.id,
                    kind: d.kind,
                    personality: d.personality,
                    x: d.pos.x,
                    y: d.pos.y,
                    dir_x: d.dir.x,
                    dir_y: d.dir.y,
                    facing: d.facing,
                    hp: d.hp,
                    max_hp: d.max_hp,
                    posture: d.posture,
                    max_posture: d.max_posture,
                    sight_range: d.sight_range,
                    sight_fov: d.sight_fov,
                    ai_state: d.ai_state,
                    stun_timer: d.stun_timer,
                    dashing: d.dash_timer > 0.0,
                    telegraph_glint,
                    teoni_attack: d.teoni_attack,
                    spotted_player: d.spotted_player,
                    seeing_player: d.seeing_player,
                    alert_timer: d.alert_timer,
                    opening_thread_timer: d.opening_thread_timer,
                    hurt_flash: d.hurt_flash,
                    burning: d.burn_timer > 0.0,
                    slowed: d.slow_timer > 0.0,
                    anim_time: d.anim_time,
                });
            }
        }

        scents.sort_by(|a, b| a.dist.partial_cmp(&b.dist).unwrap_or(std::cmp::Ordering::Equal));
        scents.truncate(6);

        let visible_herbs: Vec<MedicinalHerb> = self
            .herbs
            .iter()
            .filter(|h| {
                h.active
                    && h.x >= vis_min_x
                    && h.x <= vis_max_x
                    && h.y >= vis_min_y
                    && h.y <= vis_max_y
            })
            .cloned()
            .collect();

        let visible_orbs: Vec<[f32; 3]> = self
            .orbs
            .iter()
            .filter(|o| {
                o.pos.x >= vis_min_x
                    && o.pos.x <= vis_max_x
                    && o.pos.y >= vis_min_y
                    && o.pos.y <= vis_max_y
            })
            .map(|o| [o.pos.x, o.pos.y, o.age])
            .collect();

        let visible_particles: Vec<Particle> = self
            .particles
            .iter()
            .filter(|p| {
                p.pos.x >= vis_min_x
                    && p.pos.x <= vis_max_x
                    && p.pos.y >= vis_min_y
                    && p.pos.y <= vis_max_y
            })
            .cloned()
            .collect();

        let nearby_herb_id = self.find_nearby_herb().map(|idx| self.herbs[idx].id);
        let executable_demon_id = self.find_executable_demon().map(|idx| self.demons[idx].id);
        let cur_tile = self.tile_at(self.player_pos.x, self.player_pos.y);

        let state = RenderState {
            cam_x: self.cam_pos.x,
            cam_y: self.cam_pos.y,
            cam_zoom: self.cam_zoom,
            cam_focus_x: self.cam_focus.x,
            cam_focus_y: self.cam_focus.y,
            cinematic_grade: self.cinematic_grade,
            shake_x,
            shake_y,
            hit_flash: self.hit_flash,
            game_minutes: self.game_minutes,
            clock_hour,
            clock_min,
            dawn_progress,
            objective,
            stage_status: self.stage_status,
            paused: self.paused,
            level_up_banner: self.level_up_banner,
            boss_banner: self.boss_banner,
            player_x: self.player_pos.x,
            player_y: self.player_pos.y,
            player_facing: self.player_facing,
            player_moving: self.player_vel.norm() > 5.0,
            player_anim: self.player_anim,
            aim_x: self.aim_dir.x,
            aim_y: self.aim_dir.y,
            hp: self.hp,
            max_hp: self.max_hp(),
            sp: self.sp,
            max_sp: self.max_sp(),
            posture: self.posture,
            max_posture: 10.0,
            player_stun_timer: self.player_stun_timer,
            guarding: self.guard_held && self.player_stun_timer <= 0.0 && self.attack_timer <= 0.0,
            parry_active: self.parry_window_timer > 0.0,
            ult: self.ult,
            has_light_item: self.has_light_item,
            dash_timer: self.dash_timer,
            iframe_timer: self.iframe_timer,
            hurt_flash: self.hurt_flash,
            combo_step: self.combo_step,
            rhythm_ready: self.rhythm_window_timer > 0.0
                && self.combo_step > 0
                && self.attack_timer <= 0.0,
            lock_on_id: self.lock_on_id,
            nearby_herb_id,
            executable_demon_id,
            water_wheel_active: self.water_wheel_timer > 0.0,
            flowing_dance_timer: self.flowing_dance_timer,
            whirlpool_timer: self.whirlpool_timer,
            constant_flux_timer: self.constant_flux_timer,
            constant_flux_angle: self.constant_flux_angle,
            hinokami_timer: self.hinokami_timer,
            hinokami_max_duration: self.hinokami_duration(),
            is_spotted: self.spotted,
            struggle: self.struggle.clone(),
            stealth_thread: self.stealth_thread.clone(),
            boss: boss_info,
            camp_timer: self.camp_timer,
            player_level: self.player_level,
            player_exp: self.player_exp,
            exp_to_next: self.exp_to_next_level(),
            stat_points: self.stat_points,
            skill_points: self.skill_points,
            demons_slain: self.demons_slain,
            run_kills: self.run_kills,
            highest_stage: self.highest_stage,
            stats: self.stats.clone(),
            skills: self.skills.clone(),
            cd_q: self.cd_q,
            cd_q_max: self.cd_q_max,
            cd_e: self.cd_e,
            cd_e_max: self.cd_e_max,
            cd_dash: self.cd_dash,
            cd_dash_max: (0.62 * self.cdr_mult()).max(0.32),
            building_alphas: self.buildings.iter().map(|b| b.roof_alpha).collect(),
            herbs: visible_herbs,
            hazards: self.hazards.clone(),
            demons: demon_list,
            minimap_enemies,
            orbs: visible_orbs,
            slashes: self.slashes.clone(),
            projectiles: self
                .projectiles
                .iter()
                .map(|p| [p.pos.x, p.pos.y, p.vel.x, p.vel.y, p.element as f32])
                .collect(),
            particles: visible_particles,
            texts: self.texts.clone(),
            afterimages: self.afterimages.clone(),
            rings: self.rings.clone(),
            scents,
            lights,
            blood_events: self.blood_events.clone(),
            sfx: self.sfx_queue.clone(),
            telemetry: TelemetrySnapshot {
                player_vel: [self.player_vel.x, self.player_vel.y],
                player_speed: self.player_vel.norm(),
                aim_dir: [self.aim_dir.x, self.aim_dir.y],
                current_tile: cur_tile,
                nearest_demon_dist: if nearest_dist == f32::MAX { -1.0 } else { nearest_dist },
                nearest_demon_dot: nearest_dot,
                nearest_demon_cos_threshold: nearest_cos_thresh,
                nearest_demon_in_los: nearest_los,
                wall_contact_active: self.wall_contact_timer > 0.0,
                last_wall_normal: [self.last_wall_normal.x, self.last_wall_normal.y],
                last_wall_proj: [self.last_wall_proj.x, self.last_wall_proj.y],
                last_wall_slide: [self.last_wall_slide.x, self.last_wall_slide.y],
                active_opening_threads: active_threads,
                active_demons,
                sleeping_demons,
                spotted_count: self.spotted_count,
                distance_walked: self.distance_walked,
            },
        };

        serde_json::to_string(&state).unwrap_or_else(|_| "{}".to_string())
    }

    // Starter-kit compatible getters
    pub fn get_buffer_ptr(&self) -> *const u8 {
        self.legacy_buffer.as_ptr()
    }

    pub fn is_spotted(&self) -> bool {
        self.spotted
    }

    pub fn get_pos_x(&self) -> f32 {
        self.player_pos.x
    }

    pub fn get_pos_y(&self) -> f32 {
        self.player_pos.y
    }

    pub fn get_spotted_count(&self) -> u64 {
        self.spotted_count
    }

    pub fn get_distance_walked(&self) -> f64 {
        self.distance_walked
    }
}

// ==========================================
// INTERNAL SIMULATION & PHASE 2 COMBAT ENGINE
// ==========================================
impl GameEngine {
    fn player_atk(&self) -> f32 {
        let base = 12.0 + self.stats.swordsmanship as f32 * 3.0;
        if self.hinokami_timer > 0.0 {
            base * 1.45
        } else {
            base
        }
    }

    fn player_def(&self) -> f32 {
        10.0 + self.stats.willpower as f32 * 2.5
    }

    fn player_agi(&self) -> f32 {
        12.0 + self.stats.agility as f32 * 3.0
    }

    fn skill_level(&self, skill_id: u8) -> u8 {
        if let Some(&lv) = self.skills.levels.get(&skill_id) {
            lv.clamp(1, 5)
        } else if self.skills.unlocked.contains(&skill_id) {
            1
        } else {
            0
        }
    }

    fn breath_endurance_level(&self) -> u8 {
        (*self.skills.levels.get(&9).unwrap_or(&0)).min(5)
    }

    fn skill_level_dmg_mult(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        1.0 + (lv - 1) as f32 * 0.16
    }

    fn skill_sp_cost_for(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        (skill_sp_cost(skill_id) - (lv - 1) as f32 * 1.5).max(10.0)
    }

    fn skill_cd_for(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        let lv_cdr = (1.0 - (lv - 1) as f32 * 0.07).max(0.72);
        (skill_base_cd(skill_id) * lv_cdr * self.cdr_mult()).max(1.2)
    }

    fn hinokami_duration(&self) -> f32 {
        let lv = self.skill_level(8).max(1);
        8.0 + (lv - 1) as f32 * 1.2
            + self.stats.concentration as f32 * 0.75
            + self.breath_endurance_level() as f32 * 1.8
    }

    fn constant_flux_duration(&self) -> f32 {
        let lv = self.skill_level(7).max(1);
        7.2 + (lv - 1) as f32 * 1.0
            + self.stats.concentration as f32 * 0.55
            + self.breath_endurance_level() as f32 * 1.4
    }

    fn skill_effective_atk(&self, skill_id: u8) -> f32 {
        let base_atk = self.player_atk() * skill_atk_multiplier(skill_id) * self.skill_level_dmg_mult(skill_id);
        if self.hinokami_timer > 0.0 && !is_ultimate_skill(skill_id) {
            base_atk * 1.40 // Sun Breathing morphed skill elevated ATK_skill (Section 8.3)!
        } else {
            base_atk
        }
    }

    fn max_hp(&self) -> f32 {
        100.0 + self.stats.willpower as f32 * 18.0
    }

    fn max_sp(&self) -> f32 {
        100.0 + self.stats.concentration as f32 * 15.0
    }

    fn move_speed(&self) -> f32 {
        let base = 98.0 + self.stats.agility as f32 * 6.5;
        let flow_mult = if self.flowing_dance_timer > 0.0 { 1.32 } else { 1.0 };
        let guard_mult = if self.guard_held { 0.52 } else { 1.0 };
        base * flow_mult * guard_mult
    }

    fn base_slash_damage(&self) -> f32 {
        24.0 + self.stats.swordsmanship as f32 * 5.0
    }

    fn skill_damage_mult(&self) -> f32 {
        1.0 + self.stats.swordsmanship as f32 * 0.11
    }

    fn cdr_mult(&self) -> f32 {
        (1.0 / (1.0 + self.stats.concentration as f32 * 0.055)).max(0.65)
    }

    fn attack_speed_mult(&self) -> f32 {
        1.0 + self.stats.agility as f32 * 0.075
    }

    fn crit_chance(&self) -> f32 {
        (0.10 + self.stats.olfactory as f32 * 0.04).min(0.65)
    }

    fn exp_to_next_level(&self) -> u32 {
        60 + (self.player_level.saturating_sub(1)) * 45
    }

    fn add_ult(&mut self, amount: f32) {
        let mult = 1.0 + self.stats.willpower as f32 * 0.12 + self.breath_endurance_level() as f32 * 0.08;
        self.ult = (self.ult + amount * mult).min(100.0);
    }

    fn is_player_neutral(&self) -> bool {
        self.attack_timer <= 0.0
            && self.dash_timer <= 0.0
            && self.water_wheel_timer <= 0.0
            && self.player_stun_timer <= 0.0
            && !self.struggle.active
    }

    fn try_open_parry_window(&mut self) {
        if self.paused || self.stage_status != 0 {
            return;
        }
        // Neutral-state rule: Parry can ONLY open when neutral and off brief spam cooldown
        if self.is_player_neutral() && self.parry_cooldown <= 0.0 {
            self.parry_window_timer = 0.30; // Exact 0.30s Sekiro Perfect Parry window!
            self.parry_cooldown = 0.20;
        }
    }

    fn has_imminent_enemy_attack(&self) -> bool {
        let near_demon_attack = self.demons.iter().any(|d| {
            !d.asleep
                && (d.ai_state == AI_WINDUP || d.ai_state == AI_LUNGE)
                && d.pos.sub(self.player_pos).norm() <= 96.0
        });
        let near_hazard = self.hazards.iter().any(|hz| {
            !hz.resolved
                && hz.timer <= 0.35
                && Vec2::new(hz.x, hz.y).sub(self.player_pos).norm() <= hz.radius + 14.0
        });
        near_demon_attack || near_hazard
    }

    fn find_nearby_herb(&self) -> Option<usize> {
        let mut best = None;
        let mut best_d = 32.0;
        for (i, h) in self.herbs.iter().enumerate() {
            if !h.active {
                continue;
            }
            let d = Vec2::new(h.x, h.y).sub(self.player_pos).norm();
            if d <= best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    fn find_executable_demon(&self) -> Option<usize> {
        let mut best = None;
        let mut best_d = 70.0;
        for (i, d) in self.demons.iter().enumerate() {
            if d.asleep || d.ai_state != AI_STUNNED || d.stun_timer <= 0.0 {
                continue;
            }
            let dist = d.pos.sub(self.player_pos).norm();
            if dist <= best_d + d.radius {
                best_d = dist;
                best = Some(i);
            }
        }
        best
    }

    fn read_input_vec(&self) -> Vec2 {
        let mut input = Vec2::new(0.0, 0.0);
        if self.input_mask & BTN_UP != 0 {
            input.y -= 1.0;
        }
        if self.input_mask & BTN_DOWN != 0 {
            input.y += 1.0;
        }
        if self.input_mask & BTN_LEFT != 0 {
            input.x -= 1.0;
        }
        if self.input_mask & BTN_RIGHT != 0 {
            input.x += 1.0;
        }
        input
    }

    fn vec_to_facing(v: Vec2, fallback: u8) -> u8 {
        if v.norm() < 1e-4 {
            return fallback;
        }
        if v.x.abs() > v.y.abs() {
            if v.x < 0.0 {
                DIR_LEFT
            } else {
                DIR_RIGHT
            }
        } else if v.y < 0.0 {
            DIR_UP
        } else {
            DIR_DOWN
        }
    }

    fn tile_at(&self, px: f32, py: f32) -> u8 {
        let tx = (px.floor() as i32)
            .div_euclid(TILE_SIZE as i32)
            .clamp(0, (MAP_W - 1) as i32) as usize;
        let ty = (py.floor() as i32)
            .div_euclid(TILE_SIZE as i32)
            .clamp(0, (MAP_H - 1) as i32) as usize;
        self.tiles[ty * MAP_W + tx]
    }

    fn hits_wall(&self, cx: f32, cy: f32) -> bool {
        hits_wall_tiles(&self.tiles, cx, cy)
    }

    fn update_lock_on_and_aim(&mut self) {
        if let Some(target_id) = self.lock_on_id {
            if let Some(d) = self.demons.iter().find(|d| d.id == target_id && !d.asleep) {
                let diff = d.pos.sub(self.player_pos);
                let dist = diff.norm();
                if dist > 380.0 {
                    // Break range exceeded (Section 5.5)
                    self.lock_on_id = None;
                } else if dist > 1e-4 {
                    self.aim_dir = diff.normalize();
                    return;
                }
            } else {
                self.lock_on_id = None;
            }
        }

        let aim_delta = self.mouse_world.sub(self.player_pos);
        if aim_delta.norm() > 1e-4 {
            self.aim_dir = aim_delta.normalize();
        }
    }

    fn update_building_roofs(&mut self, dt: f32) {
        let px = self.player_pos.x;
        let py = self.player_pos.y;
        let step = 4.5 * dt;
        for b in &mut self.buildings {
            let inside = px >= b.interior_x - 6.0
                && px <= b.interior_x + b.interior_w + 6.0
                && py >= b.interior_y - 6.0
                && py <= b.interior_y + b.interior_h + 6.0;
            let target = if inside { 0.10 } else { 1.0 };
            if b.roof_alpha > target {
                b.roof_alpha = (b.roof_alpha - step).max(target);
            } else if b.roof_alpha < target {
                b.roof_alpha = (b.roof_alpha + step).min(target);
            }
        }
    }

    fn update_player_movement(&mut self, dt: f32) {
        let input = if self.player_stun_timer > 0.0 {
            Vec2::new(0.0, 0.0)
        } else {
            self.read_input_vec()
        };
        let tile = self.tile_at(self.player_pos.x, self.player_pos.y);

        if self.water_wheel_timer > 0.0 {
            self.player_vel = self.water_wheel_dir.scale(310.0);
        } else if self.dash_timer > 0.0 {
            self.dash_timer = (self.dash_timer - dt).max(0.0);
            let dash_speed = 275.0 + self.stats.agility as f32 * 14.0;
            self.player_vel = self.dash_dir.scale(dash_speed);
            if self.rng.next_f32() < 0.7 {
                self.afterimages.push(AfterImage {
                    pos: self.player_pos,
                    facing: self.player_facing,
                    alpha: 0.65,
                    is_fire: self.hinokami_timer > 0.0,
                });
            }
        } else {
            let speed = self.move_speed();
            if tile == TILE_ICE {
                // Frozen Lake (Tile 2): preserve momentum on release; smooth velocity interpolation on steer
                if input.norm() > 0.0 {
                    let target = input.normalize().scale(speed * 1.18);
                    let alpha = (4.6 * dt).min(1.0);
                    self.player_vel = self
                        .player_vel
                        .add(target.sub(self.player_vel).scale(alpha));
                }
                if self.player_vel.norm() > 25.0 && self.rng.next_f32() < 0.35 {
                    self.particles.push(Particle {
                        pos: self
                            .player_pos
                            .add(Vec2::new(self.rng.range(-4.0, 4.0), 4.0)),
                        vel: self.player_vel.scale(-0.15),
                        size: 1.5,
                        color: [175, 235, 255, 190],
                        emissive: true,
                        life: 0.25,
                        max_life: 0.25,
                    });
                }
            } else {
                let target = input.normalize().scale(speed);
                let alpha = (18.0 * dt).min(1.0);
                self.player_vel = self
                    .player_vel
                    .add(target.sub(self.player_vel).scale(alpha));
                if input.norm() < 1e-4 && self.player_vel.norm() < 6.0 {
                    self.player_vel = Vec2::new(0.0, 0.0);
                }
            }
        }

        // Solid obstacle collision via Chapter 3 orthogonal projection (`Vec2::slide_along_wall`)
        let prev_pos = self.player_pos;
        let mut next = self.player_pos.add(self.player_vel.scale(dt));

        if self.hits_wall(next.x, self.player_pos.y) {
            let wall_normal = Vec2::new(if self.player_vel.x >= 0.0 { -1.0 } else { 1.0 }, 0.0);
            let proj = self.player_vel.project_onto(wall_normal);
            let slide = self.player_vel.slide_along_wall(wall_normal);
            self.last_wall_normal = wall_normal;
            self.last_wall_proj = proj;
            self.last_wall_slide = slide;
            self.wall_contact_timer = 1.25;
            self.player_vel = slide;
            next.x = self.player_pos.x;
        }
        if self.hits_wall(next.x, next.y) {
            let wall_normal = Vec2::new(0.0, if self.player_vel.y >= 0.0 { -1.0 } else { 1.0 });
            let proj = self.player_vel.project_onto(wall_normal);
            let slide = self.player_vel.slide_along_wall(wall_normal);
            self.last_wall_normal = wall_normal;
            self.last_wall_proj = proj;
            self.last_wall_slide = slide;
            self.wall_contact_timer = 1.25;
            self.player_vel = slide;
            next.y = self.player_pos.y;
        }

        self.player_pos = next;
        let moved_dist = self.player_pos.sub(prev_pos).norm();
        self.distance_walked += moved_dist as f64;

        if self.attack_timer > 0.08 || self.guard_held || self.lock_on_id.is_some() {
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
        } else if input.norm() > 0.0 {
            self.player_facing = Self::vec_to_facing(input, self.player_facing);
        } else if moved_dist < 0.05 {
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
        }

        if moved_dist > 0.05 {
            self.player_anim += dt * 9.5;
        } else {
            self.player_anim += dt * 2.2;
        }
    }

    // =========================================================================
    // STEALTH RED THREAD (Section 5.6 — Regular Unaware Demons Only, NEVER Boss)
    // =========================================================================
    fn build_stealth_curve(&self, start: Vec2, d: &Demon) -> Option<Vec<[f32; 2]>> {
        let back_dir = d.dir.normalize().scale(-1.0);
        let target = d.pos.add(back_dir.scale(20.0));
        let chord = target.sub(start);
        let chord_len = chord.norm();
        if chord_len < 12.0 {
            return Some(vec![[start.x, start.y], [target.x, target.y]]);
        }
        let fwd = chord.normalize();
        let perp = Vec2::new(-fwd.y, fwd.x);
        let mid = start.add(target).scale(0.5);

        // Try randomized curved lateral arcs avoiding solid walls & the demon's front FOV cone
        let base_sign = if d.stealth_seed >= 0.0 { 1.0 } else { -1.0 };
        let base_mag = 24.0 + d.stealth_seed.abs() * 34.0;
        let candidates = [
            base_sign * base_mag,
            -base_sign * base_mag,
            base_sign * (base_mag * 1.45),
            -base_sign * (base_mag * 1.45),
            0.0,
        ];

        for &arc in &candidates {
            let ctrl = mid.add(perp.scale(arc));
            let mut pts = Vec::with_capacity(12);
            let mut valid = true;
            for step in 0..12 {
                let t = step as f32 / 11.0;
                let u = 1.0 - t;
                let px = u * u * start.x + 2.0 * u * t * ctrl.x + t * t * target.x;
                let py = u * u * start.y + 2.0 * u * t * ctrl.y + t * t * target.y;
                let pt = Vec2::new(px, py);
                if self.hits_wall(pt.x, pt.y) {
                    valid = false;
                    break;
                }
                // Curve must avoid crossing the demon's front FOV cone!
                if step > 0
                    && step < 11
                    && trainer_can_see(d.pos, d.dir, pt, d.sight_range * 0.95, d.sight_fov)
                {
                    valid = false;
                    break;
                }
                pts.push([px, py]);
            }
            if valid {
                return Some(pts);
            }
        }
        None
    }

    fn dist_to_stealth_corridor(&self) -> f32 {
        let pts = &self.stealth_thread.points;
        if pts.len() < 2 {
            return 0.0;
        }
        let mut best = f32::MAX;
        for w in pts.windows(2) {
            let a = Vec2::new(w[0][0], w[0][1]);
            let b = Vec2::new(w[1][0], w[1][1]);
            let d = point_to_segment_dist(self.player_pos, a, b);
            if d < best {
                best = d;
            }
        }
        best
    }

    fn update_stealth_thread(&mut self) {
        if self.teoni_spawned && !self.teoni_defeated {
            self.stealth_thread.active = false;
            return;
        }
        let corridor_width = 20.0 + self.stats.olfactory as f32 * 2.5;
        let sense_range = 190.0 + self.stats.olfactory as f32 * 18.0;

        // Validate currently active Stealth Red Thread
        if self.stealth_thread.active {
            let target_id = self.stealth_thread.demon_id;
            let demon_idx = self.demons.iter().position(|d| d.id == target_id);
            let Some(idx) = demon_idx else {
                self.stealth_thread.active = false;
                return;
            };
            let d_pos = self.demons[idx].pos;
            let d_dir = self.demons[idx].dir;
            let d_spotted = self.demons[idx].spotted_player;
            let d_asleep = self.demons[idx].asleep;
            let d_kind = self.demons[idx].kind;
            if d_asleep || d_spotted || d_kind == DEMON_TEONI {
                self.stealth_thread.active = false;
                return;
            }

            // Keep final endpoint anchored gently to demon's moving back
            if let Some(last) = self.stealth_thread.points.last_mut() {
                let back = d_pos.add(d_dir.normalize().scale(-18.0));
                last[0] = back.x;
                last[1] = back.y;
            }

            let dist_to_demon = d_pos.sub(self.player_pos).norm();
            let dist_off_path = self.dist_to_stealth_corridor();
            self.stealth_thread.corridor_width = corridor_width;
            self.stealth_thread.in_kill_range = dist_to_demon <= 40.0;

            if dist_off_path > corridor_width {
                if dist_to_demon > sense_range + 45.0 {
                    // Cleanly left stealth sense radius
                    self.stealth_thread.active = false;
                } else {
                    // Stepped outside corridor -> SNAP Red Thread & immediately ALERT demon!
                    self.stealth_thread.active = false;
                    self.demons[idx].spotted_player = true;
                    self.demons[idx].alert_timer = 1.6;
                    self.demons[idx].ai_state = AI_CHASE;
                    self.spotted_count += 1;
                    self.pending_sfx.push("stealth_snap".to_string());
                    self.pending_sfx.push("alert".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -20.0)),
                        "THREAD SNAPPED!",
                        "#ff4b69",
                        false,
                    );
                    for _ in 0..10 {
                        let a = self.rng.range(0.0, PI * 2.0);
                        let spd = self.rng.range(25.0, 85.0);
                        self.particles.push(Particle {
                            pos: self.player_pos,
                            vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                            size: 2.0,
                            color: [255, 58, 86, 255],
                            emissive: true,
                            life: 0.30,
                            max_life: 0.30,
                        });
                    }
                }
            }
            return;
        }

        // Look for closest eligible unaware non-boss demon behind/out-of-FOV to form a Red Thread
        let mut best_idx = None;
        let mut best_dist = sense_range;
        for (idx, d) in self.demons.iter().enumerate() {
            if d.asleep || d.kind == DEMON_TEONI || d.spotted_player || d.seeing_player {
                continue;
            }
            // Must not be directly inside demon's front FOV cone already
            if trainer_can_see(d.pos, d.dir, self.player_pos, d.sight_range, d.sight_fov) {
                continue;
            }
            let dist = d.pos.sub(self.player_pos).norm();
            if dist <= best_dist && dist >= 22.0 {
                best_dist = dist;
                best_idx = Some(idx);
            }
        }

        if let Some(idx) = best_idx {
            let d_clone = self.demons[idx].clone();
            if let Some(pts) = self.build_stealth_curve(self.player_pos, &d_clone) {
                self.stealth_thread = StealthThread {
                    active: true,
                    demon_id: d_clone.id,
                    points: pts,
                    corridor_width,
                    in_kill_range: best_dist <= 40.0,
                };
            }
        }
    }

    // =========================================================================
    // PLAYER COMBAT KIT (Section 5.1 & 5.4 — Light, Heavy, Dash-Light, Dash-Heavy, Executions)
    // =========================================================================
    fn update_manual_combat(&mut self) {
        if self.water_wheel_timer > 0.0 || self.player_stun_timer > 0.0 || self.struggle.active {
            return;
        }

        // 1. Instant-Death Stealth Execution when reaching end of Stealth Red Thread (Section 5.6)
        if self.attack_just_pressed && self.stealth_thread.active && self.stealth_thread.in_kill_range {
            let tid = self.stealth_thread.demon_id;
            if let Some(idx) = self.demons.iter().position(|d| d.id == tid && !d.asleep) {
                self.stealth_thread.active = false;
                self.perform_clean_decapitation(idx, true);
                return;
            }
        }

        // 2. Posture-Broken Standard Execution via LMB (Section 5.4)
        if self.attack_just_pressed && self.attack_timer <= 0.08 {
            if let Some(exec_idx) = self.find_executable_demon() {
                self.guard_held = false;
                self.parry_window_timer = 0.0;
                self.trigger_execution(exec_idx, self.player_atk(), self.base_slash_damage(), false);
                return;
            }
        }

        // 3. Dash-Light (1.5x) & Dash-Heavy (3.0x) when attacking during/immediately after Dash!
        let in_dash_atk = self.dash_timer > 0.0 || self.dash_attack_window > 0.0;
        if self.attack_timer <= 0.0 && in_dash_atk && (self.heavy_just_pressed || self.attack_just_pressed) {
            let is_heavy = self.heavy_just_pressed;
            self.dash_timer = 0.0;
            self.dash_attack_window = 0.0;
            self.guard_held = false;
            self.parry_window_timer = 0.0;

            let is_fire = self.hinokami_timer > 0.0;
            let spd = self.attack_speed_mult();
            let (cd, mut range, fov, mut dmg_mult, posture_dmg, kb, elem) = if is_heavy {
                // Dash-Heavy Attack: 3.0x ATK, Very High posture damage!
                (0.46 / spd, 62.0, 148.0, 3.00, 4.8, 210.0, if is_fire { 2 } else { 3 })
            } else {
                // Dash-Light Attack: 1.5x ATK, Medium posture damage!
                (0.28 / spd, 54.0, 120.0, 1.50, 2.4, 130.0, if is_fire { 2 } else { 1 })
            };
            if is_fire {
                range *= 1.35;
                dmg_mult *= 1.55;
            }
            // Forward lunge momentum along aim vector
            self.player_vel = self.aim_dir.scale(if is_heavy { 160.0 } else { 195.0 });
            self.attack_timer = cd;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);

            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir: self.aim_dir,
                radius: range,
                fov_deg: fov,
                combo_step: 3,
                element: elem,
                timer: if is_heavy { 0.22 } else { 0.16 },
                duration: if is_heavy { 0.22 } else { 0.16 },
            });
            self.pending_sfx.push(if is_heavy { "heavy_slash" } else { "slash3" }.to_string());

            let dmg = self.base_slash_damage() * dmg_mult;
            let hit = self.apply_cone_slash(
                self.player_pos,
                self.aim_dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk() * dmg_mult.min(2.0),
                kb,
                is_fire,
                false,
                false,
                true,
            );
            if hit > 0 {
                self.screen_shake = self.screen_shake.max(if is_heavy { 4.8 } else { 2.8 });
            }
            return;
        }

        // 4. Heavy Attack 3-Hit Combo (RMB / K — 2.5x ATK, High Posture Damage!)
        if self.attack_timer <= 0.0 && (self.heavy_just_pressed || self.heavy_held) {
            self.guard_held = false;
            self.parry_window_timer = 0.0;
            self.heavy_combo_step = (self.heavy_combo_step % 3) + 1;
            let spd = self.attack_speed_mult();
            let (cd, mut range, fov, posture_dmg, kb) = match self.heavy_combo_step {
                1 => (0.44 / spd, 52.0, 124.0, 3.2, 145.0),
                2 => (0.46 / spd, 56.0, 136.0, 3.6, 165.0),
                _ => (0.56 / spd, 64.0, 158.0, 4.4, 210.0),
            };
            let is_fire = self.hinokami_timer > 0.0;
            let mut dmg_mult = 2.50;
            if is_fire {
                range *= 1.35;
                dmg_mult *= 1.55;
            }
            self.attack_timer = cd;
            self.combo_reset_timer = cd + 0.65;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);

            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir: self.aim_dir,
                radius: range,
                fov_deg: fov,
                combo_step: self.heavy_combo_step,
                element: if is_fire { 2 } else { 3 },
                timer: 0.22,
                duration: 0.22,
            });
            self.pending_sfx.push("heavy_slash".to_string());

            let dmg = self.base_slash_damage() * dmg_mult;
            let hit = self.apply_cone_slash(
                self.player_pos,
                self.aim_dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk(),
                kb,
                is_fire,
                false,
                false,
                true,
            );
            if hit > 0 {
                self.screen_shake = self.screen_shake.max(4.0);
            }
            return;
        }

        // 5. Light Attack 3-Hit Combo (LMB / J — 1.0x ATK, Low-Medium Posture Damage!)
        if self.attack_timer <= 0.0 && (self.attack_just_pressed || self.attack_held) {
            self.guard_held = false;
            self.parry_window_timer = 0.0;
            let rhythm_bonus =
                self.attack_just_pressed && self.rhythm_window_timer > 0.0 && self.combo_step > 0;
            self.combo_step = (self.combo_step % 3) + 1;
            let spd = self.attack_speed_mult();

            let (cd, mut range, fov, posture_dmg, kb) = match self.combo_step {
                1 => (0.27 / spd, 44.0, 112.0, 1.5, 95.0),
                2 => (0.26 / spd, 46.0, 122.0, 1.7, 110.0),
                _ => (0.37 / spd, 56.0, 152.0, 2.2, 165.0),
            };

            let is_fire = self.hinokami_timer > 0.0;
            let mut dmg_mult = 1.00;
            if is_fire {
                range *= 1.35;
                dmg_mult *= 1.55;
            }
            if rhythm_bonus {
                dmg_mult *= 1.15;
                self.pending_sfx.push("rhythm_bonus".to_string());
            }

            self.attack_timer = cd;
            self.combo_reset_timer = cd + 0.55;
            self.rhythm_window_timer = cd + 0.24;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);

            let element = if is_fire {
                2
            } else if self.combo_step == 3 {
                1
            } else {
                0
            };

            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir: self.aim_dir,
                radius: range,
                fov_deg: fov,
                combo_step: self.combo_step,
                element,
                timer: 0.16,
                duration: 0.16,
            });

            self.pending_sfx.push(match self.combo_step {
                1 => "slash1".to_string(),
                2 => "slash2".to_string(),
                _ => "slash3".to_string(),
            });

            if self.flowing_dance_timer > 0.0 {
                self.projectiles.push(Projectile {
                    pos: self.player_pos.add(self.aim_dir.scale(14.0)),
                    vel: self.aim_dir.scale(260.0),
                    radius: 14.0,
                    damage: self.base_slash_damage() * 0.72 * self.skill_damage_mult(),
                    element: if is_fire { 2 } else { 1 },
                    life: 0.55,
                    hit_ids: Vec::new(),
                });
            }

            for _ in 0..(if self.combo_step == 3 { 10 } else { 5 }) {
                let ang = self.aim_dir.y.atan2(self.aim_dir.x)
                    + self.rng.range(-fov * 0.5, fov * 0.5) * PI / 180.0;
                let dir = Vec2::new(ang.cos(), ang.sin());
                let dist = self.rng.range(range * 0.45, range * 1.0);
                let col = if is_fire {
                    [255, 130, 45, 255]
                } else if self.combo_step == 3 || rhythm_bonus {
                    [80, 225, 255, 255]
                } else {
                    [195, 235, 255, 230]
                };
                self.particles.push(Particle {
                    pos: self.player_pos.add(dir.scale(dist)),
                    vel: dir.scale(self.rng.range(35.0, 90.0)),
                    size: if self.combo_step == 3 { 2.4 } else { 1.8 },
                    color: col,
                    emissive: true,
                    life: 0.24,
                    max_life: 0.24,
                });
            }

            let dmg = self.base_slash_damage() * dmg_mult;
            let hit_count = self.apply_cone_slash(
                self.player_pos,
                self.aim_dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk(),
                kb,
                is_fire,
                false,
                rhythm_bonus,
                true,
            );
            if hit_count > 0 && self.combo_step == 3 {
                self.screen_shake = self.screen_shake.max(2.6);
            }
        }
    }

    // =========================================================================
    // EXECUTION, CLEAN DECAPITATION & NECK-CUTTING STRUGGLE (Section 5.4)
    // =========================================================================
    fn break_enemy_posture(&mut self, idx: usize) {
        if idx >= self.demons.len() {
            return;
        }
        let d = &mut self.demons[idx];
        d.posture = 0.0;
        d.ai_state = AI_STUNNED;
        d.stun_timer = 3.0; // Exact 3.0s Posture Broken execution window!
        d.opening_thread_timer = 3.0;
        d.vel = Vec2::new(0.0, 0.0);
        d.dash_timer = 0.0;
        d.iframe_timer = 0.0;
        let d_pos = d.pos;
        self.pending_sfx.push("posture_break".to_string());
        self.push_text(d_pos.add(Vec2::new(0.0, -22.0)), "POSTURE BROKEN!", "#ff4b69", true);
        self.rings.push(RingVfx {
            pos: d_pos,
            radius: 4.0,
            max_radius: 46.0,
            color: [255, 75, 105, 255],
            life: 0.34,
            max_life: 0.34,
        });
    }

    fn trigger_execution(
        &mut self,
        idx: usize,
        atk_effective: f32,
        skill_doubled_dmg: f32,
        from_skill: bool,
    ) {
        if idx >= self.demons.len() {
            return;
        }
        let d_def = self.demons[idx].def;
        let d_pos = self.demons[idx].pos;
        let d_id = self.demons[idx].id;

        // Close gap slightly toward demon neck
        let to_demon = d_pos.sub(self.player_pos);
        if to_demon.norm() > 20.0 {
            let step_dir = to_demon.normalize();
            let target_p = d_pos.sub(step_dir.scale(18.0));
            if !self.hits_wall(target_p.x, target_p.y) {
                self.player_pos = target_p;
            }
            self.aim_dir = step_dir;
        }
        self.cam_focus = d_pos;

        if atk_effective >= d_def {
            // Outcome 1: Clean Decapitation (ATK_effective >= DEF_enemy) -> Instant Death!
            self.perform_clean_decapitation(idx, false);
        } else {
            // Outcome 2: Neck-Cutting Struggle (ATK_effective < DEF_enemy) -> NO slow-motion, infinite-time LMB spam!
            let delta_def = (d_def - atk_effective).max(0.5);
            let delta_click = 0.09 / (1.0 + 0.08 * delta_def);
            let push_rate = 0.28 + 0.035 * delta_def;
            let normal_dmg = self.base_slash_damage();
            let win_damage = if from_skill {
                skill_doubled_dmg.max(normal_dmg * 10.0)
            } else {
                normal_dmg * 10.0
            };
            let loss_damage = normal_dmg * 5.0;

            self.struggle = StruggleState {
                active: true,
                demon_id: d_id,
                progress: 0.50,
                delta_def,
                delta_click,
                push_rate,
                win_damage,
                loss_damage,
                from_skill,
            };
            self.iframe_timer = 1.0;
            self.pending_sfx.push("parry_clang".to_string());
            self.push_text(d_pos.add(Vec2::new(0.0, -24.0)), "NECK STRUGGLE!", "#ff6b6b", true);
        }
    }

    fn perform_clean_decapitation(&mut self, idx: usize, is_stealth: bool) {
        if idx >= self.demons.len() {
            return;
        }
        let d_pos = self.demons[idx].pos;
        let slash_dir = {
            let v = d_pos.sub(self.player_pos);
            if v.norm() > 1e-4 { v.normalize() } else { self.aim_dir }
        };

        self.demons[idx].last_hit_dir = slash_dir;
        self.demons[idx].hp = 0.0;
        self.demons[idx].opening_thread_timer = 0.0;

        // Cinematic Presentation: 0.25x slow-motion, 1.22x zoom-in, crimson grading, razor SFX, blood burst!
        self.cinematic_timer = 0.72;
        self.cam_focus = d_pos;
        self.hit_stop_timer = 0.06;
        self.hit_flash = 0.20;
        self.screen_shake = self.screen_shake.max(6.5);
        self.iframe_timer = self.iframe_timer.max(0.8);
        self.add_ult(18.0);
        self.pending_sfx.push("decapitate".to_string());

        self.slashes.push(SlashVfx {
            pos: self.player_pos,
            dir: slash_dir,
            radius: 66.0,
            fov_deg: 165.0,
            combo_step: 3,
            element: 3,
            timer: 0.28,
            duration: 0.28,
        });
        self.rings.push(RingVfx {
            pos: d_pos,
            radius: 5.0,
            max_radius: 58.0,
            color: [235, 52, 72, 255],
            life: 0.36,
            max_life: 0.36,
        });
        self.push_text(
            d_pos.add(Vec2::new(0.0, -24.0)),
            if is_stealth { "STEALTH SEVER!" } else { "DECAPITATED!" },
            "#ff4b69",
            true,
        );

        // Extra dramatic directional blood splatter burst (persists 10 full minutes!)
        for i in 0..7 {
            let ang = slash_dir.y.atan2(slash_dir.x) + self.rng.range(-0.48, 0.48);
            let sd = Vec2::new(ang.cos(), ang.sin());
            let bpos = d_pos.add(sd.scale(self.rng.range(2.0, 28.0)));
            let scale = if i < 2 { self.rng.range(16.0, 22.0) } else { self.rng.range(8.0, 14.0) };
            self.pending_blood.push([
                bpos.x,
                bpos.y,
                sd.x,
                sd.y,
                scale,
                (self.rng.next_u64() % 4) as f32,
            ]);
        }

        self.cleanup_dead_demons();
    }

    fn handle_struggle_click(&mut self) {
        if !self.struggle.active {
            return;
        }
        self.struggle.progress += self.struggle.delta_click;
        self.pending_sfx.push("struggle_clash".to_string());
        let focus = self.cam_focus;
        for _ in 0..5 {
            let a = self.rng.range(0.0, PI * 2.0);
            let spd = self.rng.range(50.0, 140.0);
            self.particles.push(Particle {
                pos: focus,
                vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                size: 2.0,
                color: [255, 220, 110, 255],
                emissive: true,
                life: 0.22,
                max_life: 0.22,
            });
        }
    }

    fn update_struggle(&mut self, dt: f32) {
        let tid = self.struggle.demon_id;
        let Some(idx) = self.demons.iter().position(|d| d.id == tid) else {
            self.struggle.active = false;
            return;
        };

        self.cam_focus = self.demons[idx].pos;
        if self.struggle.progress < 1.0 {
            self.struggle.progress -= self.struggle.push_rate * dt;
        }

        if self.struggle.progress >= 1.0 {
            // WIN: Blade slices through! Deals 10x Normal Attack damage (or 2x Skill damage)!
            let win_dmg = self.struggle.win_damage;
            self.struggle.active = false;
            let d_pos = self.demons[idx].pos;
            let dir = {
                let v = d_pos.sub(self.player_pos);
                if v.norm() > 1e-4 { v.normalize() } else { self.aim_dir }
            };
            self.demons[idx].hp -= win_dmg;
            self.demons[idx].last_hit_dir = dir;
            self.demons[idx].hurt_flash = 0.28;
            self.demons[idx].posture = 5.0;
            self.demons[idx].ai_state = AI_RECOVER;
            self.demons[idx].state_timer = 1.0;
            self.demons[idx].stun_timer = 0.0;
            self.demons[idx].opening_thread_timer = 0.0;

            self.cinematic_timer = 0.58;
            self.hit_flash = 0.22;
            self.screen_shake = 7.0;
            self.iframe_timer = 0.85;
            self.pending_sfx.push("decapitate".to_string());
            self.push_text(
                d_pos.add(Vec2::new(0.0, -24.0)),
                &format!("SEVERED! {}!", win_dmg.round() as i32),
                "#ff4b69",
                true,
            );
            // Directional blood burst even if boss survives
            for _ in 0..6 {
                let ang = dir.y.atan2(dir.x) + self.rng.range(-0.5, 0.5);
                let sd = Vec2::new(ang.cos(), ang.sin());
                let bp = d_pos.add(sd.scale(self.rng.range(4.0, 24.0)));
                self.pending_blood.push([
                    bp.x,
                    bp.y,
                    sd.x,
                    sd.y,
                    self.rng.range(10.0, 18.0),
                    (self.rng.next_u64() % 4) as f32,
                ]);
            }
            self.cleanup_dead_demons();
        } else if self.struggle.progress <= 0.0 {
            // LOSS (Section 5.4): 5x Normal Attack gouge, demon shoves Tanjiro back,
            // BOTH Demon Posture & Tanjiro Posture set to 5.0 / 10.0 (50%)!
            let loss_dmg = self.struggle.loss_damage;
            self.struggle.active = false;
            let d_pos = self.demons[idx].pos;
            let push_back = {
                let v = self.player_pos.sub(d_pos);
                if v.norm() > 1e-4 { v.normalize() } else { Vec2::new(-1.0, 0.0) }
            };
            self.demons[idx].hp -= loss_dmg;
            self.demons[idx].hurt_flash = 0.22;
            self.demons[idx].posture = 5.0; // Exact 5.0 / 10.0 (50%)
            self.demons[idx].ai_state = AI_RECOVER;
            self.demons[idx].state_timer = 0.85;
            self.demons[idx].stun_timer = 0.0;
            self.demons[idx].opening_thread_timer = 0.0;

            self.posture = 5.0; // Exact 5.0 / 10.0 (50%)
            self.player_vel = push_back.scale(220.0);
            self.iframe_timer = 0.55;
            self.screen_shake = 5.0;
            self.pending_sfx.push("block_thud".to_string());
            self.push_text(
                d_pos.add(Vec2::new(0.0, -20.0)),
                &format!("GOUGED {} - REPELLED!", loss_dmg.round() as i32),
                "#e8c374",
                true,
            );
            self.cleanup_dead_demons();
        }
    }

    // =========================================================================
    // ENEMY REACTIVE DEFENSE AI & HIT RESOLUTION (Section 5.3)
    // =========================================================================
    #[allow(clippy::too_many_arguments)]
    fn apply_cone_slash(
        &mut self,
        origin: Vec2,
        dir: Vec2,
        range: f32,
        fov_deg: f32,
        base_dmg: f32,
        posture_dmg: f32,
        atk_effective: f32,
        knockback: f32,
        apply_burn: bool,
        is_skill: bool,
        rhythm_bonus: bool,
        allow_reaction: bool,
    ) -> usize {
        let mut hit_indices = Vec::new();
        for (idx, d) in self.demons.iter().enumerate() {
            if !d.asleep && trainer_can_see(origin, dir, d.pos, range + d.radius, fov_deg) {
                hit_indices.push(idx);
            }
        }
        if hit_indices.is_empty() {
            return 0;
        }

        let player_agi = self.player_agi();
        let player_def = self.player_def();
        let mut any_hit = false;

        for idx in hit_indices {
            if idx >= self.demons.len() || self.demons[idx].hp <= 0.0 {
                continue;
            }
            // 1. Enemy Dash i-frames -> completely immune to HP and Posture damage!
            if self.demons[idx].iframe_timer > 0.0 || self.demons[idx].dash_timer > 0.0 {
                let p = self.demons[idx].pos;
                self.push_text(p.add(Vec2::new(0.0, -16.0)), "EVADED", "#9bc5d9", false);
                continue;
            }

            // 2. Skill Execution on Posture Broken enemy -> 2x skill effect & execution evaluation!
            if is_skill && self.demons[idx].ai_state == AI_STUNNED && self.demons[idx].stun_timer > 0.0 {
                self.trigger_execution(idx, atk_effective, base_dmg * 2.0, true);
                return 1;
            }

            // 3. Enemy Reactive Defense AI (STRICTLY Neutral-State Only! Section 5.3)
            let is_enemy_neutral = matches!(
                self.demons[idx].ai_state,
                AI_PATROL | AI_WATCH | AI_CHASE
            ) && self.demons[idx].dash_timer <= 0.0
                && self.demons[idx].stun_timer <= 0.0;

            if allow_reaction && is_enemy_neutral {
                let d_agi = self.demons[idx].agi;
                let d_def = self.demons[idx].def;
                let d_atk = self.demons[idx].atk;
                let h_ratio = (self.demons[idx].hp / self.demons[idx].max_hp.max(1.0)).clamp(0.0, 1.0);

                let p_react_normal = (0.30 * (d_agi / player_agi.max(1.0))).clamp(0.05, 0.75);
                let p_react = if is_skill {
                    (p_react_normal * (d_def / atk_effective.max(1.0)).powf(1.25)).clamp(0.02, 0.45)
                } else {
                    p_react_normal
                };

                if self.rng.next_f32() < p_react {
                    self.demons[idx].spotted_player = true;
                    // Decision Tree: 50% Invulnerable Dash vs 50% Guard/Parry!
                    if self.rng.next_f32() < 0.50 {
                        let away = self.demons[idx].pos.sub(origin).normalize();
                        let side = Vec2::new(-away.y, away.x);
                        let dir_sign = if self.rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
                        let evade = away.scale(0.65).add(side.scale(0.75 * dir_sign)).normalize();
                        let d = &mut self.demons[idx];
                        d.ai_state = AI_DASH;
                        d.dash_dir = evade;
                        d.dash_timer = if d.kind == DEMON_SWIFT { 0.30 } else { 0.22 };
                        d.iframe_timer = d.dash_timer + 0.04;
                        d.state_timer = d.dash_timer;
                        let p = d.pos;
                        self.pending_sfx.push("dodge".to_string());
                        self.push_text(p.add(Vec2::new(0.0, -16.0)), "DASH EVADE", "#7dcfff", false);
                        continue;
                    } else {
                        // Guard/Parry split weighted by remaining HP ratio h!
                        let p_block = (0.25 + 0.60 * (1.0 - h_ratio)).clamp(0.25, 0.85);
                        if self.rng.next_f32() < p_block {
                            // Enemy BLOCK: negates HP damage, drains enemy's own posture!
                            let ratio = (atk_effective / d_def.max(1.0)).clamp(0.4, 3.0);
                            let p_loss = 2.0 * ratio;
                            let d_pos = self.demons[idx].pos;
                            self.demons[idx].posture = (self.demons[idx].posture - p_loss).max(0.0);
                            self.demons[idx].posture_regen_delay = 2.6;
                            self.demons[idx].vel = self.demons[idx].vel.add(dir.scale(70.0));
                            self.pending_sfx.push("block_thud".to_string());
                            self.spawn_sparks(d_pos, false);
                            self.push_text(d_pos.add(Vec2::new(0.0, -16.0)), "BLOCKED", "#e09348", false);
                            if self.demons[idx].posture <= 0.0 {
                                self.break_enemy_posture(idx);
                            }
                            continue;
                        } else {
                            // Enemy PERFECT PARRY: negates HP damage, drains Tanjiro's posture!
                            let ratio = (d_atk / player_def.max(1.0)).clamp(0.4, 3.0);
                            let p_loss = 2.5 * ratio;
                            let d_pos = self.demons[idx].pos;
                            self.posture = (self.posture - p_loss).max(0.0);
                            self.hit_stop_timer = 0.05; // 50ms micro hit-stop
                            self.pending_sfx.push("parry_clang".to_string());
                            self.spawn_sparks(d_pos, true);
                            self.push_text(d_pos.add(Vec2::new(0.0, -18.0)), "PARRIED!", "#ffd166", true);
                            if self.posture <= 0.0 {
                                self.trigger_player_posture_break();
                            }
                            continue;
                        }
                    }
                }
            }

            // 4. Direct Hit Connects!
            any_hit = true;
            let is_crit = self.rng.next_f32() < self.crit_chance();
            let mut final_dmg = base_dmg;
            if is_crit {
                final_dmg *= 1.50;
            }

            let raw_push = self.demons[idx].pos.sub(origin);
            let radial = raw_push.normalize();
            let projected_along_aim = radial.project_onto(dir).add(dir.scale(0.55));
            let kb_dir = radial.add(projected_along_aim).normalize();
            let kb_resist = match self.demons[idx].kind {
                DEMON_TEONI => 0.22,
                DEMON_BRUTE => 0.42,
                _ => 1.0,
            };

            let posture_ratio = (atk_effective / self.demons[idx].def.max(1.0)).clamp(0.5, 2.2);
            let final_posture_dmg = posture_dmg * posture_ratio;

            let d = &mut self.demons[idx];
            d.hp -= final_dmg;
            d.posture = (d.posture - final_posture_dmg).max(0.0);
            d.posture_regen_delay = 2.6;
            d.hurt_flash = 0.15;
            d.last_hit_dir = kb_dir;
            d.vel = d.vel.add(kb_dir.scale(knockback * kb_resist));
            d.spotted_player = true;
            if apply_burn {
                d.burn_timer = 3.2;
            }

            let d_pos = d.pos;
            let broken_now = d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED;

            if is_crit {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -14.0)),
                    &format!("{}*", final_dmg.round() as i32),
                    "#e09348",
                    false,
                );
            } else if rhythm_bonus {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -14.0)),
                    &format!("{}+", final_dmg.round() as i32),
                    "#7dcfff",
                    false,
                );
            } else {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -12.0)),
                    &format!("{}", final_dmg.round() as i32),
                    "#eee4cf",
                    false,
                );
            }

            for _ in 0..6 {
                let v = kb_dir
                    .scale(self.rng.range(40.0, 120.0))
                    .add(Vec2::new(self.rng.range(-50.0, 50.0), self.rng.range(-50.0, 50.0)));
                let col = if apply_burn { [255, 110, 40, 255] } else { [200, 34, 48, 255] };
                self.particles.push(Particle {
                    pos: d_pos,
                    vel: v,
                    size: 2.0,
                    color: col,
                    emissive: apply_burn,
                    life: 0.28,
                    max_life: 0.28,
                });
            }

            if broken_now {
                self.break_enemy_posture(idx);
            }
        }

        if any_hit {
            self.add_ult(3.0);
            self.pending_sfx.push("hit".to_string());
        }

        self.cleanup_dead_demons();
        if any_hit { 1 } else { 0 }
    }

    fn spawn_sparks(&mut self, pos: Vec2, is_parry: bool) {
        let count = if is_parry { 16 } else { 8 };
        for _ in 0..count {
            let a = self.rng.range(0.0, PI * 2.0);
            let spd = if is_parry {
                self.rng.range(75.0, 185.0)
            } else {
                self.rng.range(35.0, 95.0)
            };
            let col = if is_parry {
                if self.rng.next_f32() < 0.35 {
                    [110, 235, 255, 255]
                } else {
                    [255, 224, 115, 255]
                }
            } else {
                [245, 145, 58, 255]
            };
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                size: if is_parry { 2.4 } else { 1.8 },
                color: col,
                emissive: true,
                life: if is_parry { 0.30 } else { 0.20 },
                max_life: if is_parry { 0.30 } else { 0.20 },
            });
        }
        if is_parry {
            self.rings.push(RingVfx {
                pos,
                radius: 4.0,
                max_radius: 36.0,
                color: [255, 232, 130, 255],
                life: 0.22,
                max_life: 0.22,
            });
        }
    }

    fn trigger_player_posture_break(&mut self) {
        self.posture = 0.0;
        self.player_stun_timer = 3.0; // Exact 3.0s Posture Break Stun (Section 5.2)
        self.guard_held = false;
        self.parry_window_timer = 0.0;
        self.screen_shake = self.screen_shake.max(5.5);
        self.pending_sfx.push("posture_break".to_string());
        self.push_text(
            self.player_pos.add(Vec2::new(0.0, -22.0)),
            "POSTURE BROKEN! (3s)",
            "#ff4b69",
            true,
        );
    }

    fn resolve_enemy_hit_on_player(
        &mut self,
        source_idx: Option<usize>,
        attacker_atk: f32,
        raw_damage: f32,
        posture_mult: f32,
        hit_knockback: Vec2,
    ) {
        // Complete immunity during Dash i-frames or cinematics (Section 5.1)
        if self.iframe_timer > 0.0
            || self.dash_timer > 0.0
            || self.water_wheel_timer > 0.0
            || self.struggle.active
            || self.cinematic_timer > 0.0
        {
            return;
        }

        let player_def = self.player_def();

        // 1. PERFECT PARRY (Pressed F within <= 0.30s before impact — Section 5.2!)
        if self.parry_window_timer > 0.0 && self.player_stun_timer <= 0.0 {
            self.parry_window_timer = 0.0;
            self.posture = (self.posture + 1.0).min(10.0); // Immediate +1.0 Posture recovery!
            self.hit_stop_timer = 0.05; // 50ms micro hit-stop!
            self.screen_shake = self.screen_shake.max(3.8);
            self.add_ult(8.5);
            self.pending_sfx.push("parry_clang".to_string());
            let spark_pos = self.player_pos.add(self.aim_dir.scale(10.0));
            self.spawn_sparks(spark_pos, true);
            self.push_text(self.player_pos.add(Vec2::new(0.0, -20.0)), "PERFECT PARRY!", "#ffd166", true);

            // Inflict inverse-ratio heavy posture damage on attacking enemy!
            if let Some(idx) = source_idx {
                if idx < self.demons.len() {
                    let ratio = (self.player_atk() / self.demons[idx].def.max(1.0)).clamp(0.4, 3.0);
                    let p_parry = 2.5 * ratio;
                    self.demons[idx].posture = (self.demons[idx].posture - p_parry).max(0.0);
                    self.demons[idx].posture_regen_delay = 3.0;
                    self.demons[idx].hurt_flash = 0.14;
                    if self.demons[idx].posture <= 0.0 {
                        self.break_enemy_posture(idx);
                    }
                }
            }
            return;
        }

        // 2. BLOCK (Holding F / Guard — Section 5.2!)
        if self.guard_held && self.player_stun_timer <= 0.0 && self.attack_timer <= 0.0 {
            let ratio = (attacker_atk / player_def.max(1.0)).clamp(0.4, 3.0);
            let p_block = (2.0 * posture_mult) * ratio;
            self.posture = (self.posture - p_block).max(0.0);
            self.player_vel = self.player_vel.add(hit_knockback.scale(85.0));
            self.iframe_timer = 0.18;
            self.pending_sfx.push("block_thud".to_string());
            self.spawn_sparks(self.player_pos.add(self.aim_dir.scale(8.0)), false);
            self.push_text(
                self.player_pos.add(Vec2::new(0.0, -18.0)),
                &format!("BLOCK -{:.1}P", p_block),
                "#e09348",
                false,
            );
            if self.posture <= 0.0 {
                self.trigger_player_posture_break();
            }
            return;
        }

        // 3. UNGUARDED DIRECT HIT (NO full-screen red damage flash!)
        let reduction = (self.stats.willpower as f32 * 0.04).min(0.40);
        let taken = (raw_damage * (1.0 - reduction)).max(1.0);
        self.hp = (self.hp - taken).max(0.0);
        self.posture = (self.posture - 1.4).max(0.0);
        self.iframe_timer = 0.58;
        self.hurt_flash = 0.25;
        self.player_vel = self.player_vel.add(hit_knockback.scale(145.0));
        self.screen_shake = self.screen_shake.max(4.0);
        self.pending_sfx.push("player_hit".to_string());
        self.push_text(
            self.player_pos.add(Vec2::new(0.0, -18.0)),
            &format!("-{}", taken.round() as i32),
            "#eb5e67",
            true,
        );
        if self.hp <= 0.0 {
            self.stage_status = 2;
            self.pending_sfx.push("game_over".to_string());
        }
    }

    // =========================================================================
    // ACTIVE SKILLS (Lv 1-5 Scaling, 2x Skill Execution & Hinokami Sun Morphs!)
    // =========================================================================
    fn execute_skill(&mut self, skill_id: u8) {
        let mult = self.skill_damage_mult();
        let lv_mult = self.skill_level_dmg_mult(skill_id);
        let base = self.base_slash_damage() * mult * lv_mult;
        let atk_skill = self.skill_effective_atk(skill_id);
        let is_fire = self.hinokami_timer > 0.0;

        // Check if an executable Posture-Broken enemy is in skill reach -> 2x Skill Execution (Section 5.4)!
        if let Some(exec_idx) = self.find_executable_demon() {
            let sun_bonus = if is_fire && !is_ultimate_skill(skill_id) { 1.40 } else { 1.0 };
            let doubled = base * skill_atk_multiplier(skill_id) * sun_bonus * 2.0;
            self.push_text(
                self.player_pos.add(Vec2::new(0.0, -24.0)),
                if is_fire { "2x SUN SKILL EXECUTION!" } else { "2x SKILL EXECUTION!" },
                if is_fire { "#ff9e3b" } else { "#5ce1ff" },
                true,
            );
            self.pending_sfx.push(if is_fire { "hinokami_roar" } else { "water_skill" }.to_string());
            self.trigger_execution(exec_idx, atk_skill, doubled, true);
            return;
        }

        match skill_id {
            1 => {
                if is_fire {
                    // Hinokami Kagura: Clear Blue Sky — full 360-degree solar flame crescent!
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos,
                        dir: self.aim_dir,
                        radius: 88.0,
                        fov_deg: 360.0,
                        combo_step: 3,
                        element: 2,
                        timer: 0.28,
                        duration: 0.28,
                    });
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 12.0,
                        max_radius: 90.0,
                        color: [255, 132, 36, 255],
                        life: 0.36,
                        max_life: 0.36,
                    });
                    for _ in 0..22 {
                        let a = self.rng.range(0.0, PI * 2.0);
                        let spd = self.rng.range(55.0, 155.0);
                        self.particles.push(Particle {
                            pos: self.player_pos,
                            vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                            size: 2.6,
                            color: [255, 148, 42, 255],
                            emissive: true,
                            life: 0.38,
                            max_life: 0.38,
                        });
                    }
                    self.screen_shake = self.screen_shake.max(6.2);
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -24.0)),
                        "HINOKAMI: CLEAR BLUE SKY!",
                        "#ff9e3b",
                        true,
                    );
                    self.apply_cone_slash(
                        self.player_pos,
                        self.aim_dir,
                        88.0,
                        360.0,
                        base * 3.15,
                        4.2,
                        atk_skill,
                        250.0,
                        true,
                        true,
                        false,
                        true,
                    );
                } else {
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos,
                        dir: self.aim_dir,
                        radius: 78.0,
                        fov_deg: 138.0,
                        combo_step: 3,
                        element: 1,
                        timer: 0.24,
                        duration: 0.24,
                    });
                    self.screen_shake = self.screen_shake.max(4.5);
                    self.pending_sfx.push("water_skill".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -22.0)),
                        "I: WATER SURFACE SLASH",
                        "#5ce1ff",
                        false,
                    );
                    self.apply_cone_slash(
                        self.player_pos,
                        self.aim_dir,
                        78.0,
                        138.0,
                        base * 2.25,
                        3.0,
                        atk_skill,
                        220.0,
                        false,
                        true,
                        false,
                        true,
                    );
                }
            }
            2 => {
                self.water_wheel_dir = self.aim_dir.normalize();
                if self.water_wheel_dir.norm() < 1e-4 {
                    self.water_wheel_dir = Vec2::new(1.0, 0.0);
                }
                self.water_wheel_timer = if is_fire { 0.38 } else { 0.34 };
                self.iframe_timer = self.iframe_timer.max(if is_fire { 0.44 } else { 0.38 });
                if is_fire {
                    // Hinokami Kagura: Raging Sun — blazing twin-arc forward dash slash!
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos,
                        dir: self.water_wheel_dir,
                        radius: 76.0,
                        fov_deg: 175.0,
                        combo_step: 2,
                        element: 2,
                        timer: 0.26,
                        duration: 0.26,
                    });
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos.add(self.water_wheel_dir.scale(16.0)),
                        dir: self.water_wheel_dir.scale(-1.0),
                        radius: 62.0,
                        fov_deg: 155.0,
                        combo_step: 3,
                        element: 2,
                        timer: 0.24,
                        duration: 0.24,
                    });
                    self.screen_shake = self.screen_shake.max(5.5);
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -24.0)),
                        "HINOKAMI: RAGING SUN!",
                        "#ff9e3b",
                        true,
                    );
                } else {
                    self.pending_sfx.push("water_skill".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -22.0)),
                        "II: WATER WHEEL",
                        "#5ce1ff",
                        false,
                    );
                }
            }
            3 => {
                if is_fire {
                    // Hinokami Kagura: Burning Bones, Summer Sun — flame vortex steps + scorching burst!
                    self.flowing_dance_timer = 6.8;
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.screen_shake = self.screen_shake.max(5.2);
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 10.0,
                        max_radius: 72.0,
                        color: [255, 118, 32, 245],
                        life: 0.38,
                        max_life: 0.38,
                    });
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos,
                        dir: self.aim_dir,
                        radius: 68.0,
                        fov_deg: 360.0,
                        combo_step: 2,
                        element: 2,
                        timer: 0.24,
                        duration: 0.24,
                    });
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -24.0)),
                        "HINOKAMI: BURNING BONES!",
                        "#ff9e3b",
                        true,
                    );
                    self.apply_cone_slash(
                        self.player_pos,
                        self.aim_dir,
                        72.0,
                        360.0,
                        base * 1.65,
                        2.6,
                        atk_skill,
                        180.0,
                        true,
                        true,
                        false,
                        true,
                    );
                } else {
                    self.flowing_dance_timer = 6.2;
                    self.pending_sfx.push("water_skill".to_string());
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 8.0,
                        max_radius: 52.0,
                        color: [90, 220, 255, 220],
                        life: 0.35,
                        max_life: 0.35,
                    });
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -22.0)),
                        "III: FLOWING DANCE",
                        "#73daca",
                        false,
                    );
                }
            }
            4 => {
                self.pending_tides.clear();
                self.pending_tides.push(PendingTide { timer: 0.0, wave_index: 0 });
                self.pending_tides.push(PendingTide { timer: 0.12, wave_index: 1 });
                self.pending_tides.push(PendingTide { timer: 0.24, wave_index: 2 });
                if is_fire {
                    // Hinokami Kagura: Fire Wheel — rapid 3-hit scorching spiral strikes!
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -24.0)),
                        "HINOKAMI: FIRE WHEEL!",
                        "#ff9e3b",
                        true,
                    );
                } else {
                    self.pending_sfx.push("water_skill".to_string());
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -22.0)),
                        "IV: STRIKING TIDE",
                        "#5ce1ff",
                        false,
                    );
                }
            }
            5 => {
                self.whirlpool_timer = 0.52;
                self.whirlpool_burst_done = false;
                if is_fire {
                    // Hinokami Kagura: Solar Heat Haze — fiery vortex & explosive solar shockwave!
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 92.0,
                        max_radius: 18.0,
                        color: [255, 128, 36, 245],
                        life: 0.36,
                        max_life: 0.36,
                    });
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -24.0)),
                        "HINOKAMI: SOLAR HEAT HAZE!",
                        "#ff9e3b",
                        true,
                    );
                } else {
                    self.pending_sfx.push("water_skill".to_string());
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 82.0,
                        max_radius: 16.0,
                        color: [65, 200, 255, 230],
                        life: 0.36,
                        max_life: 0.36,
                    });
                    self.push_text(
                        self.player_pos.add(Vec2::new(0.0, -22.0)),
                        "VI: WHIRLPOOL",
                        "#5ce1ff",
                        false,
                    );
                }
            }
            6 => {
                let impact = self.player_pos.add(self.aim_dir.scale(if is_fire { 52.0 } else { 48.0 }));
                let radius = if is_fire { 78.0 } else { 64.0 };
                let slam_dmg = base * if is_fire { 4.2 } else { 3.1 };
                let posture_shatter = if is_fire { 5.8 } else { 4.2 };
                self.screen_shake = self.screen_shake.max(if is_fire { 8.4 } else { 6.8 });
                self.pending_sfx.push(if is_fire { "hinokami_roar" } else { "water_skill" }.to_string());
                self.rings.push(RingVfx {
                    pos: impact,
                    radius: 8.0,
                    max_radius: radius,
                    color: if is_fire { [255, 130, 32, 255] } else { [60, 195, 255, 255] },
                    life: 0.40,
                    max_life: 0.40,
                });
                if is_fire {
                    self.hit_flash = self.hit_flash.max(0.14);
                    self.slashes.push(SlashVfx {
                        pos: impact,
                        dir: self.aim_dir,
                        radius,
                        fov_deg: 360.0,
                        combo_step: 3,
                        element: 2,
                        timer: 0.28,
                        duration: 0.28,
                    });
                }
                self.push_text(
                    impact.add(Vec2::new(0.0, -22.0)),
                    if is_fire { "HINOKAMI: BENEFICENT RADIANCE!" } else { "VIII: WATERFALL BASIN" },
                    if is_fire { "#ff9e3b" } else { "#5ce1ff" },
                    true,
                );
                let mut broken_list = Vec::new();
                let mut hit_positions = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let diff = d.pos.sub(impact);
                    if diff.norm() <= radius + d.radius {
                        d.hp -= slam_dmg;
                        d.posture = (d.posture - posture_shatter).max(0.0);
                        d.posture_regen_delay = 3.0;
                        d.hurt_flash = 0.22;
                        if is_fire {
                            d.burn_timer = d.burn_timer.max(4.2);
                        } else {
                            d.slow_timer = 3.2;
                        }
                        let push_dir = diff.normalize();
                        d.last_hit_dir = push_dir;
                        d.vel = d.vel.add(push_dir.scale(if is_fire { 195.0 } else { 140.0 }));
                        hit_positions.push(d.pos);
                        if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                            broken_list.push(i);
                        }
                    }
                }
                for p in hit_positions {
                    self.push_text(
                        p.add(Vec2::new(0.0, -14.0)),
                        &format!("{}", slam_dmg.round() as i32),
                        if is_fire { "#ff9e3b" } else { "#7dcfff" },
                        is_fire,
                    );
                }
                for idx in broken_list {
                    self.break_enemy_posture(idx);
                }
                let p_count = if is_fire { 32 } else { 24 };
                for _ in 0..p_count {
                    let ang = self.rng.range(0.0, PI * 2.0);
                    let spd = self.rng.range(45.0, if is_fire { 175.0 } else { 145.0 });
                    self.particles.push(Particle {
                        pos: impact,
                        vel: Vec2::new(ang.cos() * spd, ang.sin() * spd),
                        size: if is_fire { 3.1 } else { 2.8 },
                        color: if is_fire { [255, 145, 38, 255] } else { [90, 220, 255, 255] },
                        emissive: true,
                        life: 0.44,
                        max_life: 0.44,
                    });
                }
                self.cleanup_dead_demons();
            }
            7 => {
                self.constant_flux_timer = self.constant_flux_duration();
                self.constant_flux_tick = 0.05;
                self.constant_flux_hits = 0;
                self.hit_flash = 0.14;
                self.screen_shake = self.screen_shake.max(6.0);
                self.pending_sfx.push("water_skill".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 8.0,
                    max_radius: 78.0,
                    color: [60, 215, 255, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(
                    self.player_pos.add(Vec2::new(0.0, -26.0)),
                    "X: CONSTANT FLUX!",
                    "#44e2ff",
                    true,
                );
            }
            8 => {
                self.hinokami_timer = self.hinokami_duration();
                self.hit_flash = 0.18;
                self.screen_shake = self.screen_shake.max(7.0);
                self.pending_sfx.push("hinokami_roar".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 8.0,
                    max_radius: 90.0,
                    color: [255, 120, 35, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(
                    self.player_pos.add(Vec2::new(0.0, -26.0)),
                    "HINOKAMI KAGURA: DANCE!",
                    "#ff9e3b",
                    true,
                );
            }
            _ => {}
        }
    }

    fn update_active_skills(&mut self, dt: f32) {
        let mult = self.skill_damage_mult();
        let base = self.base_slash_damage() * mult;
        let is_fire = self.hinokami_timer > 0.0;

        if self.water_wheel_timer > 0.0 {
            self.water_wheel_timer = (self.water_wheel_timer - dt).max(0.0);
            let spin_angle = self.elapsed * 26.0;
            for k in 0..2 {
                let a = spin_angle + k as f32 * PI;
                let offset = Vec2::new(a.cos() * 16.0, a.sin() * 16.0);
                self.particles.push(Particle {
                    pos: self.player_pos.add(offset),
                    vel: offset.scale(1.5),
                    size: if is_fire { 2.9 } else { 2.5 },
                    color: if is_fire { [255, 132, 34, 255] } else { [75, 220, 255, 255] },
                    emissive: true,
                    life: 0.24,
                    max_life: 0.24,
                });
            }
            let lv2 = self.skill_level_dmg_mult(2);
            let dmg = base * lv2 * if is_fire { 2.85 } else { 2.05 };
            let posture_hit = if is_fire { 3.3 } else { 2.4 };
            let mut hits = Vec::new();
            let mut broken = Vec::new();
            for (i, d) in self.demons.iter_mut().enumerate() {
                if !d.asleep
                    && d.iframe_timer <= 0.0
                    && d.wheel_hit_cooldown <= 0.0
                    && d.pos.sub(self.player_pos).norm() <= (if is_fire { 40.0 } else { 34.0 }) + d.radius
                {
                    d.hp -= dmg;
                    d.posture = (d.posture - posture_hit).max(0.0);
                    d.posture_regen_delay = 2.8;
                    d.hurt_flash = 0.16;
                    if is_fire {
                        d.burn_timer = d.burn_timer.max(3.6);
                    }
                    d.wheel_hit_cooldown = 0.34;
                    d.last_hit_dir = self.water_wheel_dir;
                    d.vel = d.vel.add(self.water_wheel_dir.scale(if is_fire { 175.0 } else { 140.0 }));
                    hits.push(d.pos);
                    if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                        broken.push(i);
                    }
                }
            }
            if !hits.is_empty() {
                self.add_ult(if is_fire { 5.0 } else { 4.0 });
                self.pending_sfx.push("hit".to_string());
                for p in hits {
                    self.push_text(
                        p.add(Vec2::new(0.0, -14.0)),
                        &format!("{}", dmg.round() as i32),
                        if is_fire { "#ff9e3b" } else { "#7dcfff" },
                        is_fire,
                    );
                }
                for idx in broken {
                    self.break_enemy_posture(idx);
                }
                self.cleanup_dead_demons();
            }
        }

        if self.flowing_dance_timer > 0.0 {
            self.flowing_dance_timer = (self.flowing_dance_timer - dt).max(0.0);
            if self.rng.next_f32() < if is_fire { 0.62 } else { 0.4 } {
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(self.rng.range(-9.0, 9.0), self.rng.range(-8.0, 6.0))),
                    vel: Vec2::new(self.rng.range(-18.0, 18.0), if is_fire { -38.0 } else { -25.0 }),
                    size: if is_fire { 2.3 } else { 1.8 },
                    color: if is_fire { [255, 128, 36, 235] } else { [95, 230, 255, 210] },
                    emissive: true,
                    life: 0.32,
                    max_life: 0.32,
                });
            }
            // Burning Bones, Summer Sun scorches enemies brushed during high-speed flame steps!
            if is_fire && self.player_vel.norm() > 45.0 {
                let burn_aura = base * self.skill_level_dmg_mult(3) * 0.45 * dt;
                for d in &mut self.demons {
                    if !d.asleep && d.pos.sub(self.player_pos).norm() <= 32.0 + d.radius {
                        d.hp -= burn_aura;
                        d.burn_timer = d.burn_timer.max(3.0);
                    }
                }
            }
        }

        if !self.pending_tides.is_empty() {
            let mut ready = Vec::new();
            for item in &mut self.pending_tides {
                item.timer -= dt;
                if item.timer <= 0.0 {
                    ready.push(item.wave_index);
                }
            }
            self.pending_tides.retain(|item| item.timer > 0.0);
            let atk_skill = self.skill_effective_atk(4);
            let lv4 = self.skill_level_dmg_mult(4);
            for wave_idx in ready {
                let range = (if is_fire { 64.0 } else { 54.0 }) + wave_idx as f32 * 12.0;
                let fov = (if is_fire { 160.0 } else { 110.0 }) + wave_idx as f32 * (if is_fire { 25.0 } else { 14.0 });
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: range,
                    fov_deg: fov,
                    combo_step: (wave_idx % 3) + 1,
                    element: if is_fire { 2 } else { 1 },
                    timer: 0.20,
                    duration: 0.20,
                });
                self.pending_sfx.push(format!("slash{}", (wave_idx % 3) + 1));
                self.apply_cone_slash(
                    self.player_pos,
                    self.aim_dir,
                    range,
                    fov,
                    base * lv4 * (if is_fire { 1.48 } else { 1.05 } + wave_idx as f32 * 0.30),
                    if is_fire { 2.2 } else { 1.6 },
                    atk_skill,
                    if is_fire { 165.0 } else { 135.0 },
                    is_fire,
                    true,
                    false,
                    true,
                );
            }
        }

        if self.whirlpool_timer > 0.0 {
            self.whirlpool_timer = (self.whirlpool_timer - dt).max(0.0);
            let vortex_r = if is_fire { 96.0 } else { 86.0 };
            for _ in 0..3 {
                let a = self.rng.range(0.0, PI * 2.0);
                let dist = self.rng.range(18.0, vortex_r);
                let tangent = Vec2::new(-a.sin(), a.cos());
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(a.cos() * dist, a.sin() * dist)),
                    vel: tangent.scale(if is_fire { 120.0 } else { 95.0 }),
                    size: if is_fire { 2.6 } else { 2.2 },
                    color: if is_fire { [255, 134, 34, 245] } else { [70, 210, 255, 240] },
                    emissive: true,
                    life: 0.26,
                    max_life: 0.26,
                });
            }

            if self.whirlpool_timer > 0.16 {
                for d in &mut self.demons {
                    if d.asleep || d.kind == DEMON_TEONI {
                        continue;
                    }
                    let to_center = self.player_pos.sub(d.pos);
                    let dist = to_center.norm();
                    if dist <= vortex_r && dist > 18.0 {
                        let pull = to_center.normalize().scale(185.0 * dt);
                        d.pos = d.pos.add(pull);
                    }
                }
            } else if !self.whirlpool_burst_done {
                self.whirlpool_burst_done = true;
                self.screen_shake = self.screen_shake.max(if is_fire { 7.5 } else { 5.8 });
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 14.0,
                    max_radius: vortex_r + 14.0,
                    color: if is_fire { [255, 140, 35, 255] } else { [110, 235, 255, 255] },
                    life: 0.36,
                    max_life: 0.36,
                });
                let lv5 = self.skill_level_dmg_mult(5);
                let burst_dmg = base * lv5 * if is_fire { 3.45 } else { 2.5 };
                let posture_hit = if is_fire { 4.0 } else { 2.8 };
                let mut hit_pos = Vec::new();
                let mut broken = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= vortex_r + d.radius {
                        let push_dir = away.normalize();
                        d.hp -= burst_dmg;
                        d.posture = (d.posture - posture_hit).max(0.0);
                        d.posture_regen_delay = 2.8;
                        d.hurt_flash = 0.22;
                        if is_fire {
                            d.burn_timer = d.burn_timer.max(4.0);
                        }
                        d.last_hit_dir = push_dir;
                        d.vel = d.vel.add(push_dir.scale(if is_fire { 260.0 } else { 220.0 }));
                        hit_pos.push(d.pos);
                        if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                            broken.push(i);
                        }
                    }
                }
                for p in hit_pos {
                    self.push_text(
                        p.add(Vec2::new(0.0, -14.0)),
                        &format!("{}", burst_dmg.round() as i32),
                        if is_fire { "#ff9e3b" } else { "#5ce1ff" },
                        is_fire,
                    );
                }
                for idx in broken {
                    self.break_enemy_posture(idx);
                }
                self.pending_sfx.push(if is_fire { "hinokami_roar" } else { "hit" }.to_string());
                self.cleanup_dead_demons();
            }
        }

        if self.constant_flux_timer > 0.0 {
            self.constant_flux_timer = (self.constant_flux_timer - dt).max(0.0);
            self.constant_flux_angle += dt * 5.8;
            self.constant_flux_tick -= dt;

            let dragon_head = self.player_pos.add(Vec2::new(
                self.constant_flux_angle.cos() * 48.0,
                self.constant_flux_angle.sin() * 48.0,
            ));
            for _ in 0..2 {
                self.particles.push(Particle {
                    pos: dragon_head.add(Vec2::new(self.rng.range(-5.0, 5.0), self.rng.range(-5.0, 5.0))),
                    vel: Vec2::new(self.rng.range(-20.0, 20.0), self.rng.range(-20.0, 20.0)),
                    size: 3.0,
                    color: [65, 225, 255, 255],
                    emissive: true,
                    life: 0.35,
                    max_life: 0.35,
                });
            }

            if self.constant_flux_tick <= 0.0 {
                self.constant_flux_tick = 0.26;
                let lv7 = self.skill_level_dmg_mult(7);
                let escalating = 1.0 + (self.constant_flux_hits as f32 * 0.12).min(1.8);
                let tick_dmg = base * lv7 * 1.15 * escalating;
                let mut hits = Vec::new();
                for d in &mut self.demons {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let diff = d.pos.sub(self.player_pos);
                    if diff.norm() <= 68.0 + d.radius {
                        let push_dir = diff.normalize();
                        d.hp -= tick_dmg;
                        d.posture = (d.posture - 1.2).max(0.0);
                        d.posture_regen_delay = 2.6;
                        d.hurt_flash = 0.12;
                        d.last_hit_dir = push_dir;
                        d.vel = d.vel.add(push_dir.scale(75.0));
                        self.constant_flux_hits += 1;
                        hits.push(d.pos);
                    }
                }
                if !hits.is_empty() {
                    self.pending_sfx.push("hit".to_string());
                    for p in hits {
                        self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", tick_dmg.round() as i32), "#44e2ff", false);
                    }
                    self.cleanup_dead_demons();
                }
            }
        }

        if self.hinokami_timer > 0.0 {
            let prev = self.hinokami_timer;
            self.hinokami_timer = (self.hinokami_timer - dt).max(0.0);
            if self.rng.next_f32() < 0.65 {
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(self.rng.range(-10.0, 10.0), self.rng.range(-12.0, 4.0))),
                    vel: Vec2::new(self.rng.range(-18.0, 18.0), self.rng.range(-55.0, -25.0)),
                    size: 2.3,
                    color: [255, 130, 35, 255],
                    emissive: true,
                    life: 0.35,
                    max_life: 0.35,
                });
            }

            if prev > 0.0 && self.hinokami_timer <= 0.0 {
                let burst_r = 112.0;
                let burst_dmg = base * self.skill_level_dmg_mult(8) * 4.4;
                self.screen_shake = 8.5;
                self.hit_flash = 0.22;
                self.pending_sfx.push("hinokami_roar".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 10.0,
                    max_radius: burst_r,
                    color: [255, 135, 35, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(self.player_pos.add(Vec2::new(0.0, -24.0)), "SOLAR BURST!", "#ff9e3b", true);

                let mut hit_pos = Vec::new();
                for d in &mut self.demons {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= burst_r + d.radius {
                        let push_dir = away.normalize();
                        d.hp -= burst_dmg;
                        d.posture = (d.posture - 4.0).max(0.0);
                        d.posture_regen_delay = 3.0;
                        d.hurt_flash = 0.24;
                        d.burn_timer = 4.0;
                        d.last_hit_dir = push_dir;
                        d.vel = d.vel.add(push_dir.scale(240.0));
                        hit_pos.push(d.pos);
                    }
                }
                for p in hit_pos {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}!", burst_dmg.round() as i32), "#ff9e3b", true);
                }
                for _ in 0..32 {
                    let a = self.rng.range(0.0, PI * 2.0);
                    let spd = self.rng.range(60.0, 195.0);
                    self.particles.push(Particle {
                        pos: self.player_pos,
                        vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                        size: 3.0,
                        color: [255, 140, 40, 255],
                        emissive: true,
                        life: 0.45,
                        max_life: 0.45,
                    });
                }
                self.cleanup_dead_demons();
            }
        }
    }

    fn update_projectiles(&mut self, dt: f32) {
        let mut hit_texts = Vec::new();
        let tiles_ref = &self.tiles;
        for p in &mut self.projectiles {
            p.life -= dt;
            p.pos = p.pos.add(p.vel.scale(dt));
            if is_solid_tiles(tiles_ref, p.pos.x, p.pos.y) {
                p.life = 0.0;
                continue;
            }
            for d in &mut self.demons {
                if !d.asleep
                    && d.iframe_timer <= 0.0
                    && !p.hit_ids.contains(&d.id)
                    && d.pos.sub(p.pos).norm() <= p.radius + d.radius
                {
                    p.hit_ids.push(d.id);
                    d.hp -= p.damage;
                    d.hurt_flash = 0.14;
                    let push_dir = p.vel.normalize();
                    d.last_hit_dir = push_dir;
                    d.vel = d.vel.add(push_dir.scale(90.0));
                    if p.element == 2 {
                        d.burn_timer = 3.0;
                    }
                    hit_texts.push((d.pos, p.damage.round() as i32));
                }
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);
        if !hit_texts.is_empty() {
            self.pending_sfx.push("hit".to_string());
            for (pos, dmg) in hit_texts {
                self.push_text(pos.add(Vec2::new(0.0, -12.0)), &format!("{dmg}"), "#7dcfff", false);
            }
            self.cleanup_dead_demons();
        }
    }

    // =========================================================================
    // TEONI BOSS HAZARDS (Subterranean Arm Grab & Dual-Palm Crushing Slam)
    // =========================================================================
    fn update_hazards(&mut self, dt: f32) {
        let mut eruptions: Vec<(Vec2, f32, f32, f32, u8, u32)> = Vec::new();
        for hz in &mut self.hazards {
            if !hz.resolved {
                hz.timer -= dt;
                if hz.timer <= 0.0 {
                    hz.resolved = true;
                    hz.erupted_timer = 0.28;
                    eruptions.push((
                        Vec2::new(hz.x, hz.y),
                        hz.radius,
                        hz.damage,
                        hz.posture_mult,
                        hz.kind,
                        hz.source_demon_id,
                    ));
                }
            } else {
                hz.erupted_timer -= dt;
            }
        }
        self.hazards.retain(|hz| !hz.resolved || hz.erupted_timer > 0.0);

        for (pos, radius, dmg, posture_mult, kind, source_id) in eruptions {
            self.pending_sfx.push("teoni_slam".to_string());
            self.screen_shake = self.screen_shake.max(if kind == 1 { 6.0 } else { 3.5 });
            self.rings.push(RingVfx {
                pos,
                radius: 4.0,
                max_radius: radius,
                color: if kind == 1 { [235, 72, 92, 255] } else { [135, 185, 145, 255] },
                life: 0.30,
                max_life: 0.30,
            });
            for _ in 0..12 {
                let a = self.rng.range(0.0, PI * 2.0);
                let spd = self.rng.range(35.0, 120.0);
                self.particles.push(Particle {
                    pos,
                    vel: Vec2::new(a.cos() * spd, a.sin() * spd - 35.0),
                    size: 2.5,
                    color: [115, 165, 130, 240],
                    emissive: false,
                    life: 0.38,
                    max_life: 0.38,
                });
            }

            let to_player = self.player_pos.sub(pos);
            if to_player.norm() <= radius + 6.0 {
                let kb = if to_player.norm() > 1e-4 {
                    to_player.normalize()
                } else {
                    Vec2::new(0.0, 1.0)
                };
                let src_idx = self.demons.iter().position(|d| d.id == source_id);
                let src_atk = src_idx.map(|i| self.demons[i].atk).unwrap_or(20.0);
                self.resolve_enemy_hit_on_player(src_idx, src_atk, dmg, posture_mult, kb);
            }
        }
    }

    // =========================================================================
    // AMBIENT SPAWN CAP (1 early / 2 late) & 40s ANTI-CAMPING ESCALATION (Section 6.2)
    // =========================================================================
    fn update_spawner_and_anti_camp(&mut self, dt: f32) {
        // Completely disabled during Teoni 1v1 Boss Battle!
        if self.teoni_spawned && !self.teoni_defeated {
            self.camp_timer = 0.0;
            return;
        }

        // Check if Tanjiro is currently engaged in active combat
        let in_active_combat = self.demons.iter().any(|d| {
            !d.asleep
                && (d.spotted_player || d.seeing_player || d.ai_state == AI_STUNNED)
                && d.pos.sub(self.player_pos).norm() <= 280.0
        });

        // Anti-Camping Escalation System (Section 6.2):
        // Tracks lingering within ~96 px radius ONLY while NOT actively engaged in combat!
        let dist_from_anchor = self.player_pos.sub(self.camp_anchor).norm();
        if dist_from_anchor > 96.0 {
            self.camp_anchor = self.player_pos;
            self.camp_timer = 0.0;
        } else if !in_active_combat {
            self.camp_timer += dt;
            if self.camp_timer >= 40.0 {
                // Penalty: demonic scent surges -> spawn 3 aggressive demons EXCEEDING the 2-demon cap!
                self.camp_timer = 22.0;
                self.anti_camp_waves += 1;
                self.pending_sfx.push("teoni_roar".to_string());
                self.screen_shake = self.screen_shake.max(4.5);
                self.push_text(
                    self.player_pos.add(Vec2::new(0.0, -28.0)),
                    "DEMONIC SCENT SURGE!",
                    "#ff4b69",
                    true,
                );
                let kinds = [DEMON_SWIFT, DEMON_NORMAL, DEMON_BRUTE];
                for &k in &kinds {
                    self.spawn_demon_around_player(k, PERS_AMBUSHER, true);
                }
            }
        }

        // Normal Spawn Cap: 1 active nearby demon early (00:00-02:30), max 2 later (02:30-05:00)
        let active_nearby = self
            .demons
            .iter()
            .filter(|d| !d.asleep && d.pos.sub(self.player_pos).norm() <= 320.0)
            .count();
        let cap = if self.game_minutes < 150.0 { 1 } else { 2 };

        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 && active_nearby < cap && self.demons.len() < 16 {
            self.spawn_timer = 7.5;
            let roll = self.rng.next_f32();
            let kind = if self.game_minutes > 150.0 && roll < 0.25 {
                DEMON_BRUTE
            } else if roll < 0.55 {
                DEMON_SWIFT
            } else {
                DEMON_NORMAL
            };
            let pers = match self.rng.next_u64() % 3 {
                0 => PERS_AMBUSHER,
                1 => PERS_WATCHER,
                _ => PERS_PATROL,
            };
            self.spawn_demon_around_player(kind, pers, false);
        }
    }

    fn spawn_demon_around_player(&mut self, kind: u8, personality: u8, aggro_now: bool) {
        for _ in 0..14 {
            let angle = self.rng.range(0.0, PI * 2.0);
            let dist = if aggro_now {
                self.rng.range(150.0, 220.0)
            } else {
                self.rng.range(230.0, 340.0)
            };
            let pos = Vec2::new(
                (self.player_pos.x + angle.cos() * dist).clamp(64.0, WORLD_W - 64.0),
                (self.player_pos.y + angle.sin() * dist).clamp(64.0, WORLD_H - 64.0),
            );
            if !self.hits_wall(pos.x, pos.y) {
                let p_ang = self.rng.range(0.0, PI * 2.0);
                let patrol_b = Vec2::new(
                    (pos.x + p_ang.cos() * 100.0).clamp(64.0, WORLD_W - 64.0),
                    (pos.y + p_ang.sin() * 100.0).clamp(64.0, WORLD_H - 64.0),
                );
                self.spawn_demon_at(kind, personality, pos, patrol_b);
                if aggro_now {
                    if let Some(d) = self.demons.last_mut() {
                        d.spotted_player = true;
                        d.alert_timer = 1.8;
                        d.ai_state = AI_CHASE;
                    }
                }
                break;
            }
        }
    }

    fn spawn_demon_at(&mut self, kind: u8, personality: u8, pos: Vec2, patrol_b: Vec2) {
        let (hp, atk, def, agi, speed, radius, damage, sight_range, sight_fov) = match kind {
            DEMON_SWIFT => (62.0, 11.0, 7.0, 20.0, 78.0, 7.5, 13.0, 132.0, 88.0),
            DEMON_BRUTE => (175.0, 18.0, 20.0, 7.0, 44.0, 10.5, 22.0, 112.0, 68.0),
            DEMON_TEONI => (420.0, 20.0, 22.0, 14.0, 56.0, 15.5, 24.0, 320.0, 140.0),
            _ => (85.0, 10.0, 10.0, 10.0, 58.0, 8.0, 15.0, 120.0, 78.0),
        };
        let initial_dir = patrol_b.sub(pos).normalize();
        let dir = if initial_dir.norm() < 1e-4 {
            Vec2::new(-1.0, 0.0)
        } else {
            initial_dir
        };
        let id = self.next_demon_id;
        self.next_demon_id += 1;
        let initial_state = if kind == DEMON_TEONI {
            AI_CHASE
        } else if personality == PERS_WATCHER {
            AI_WATCH
        } else {
            AI_PATROL
        };
        let stealth_seed = self.rng.range(-1.0, 1.0);

        self.demons.push(Demon {
            id,
            kind,
            personality,
            pos,
            vel: Vec2::new(0.0, 0.0),
            dir,
            facing: Self::vec_to_facing(dir, DIR_DOWN),
            hp,
            max_hp: hp,
            posture: 10.0,
            max_posture: 10.0,
            atk,
            def,
            agi,
            speed,
            radius,
            damage,
            sight_range,
            sight_fov,
            ai_state: initial_state,
            state_timer: 0.0,
            windup_total: 0.4,
            stun_timer: 0.0,
            posture_regen_delay: 0.0,
            dash_timer: 0.0,
            dash_cd: 1.5,
            dash_dir: dir,
            iframe_timer: 0.0,
            attack_hit_applied: false,
            attack_posture_mult: 1.0,
            teoni_attack: TEONI_ATK_NONE,
            teoni_flurry_left: 0,
            teoni_next_atk_idx: 0,
            patrol_a: pos,
            patrol_b,
            patrol_to_b: true,
            spotted_player: kind == DEMON_TEONI,
            seeing_player: false,
            alert_timer: if kind == DEMON_TEONI { 2.0 } else { 0.0 },
            opening_thread_timer: 0.0,
            hurt_flash: 0.0,
            burn_timer: 0.0,
            burn_tick: 0.4,
            slow_timer: 0.0,
            lunge_dir: dir,
            last_hit_dir: Vec2::new(1.0, 0.0),
            anim_time: self.rng.range(0.0, 4.0),
            wheel_hit_cooldown: 0.0,
            stealth_seed,
            asleep: false,
        });
    }

    // =========================================================================
    // 05:00 TEONI BOSS TRIGGER (Section 6.1 — Pure 1v1 Duel Wherever Tanjiro Stands!)
    // =========================================================================
    fn spawn_teoni_boss(&mut self) {
        self.teoni_spawned = true;
        self.teoni_defeated = false;
        self.boss_banner = 3.4;
        self.camp_timer = 0.0;
        self.stealth_thread.active = false;
        self.lock_on_id = None;
        self.hazards.clear();

        // Pure 1v1 duel: clear minor ambient demons
        self.demons.clear();

        // Find unobstructed emergence point ~130 px ahead/around Tanjiro
        let mut spawn_pos = self.player_pos.add(Vec2::new(0.0, -120.0));
        let mut found = false;
        for step in 0..16 {
            let ang = self.aim_dir.y.atan2(self.aim_dir.x) + (step as f32) * (PI / 8.0);
            let cand = Vec2::new(
                (self.player_pos.x + ang.cos() * 130.0).clamp(96.0, WORLD_W - 96.0),
                (self.player_pos.y + ang.sin() * 130.0).clamp(96.0, WORLD_H - 96.0),
            );
            if !self.hits_wall(cand.x, cand.y)
                && !self.hits_wall(cand.x + 12.0, cand.y)
                && !self.hits_wall(cand.x - 12.0, cand.y)
            {
                spawn_pos = cand;
                found = true;
                break;
            }
        }
        if !found {
            spawn_pos = self.player_pos.add(Vec2::new(0.0, -48.0));
        }

        self.spawn_demon_at(DEMON_TEONI, PERS_AMBUSHER, spawn_pos, self.player_pos);
        self.pending_sfx.push("teoni_roar".to_string());
        self.screen_shake = 7.5;
        self.hit_flash = 0.16;
        self.rings.push(RingVfx {
            pos: spawn_pos,
            radius: 8.0,
            max_radius: 110.0,
            color: [165, 225, 175, 255],
            life: 0.55,
            max_life: 0.55,
        });
        self.push_text(
            spawn_pos.add(Vec2::new(0.0, -32.0)),
            "TEONI, THE HAND DEMON!",
            "#ff4b69",
            true,
        );
    }

    // =========================================================================
    // DEMON & TEONI AI UPDATE (Active Logic Buffer + 4 Teoni Attacks + Swift Long Dash)
    // =========================================================================
    fn update_demons(&mut self, dt: f32) {
        let player_pos = self.player_pos;
        let stealth_active_id = if self.stealth_thread.active {
            Some(self.stealth_thread.demon_id)
        } else {
            None
        };

        let buf_min_x = self.cam_pos.x - ACTIVE_LOGIC_MARGIN;
        let buf_max_x = self.cam_pos.x + VIEW_W + ACTIVE_LOGIC_MARGIN;
        let buf_min_y = self.cam_pos.y - ACTIVE_LOGIC_MARGIN;
        let buf_max_y = self.cam_pos.y + VIEW_H + ACTIVE_LOGIC_MARGIN;

        let mut any_seeing = false;
        let mut newly_spotted = 0u64;
        let mut pending_hits: Vec<(usize, f32, f32, f32, Vec2)> = Vec::new();
        let mut burn_texts = Vec::new();
        let mut new_hazards = Vec::new();
        let mut new_slashes = Vec::new();
        let mut new_afterimages = Vec::new();
        let mut new_rings = Vec::new();
        let mut new_sfx = Vec::new();

        let positions: Vec<(Vec2, bool)> = self
            .demons
            .iter()
            .map(|d| {
                let in_buf = d.kind == DEMON_TEONI
                    || (d.pos.x >= buf_min_x
                        && d.pos.x <= buf_max_x
                        && d.pos.y >= buf_min_y
                        && d.pos.y <= buf_max_y);
                (d.pos, !in_buf)
            })
            .collect();

        for i in 0..self.demons.len() {
            let asleep = positions[i].1;
            self.demons[i].asleep = asleep;
            if asleep {
                self.demons[i].seeing_player = false;
                continue;
            }

            let mut sep = Vec2::new(0.0, 0.0);
            for (j, (other_p, other_asleep)) in positions.iter().enumerate() {
                if i == j || *other_asleep {
                    continue;
                }
                let diff = positions[i].0.sub(*other_p);
                let dist = diff.norm();
                if dist > 0.01 && dist < 24.0 {
                    sep = sep.add(diff.normalize().scale((24.0 - dist) * 2.4));
                }
            }

            let d = &mut self.demons[i];
            d.anim_time += dt * 7.5;
            d.hurt_flash = (d.hurt_flash - dt).max(0.0);
            d.alert_timer = (d.alert_timer - dt).max(0.0);
            d.opening_thread_timer = (d.opening_thread_timer - dt).max(0.0);
            d.slow_timer = (d.slow_timer - dt).max(0.0);
            d.wheel_hit_cooldown = (d.wheel_hit_cooldown - dt).max(0.0);
            d.iframe_timer = (d.iframe_timer - dt).max(0.0);
            d.dash_cd = (d.dash_cd - dt).max(0.0);
            d.posture_regen_delay = (d.posture_regen_delay - dt).max(0.0);

            // Passive enemy posture recovery ONLY when neutral and unpressured (>2.6s since last hit/parry)
            if matches!(d.ai_state, AI_PATROL | AI_WATCH | AI_CHASE)
                && d.posture_regen_delay <= 0.0
                && d.hurt_flash <= 0.0
            {
                d.posture = (d.posture + 0.35 * dt).min(d.max_posture);
            }

            if d.burn_timer > 0.0 {
                d.burn_timer = (d.burn_timer - dt).max(0.0);
                d.burn_tick -= dt;
                if d.burn_tick <= 0.0 {
                    d.burn_tick = 0.45;
                    let burn_dmg = 8.0 + self.stats.swordsmanship as f32 * 1.5;
                    d.hp -= burn_dmg;
                    d.hurt_flash = 0.08;
                    burn_texts.push((d.pos, burn_dmg.round() as i32));
                }
            }

            // Posture Broken Stun (3.0s Execution Window — Section 5.2 & 5.4)
            if d.ai_state == AI_STUNNED {
                d.stun_timer -= dt;
                d.opening_thread_timer = d.stun_timer.max(0.0);
                d.vel = d.vel.scale(0.82);
                if d.stun_timer <= 0.0 {
                    d.ai_state = AI_CHASE;
                    d.posture = 5.0; // Recover to 50% posture if unexecuted
                    d.opening_thread_timer = 0.0;
                }
                continue;
            }

            let under_stealth = stealth_active_id == Some(d.id);
            let to_player = player_pos.sub(d.pos);
            let dist_to_player = to_player.norm();
            let slow_mult = if d.slow_timer > 0.0 { 0.48 } else { 1.0 };

            // Chapter 3.2: Line-of-Sight check via `trainer_can_see` (suppressed while player stays inside Stealth Red Thread!)
            let can_see = if under_stealth {
                false
            } else {
                trainer_can_see(d.pos, d.dir, player_pos, d.sight_range, d.sight_fov)
            };
            d.seeing_player = can_see;

            if can_see {
                any_seeing = true;
                if !d.spotted_player {
                    d.spotted_player = true;
                    d.alert_timer = 1.6;
                    d.ai_state = AI_CHASE;
                    newly_spotted += 1;
                }
            }

            // Personality-specific detection
            if !d.spotted_player && !under_stealth {
                if d.personality == PERS_AMBUSHER && dist_to_player <= 110.0 {
                    // Ambusher immediately lunges from shadows with directional `!`!
                    d.spotted_player = true;
                    d.alert_timer = 1.6;
                    d.dir = to_player.normalize();
                    d.lunge_dir = d.dir;
                    d.ai_state = AI_WINDUP;
                    d.state_timer = 0.34;
                    d.windup_total = 0.34;
                    d.attack_hit_applied = false;
                    d.attack_posture_mult = 1.0;
                    newly_spotted += 1;
                } else if dist_to_player < 32.0 {
                    d.spotted_player = true;
                    d.alert_timer = 1.3;
                    d.ai_state = AI_CHASE;
                    newly_spotted += 1;
                }
            }

            if d.spotted_player
                && d.kind != DEMON_TEONI
                && !can_see
                && dist_to_player > d.sight_range * 2.6
                && d.ai_state == AI_CHASE
            {
                d.spotted_player = false;
                d.ai_state = if d.personality == PERS_WATCHER { AI_WATCH } else { AI_PATROL };
            }

            let mut desired_vel = Vec2::new(0.0, 0.0);

            match d.ai_state {
                AI_PATROL => {
                    let target = if d.patrol_to_b { d.patrol_b } else { d.patrol_a };
                    let to_wp = target.sub(d.pos);
                    if to_wp.norm() < 12.0 {
                        d.patrol_to_b = !d.patrol_to_b;
                    } else {
                        let move_dir = to_wp.normalize();
                        d.dir = move_dir;
                        desired_vel = move_dir.scale(d.speed * 0.60 * slow_mult);
                    }
                }
                AI_WATCH => {
                    // Watcher stands motionless scanning its FOV cone
                    desired_vel = Vec2::new(0.0, 0.0);
                }
                AI_DASH => {
                    // Invulnerable Dash (Swift long-range dash or reactive evade!)
                    d.dash_timer = (d.dash_timer - dt).max(0.0);
                    let dash_spd = if d.kind == DEMON_SWIFT { 245.0 } else { 195.0 };
                    desired_vel = d.dash_dir.scale(dash_spd * slow_mult);
                    d.vel = desired_vel;
                    if self.rng.next_f32() < 0.65 {
                        new_afterimages.push(AfterImage {
                            pos: d.pos,
                            facing: d.facing,
                            alpha: 0.55,
                            is_fire: false,
                        });
                    }
                    if d.dash_timer <= 0.0 {
                        d.ai_state = AI_CHASE;
                    }
                }
                AI_CHASE => {
                    let chase_dir = to_player.normalize();
                    if chase_dir.norm() > 1e-4 {
                        d.dir = chase_dir;
                    }
                    desired_vel = chase_dir.scale(d.speed * slow_mult).add(sep);

                    if d.kind == DEMON_TEONI {
                        // Teoni Boss cycles cleanly across ALL 4 lore-accurate unique moves!
                        d.state_timer -= dt;
                        let ready_for_move = d.state_timer <= 0.0;
                        if ready_for_move {
                            let choice = d.teoni_next_atk_idx % 4;
                            d.teoni_next_atk_idx = d.teoni_next_atk_idx.wrapping_add(1);
                            match choice {
                                0 if dist_to_player <= 78.0 => {
                                    // 1. Multi-Arm Flurry Barrage (4-hit alternating combo)
                                    d.teoni_attack = TEONI_ATK_FLURRY;
                                    d.teoni_flurry_left = 4;
                                    d.ai_state = AI_WINDUP;
                                    d.state_timer = 0.44;
                                    d.windup_total = 0.44;
                                    d.lunge_dir = chase_dir;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 0.9;
                                }
                                1 => {
                                    // 2. Subterranean Extending Arm Grab (long-range dark tremor circles!)
                                    d.teoni_attack = TEONI_ATK_BURROW_GRAB;
                                    d.ai_state = AI_WINDUP;
                                    d.state_timer = 0.52;
                                    d.windup_total = 0.52;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.2;
                                }
                                2 if dist_to_player <= 90.0 => {
                                    // 3. Dual-Palm Crushing Slam (high-ATK AoE shockwave!)
                                    d.teoni_attack = TEONI_ATK_CRUSH_SLAM;
                                    d.ai_state = AI_WINDUP;
                                    d.state_timer = 0.66;
                                    d.windup_total = 0.66;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.8;
                                }
                                _ if dist_to_player <= 98.0 => {
                                    // 4. Sweeping Tentacle-Arm Whip (wide 180-deg sweeping arc!)
                                    d.teoni_attack = TEONI_ATK_WHIP;
                                    d.ai_state = AI_WINDUP;
                                    d.state_timer = 0.54;
                                    d.windup_total = 0.54;
                                    d.lunge_dir = chase_dir;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.3;
                                }
                                _ => {
                                    // Too far for melee -> launch Subterranean Extending Arm Grab!
                                    d.teoni_attack = TEONI_ATK_BURROW_GRAB;
                                    d.ai_state = AI_WINDUP;
                                    d.state_timer = 0.52;
                                    d.windup_total = 0.52;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.2;
                                }
                            }
                        }
                    } else if d.kind == DEMON_SWIFT && d.dash_cd <= 0.0 && dist_to_player > 72.0 && dist_to_player < 165.0 {
                        // Swift Demon signature long-range invulnerable flanking dash!
                        let side = Vec2::new(-chase_dir.y, chase_dir.x);
                        let flank = chase_dir
                            .scale(0.82)
                            .add(side.scale(if self.rng.next_f32() < 0.5 { 0.55 } else { -0.55 }))
                            .normalize();
                        d.ai_state = AI_DASH;
                        d.dash_dir = flank;
                        d.dash_timer = 0.34;
                        d.iframe_timer = 0.36;
                        d.dash_cd = 3.2;
                        new_sfx.push("dodge".to_string());
                    } else {
                        let lunge_trigger = match d.kind {
                            DEMON_SWIFT => 66.0,
                            DEMON_BRUTE => 52.0,
                            _ => 52.0,
                        };
                        if dist_to_player <= lunge_trigger {
                            d.ai_state = AI_WINDUP;
                            let wu = match d.kind {
                                DEMON_SWIFT => 0.36,
                                DEMON_BRUTE => 0.62,
                                _ => 0.44,
                            };
                            d.state_timer = wu;
                            d.windup_total = wu;
                            d.lunge_dir = chase_dir;
                            d.attack_hit_applied = false;
                            d.attack_posture_mult = if d.kind == DEMON_BRUTE { 1.5 } else { 1.0 };
                        }
                    }
                }
                AI_WINDUP => {
                    d.state_timer -= dt;
                    desired_vel = Vec2::new(0.0, 0.0);
                    if d.state_timer <= 0.0 {
                        if d.kind == DEMON_TEONI {
                            match d.teoni_attack {
                                TEONI_ATK_BURROW_GRAB => {
                                    // Spawn 3 telegraphed Subterranean Arm Grab circles around Tanjiro!
                                    for k in 0..3 {
                                        let off = if k == 0 {
                                            Vec2::new(0.0, 0.0)
                                        } else {
                                            let a = self.rng.range(0.0, PI * 2.0);
                                            Vec2::new(a.cos() * 34.0, a.sin() * 34.0)
                                        };
                                        let hx = (player_pos.x + off.x).clamp(48.0, WORLD_W - 48.0);
                                        let hy = (player_pos.y + off.y).clamp(48.0, WORLD_H - 48.0);
                                        new_hazards.push(HazardZone {
                                            x: hx,
                                            y: hy,
                                            radius: 25.0,
                                            timer: 0.72 + k as f32 * 0.16,
                                            max_timer: 0.72 + k as f32 * 0.16,
                                            erupted_timer: 0.0,
                                            damage: d.damage * 1.1,
                                            posture_mult: 1.35,
                                            kind: 0,
                                            source_demon_id: d.id,
                                            resolved: false,
                                        });
                                    }
                                    new_sfx.push("teoni_roar".to_string());
                                    d.ai_state = AI_RECOVER;
                                    d.state_timer = 1.15;
                                }
                                TEONI_ATK_CRUSH_SLAM => {
                                    // Immediate Dual-Palm Crushing Slam AoE shockwave!
                                    new_hazards.push(HazardZone {
                                        x: d.pos.x,
                                        y: d.pos.y,
                                        radius: 72.0,
                                        timer: 0.02,
                                        max_timer: 0.02,
                                        erupted_timer: 0.0,
                                        damage: d.damage * 1.35,
                                        posture_mult: 1.85,
                                        kind: 1,
                                        source_demon_id: d.id,
                                        resolved: false,
                                    });
                                    d.ai_state = AI_RECOVER;
                                    d.state_timer = 1.35;
                                }
                                TEONI_ATK_WHIP => {
                                    // Wide 180-degree Sweeping Tentacle-Arm Whip evaluated via trainer_can_see!
                                    let whip_dir = d.lunge_dir.normalize();
                                    new_slashes.push(SlashVfx {
                                        pos: d.pos,
                                        dir: whip_dir,
                                        radius: 88.0,
                                        fov_deg: 180.0,
                                        combo_step: 3,
                                        element: 4,
                                        timer: 0.24,
                                        duration: 0.24,
                                    });
                                    new_sfx.push("heavy_slash".to_string());
                                    if trainer_can_see(d.pos, whip_dir, player_pos, 88.0, 180.0) {
                                        let kb = player_pos.sub(d.pos).normalize();
                                        pending_hits.push((i, d.atk, d.damage * 1.15, 1.35, kb));
                                    }
                                    d.ai_state = AI_RECOVER;
                                    d.state_timer = 1.15;
                                }
                                _ => {
                                    // TEONI_ATK_FLURRY: 4-hit rapid alternating lunge strikes!
                                    d.ai_state = AI_LUNGE;
                                    d.state_timer = 0.16;
                                    d.vel = d.lunge_dir.scale(175.0 * slow_mult);
                                    d.attack_hit_applied = false;
                                    new_slashes.push(SlashVfx {
                                        pos: d.pos,
                                        dir: d.lunge_dir,
                                        radius: 56.0,
                                        fov_deg: 105.0,
                                        combo_step: (d.teoni_flurry_left % 2) + 1,
                                        element: 4,
                                        timer: 0.16,
                                        duration: 0.16,
                                    });
                                    new_sfx.push("slash2".to_string());
                                }
                            }
                        } else {
                            // Standard / Swift / Brute melee lunge
                            d.ai_state = AI_LUNGE;
                            d.state_timer = match d.kind {
                                DEMON_SWIFT => 0.24,
                                DEMON_BRUTE => 0.20,
                                _ => 0.22,
                            };
                            let lunge_spd = match d.kind {
                                DEMON_SWIFT => 215.0,
                                DEMON_BRUTE => 150.0,
                                _ => 170.0,
                            };
                            d.vel = d.lunge_dir.scale(lunge_spd * slow_mult);
                            d.attack_hit_applied = false;
                            if d.kind == DEMON_BRUTE {
                                new_rings.push(RingVfx {
                                    pos: d.pos.add(d.lunge_dir.scale(14.0)),
                                    radius: 4.0,
                                    max_radius: 32.0,
                                    color: [220, 75, 92, 220],
                                    life: 0.22,
                                    max_life: 0.22,
                                });
                            }
                        }
                    }
                }
                AI_LUNGE => {
                    d.state_timer -= dt;
                    desired_vel = d.vel;
                    let hit_reach = if d.kind == DEMON_TEONI {
                        d.radius + 32.0
                    } else {
                        d.radius + 11.0
                    };
                    if !d.attack_hit_applied && d.pos.sub(player_pos).norm() <= hit_reach {
                        d.attack_hit_applied = true;
                        let kb = player_pos.sub(d.pos).normalize();
                        pending_hits.push((i, d.atk, d.damage, d.attack_posture_mult, kb));
                    }
                    if d.state_timer <= 0.0 {
                        if d.kind == DEMON_TEONI && d.teoni_attack == TEONI_ATK_FLURRY && d.teoni_flurry_left > 1 {
                            d.teoni_flurry_left -= 1;
                            d.ai_state = AI_WINDUP;
                            d.state_timer = 0.28; // Rhythmic multi-parry beat!
                            d.windup_total = 0.28;
                            d.lunge_dir = player_pos.sub(d.pos).normalize();
                            d.attack_hit_applied = false;
                        } else {
                            d.ai_state = AI_RECOVER;
                            d.teoni_attack = TEONI_ATK_NONE;
                            d.state_timer = match d.kind {
                                DEMON_TEONI => 1.05,
                                DEMON_BRUTE => 1.45,
                                DEMON_SWIFT => 0.95,
                                _ => 1.15,
                            };
                        }
                    }
                }
                _ => {
                    // AI_RECOVER
                    d.state_timer -= dt;
                    desired_vel = sep.scale(0.35);
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_CHASE;
                        if d.kind == DEMON_TEONI {
                            d.state_timer = 0.85; // Cooldown before next boss pattern
                        }
                    }
                }
            }

            let blend = if d.ai_state == AI_LUNGE || d.ai_state == AI_DASH {
                0.0
            } else {
                (8.0 * dt).min(1.0)
            };
            d.vel = d.vel.add(desired_vel.sub(d.vel).scale(blend));

            let mut next = d.pos.add(d.vel.scale(dt));
            if hits_wall_tiles(&self.tiles, next.x, d.pos.y) {
                d.vel = d.vel.slide_along_wall(Vec2::new(1.0, 0.0));
                next.x = d.pos.x;
                if d.ai_state == AI_PATROL {
                    d.patrol_to_b = !d.patrol_to_b;
                }
            }
            if hits_wall_tiles(&self.tiles, next.x, next.y) {
                d.vel = d.vel.slide_along_wall(Vec2::new(0.0, 1.0));
                next.y = d.pos.y;
                if d.ai_state == AI_PATROL {
                    d.patrol_to_b = !d.patrol_to_b;
                }
            }
            d.pos = next;
            d.facing = Self::vec_to_facing(d.dir, d.facing);
        }

        self.hazards.extend(new_hazards);
        self.slashes.extend(new_slashes);
        self.afterimages.extend(new_afterimages);
        self.rings.extend(new_rings);
        self.pending_sfx.extend(new_sfx);

        self.spotted = any_seeing;
        if newly_spotted > 0 {
            self.spotted_count += newly_spotted;
            self.pending_sfx.push("alert".to_string());
        }

        for (pos, dmg) in burn_texts {
            self.push_text(pos.add(Vec2::new(0.0, -14.0)), &format!("{dmg}"), "#ff9e3b", false);
        }

        // Resolve all incoming enemy hits through Perfect Parry / Block / Direct Hit pipeline!
        for (idx, atk, dmg, posture_mult, kb) in pending_hits {
            self.resolve_enemy_hit_on_player(Some(idx), atk, dmg, posture_mult, kb);
        }

        self.cleanup_dead_demons();
    }

    fn cleanup_dead_demons(&mut self) {
        let mut dead_list = Vec::new();
        self.demons.retain(|d| {
            if d.hp <= 0.0 {
                dead_list.push((d.id, d.pos, d.kind, d.last_hit_dir));
                false
            } else {
                true
            }
        });

        for (id, pos, kind, hit_dir) in dead_list {
            if self.lock_on_id == Some(id) {
                self.lock_on_id = None;
            }
            if self.stealth_thread.active && self.stealth_thread.demon_id == id {
                self.stealth_thread.active = false;
            }
            self.demons_slain += 1;
            self.run_kills += 1;

            if kind == DEMON_TEONI {
                self.teoni_defeated = true;
                self.hazards.clear();
                self.pending_sfx.push("dawn_victory".to_string());
                self.push_text(
                    pos.add(Vec2::new(0.0, -30.0)),
                    "TEONI VANQUISHED! DAWN BREAKS!",
                    "#e8c374",
                    true,
                );
            }

            self.add_ult(match kind {
                DEMON_TEONI => 50.0,
                DEMON_BRUTE => 12.0,
                DEMON_SWIFT => 6.0,
                _ => 5.0,
            });
            let exp_val = match kind {
                DEMON_TEONI => 220,
                DEMON_BRUTE => 55,
                DEMON_SWIFT => 24,
                _ => 18,
            };
            self.orbs.push(ExpOrb {
                pos,
                vel: Vec2::new(self.rng.range(-25.0, 25.0), self.rng.range(-25.0, 25.0)),
                value: exp_val,
                age: 0.0,
            });

            // Directional blood splatter cluster (persists 10 full minutes in WebGL2 1024-slot ring buffer!)
            let dir = if hit_dir.norm() > 1e-4 {
                hit_dir.normalize()
            } else {
                self.aim_dir.normalize()
            };
            let splatter_count = match kind {
                DEMON_TEONI => 14,
                DEMON_BRUTE => 8,
                _ => 5,
            };
            for i in 0..splatter_count {
                let spread = self.rng.range(-0.55, 0.55);
                let ang = dir.y.atan2(dir.x) + spread;
                let s_dir = Vec2::new(ang.cos(), ang.sin());
                let dist = if i == 0 {
                    self.rng.range(0.0, 4.0)
                } else {
                    self.rng.range(4.0, 26.0)
                };
                let bpos = pos.add(s_dir.scale(dist));
                let scale = if i == 0 {
                    self.rng.range(14.0, 22.0)
                } else {
                    self.rng.range(6.0, 14.0)
                };
                let variant = (self.rng.next_u64() % 4) as f32;
                self.pending_blood
                    .push([bpos.x, bpos.y, s_dir.x, s_dir.y, scale, variant]);
            }

            for _ in 0..12 {
                let a = self.rng.range(0.0, PI * 2.0);
                let spd = self.rng.range(18.0, 85.0);
                self.particles.push(Particle {
                    pos,
                    vel: Vec2::new(a.cos() * spd, a.sin() * spd - 20.0),
                    size: 2.2,
                    color: [185, 36, 52, 240],
                    emissive: false,
                    life: 0.45,
                    max_life: 0.45,
                });
            }
        }
    }

    fn update_orbs(&mut self, dt: f32) {
        let magnet_radius = 58.0 + self.stats.olfactory as f32 * 8.0;
        let player_pos = self.player_pos;
        let mut collected = 0u32;

        self.orbs.retain_mut(|o| {
            o.age += dt;
            let to_player = player_pos.sub(o.pos);
            let dist = to_player.norm();
            if dist <= 12.0 {
                collected += o.value;
                return false;
            }
            if dist <= magnet_radius {
                let pull = to_player.normalize().scale(225.0);
                o.vel = o.vel.add(pull.sub(o.vel).scale((10.0 * dt).min(1.0)));
            } else {
                o.vel = o.vel.scale(0.90);
            }
            o.pos = o.pos.add(o.vel.scale(dt));
            true
        });

        if collected > 0 {
            self.player_exp += collected;
            self.pending_sfx.push("exp_pickup".to_string());
            while self.player_exp >= self.exp_to_next_level() {
                let req = self.exp_to_next_level();
                self.player_exp -= req;
                self.player_level += 1;
                self.stat_points += 3;
                self.skill_points += 1;
                self.hp = (self.hp + self.max_hp() * 0.25).min(self.max_hp());
                self.sp = (self.sp + self.max_sp() * 0.40).min(self.max_sp());
                self.level_up_banner = 2.6;
                self.pending_sfx.push("level_up".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 6.0,
                    max_radius: 68.0,
                    color: [232, 195, 116, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(
                    self.player_pos.add(Vec2::new(0.0, -28.0)),
                    &format!("LEVEL UP! LV.{}", self.player_level),
                    "#e8c374",
                    true,
                );
            }
        }
    }

    fn update_vfx(&mut self, dt: f32) {
        for l in &self.lanterns {
            if l.kind == 0
                && (l.x - self.player_pos.x).abs() < 300.0
                && (l.y - self.player_pos.y).abs() < 200.0
                && self.rng.next_f32() < 0.14
            {
                self.particles.push(Particle {
                    pos: Vec2::new(l.x + self.rng.range(-3.0, 3.0), l.y - 4.0),
                    vel: Vec2::new(self.rng.range(-8.0, 8.0), self.rng.range(-28.0, -12.0)),
                    size: 1.5,
                    color: [255, 170, 55, 220],
                    emissive: true,
                    life: 0.45,
                    max_life: 0.45,
                });
            }
        }

        self.slashes.retain_mut(|s| {
            s.timer -= dt;
            s.timer > 0.0
        });

        self.particles.retain_mut(|p| {
            p.life -= dt;
            p.pos = p.pos.add(p.vel.scale(dt));
            p.vel = p.vel.scale(0.95);
            p.life > 0.0
        });
        if self.particles.len() > 260 {
            let excess = self.particles.len() - 260;
            self.particles.drain(0..excess);
        }

        self.texts.retain_mut(|t| {
            t.life -= dt;
            t.pos.y -= 24.0 * dt;
            t.life > 0.0
        });

        self.afterimages.retain_mut(|a| {
            a.alpha -= dt * 3.0;
            a.alpha > 0.0
        });

        self.rings.retain_mut(|r| {
            r.life -= dt;
            let frac = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
            r.radius = r.radius + (r.max_radius - r.radius) * frac.min(1.0);
            r.life > 0.0
        });
    }

    fn push_text(&mut self, pos: Vec2, text: &str, color: &str, large: bool) {
        self.texts.push(FloatingText {
            pos,
            text: text.to_string(),
            color: color.to_string(),
            life: if large { 0.95 } else { 0.65 },
            max_life: if large { 0.95 } else { 0.65 },
            large,
        });
    }

    fn snap_camera(&mut self) {
        self.cam_pos = Vec2::new(
            (self.player_pos.x - VIEW_W * 0.5).clamp(0.0, WORLD_W - VIEW_W),
            (self.player_pos.y - VIEW_H * 0.5).clamp(0.0, WORLD_H - VIEW_H),
        );
    }

    fn update_camera(&mut self, dt: f32) {
        let focus = if self.cinematic_timer > 0.0 || self.struggle.active {
            self.cam_focus
        } else {
            self.player_pos.add(self.aim_dir.scale(18.0))
        };
        let target = Vec2::new(
            (focus.x - VIEW_W * 0.5).clamp(0.0, WORLD_W - VIEW_W),
            (focus.y - VIEW_H * 0.5).clamp(0.0, WORLD_H - VIEW_H),
        );
        let smooth = (9.5 * dt).min(1.0);
        self.cam_pos = self.cam_pos.add(target.sub(self.cam_pos).scale(smooth));
    }
}
