mod linalg;

use linalg::{trainer_can_see, Vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use wasm_bindgen::prelude::*;

pub const TILE_SIZE: f32 = 16.0;
pub const ENTITY_SPRITE_SIZE: f32 = 32.0;
pub const MAP_W: usize = 60;
pub const MAP_H: usize = 40;
pub const WORLD_W: f32 = MAP_W as f32 * TILE_SIZE; // 960.0
pub const WORLD_H: f32 = MAP_H as f32 * TILE_SIZE; // 640.0
pub const VIEW_W: f32 = 480.0;
pub const VIEW_H: f32 = 270.0;

// Input bitmask
const BTN_UP: u8 = 1 << 0;
const BTN_DOWN: u8 = 1 << 1;
const BTN_LEFT: u8 = 1 << 2;
const BTN_RIGHT: u8 = 1 << 3;

// Tile IDs (strictly matching Linear Algebra Chapter 3 rubric)
const TILE_GRASS: u8 = 0;
const TILE_WALL: u8 = 1;
const TILE_ICE: u8 = 2; // Frozen Mist (inertia + interpolation)
const TILE_WIND: u8 = 3; // Blood Demon Gust (constant external force vector w)
const TILE_SHRINE: u8 = 4; // Moonlit Shrine stone courtyard

// Facing directions (for 32x32 4-direction sprite animation)
const DIR_DOWN: u8 = 0;
const DIR_UP: u8 = 1;
const DIR_LEFT: u8 = 2;
const DIR_RIGHT: u8 = 3;

// Demon kinds
const DEMON_STALKER: u8 = 0;
const DEMON_FERAL: u8 = 1;
const DEMON_BRUTE: u8 = 2;

// Demon AI states
const AI_PATROL: u8 = 0;
const AI_CHASE: u8 = 1;
const AI_WINDUP: u8 = 2;
const AI_LUNGE: u8 = 3;
const AI_RECOVER: u8 = 4;

// Stage duration (Level 1: 3-minute Survive Until Dawn)
const LEVEL1_DURATION: f32 = 180.0;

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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            olfactory: 0,
            swordsmanship: 0,
            concentration: 0,
            agility: 0,
            willpower: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillLoadout {
    #[serde(default = "default_unlocked_skills")]
    pub unlocked: Vec<u8>,
    #[serde(default = "default_equip_q")]
    pub equip_q: Option<u8>,
    #[serde(default)]
    pub equip_e: Option<u8>,
    #[serde(default)]
    pub equip_r: Option<u8>,
}

fn default_unlocked_skills() -> Vec<u8> {
    vec![1]
}

fn default_equip_q() -> Option<u8> {
    Some(1)
}

impl Default for SkillLoadout {
    fn default() -> Self {
        Self {
            unlocked: vec![1],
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
}

#[derive(Clone, Debug, Serialize)]
struct Demon {
    id: u32,
    kind: u8,
    pos: Vec2,
    vel: Vec2,
    dir: Vec2,
    facing: u8,
    hp: f32,
    max_hp: f32,
    speed: f32,
    radius: f32,
    damage: f32,
    sight_range: f32,
    sight_fov: f32,
    ai_state: u8,
    state_timer: f32,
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
    anim_time: f32,
    wheel_hit_cooldown: f32,
}

#[derive(Clone, Debug, Serialize)]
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
    element: u8, // 0 = steel/water, 1 = water skill, 2 = solar fire, 3 = crit opening thread
    timer: f32,
    duration: f32,
}

#[derive(Clone, Debug, Serialize)]
struct Projectile {
    pos: Vec2,
    vel: Vec2,
    radius: f32,
    damage: f32,
    element: u8, // 1 = water crescent, 2 = fire crescent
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

#[derive(Clone, Debug, Serialize)]
struct WallObstacle {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Debug, Serialize)]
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
    wind_vec: [f32; 2],
    nearest_demon_dist: f32,
    nearest_demon_dot: f32,
    nearest_demon_cos_threshold: f32,
    nearest_demon_in_los: bool,
    wall_contact_active: bool,
    last_wall_normal: [f32; 2],
    last_wall_proj: [f32; 2],
    last_wall_slide: [f32; 2],
    active_opening_threads: usize,
    spotted_count: u64,
    distance_walked: f64,
}

#[derive(Clone, Debug, Serialize)]
struct RenderDemon {
    id: u32,
    kind: u8,
    x: f32,
    y: f32,
    dir_x: f32,
    dir_y: f32,
    facing: u8,
    hp: f32,
    max_hp: f32,
    sight_range: f32,
    sight_fov: f32,
    ai_state: u8,
    seeing_player: bool,
    alert_timer: f32,
    opening_thread_timer: f32,
    hurt_flash: f32,
    burning: bool,
    slowed: bool,
    anim_time: f32,
}

#[derive(Clone, Debug, Serialize)]
struct RenderState {
    // Camera & status
    cam_x: f32,
    cam_y: f32,
    shake_x: f32,
    shake_y: f32,
    hit_flash: f32,
    damage_vignette: f32,
    dawn_progress: f32, // 0.0 (midnight) -> 1.0 (golden sunrise)
    time_remaining: f32,
    wave: u8,
    stage_status: u8, // 0 = playing, 1 = victory, 2 = game_over
    paused: bool,
    level_up_banner: f32,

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
    ult: f32,
    dash_timer: f32,
    iframe_timer: f32,
    hurt_flash: f32,
    combo_step: u8,
    rhythm_ready: bool,
    water_wheel_active: bool,
    flowing_dance_timer: f32,
    whirlpool_timer: f32,
    constant_flux_timer: f32,
    constant_flux_angle: f32,
    hinokami_timer: f32,
    is_spotted: bool,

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

    // Entities & VFX
    demons: Vec<RenderDemon>,
    orbs: Vec<[f32; 3]>, // [x, y, age]
    slashes: Vec<SlashVfx>,
    projectiles: Vec<[f32; 5]>, // [x, y, vx, vy, element]
    particles: Vec<Particle>,
    texts: Vec<FloatingText>,
    afterimages: Vec<AfterImage>,
    rings: Vec<RingVfx>,
    scents: Vec<ScentIndicator>,
    lights: Vec<LightEmit>,
    sfx: Vec<String>,
    telemetry: TelemetrySnapshot,
}

#[derive(Clone, Debug, Serialize)]
struct MapInitData {
    width: usize,
    height: usize,
    tile_size: f32,
    tiles: Vec<u8>,
    wind_zones: Vec<[f32; 6]>, // [x, y, w, h, wx, wy]
    torches: Vec<[f32; 2]>,
    obstacles: Vec<WallObstacle>,
}

fn generate_moonlit_forest() -> (Vec<u8>, Vec<[f32; 6]>, Vec<[f32; 2]>) {
    let mut tiles = vec![TILE_GRASS; MAP_W * MAP_H];
    let set = |grid: &mut [u8], x: usize, y: usize, val: u8| {
        if x < MAP_W && y < MAP_H {
            grid[y * MAP_W + x] = val;
        }
    };

    // Dense pine border (2 tiles thick at outer rim, natural uneven inner edge)
    for x in 0..MAP_W {
        set(&mut tiles, x, 0, TILE_WALL);
        set(&mut tiles, x, MAP_H - 1, TILE_WALL);
    }
    for y in 0..MAP_H {
        set(&mut tiles, 0, y, TILE_WALL);
        set(&mut tiles, MAP_W - 1, y, TILE_WALL);
    }

    // Central Moonlit Shrine Stone Courtyard (tiles x: 25..35, y: 16..24)
    for y in 16..=24 {
        for x in 25..=35 {
            set(&mut tiles, x, y, TILE_SHRINE);
        }
    }
    // Cardinal stone paths radiating from the Shrine
    for x in 10..50 {
        set(&mut tiles, x, 20, TILE_SHRINE);
        set(&mut tiles, x, 19, TILE_SHRINE);
    }
    for y in 6..34 {
        set(&mut tiles, 29, y, TILE_SHRINE);
        set(&mut tiles, 30, y, TILE_SHRINE);
    }

    // Frozen Mist / Ice Ground patches (Tile 2 - Momentum & Velocity Interpolation)
    // Patch A: Northwest Frozen Clearing (x: 6..18, y: 6..14)
    for y in 6..=14 {
        for x in 6..=18 {
            let dx = x as i32 - 12;
            let dy = y as i32 - 10;
            if dx * dx + dy * dy * 2 <= 44 {
                set(&mut tiles, x, y, TILE_ICE);
            }
        }
    }
    // Patch B: Southeast Frozen Pond (x: 41..53, y: 25..33)
    for y in 25..=33 {
        for x in 41..=53 {
            let dx = x as i32 - 47;
            let dy = y as i32 - 29;
            if dx * dx + dy * dy * 2 <= 44 {
                set(&mut tiles, x, y, TILE_ICE);
            }
        }
    }
    // Patch C: Small Frost Ring just north-west of shrine (easy immediate test!)
    for y in 14..=17 {
        for x in 20..=24 {
            set(&mut tiles, x, y, TILE_ICE);
        }
    }

    // Blood Demon Gust / Wind Zones (Tile 3 - External Vector Force w = (wx, wy))
    // Zone 1: Northeast Wind Gorge (x: 37..52, y: 7..14) -> blows West-Southwest (-58, 18)
    for y in 7..=14 {
        for x in 37..=52 {
            set(&mut tiles, x, y, TILE_WIND);
        }
    }
    // Zone 2: Southwest Wind Ravine (x: 8..22, y: 26..33) -> blows East-Northeast (58, -18)
    for y in 26..=33 {
        for x in 8..=22 {
            set(&mut tiles, x, y, TILE_WIND);
        }
    }
    // Zone 3: East Shrine Wind Corridor (x: 36..41, y: 16..18) -> blows North (0, -52)
    for y in 16..=18 {
        for x in 36..=41 {
            set(&mut tiles, x, y, TILE_WIND);
        }
    }

    let wind_zones = vec![
        [37.0 * TILE_SIZE, 7.0 * TILE_SIZE, 16.0 * TILE_SIZE, 8.0 * TILE_SIZE, -58.0, 18.0],
        [8.0 * TILE_SIZE, 26.0 * TILE_SIZE, 15.0 * TILE_SIZE, 8.0 * TILE_SIZE, 58.0, -18.0],
        [36.0 * TILE_SIZE, 16.0 * TILE_SIZE, 6.0 * TILE_SIZE, 3.0 * TILE_SIZE, 0.0, -52.0],
    ];

    // Tactical Shrine Pillars & Pine/Boulder Obstacles (Tile 1 - casts 2D shadows & Wall Sliding!)
    let obstacles_coords: &[(usize, usize, usize, usize)] = &[
        // 4 Shrine corner stone pillars framing the courtyard
        (25, 16, 1, 1),
        (35, 16, 1, 1),
        (25, 24, 1, 1),
        (35, 24, 1, 1),
        // Torii Gate pillars at North and South entrances
        (28, 13, 1, 1),
        (31, 13, 1, 1),
        (28, 27, 1, 1),
        (31, 27, 1, 1),
        // Pine tree & mossy boulder clusters for kiting loops & raycasted shadow depth
        (11, 10, 2, 1), // Ice island boulder (classic sliding obstacle!)
        (46, 29, 2, 1), // SE ice pond boulder
        (18, 17, 1, 2),
        (42, 22, 1, 2),
        (22, 9, 2, 2),
        (36, 29, 2, 2),
        (14, 21, 2, 1),
        (46, 18, 2, 1),
        (5, 19, 2, 2),
        (53, 19, 2, 2),
        (29, 4, 2, 1),
        (29, 35, 2, 1),
        (19, 34, 2, 1),
        (40, 4, 2, 1),
        (44, 11, 1, 1),
        (15, 29, 1, 1),
    ];

    for &(ox, oy, ow, oh) in obstacles_coords {
        for dy in 0..oh {
            for dx in 0..ow {
                set(&mut tiles, ox + dx, oy + dy, TILE_WALL);
            }
        }
    }

    // 4 Shrine Torches + 2 Outer Lanterns (warm amber light sources casting dynamic shadows)
    let torches = vec![
        [26.5 * TILE_SIZE, 17.5 * TILE_SIZE],
        [34.5 * TILE_SIZE, 17.5 * TILE_SIZE],
        [26.5 * TILE_SIZE, 23.5 * TILE_SIZE],
        [34.5 * TILE_SIZE, 23.5 * TILE_SIZE],
        [30.0 * TILE_SIZE, 12.5 * TILE_SIZE],
        [30.0 * TILE_SIZE, 28.5 * TILE_SIZE],
    ];

    (tiles, wind_zones, torches)
}

fn is_solid_tiles(tiles: &[u8], px: f32, py: f32) -> bool {
    if px < TILE_SIZE || py < TILE_SIZE || px >= WORLD_W - TILE_SIZE || py >= WORLD_H - TILE_SIZE {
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

fn skill_prereq(skill_id: u8) -> Option<u8> {
    match skill_id {
        1 => None,
        // Branch 1: Flow & Mobility
        2 => Some(1),
        3 => Some(2),
        7 => Some(3),
        // Branch 2: Tide & Burst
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

#[wasm_bindgen]
pub struct GameEngine {
    // World & Map
    tiles: Vec<u8>,
    wind_zones: Vec<[f32; 6]>,
    torches: Vec<[f32; 2]>,
    rng: Rng,
    map_id: String,

    // Legacy 240x160 compatibility buffer (preserved so original starter getters never fail)
    legacy_buffer: Vec<u8>,

    // Player physics & combat
    player_pos: Vec2,
    player_vel: Vec2,
    player_facing: u8,
    player_anim: f32,
    aim_dir: Vec2,
    mouse_world: Vec2,
    input_mask: u8,
    attack_held: bool,
    attack_just_pressed: bool,

    // Player resources
    hp: f32,
    sp: f32,
    ult: f32,
    dash_timer: f32,
    dash_dir: Vec2,
    cd_dash: f32,
    iframe_timer: f32,
    hurt_flash: f32,
    damage_vignette: f32,

    // Manual 3-Swing Combo
    combo_step: u8,
    attack_timer: f32,
    combo_reset_timer: f32,
    rhythm_window_timer: f32,

    // Skill states & cooldowns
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

    // Stage Loop
    time_remaining: f32,
    spawn_timer: f32,
    stage_status: u8, // 0 = playing, 1 = victory, 2 = game_over
    paused: bool,
    hit_stop_timer: f32,
    screen_shake: f32,
    hit_flash: f32,
    level_up_banner: f32,
    elapsed: f32,

    // Entities
    next_demon_id: u32,
    demons: Vec<Demon>,
    orbs: Vec<ExpOrb>,
    slashes: Vec<SlashVfx>,
    projectiles: Vec<Projectile>,
    particles: Vec<Particle>,
    texts: Vec<FloatingText>,
    afterimages: Vec<AfterImage>,
    rings: Vec<RingVfx>,
    sfx_queue: Vec<String>,

    // Camera
    cam_pos: Vec2,

    // Linear Algebra Telemetry tracking
    last_wall_normal: Vec2,
    last_wall_proj: Vec2,
    last_wall_slide: Vec2,
    wall_contact_timer: f32,
}

#[wasm_bindgen]
impl GameEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(pos_x: f32, pos_y: f32) -> Self {
        let (tiles, wind_zones, torches) = generate_moonlit_forest();
        let shrine_center = Vec2::new(30.0 * TILE_SIZE, 20.0 * TILE_SIZE);
        let mut engine = Self {
            tiles,
            wind_zones,
            torches,
            rng: Rng::new(0xD3A0_51A7_E216),
            map_id: "moonlit_forest".to_string(),
            legacy_buffer: vec![0; 240 * 160 * 4],
            player_pos: shrine_center,
            player_vel: Vec2::new(0.0, 0.0),
            player_facing: DIR_DOWN,
            player_anim: 0.0,
            aim_dir: Vec2::new(1.0, 0.0),
            mouse_world: Vec2::new(shrine_center.x + 48.0, shrine_center.y),
            input_mask: 0,
            attack_held: false,
            attack_just_pressed: false,
            hp: 100.0,
            sp: 100.0,
            ult: 0.0,
            dash_timer: 0.0,
            dash_dir: Vec2::new(1.0, 0.0),
            cd_dash: 0.0,
            iframe_timer: 0.0,
            hurt_flash: 0.0,
            damage_vignette: 0.0,
            combo_step: 0,
            attack_timer: 0.0,
            combo_reset_timer: 0.0,
            rhythm_window_timer: 0.0,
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
            time_remaining: LEVEL1_DURATION,
            spawn_timer: 1.5,
            stage_status: 0,
            paused: false,
            hit_stop_timer: 0.0,
            screen_shake: 0.0,
            hit_flash: 0.0,
            level_up_banner: 0.0,
            elapsed: 0.0,
            next_demon_id: 1,
            demons: Vec::new(),
            orbs: Vec::new(),
            slashes: Vec::new(),
            projectiles: Vec::new(),
            particles: Vec::new(),
            texts: Vec::new(),
            afterimages: Vec::new(),
            rings: Vec::new(),
            sfx_queue: Vec::new(),
            cam_pos: Vec2::new(shrine_center.x - VIEW_W * 0.5, shrine_center.y - VIEW_H * 0.5),
            last_wall_normal: Vec2::new(0.0, 0.0),
            last_wall_proj: Vec2::new(0.0, 0.0),
            last_wall_slide: Vec2::new(0.0, 0.0),
            wall_contact_timer: 0.0,
        };

        // Respect saved position if inside valid walkable bounds and not untouched 01_init.sql default
        if pos_x > 24.0 && pos_y > 24.0 && pos_x < WORLD_W - 24.0 && pos_y < WORLD_H - 24.0 {
            let is_starter_default = (pos_x - 32.0).abs() < 0.5 && (pos_y - 112.0).abs() < 0.5;
            if !is_starter_default && !engine.hits_wall(pos_x, pos_y) {
                engine.player_pos = Vec2::new(pos_x, pos_y);
            }
        }
        engine.snap_camera();
        engine
    }

    /// Memuat seluruh data progres SQLite ke dalam WASM engine.
    pub fn load_profile_json(&mut self, json: &str) {
        if let Ok(data) = serde_json::from_str::<PersistData>(json) {
            self.map_id = if data.map_id.is_empty() {
                "moonlit_forest".to_string()
            } else {
                data.map_id
            };
            self.spotted_count = data.spotted_count;
            self.distance_walked = data.distance_walked;
            self.demons_slain = data.demons_slain;
            self.player_level = data.player_level.max(1);
            self.player_exp = data.player_exp;
            self.stat_points = data.stat_points;
            self.skill_points = data.skill_points;
            self.highest_stage = data.highest_stage.max(1);

            if let Ok(parsed_stats) = serde_json::from_str::<PlayerStats>(&data.stats_json) {
                self.stats = parsed_stats;
            }
            if let Ok(parsed_skills) = serde_json::from_str::<SkillLoadout>(&data.skills_json) {
                let mut sk = parsed_skills;
                if !sk.unlocked.contains(&1) {
                    sk.unlocked.push(1);
                }
                if sk.equip_q.is_none() && sk.equip_e != Some(1) {
                    sk.equip_q = Some(1);
                }
                self.skills = sk;
            }

            let is_starter_default =
                (data.pos_x - 32.0).abs() < 0.5 && (data.pos_y - 112.0).abs() < 0.5 && data.distance_walked < 1.0;
            if !is_starter_default
                && data.pos_x > 24.0
                && data.pos_y > 24.0
                && data.pos_x < WORLD_W - 24.0
                && data.pos_y < WORLD_H - 24.0
                && !self.hits_wall(data.pos_x, data.pos_y)
            {
                self.player_pos = Vec2::new(data.pos_x, data.pos_y);
            } else {
                self.player_pos = Vec2::new(30.0 * TILE_SIZE, 20.0 * TILE_SIZE);
            }

            self.hp = self.max_hp();
            self.sp = self.max_sp();
            self.snap_camera();
        }
    }

    /// Mengekspor data progres saat ini untuk disimpan ke `/api/save` (SQLite).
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
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    /// Mengembalikan data peta statis (tilemap, zona angin, lentera, dan AABB dinding untuk WebGL2 shadows).
    pub fn get_map_init_json(&self) -> String {
        let mut obstacles = Vec::new();
        // Gabungkan blok dinding horisontal per baris agar jumlah AABB occluder efisien untuk shader WebGL2
        for ty in 0..MAP_H {
            let mut tx = 0;
            while tx < MAP_W {
                if self.tiles[ty * MAP_W + tx] == TILE_WALL {
                    let start = tx;
                    while tx < MAP_W && self.tiles[ty * MAP_W + tx] == TILE_WALL {
                        tx += 1;
                    }
                    // Lewati border luar paling tepi agar occluder list tetap super cepat untuk shadow casting di dalam arena
                    if ty > 0 && ty < MAP_H - 1 {
                        let s = if start == 0 { 1 } else { start };
                        let e = if tx == MAP_W { MAP_W - 1 } else { tx };
                        if e > s {
                            obstacles.push(WallObstacle {
                                x: s as f32 * TILE_SIZE,
                                y: ty as f32 * TILE_SIZE,
                                w: (e - s) as f32 * TILE_SIZE,
                                h: TILE_SIZE,
                            });
                        }
                    }
                } else {
                    tx += 1;
                }
            }
        }

        let data = MapInitData {
            width: MAP_W,
            height: MAP_H,
            tile_size: TILE_SIZE,
            tiles: self.tiles.clone(),
            wind_zones: self.wind_zones.clone(),
            torches: self.torches.clone(),
            obstacles,
        };
        serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string())
    }

    /// Memulai atau mereset Stage Level 1: Moonlit Forest (Survive Until Dawn).
    pub fn start_stage(&mut self, stage_id: u32, keep_saved_pos: bool) {
        self.map_id = match stage_id {
            1 => "moonlit_forest".to_string(),
            _ => "moonlit_forest".to_string(),
        };
        if !keep_saved_pos || self.hits_wall(self.player_pos.x, self.player_pos.y) {
            self.player_pos = Vec2::new(30.0 * TILE_SIZE, 20.0 * TILE_SIZE);
        }
        self.player_vel = Vec2::new(0.0, 0.0);
        self.hp = self.max_hp();
        self.sp = self.max_sp();
        self.ult = 25.0; // Mulai dengan 25% semangat bertarung agar Ultimate terasa responsif
        self.dash_timer = 0.0;
        self.cd_dash = 0.0;
        self.iframe_timer = 0.5;
        self.hurt_flash = 0.0;
        self.damage_vignette = 0.0;
        self.combo_step = 0;
        self.attack_timer = 0.0;
        self.combo_reset_timer = 0.0;
        self.rhythm_window_timer = 0.0;
        self.cd_q = 0.0;
        self.cd_e = 0.0;
        self.water_wheel_timer = 0.0;
        self.flowing_dance_timer = 0.0;
        self.pending_tides.clear();
        self.whirlpool_timer = 0.0;
        self.constant_flux_timer = 0.0;
        self.hinokami_timer = 0.0;
        self.time_remaining = LEVEL1_DURATION;
        self.spawn_timer = 1.4;
        self.stage_status = 0;
        self.paused = false;
        self.hit_stop_timer = 0.0;
        self.screen_shake = 0.0;
        self.hit_flash = 0.0;
        self.level_up_banner = 0.0;
        self.run_kills = 0;
        self.spotted = false;
        self.demons.clear();
        self.orbs.clear();
        self.slashes.clear();
        self.projectiles.clear();
        self.particles.clear();
        self.texts.clear();
        self.afterimages.clear();
        self.rings.clear();
        self.sfx_queue.clear();
        self.snap_camera();

        // Spawn 4 patrolling Stalker Demons di sekitar hutan sekitar kuil
        let initial_spawns = [
            (Vec2::new(22.0 * TILE_SIZE, 16.0 * TILE_SIZE), Vec2::new(14.0 * TILE_SIZE, 16.0 * TILE_SIZE)),
            (Vec2::new(38.0 * TILE_SIZE, 18.0 * TILE_SIZE), Vec2::new(45.0 * TILE_SIZE, 14.0 * TILE_SIZE)),
            (Vec2::new(30.0 * TILE_SIZE, 10.0 * TILE_SIZE), Vec2::new(24.0 * TILE_SIZE, 10.0 * TILE_SIZE)),
            (Vec2::new(30.0 * TILE_SIZE, 30.0 * TILE_SIZE), Vec2::new(38.0 * TILE_SIZE, 30.0 * TILE_SIZE)),
        ];
        for (p1, p2) in initial_spawns {
            if !self.hits_wall(p1.x, p1.y) {
                self.spawn_demon_at(DEMON_STALKER, p1, p2);
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.input_mask = 0;
            self.attack_held = false;
            self.attack_just_pressed = false;
        }
    }

    pub fn set_input(&mut self, mask: u8) {
        self.input_mask = mask;
    }

    pub fn set_mouse_world(&mut self, wx: f32, wy: f32) {
        self.mouse_world = Vec2::new(wx, wy);
        let d = self.mouse_world.sub(self.player_pos);
        if d.norm() > 1e-4 {
            self.aim_dir = d.normalize();
        }
    }

    pub fn set_attack_state(&mut self, held: bool, just_pressed: bool) {
        self.attack_held = held;
        if just_pressed {
            self.attack_just_pressed = true;
        }
    }

    pub fn trigger_dash(&mut self) {
        if self.paused || self.stage_status != 0 {
            return;
        }
        let sp_cost = 16.0;
        if self.cd_dash > 0.0 || self.sp < sp_cost || self.dash_timer > 0.0 || self.water_wheel_timer > 0.0 {
            return;
        }
        self.sp -= sp_cost;
        let input = self.read_input_vec();
        self.dash_dir = if input.norm() > 0.0 {
            input.normalize()
        } else {
            self.aim_dir.normalize()
        };
        if self.dash_dir.norm() < 1e-4 {
            self.dash_dir = Vec2::new(1.0, 0.0);
        }
        self.dash_timer = 0.16;
        self.cd_dash = (0.62 * self.cdr_mult()).max(0.32);
        self.iframe_timer = self.iframe_timer.max(0.24 + self.stats.agility as f32 * 0.015);
        self.sfx_queue.push("dodge".to_string());

        // Near-Miss Dodge Bonus -> ULT gain!
        let near_danger = self
            .demons
            .iter()
            .any(|d| d.pos.sub(self.player_pos).norm() <= 38.0);
        if near_danger {
            self.add_ult(6.5);
            self.push_text(self.player_pos.add(Vec2::new(0.0, -18.0)), "EVADE +ULT", "#73daca", false);
        }

        // Dash water/air mist burst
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

    /// Memicu skill aktif pada slot Q (slot=0), E (slot=1), atau Ultimate R (slot=2).
    pub fn trigger_skill_slot(&mut self, slot: u8) {
        if self.paused || self.stage_status != 0 {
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
            let cost = skill_sp_cost(id);
            if cd > 0.0 || self.sp < cost {
                return;
            }
            self.sp -= cost;
            let full_cd = skill_base_cd(id) * self.cdr_mult();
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

    /// Menambah 1 poin pada stat (0=Olfactory, 1=Swordsmanship, 2=Concentration, 3=Agility, 4=Willpower).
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
        self.sfx_queue.push("ui_upgrade".to_string());
        true
    }

    /// Membuka skill di Skill Tree (ID 1..=8) dengan validasi prasyarat cabang.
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

        // Auto-equip ke slot kosong yang sesuai agar pemain langsung bisa mencobanya
        if is_ultimate_skill(skill_id) {
            if self.skills.equip_r.is_none() {
                self.skills.equip_r = Some(skill_id);
            }
        } else if self.skills.equip_q.is_none() {
            self.skills.equip_q = Some(skill_id);
        } else if self.skills.equip_e.is_none() {
            self.skills.equip_e = Some(skill_id);
        }

        self.sfx_queue.push("level_up".to_string());
        true
    }

    /// Memasang skill yang sudah terbuka ke slot Q (0), E (1), atau Ultimate R (2).
    pub fn equip_skill(&mut self, skill_id: u8, slot: u8) -> bool {
        if !self.skills.unlocked.contains(&skill_id) {
            return false;
        }
        if slot == 2 {
            if !is_ultimate_skill(skill_id) {
                return false;
            }
            self.skills.equip_r = Some(skill_id);
            self.sfx_queue.push("ui_upgrade".to_string());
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
        self.sfx_queue.push("ui_upgrade".to_string());
        true
    }

    /// Langkah simulasi utama dengan delta time (detik).
    pub fn step(&mut self, dt_raw: f32) {
        let dt = dt_raw.clamp(0.001, 0.05);
        self.sfx_queue.clear();

        if self.paused {
            self.attack_just_pressed = false;
            return;
        }

        self.elapsed += dt;
        self.level_up_banner = (self.level_up_banner - dt).max(0.0);
        self.hit_flash = (self.hit_flash - dt).max(0.0);
        self.damage_vignette = (self.damage_vignette - dt * 1.4).max(0.0);
        self.screen_shake = (self.screen_shake - dt * 18.0).max(0.0);
        self.wall_contact_timer = (self.wall_contact_timer - dt).max(0.0);

        // Hit-stop micro-freeze untuk sensasi Opening Thread Critical Finisher
        if self.hit_stop_timer > 0.0 {
            self.hit_stop_timer = (self.hit_stop_timer - dt).max(0.0);
            self.update_vfx(dt * 0.25);
            self.attack_just_pressed = false;
            return;
        }

        if self.stage_status != 0 {
            self.update_vfx(dt);
            self.attack_just_pressed = false;
            return;
        }

        // Hitung arah bidik kursor terbaru setiap frame
        let aim_delta = self.mouse_world.sub(self.player_pos);
        if aim_delta.norm() > 1e-4 {
            self.aim_dir = aim_delta.normalize();
        }

        // Update timers & SP regen
        self.iframe_timer = (self.iframe_timer - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        self.cd_dash = (self.cd_dash - dt).max(0.0);
        self.cd_q = (self.cd_q - dt).max(0.0);
        self.cd_e = (self.cd_e - dt).max(0.0);
        self.attack_timer = (self.attack_timer - dt).max(0.0);
        self.combo_reset_timer = (self.combo_reset_timer - dt).max(0.0);
        self.rhythm_window_timer = (self.rhythm_window_timer - dt).max(0.0);
        if self.combo_reset_timer <= 0.0 {
            self.combo_step = 0;
        }

        let sp_regen = 16.0 + self.stats.concentration as f32 * 2.8;
        self.sp = (self.sp + sp_regen * dt).min(self.max_sp());

        // 1. Update Pergerakan Pemain (Bab 3: Normalize, Ice Momentum/Interpolation, Wind Vector Addition, Wall Slide)
        self.update_player_movement(dt);

        // 2. Manual 3-Swing Sword Combo & Active Skills
        self.update_manual_combat();
        self.update_active_skills(dt);

        // 3. Projectiles
        self.update_projectiles(dt);

        // 4. Demon Spawner & Wave Progression (Survive Until Dawn)
        self.time_remaining = (self.time_remaining - dt).max(0.0);
        if self.time_remaining <= 0.0 {
            self.trigger_dawn_victory();
            self.attack_just_pressed = false;
            return;
        }
        self.update_spawner(dt);

        // 5. Demon AI, Patrol, trainer_can_see LOS & Combat
        self.update_demons(dt);

        // 6. EXP Orbs Magnet & Leveling
        self.update_orbs(dt);

        // 7. Particles, Floating Text & Camera
        self.update_vfx(dt);
        self.update_camera(dt);

        self.attack_just_pressed = false;
    }

    /// Kompatibilitas API starter kit (`update()` tanpa argumen menggunakan 1/60 detik).
    pub fn update(&mut self) {
        self.step(1.0 / 60.0);
    }

    pub fn get_render_state_json(&self) -> String {
        let shake_x = if self.screen_shake > 0.1 {
            (self.elapsed * 95.0).sin() * self.screen_shake
        } else {
            0.0
        };
        let shake_y = if self.screen_shake > 0.1 {
            (self.elapsed * 117.0).cos() * self.screen_shake
        } else {
            0.0
        };

        let dawn_progress = 1.0 - (self.time_remaining / LEVEL1_DURATION).clamp(0.0, 1.0);
        let wave = self.current_wave();

        // Hitung Olfactory Sense directional scent vectors & nearest demon telemetry
        let olf_radius = 220.0 + self.stats.olfactory as f32 * 40.0;
        let mut scents = Vec::new();
        let mut nearest_dist = f32::MAX;
        let mut nearest_dot = 0.0;
        let mut nearest_cos_thresh = 0.0;
        let mut nearest_los = false;
        let mut active_threads = 0usize;

        let mut demon_list = Vec::with_capacity(self.demons.len());
        let mut lights = Vec::with_capacity(16);

        // Tanjiro dynamic point light (Nichirin moonlight aura / Water aura / Hinokami Solar Fire!)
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
        } else if self.constant_flux_timer > 0.0 {
            lights.push(LightEmit {
                x: self.player_pos.x,
                y: self.player_pos.y - 6.0,
                radius: 155.0 + (self.elapsed * 10.0).sin() * 8.0,
                r: 0.18,
                g: 0.78,
                b: 1.0,
                intensity: 1.35,
            });
        } else {
            lights.push(LightEmit {
                x: self.player_pos.x,
                y: self.player_pos.y - 6.0,
                radius: 118.0,
                r: 0.55,
                g: 0.78,
                b: 1.0,
                intensity: 0.92,
            });
        }

        // Shrine torches (warm flickering firelight casting raycasted shadows behind pillars!)
        for (i, t) in self.torches.iter().enumerate() {
            let flick = 1.0 + (self.elapsed * (9.0 + i as f32 * 1.7)).sin() * 0.07;
            lights.push(LightEmit {
                x: t[0],
                y: t[1],
                radius: 120.0 * flick,
                r: 1.0,
                g: 0.58,
                b: 0.22,
                intensity: 0.95 * flick,
            });
        }

        // Active slash flash lights
        for s in &self.slashes {
            if lights.len() < 20 {
                let p = s.pos.add(s.dir.scale(s.radius * 0.45));
                let (r, g, b) = match s.element {
                    2 => (1.0, 0.42, 0.12),
                    3 => (1.0, 0.96, 0.75),
                    _ => (0.28, 0.85, 1.0),
                };
                lights.push(LightEmit {
                    x: p.x,
                    y: p.y,
                    radius: s.radius * 1.65,
                    r,
                    g,
                    b,
                    intensity: (s.timer / s.duration) * 1.15,
                });
            }
        }

        for d in &self.demons {
            if d.opening_thread_timer > 0.0 {
                active_threads += 1;
            }
            let to_player = self.player_pos.sub(d.pos);
            let dist = to_player.norm();
            if dist < nearest_dist {
                nearest_dist = dist;
                nearest_dot = if dist > 1e-6 {
                    to_player.normalize().dot(d.dir.normalize())
                } else {
                    1.0
                };
                nearest_cos_thresh = (d.sight_fov * 0.5 * PI / 180.0).cos();
                nearest_los = d.seeing_player;
            }

            // Olfactory scent vectors for distant / off-screen or threaded demons
            if dist <= olf_radius && (dist > 78.0 || d.opening_thread_timer > 0.0) {
                let dir_to_demon = d.pos.sub(self.player_pos).normalize();
                scents.push(ScentIndicator {
                    dir_x: dir_to_demon.x,
                    dir_y: dir_to_demon.y,
                    dist,
                    kind: d.kind,
                    opening_thread: d.opening_thread_timer > 0.0,
                });
            }

            // Subtle crimson glow on alerted/brute demons
            if (d.seeing_player || d.kind == DEMON_BRUTE || d.opening_thread_timer > 0.0) && lights.len() < 24 {
                if d.opening_thread_timer > 0.0 {
                    lights.push(LightEmit {
                        x: d.pos.x,
                        y: d.pos.y - 8.0,
                        radius: 48.0,
                        r: 0.9,
                        g: 0.98,
                        b: 1.0,
                        intensity: 0.75,
                    });
                } else {
                    lights.push(LightEmit {
                        x: d.pos.x,
                        y: d.pos.y - 8.0,
                        radius: 42.0,
                        r: 0.95,
                        g: 0.16,
                        b: 0.25,
                        intensity: 0.55,
                    });
                }
            }

            demon_list.push(RenderDemon {
                id: d.id,
                kind: d.kind,
                x: d.pos.x,
                y: d.pos.y,
                dir_x: d.dir.x,
                dir_y: d.dir.y,
                facing: d.facing,
                hp: d.hp,
                max_hp: d.max_hp,
                sight_range: d.sight_range,
                sight_fov: d.sight_fov,
                ai_state: d.ai_state,
                seeing_player: d.seeing_player,
                alert_timer: d.alert_timer,
                opening_thread_timer: d.opening_thread_timer,
                hurt_flash: d.hurt_flash,
                burning: d.burn_timer > 0.0,
                slowed: d.slow_timer > 0.0,
                anim_time: d.anim_time,
            });
        }

        scents.sort_by(|a, b| a.dist.partial_cmp(&b.dist).unwrap_or(std::cmp::Ordering::Equal));
        scents.truncate(6);

        let cur_tile = self.tile_at(self.player_pos.x, self.player_pos.y);
        let cur_wind = self.wind_at(self.player_pos);

        let state = RenderState {
            cam_x: self.cam_pos.x,
            cam_y: self.cam_pos.y,
            shake_x,
            shake_y,
            hit_flash: self.hit_flash,
            damage_vignette: self.damage_vignette,
            dawn_progress,
            time_remaining: self.time_remaining,
            wave,
            stage_status: self.stage_status,
            paused: self.paused,
            level_up_banner: self.level_up_banner,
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
            ult: self.ult,
            dash_timer: self.dash_timer,
            iframe_timer: self.iframe_timer,
            hurt_flash: self.hurt_flash,
            combo_step: self.combo_step,
            rhythm_ready: self.rhythm_window_timer > 0.0 && self.combo_step > 0 && self.attack_timer <= 0.0,
            water_wheel_active: self.water_wheel_timer > 0.0,
            flowing_dance_timer: self.flowing_dance_timer,
            whirlpool_timer: self.whirlpool_timer,
            constant_flux_timer: self.constant_flux_timer,
            constant_flux_angle: self.constant_flux_angle,
            hinokami_timer: self.hinokami_timer,
            is_spotted: self.spotted,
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
            demons: demon_list,
            orbs: self.orbs.iter().map(|o| [o.pos.x, o.pos.y, o.age]).collect(),
            slashes: self.slashes.clone(),
            projectiles: self
                .projectiles
                .iter()
                .map(|p| [p.pos.x, p.pos.y, p.vel.x, p.vel.y, p.element as f32])
                .collect(),
            particles: self.particles.clone(),
            texts: self.texts.clone(),
            afterimages: self.afterimages.clone(),
            rings: self.rings.clone(),
            scents,
            lights,
            sfx: self.sfx_queue.clone(),
            telemetry: TelemetrySnapshot {
                player_vel: [self.player_vel.x, self.player_vel.y],
                player_speed: self.player_vel.norm(),
                aim_dir: [self.aim_dir.x, self.aim_dir.y],
                current_tile: cur_tile,
                wind_vec: [cur_wind.x, cur_wind.y],
                nearest_demon_dist: if nearest_dist == f32::MAX { -1.0 } else { nearest_dist },
                nearest_demon_dot: nearest_dot,
                nearest_demon_cos_threshold: nearest_cos_thresh,
                nearest_demon_in_los: nearest_los,
                wall_contact_active: self.wall_contact_timer > 0.0,
                last_wall_normal: [self.last_wall_normal.x, self.last_wall_normal.y],
                last_wall_proj: [self.last_wall_proj.x, self.last_wall_proj.y],
                last_wall_slide: [self.last_wall_slide.x, self.last_wall_slide.y],
                active_opening_threads: active_threads,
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
// INTERNAL SIMULATION & COMBAT IMPLEMENTATION
// ==========================================
impl GameEngine {
    fn max_hp(&self) -> f32 {
        100.0 + self.stats.willpower as f32 * 18.0
    }

    fn max_sp(&self) -> f32 {
        100.0 + self.stats.concentration as f32 * 15.0
    }

    fn move_speed(&self) -> f32 {
        let base = 98.0 + self.stats.agility as f32 * 6.5;
        let flow_mult = if self.flowing_dance_timer > 0.0 { 1.32 } else { 1.0 };
        base * flow_mult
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

    fn opening_thread_duration(&self) -> f32 {
        1.35 + self.stats.olfactory as f32 * 0.20
    }

    fn exp_to_next_level(&self) -> u32 {
        60 + (self.player_level.saturating_sub(1)) * 45
    }

    fn add_ult(&mut self, amount: f32) {
        let mult = 1.0 + self.stats.willpower as f32 * 0.12;
        self.ult = (self.ult + amount * mult).min(100.0);
    }

    fn current_wave(&self) -> u8 {
        let elapsed = LEVEL1_DURATION - self.time_remaining;
        if elapsed < 45.0 {
            1
        } else if elapsed < 90.0 {
            2
        } else if elapsed < 135.0 {
            3
        } else {
            4
        }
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
        let tx = (px.floor() as i32).div_euclid(TILE_SIZE as i32).clamp(0, (MAP_W - 1) as i32) as usize;
        let ty = (py.floor() as i32).div_euclid(TILE_SIZE as i32).clamp(0, (MAP_H - 1) as i32) as usize;
        self.tiles[ty * MAP_W + tx]
    }

    fn wind_at(&self, p: Vec2) -> Vec2 {
        for z in &self.wind_zones {
            if p.x >= z[0] && p.x <= z[0] + z[2] && p.y >= z[1] && p.y <= z[1] + z[3] {
                return Vec2::new(z[4], z[5]);
            }
        }
        Vec2::new(0.0, 0.0)
    }

    fn hits_wall(&self, cx: f32, cy: f32) -> bool {
        hits_wall_tiles(&self.tiles, cx, cy)
    }

    fn update_player_movement(&mut self, dt: f32) {
        let input = self.read_input_vec();
        let tile = self.tile_at(self.player_pos.x, self.player_pos.y);

        if self.water_wheel_timer > 0.0 {
            // Second Form: Water Wheel spinning dash along aim vector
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
            match tile {
                TILE_ICE => {
                    // Frozen Mist (Tile 2): pertahankan momentum saat tombol dilepas;
                    // interpolasi kecepatan secara halus saat tombol arah ditekan!
                    if input.norm() > 0.0 {
                        let target = input.normalize().scale(speed * 1.15);
                        let alpha = (4.8 * dt).min(1.0);
                        self.player_vel = self.player_vel.add(target.sub(self.player_vel).scale(alpha));
                    }
                    // Partikel embun es di kaki
                    if self.player_vel.norm() > 25.0 && self.rng.next_f32() < 0.35 {
                        self.particles.push(Particle {
                            pos: self.player_pos.add(Vec2::new(self.rng.range(-4.0, 4.0), 4.0)),
                            vel: self.player_vel.scale(-0.15),
                            size: 1.5,
                            color: [175, 235, 255, 190],
                            emissive: true,
                            life: 0.25,
                            max_life: 0.25,
                        });
                    }
                }
                TILE_WIND => {
                    // Blood Demon Gust (Tile 3): Penjumlahan vektor gaya dorong konstan w = (wx, wy)
                    let base = input.normalize().scale(speed);
                    let wind = self.wind_at(self.player_pos);
                    self.player_vel = base.add(wind);
                }
                _ => {
                    // Normal ground / Shrine courtyard
                    let target = input.normalize().scale(speed);
                    // Transisi mulus saat baru keluar dari lantai es
                    let alpha = (18.0 * dt).min(1.0);
                    self.player_vel = self.player_vel.add(target.sub(self.player_vel).scale(alpha));
                    if input.norm() < 1e-4 && self.player_vel.norm() < 6.0 {
                        self.player_vel = Vec2::new(0.0, 0.0);
                    }
                }
            }
        }

        // Resolusi tabrakan dinding menggunakan proyeksi ortogonal (`Vec2::slide_along_wall`)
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

        // Perbarui animasi & arah hadap 4-arah (prioritaskan input gerak, atau arah kursor saat menyerang)
        if self.attack_timer > 0.08 {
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

    fn update_manual_combat(&mut self) {
        if self.water_wheel_timer > 0.0 {
            return;
        }
        if self.attack_timer <= 0.0 && (self.attack_just_pressed || self.attack_held) {
            let rhythm_bonus = self.attack_just_pressed && self.rhythm_window_timer > 0.0 && self.combo_step > 0;
            self.combo_step = (self.combo_step % 3) + 1;
            let spd = self.attack_speed_mult();

            let (cd, mut range, fov, mut dmg_mult, kb) = match self.combo_step {
                1 => (0.27 / spd, 44.0, 112.0, 1.00, 95.0),
                2 => (0.26 / spd, 46.0, 122.0, 1.15, 110.0),
                _ => (0.37 / spd, 56.0, 152.0, 1.52, 175.0),
            };

            let is_fire = self.hinokami_timer > 0.0;
            if is_fire {
                range *= 1.35;
                dmg_mult *= 1.55;
            }
            if rhythm_bonus {
                dmg_mult *= 1.22;
                self.sfx_queue.push("rhythm_bonus".to_string());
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

            self.sfx_queue.push(match self.combo_step {
                1 => "slash1".to_string(),
                2 => "slash2".to_string(),
                _ => "slash3".to_string(),
            });

            // Third Form: Flowing Dance menambahkan proyektil sabit air tiap tebasan manual!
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

            // Partikel percikan tebasan air / api
            let p_count = if self.combo_step == 3 { 12 } else { 6 };
            for _ in 0..p_count {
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
                    size: if self.combo_step == 3 { 2.5 } else { 1.8 },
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
                kb,
                is_fire,
                true,
                rhythm_bonus,
            );
            if hit_count > 0 && self.combo_step == 3 {
                self.screen_shake = self.screen_shake.max(2.8);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_cone_slash(
        &mut self,
        origin: Vec2,
        dir: Vec2,
        range: f32,
        fov_deg: f32,
        base_dmg: f32,
        knockback: f32,
        apply_burn: bool,
        allow_opening_thread: bool,
        rhythm_bonus: bool,
    ) -> usize {
        let mut hit_indices = Vec::new();
        for (idx, d) in self.demons.iter().enumerate() {
            // Menggunakan trainer_can_see (Bab 3.2: Norm + Dot Product) untuk area tebasan!
            if trainer_can_see(origin, dir, d.pos, range + d.radius, fov_deg) {
                hit_indices.push(idx);
            }
        }

        if hit_indices.is_empty() {
            return 0;
        }

        let mut triggered_thread = false;
        let mut any_hit = false;

        for idx in hit_indices {
            any_hit = true;
            let is_thread = allow_opening_thread && self.demons[idx].opening_thread_timer > 0.0;
            let is_crit = is_thread || self.rng.next_f32() < self.crit_chance();

            let mut final_dmg = base_dmg;
            if is_thread {
                final_dmg *= 2.25 + self.stats.olfactory as f32 * 0.14;
                self.demons[idx].opening_thread_timer = 0.0;
                triggered_thread = true;
            } else if is_crit {
                final_dmg *= 1.55;
            }

            // Knockback vektor (Bab 3.3: kombinasi normalisasi arah radial & proyeksi pada arah tebasan)
            let raw_push = self.demons[idx].pos.sub(origin);
            let radial = raw_push.normalize();
            let projected_along_aim = radial.project_onto(dir).add(dir.scale(0.55));
            let kb_dir = radial.add(projected_along_aim).normalize();
            let kb_resist = if self.demons[idx].kind == DEMON_BRUTE { 0.42 } else { 1.0 };

            let d = &mut self.demons[idx];
            d.hp -= final_dmg;
            d.hurt_flash = 0.15;
            d.vel = d.vel.add(kb_dir.scale(knockback * kb_resist));
            d.spotted_player = true;
            if apply_burn {
                d.burn_timer = 3.2;
            }

            let d_pos = d.pos;
            if is_thread {
                self.push_text(d_pos.add(Vec2::new(0.0, -20.0)), "OPENING THREAD!", "#f8f9ff", true);
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -8.0)),
                    &format!("{}!", final_dmg.round() as i32),
                    "#ffdf6b",
                    true,
                );
                self.rings.push(RingVfx {
                    pos: d_pos,
                    radius: 4.0,
                    max_radius: 44.0,
                    color: [230, 250, 255, 255],
                    life: 0.28,
                    max_life: 0.28,
                });
            } else if is_crit {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -14.0)),
                    &format!("{}*", final_dmg.round() as i32),
                    "#ff9e64",
                    false,
                );
            } else if rhythm_bonus {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -14.0)),
                    &format!("{}♪", final_dmg.round() as i32),
                    "#7dcfff",
                    false,
                );
            } else {
                self.push_text(
                    d_pos.add(Vec2::new(0.0, -12.0)),
                    &format!("{}", final_dmg.round() as i32),
                    "#e0e7ff",
                    false,
                );
            }

            // Blood & slash impact sparks
            for _ in 0..(if is_thread { 16 } else { 6 }) {
                let v = kb_dir
                    .scale(self.rng.range(40.0, 120.0))
                    .add(Vec2::new(self.rng.range(-50.0, 50.0), self.rng.range(-50.0, 50.0)));
                let col = if is_thread {
                    [240, 252, 255, 255]
                } else if apply_burn {
                    [255, 110, 40, 255]
                } else {
                    [225, 45, 72, 255]
                };
                self.particles.push(Particle {
                    pos: d_pos,
                    vel: v,
                    size: if is_thread { 2.6 } else { 2.0 },
                    color: col,
                    emissive: is_thread || apply_burn,
                    life: 0.30,
                    max_life: 0.30,
                });
            }
        }

        if triggered_thread {
            self.hit_stop_timer = 0.055;
            self.hit_flash = 0.14;
            self.screen_shake = self.screen_shake.max(6.5);
            self.add_ult(12.0);
            self.sfx_queue.push("opening_thread_crit".to_string());
        } else if any_hit {
            self.add_ult(2.5);
            self.sfx_queue.push("hit".to_string());
        }

        self.cleanup_dead_demons();
        1
    }

    fn execute_skill(&mut self, skill_id: u8) {
        let mult = self.skill_damage_mult();
        let base = self.base_slash_damage() * mult;
        let is_fire = self.hinokami_timer > 0.0;

        match skill_id {
            1 => {
                // First Form: Water Surface Slash
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: 78.0,
                    fov_deg: 138.0,
                    combo_step: 3,
                    element: if is_fire { 2 } else { 1 },
                    timer: 0.24,
                    duration: 0.24,
                });
                self.screen_shake = self.screen_shake.max(4.5);
                self.sfx_queue.push("water_skill".to_string());
                self.push_text(self.player_pos.add(Vec2::new(0.0, -22.0)), "I: WATER SURFACE SLASH", "#5ce1ff", false);
                self.apply_cone_slash(self.player_pos, self.aim_dir, 78.0, 138.0, base * 2.25, 220.0, is_fire, true, false);
            }
            2 => {
                // Second Form: Water Wheel
                self.water_wheel_dir = self.aim_dir.normalize();
                if self.water_wheel_dir.norm() < 1e-4 {
                    self.water_wheel_dir = Vec2::new(1.0, 0.0);
                }
                self.water_wheel_timer = 0.34;
                self.iframe_timer = self.iframe_timer.max(0.38);
                self.sfx_queue.push("water_skill".to_string());
                self.push_text(self.player_pos.add(Vec2::new(0.0, -22.0)), "II: WATER WHEEL", "#5ce1ff", false);
            }
            3 => {
                // Third Form: Flowing Dance
                self.flowing_dance_timer = 6.2;
                self.sfx_queue.push("water_skill".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 8.0,
                    max_radius: 52.0,
                    color: [90, 220, 255, 220],
                    life: 0.35,
                    max_life: 0.35,
                });
                self.push_text(self.player_pos.add(Vec2::new(0.0, -22.0)), "III: FLOWING DANCE", "#73daca", false);
            }
            4 => {
                // Fourth Form: Striking Tide (3 cascading waves)
                self.pending_tides.clear();
                self.pending_tides.push(PendingTide { timer: 0.0, wave_index: 0 });
                self.pending_tides.push(PendingTide { timer: 0.13, wave_index: 1 });
                self.pending_tides.push(PendingTide { timer: 0.26, wave_index: 2 });
                self.sfx_queue.push("water_skill".to_string());
                self.push_text(self.player_pos.add(Vec2::new(0.0, -22.0)), "IV: STRIKING TIDE", "#5ce1ff", false);
            }
            5 => {
                // Sixth Form: Whirlpool (360° vortex pull + blast)
                self.whirlpool_timer = 0.52;
                self.whirlpool_burst_done = false;
                self.sfx_queue.push("water_skill".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 82.0,
                    max_radius: 16.0,
                    color: [65, 200, 255, 230],
                    life: 0.36,
                    max_life: 0.36,
                });
                self.push_text(self.player_pos.add(Vec2::new(0.0, -22.0)), "VI: WHIRLPOOL", "#5ce1ff", false);
            }
            6 => {
                // Eighth Form: Waterfall Basin (Heavy AoE slam + 50% slow)
                let impact = self.player_pos.add(self.aim_dir.scale(48.0));
                let radius = 64.0;
                self.screen_shake = self.screen_shake.max(6.8);
                self.sfx_queue.push("water_skill".to_string());
                self.rings.push(RingVfx {
                    pos: impact,
                    radius: 6.0,
                    max_radius: radius,
                    color: [60, 195, 255, 255],
                    life: 0.36,
                    max_life: 0.36,
                });
                self.push_text(impact.add(Vec2::new(0.0, -20.0)), "VIII: WATERFALL BASIN", "#5ce1ff", true);

                let slam_dmg = base * 3.1;
                let mut hit_positions = Vec::new();
                for d in &mut self.demons {
                    let diff = d.pos.sub(impact);
                    if diff.norm() <= radius + d.radius {
                        d.hp -= slam_dmg;
                        d.hurt_flash = 0.2;
                        d.slow_timer = 3.2;
                        d.opening_thread_timer = d.opening_thread_timer.max(1.2);
                        d.vel = d.vel.add(diff.normalize().scale(140.0));
                        hit_positions.push(d.pos);
                    }
                }
                for p in hit_positions {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", slam_dmg.round() as i32), "#7dcfff", false);
                }
                for _ in 0..26 {
                    let ang = self.rng.range(0.0, PI * 2.0);
                    let spd = self.rng.range(45.0, 145.0);
                    self.particles.push(Particle {
                        pos: impact,
                        vel: Vec2::new(ang.cos() * spd, ang.sin() * spd),
                        size: 2.8,
                        color: [90, 220, 255, 255],
                        emissive: true,
                        life: 0.42,
                        max_life: 0.42,
                    });
                }
                self.cleanup_dead_demons();
            }
            7 => {
                // Ultimate: Tenth Form: Constant Flux (Water Dragon Aura)
                self.constant_flux_timer = 7.2;
                self.constant_flux_tick = 0.05;
                self.constant_flux_hits = 0;
                self.hit_flash = 0.14;
                self.screen_shake = self.screen_shake.max(6.0);
                self.sfx_queue.push("water_skill".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 8.0,
                    max_radius: 78.0,
                    color: [60, 215, 255, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(self.player_pos.add(Vec2::new(0.0, -26.0)), "X: CONSTANT FLUX!", "#44e2ff", true);
            }
            8 => {
                // Ultimate: Hinokami Kagura: Dance (Solar Fire Transformation)
                self.hinokami_timer = 8.2;
                self.hit_flash = 0.18;
                self.screen_shake = self.screen_shake.max(7.0);
                self.sfx_queue.push("hinokami_roar".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 8.0,
                    max_radius: 90.0,
                    color: [255, 120, 35, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(self.player_pos.add(Vec2::new(0.0, -26.0)), "HINOKAMI KAGURA: DANCE!", "#ff9e3b", true);
            }
            _ => {}
        }
    }

    fn update_active_skills(&mut self, dt: f32) {
        let mult = self.skill_damage_mult();
        let base = self.base_slash_damage() * mult;

        // Second Form: Water Wheel active dash
        if self.water_wheel_timer > 0.0 {
            self.water_wheel_timer = (self.water_wheel_timer - dt).max(0.0);
            let spin_angle = self.elapsed * 26.0;
            for k in 0..2 {
                let a = spin_angle + k as f32 * PI;
                let offset = Vec2::new(a.cos() * 16.0, a.sin() * 16.0);
                self.particles.push(Particle {
                    pos: self.player_pos.add(offset),
                    vel: offset.scale(1.5),
                    size: 2.5,
                    color: [75, 220, 255, 255],
                    emissive: true,
                    life: 0.22,
                    max_life: 0.22,
                });
            }
            let dmg = base * 2.05;
            let mut hits = Vec::new();
            for (idx, d) in self.demons.iter_mut().enumerate() {
                if d.wheel_hit_cooldown <= 0.0 && d.pos.sub(self.player_pos).norm() <= 34.0 + d.radius {
                    d.hp -= dmg;
                    d.hurt_flash = 0.16;
                    d.wheel_hit_cooldown = 0.36;
                    d.vel = d.vel.add(self.water_wheel_dir.scale(140.0));
                    hits.push((idx, d.pos));
                }
            }
            if !hits.is_empty() {
                self.add_ult(4.0);
                self.sfx_queue.push("hit".to_string());
                for (_, p) in hits {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", dmg.round() as i32), "#7dcfff", false);
                }
                self.cleanup_dead_demons();
            }
        }

        // Third Form: Flowing Dance
        if self.flowing_dance_timer > 0.0 {
            self.flowing_dance_timer = (self.flowing_dance_timer - dt).max(0.0);
            if self.rng.next_f32() < 0.4 {
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(self.rng.range(-8.0, 8.0), self.rng.range(-8.0, 6.0))),
                    vel: Vec2::new(self.rng.range(-15.0, 15.0), -25.0),
                    size: 1.8,
                    color: [95, 230, 255, 210],
                    emissive: true,
                    life: 0.30,
                    max_life: 0.30,
                });
            }
        }

        // Fourth Form: Striking Tide cascading fan waves
        if !self.pending_tides.is_empty() {
            let mut ready = Vec::new();
            for item in &mut self.pending_tides {
                item.timer -= dt;
                if item.timer <= 0.0 {
                    ready.push(item.wave_index);
                }
            }
            self.pending_tides.retain(|item| item.timer > 0.0);
            let is_fire = self.hinokami_timer > 0.0;
            for wave_idx in ready {
                let range = 54.0 + wave_idx as f32 * 11.0;
                let fov = 110.0 + wave_idx as f32 * 14.0;
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: range,
                    fov_deg: fov,
                    combo_step: (wave_idx % 3) + 1,
                    element: if is_fire { 2 } else { 1 },
                    timer: 0.18,
                    duration: 0.18,
                });
                self.sfx_queue.push(format!("slash{}", (wave_idx % 3) + 1));
                self.apply_cone_slash(
                    self.player_pos,
                    self.aim_dir,
                    range,
                    fov,
                    base * (1.05 + wave_idx as f32 * 0.25),
                    135.0,
                    is_fire,
                    true,
                    false,
                );
            }
        }

        // Sixth Form: Whirlpool (inward pull, then outward radial blast)
        if self.whirlpool_timer > 0.0 {
            self.whirlpool_timer = (self.whirlpool_timer - dt).max(0.0);
            let vortex_r = 86.0;
            for _ in 0..3 {
                let a = self.rng.range(0.0, PI * 2.0);
                let dist = self.rng.range(18.0, vortex_r);
                let tangent = Vec2::new(-a.sin(), a.cos());
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(a.cos() * dist, a.sin() * dist)),
                    vel: tangent.scale(95.0),
                    size: 2.2,
                    color: [70, 210, 255, 240],
                    emissive: true,
                    life: 0.25,
                    max_life: 0.25,
                });
            }

            if self.whirlpool_timer > 0.16 {
                // Tarik musuh masuk menggunakan vektor satuan menuju Tanjiro
                for d in &mut self.demons {
                    let to_center = self.player_pos.sub(d.pos);
                    let dist = to_center.norm();
                    if dist <= vortex_r && dist > 18.0 {
                        let pull = to_center.normalize().scale(175.0 * dt);
                        d.pos = d.pos.add(pull);
                    }
                }
            } else if !self.whirlpool_burst_done {
                self.whirlpool_burst_done = true;
                self.screen_shake = self.screen_shake.max(5.8);
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 14.0,
                    max_radius: vortex_r + 12.0,
                    color: [110, 235, 255, 255],
                    life: 0.32,
                    max_life: 0.32,
                });
                let burst_dmg = base * 2.5;
                let mut hit_pos = Vec::new();
                for d in &mut self.demons {
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= vortex_r + d.radius {
                        d.hp -= burst_dmg;
                        d.hurt_flash = 0.2;
                        d.vel = d.vel.add(away.normalize().scale(250.0));
                        hit_pos.push(d.pos);
                    }
                }
                for p in hit_pos {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", burst_dmg.round() as i32), "#5ce1ff", false);
                }
                self.sfx_queue.push("hit".to_string());
                self.cleanup_dead_demons();
            }
        }

        // Ultimate: Tenth Form: Constant Flux (Swirling Water Dragon)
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
                let escalating = 1.0 + (self.constant_flux_hits as f32 * 0.12).min(1.8);
                let tick_dmg = base * 1.15 * escalating;
                let mut hits = Vec::new();
                for d in &mut self.demons {
                    let diff = d.pos.sub(self.player_pos);
                    if diff.norm() <= 68.0 + d.radius {
                        d.hp -= tick_dmg;
                        d.hurt_flash = 0.12;
                        d.vel = d.vel.add(diff.normalize().scale(75.0));
                        self.constant_flux_hits += 1;
                        hits.push(d.pos);
                    }
                }
                if !hits.is_empty() {
                    self.sfx_queue.push("hit".to_string());
                    for p in hits {
                        self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", tick_dmg.round() as i32), "#44e2ff", false);
                    }
                    self.cleanup_dead_demons();
                }
            }
        }

        // Ultimate: Hinokami Kagura: Dance (Solar Fire -> ends with Circular Solar Burst)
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

            // Final Solar Burst explosion when stance concludes
            if prev > 0.0 && self.hinokami_timer <= 0.0 {
                let burst_r = 112.0;
                let burst_dmg = base * 4.4;
                self.screen_shake = 8.5;
                self.hit_flash = 0.22;
                self.sfx_queue.push("hinokami_roar".to_string());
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
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= burst_r + d.radius {
                        d.hp -= burst_dmg;
                        d.hurt_flash = 0.24;
                        d.burn_timer = 4.0;
                        d.vel = d.vel.add(away.normalize().scale(260.0));
                        hit_pos.push(d.pos);
                    }
                }
                for p in hit_pos {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}!", burst_dmg.round() as i32), "#ff9e3b", true);
                }
                for _ in 0..36 {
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
                if !p.hit_ids.contains(&d.id) && d.pos.sub(p.pos).norm() <= p.radius + d.radius {
                    p.hit_ids.push(d.id);
                    d.hp -= p.damage;
                    d.hurt_flash = 0.14;
                    d.vel = d.vel.add(p.vel.normalize().scale(90.0));
                    if p.element == 2 {
                        d.burn_timer = 3.0;
                    }
                    hit_texts.push((d.pos, p.damage.round() as i32));
                }
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);
        if !hit_texts.is_empty() {
            self.sfx_queue.push("hit".to_string());
            for (pos, dmg) in hit_texts {
                self.push_text(pos.add(Vec2::new(0.0, -12.0)), &format!("{dmg}"), "#7dcfff", false);
            }
            self.cleanup_dead_demons();
        }
    }

    fn update_spawner(&mut self, dt: f32) {
        let wave = self.current_wave();
        let max_demons = match wave {
            1 => 10,
            2 => 16,
            3 => 22,
            _ => 28,
        };
        let spawn_interval = match wave {
            1 => 2.5,
            2 => 1.85,
            3 => 1.35,
            _ => 0.95,
        };

        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 && self.demons.len() < max_demons {
            self.spawn_timer = spawn_interval;
            let count = if wave >= 3 { 2 } else { 1 };
            for _ in 0..count {
                if self.demons.len() >= max_demons {
                    break;
                }
                let roll = self.rng.next_f32();
                let kind = match wave {
                    1 => DEMON_STALKER,
                    2 => {
                        if roll < 0.38 { DEMON_FERAL } else { DEMON_STALKER }
                    }
                    3 => {
                        if roll < 0.18 {
                            DEMON_BRUTE
                        } else if roll < 0.55 {
                            DEMON_FERAL
                        } else {
                            DEMON_STALKER
                        }
                    }
                    _ => {
                        if roll < 0.24 {
                            DEMON_BRUTE
                        } else if roll < 0.65 {
                            DEMON_FERAL
                        } else {
                            DEMON_STALKER
                        }
                    }
                };
                self.spawn_demon_around_player(kind);
            }
        }
    }

    fn spawn_demon_around_player(&mut self, kind: u8) {
        for _ in 0..12 {
            let angle = self.rng.range(0.0, PI * 2.0);
            let dist = self.rng.range(185.0, 290.0);
            let pos = Vec2::new(
                (self.player_pos.x + angle.cos() * dist).clamp(32.0, WORLD_W - 32.0),
                (self.player_pos.y + angle.sin() * dist).clamp(32.0, WORLD_H - 32.0),
            );
            if !self.hits_wall(pos.x, pos.y) {
                let p_ang = self.rng.range(0.0, PI * 2.0);
                let patrol_b = Vec2::new(
                    (pos.x + p_ang.cos() * 88.0).clamp(32.0, WORLD_W - 32.0),
                    (pos.y + p_ang.sin() * 88.0).clamp(32.0, WORLD_H - 32.0),
                );
                self.spawn_demon_at(kind, pos, patrol_b);
                break;
            }
        }
    }

    fn spawn_demon_at(&mut self, kind: u8, pos: Vec2, patrol_b: Vec2) {
        let wave_scale = 1.0 + (self.current_wave().saturating_sub(1) as f32) * 0.18;
        let (hp, speed, radius, damage, sight_range, sight_fov) = match kind {
            DEMON_FERAL => (36.0 * wave_scale, 76.0, 7.5, 11.0, 128.0, 88.0),
            DEMON_BRUTE => (115.0 * wave_scale, 42.0, 10.5, 22.0, 105.0, 68.0),
            _ => (52.0 * wave_scale, 56.0, 8.0, 14.0, 115.0, 76.0),
        };
        let initial_dir = patrol_b.sub(pos).normalize();
        let dir = if initial_dir.norm() < 1e-4 {
            Vec2::new(-1.0, 0.0)
        } else {
            initial_dir
        };
        let id = self.next_demon_id;
        self.next_demon_id += 1;

        self.demons.push(Demon {
            id,
            kind,
            pos,
            vel: Vec2::new(0.0, 0.0),
            dir,
            facing: Self::vec_to_facing(dir, DIR_DOWN),
            hp,
            max_hp: hp,
            speed,
            radius,
            damage,
            sight_range,
            sight_fov,
            ai_state: AI_PATROL,
            state_timer: 0.0,
            patrol_a: pos,
            patrol_b,
            patrol_to_b: true,
            spotted_player: false,
            seeing_player: false,
            alert_timer: 0.0,
            opening_thread_timer: 0.0,
            hurt_flash: 0.0,
            burn_timer: 0.0,
            burn_tick: 0.4,
            slow_timer: 0.0,
            lunge_dir: dir,
            anim_time: self.rng.range(0.0, 4.0),
            wheel_hit_cooldown: 0.0,
        });
    }

    fn update_demons(&mut self, dt: f32) {
        let player_pos = self.player_pos;
        let olf_radius = 165.0 + self.stats.olfactory as f32 * 24.0;
        let thread_dur = self.opening_thread_duration();
        let mut any_seeing = false;
        let mut newly_spotted = 0u64;
        let mut damage_to_player = 0.0f32;
        let mut burn_texts = Vec::new();

        // Hitung vektor pemisah (soft separation) antar iblis agar tidak bertumpuk
        let positions: Vec<Vec2> = self.demons.iter().map(|d| d.pos).collect();

        for i in 0..self.demons.len() {
            let mut sep = Vec2::new(0.0, 0.0);
            for (j, other_p) in positions.iter().enumerate() {
                if i == j {
                    continue;
                }
                let diff = positions[i].sub(*other_p);
                let dist = diff.norm();
                if dist > 0.01 && dist < 20.0 {
                    sep = sep.add(diff.normalize().scale((20.0 - dist) * 2.4));
                }
            }

            let d = &mut self.demons[i];
            d.anim_time += dt * 7.5;
            d.hurt_flash = (d.hurt_flash - dt).max(0.0);
            d.alert_timer = (d.alert_timer - dt).max(0.0);
            d.opening_thread_timer = (d.opening_thread_timer - dt).max(0.0);
            d.slow_timer = (d.slow_timer - dt).max(0.0);
            d.wheel_hit_cooldown = (d.wheel_hit_cooldown - dt).max(0.0);

            // Hinokami Kagura Solar Burn DoT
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

            // Bab 3.2: Line-of-Sight Iblis menggunakan fungsi wajib `trainer_can_see`!
            let can_see = trainer_can_see(d.pos, d.dir, player_pos, d.sight_range, d.sight_fov);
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

            let to_player = player_pos.sub(d.pos);
            let dist_to_player = to_player.norm();
            let slow_mult = if d.slow_timer > 0.0 { 0.48 } else { 1.0 };

            // Jika pemain sangat dekat di belakang iblis, iblis juga mendeteksi bau/suara
            if !d.spotted_player && dist_to_player < 34.0 {
                d.spotted_player = true;
                d.alert_timer = 1.3;
                d.ai_state = AI_CHASE;
                newly_spotted += 1;
            }
            // Jika terlalu jauh dan tidak terlihat, kembali berpatroli
            if d.spotted_player && !can_see && dist_to_player > d.sight_range * 2.4 && d.ai_state == AI_CHASE {
                d.spotted_player = false;
                d.ai_state = AI_PATROL;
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
                        desired_vel = move_dir.scale(d.speed * 0.62 * slow_mult);
                    }
                }
                AI_CHASE => {
                    let chase_dir = to_player.normalize();
                    if chase_dir.norm() > 1e-4 {
                        d.dir = chase_dir;
                    }
                    desired_vel = chase_dir.scale(d.speed * slow_mult).add(sep);

                    let lunge_trigger = match d.kind {
                        DEMON_FERAL => 62.0,
                        DEMON_BRUTE => 48.0,
                        _ => 50.0,
                    };
                    if dist_to_player <= lunge_trigger {
                        d.ai_state = AI_WINDUP;
                        d.state_timer = match d.kind {
                            DEMON_FERAL => 0.30,
                            DEMON_BRUTE => 0.56,
                            _ => 0.42,
                        };
                        d.lunge_dir = chase_dir;
                    }
                }
                AI_WINDUP => {
                    d.state_timer -= dt;
                    desired_vel = Vec2::new(0.0, 0.0);
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_LUNGE;
                        d.state_timer = match d.kind {
                            DEMON_FERAL => 0.24,
                            DEMON_BRUTE => 0.20,
                            _ => 0.22,
                        };
                        let lunge_spd = match d.kind {
                            DEMON_FERAL => 210.0,
                            DEMON_BRUTE => 145.0,
                            _ => 165.0,
                        };
                        d.vel = d.lunge_dir.scale(lunge_spd * slow_mult);
                    }
                }
                AI_LUNGE => {
                    d.state_timer -= dt;
                    desired_vel = d.vel;
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_RECOVER;
                        d.state_timer = match d.kind {
                            DEMON_BRUTE => 1.55,
                            DEMON_FERAL => 1.05,
                            _ => 1.25,
                        };
                        // Opening Thread (Sukima no Ito) muncul saat iblis terbuka setelah menerjang!
                        if dist_to_player <= olf_radius {
                            d.opening_thread_timer = thread_dur;
                        }
                    }
                }
                _ => {
                    // AI_RECOVER (vulnerable window)
                    d.state_timer -= dt;
                    desired_vel = sep.scale(0.35);
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_CHASE;
                    }
                }
            }

            // Gabungkan gaya knockback dengan desired_vel
            let blend = if d.ai_state == AI_LUNGE { 0.0 } else { (8.0 * dt).min(1.0) };
            d.vel = d.vel.add(desired_vel.sub(d.vel).scale(blend));

            // Gerak + Wall Sliding via `Vec2::slide_along_wall`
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

            // Cek tabrakan serangan iblis ke Tanjiro
            if d.pos.sub(player_pos).norm() <= d.radius + 7.5 && self.iframe_timer <= 0.0 {
                damage_to_player = damage_to_player.max(d.damage);
            }
        }

        self.spotted = any_seeing;
        if newly_spotted > 0 {
            self.spotted_count += newly_spotted;
            self.sfx_queue.push("alert".to_string());
        }

        for (pos, dmg) in burn_texts {
            self.push_text(pos.add(Vec2::new(0.0, -14.0)), &format!("{dmg}"), "#ff9e3b", false);
        }

        if damage_to_player > 0.0 {
            let reduction = (self.stats.willpower as f32 * 0.04).min(0.40);
            let taken = (damage_to_player * (1.0 - reduction)).max(1.0);
            self.hp = (self.hp - taken).max(0.0);
            self.iframe_timer = 0.65;
            self.hurt_flash = 0.25;
            self.damage_vignette = 0.85;
            self.screen_shake = self.screen_shake.max(5.5);
            self.sfx_queue.push("player_hit".to_string());
            self.push_text(
                self.player_pos.add(Vec2::new(0.0, -18.0)),
                &format!("-{}", taken.round() as i32),
                "#f7768e",
                true,
            );
            if self.hp <= 0.0 {
                self.stage_status = 2; // Game Over
                self.sfx_queue.push("game_over".to_string());
            }
        }

        self.cleanup_dead_demons();
    }

    fn cleanup_dead_demons(&mut self) {
        let mut dead_list = Vec::new();
        self.demons.retain(|d| {
            if d.hp <= 0.0 {
                dead_list.push((d.pos, d.kind));
                false
            } else {
                true
            }
        });

        for (pos, kind) in dead_list {
            self.demons_slain += 1;
            self.run_kills += 1;
            self.add_ult(match kind {
                DEMON_BRUTE => 12.0,
                DEMON_FERAL => 6.0,
                _ => 5.0,
            });
            let exp_val = match kind {
                DEMON_BRUTE => 55,
                DEMON_FERAL => 24,
                _ => 18,
            };
            self.orbs.push(ExpOrb {
                pos,
                vel: Vec2::new(self.rng.range(-25.0, 25.0), self.rng.range(-25.0, 25.0)),
                value: exp_val,
                age: 0.0,
            });

            // Demon disintegration ash embers
            for _ in 0..14 {
                let a = self.rng.range(0.0, PI * 2.0);
                let spd = self.rng.range(18.0, 85.0);
                self.particles.push(Particle {
                    pos,
                    vel: Vec2::new(a.cos() * spd, a.sin() * spd - 20.0),
                    size: 2.2,
                    color: [175, 45, 95, 240],
                    emissive: true,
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
            self.sfx_queue.push("exp_pickup".to_string());
            while self.player_exp >= self.exp_to_next_level() {
                let req = self.exp_to_next_level();
                self.player_exp -= req;
                self.player_level += 1;
                self.stat_points += 2;
                self.skill_points += 1;
                self.hp = (self.hp + self.max_hp() * 0.25).min(self.max_hp());
                self.sp = (self.sp + self.max_sp() * 0.40).min(self.max_sp());
                self.level_up_banner = 2.6;
                self.sfx_queue.push("level_up".to_string());
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 6.0,
                    max_radius: 68.0,
                    color: [255, 224, 110, 255],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.push_text(
                    self.player_pos.add(Vec2::new(0.0, -28.0)),
                    &format!("LEVEL UP! LV.{}", self.player_level),
                    "#ffdf6b",
                    true,
                );
            }
        }
    }

    fn trigger_dawn_victory(&mut self) {
        self.stage_status = 1; // Victory!
        self.highest_stage = self.highest_stage.max(2);
        self.hit_flash = 0.55;
        self.sfx_queue.push("dawn_victory".to_string());

        // Sinar matahari fajar membakar seluruh iblis yang tersisa menjadi abu emas!
        let remaining: Vec<Vec2> = self.demons.iter().map(|d| d.pos).collect();
        self.demons.clear();
        for p in remaining {
            for _ in 0..16 {
                let a = self.rng.range(0.0, PI * 2.0);
                let spd = self.rng.range(20.0, 90.0);
                self.particles.push(Particle {
                    pos: p,
                    vel: Vec2::new(a.cos() * spd, a.sin() * spd - 35.0),
                    size: 2.5,
                    color: [255, 215, 110, 255],
                    emissive: true,
                    life: 0.75,
                    max_life: 0.75,
                });
            }
        }
    }

    fn update_vfx(&mut self, dt: f32) {
        // Ambient wind streak particles di zona angin (Tile 3)
        for z in &self.wind_zones {
            if self.rng.next_f32() < 0.25 {
                let px = self.rng.range(z[0], z[0] + z[2]);
                let py = self.rng.range(z[1], z[1] + z[3]);
                self.particles.push(Particle {
                    pos: Vec2::new(px, py),
                    vel: Vec2::new(z[4] * 1.4, z[5] * 1.4),
                    size: 1.6,
                    color: [215, 95, 130, 175],
                    emissive: true,
                    life: 0.45,
                    max_life: 0.45,
                });
            }
        }

        // Torch embers
        for t in &self.torches {
            if self.rng.next_f32() < 0.14 {
                self.particles.push(Particle {
                    pos: Vec2::new(t[0] + self.rng.range(-3.0, 3.0), t[1] - 4.0),
                    vel: Vec2::new(self.rng.range(-8.0, 8.0), self.rng.range(-30.0, -14.0)),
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
        // Sedikit look-ahead mengikuti arah kursor untuk rasa aim yang responsif
        let look = self.aim_dir.scale(20.0);
        let target = Vec2::new(
            (self.player_pos.x + look.x - VIEW_W * 0.5).clamp(0.0, WORLD_W - VIEW_W),
            (self.player_pos.y + look.y - VIEW_H * 0.5).clamp(0.0, WORLD_H - VIEW_H),
        );
        let smooth = (9.5 * dt).min(1.0);
        self.cam_pos = self.cam_pos.add(target.sub(self.cam_pos).scale(smooth));
    }
}
