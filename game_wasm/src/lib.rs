mod linalg;

use linalg::{trainer_can_see, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use wasm_bindgen::prelude::*;

pub const TILE_SIZE: f32 = 16.0;
pub const CHUNK_TILES: usize = 16;
pub const CHUNKS_X: usize = 12;
pub const CHUNKS_Y: usize = 12;
pub const MAP_W: usize = CHUNK_TILES * CHUNKS_X; // 192 tiles
pub const MAP_H: usize = CHUNK_TILES * CHUNKS_Y; // 192 tiles
pub const WORLD_W: f32 = MAP_W as f32 * TILE_SIZE; // 3072.0 px
pub const WORLD_H: f32 = MAP_H as f32 * TILE_SIZE; // 3072.0 px
pub const SPAWN_TILE_X: f32 = 96.0;
pub const SPAWN_TILE_Y: f32 = 100.0;
pub const VIEW_W: f32 = 480.0;
pub const VIEW_H: f32 = 270.0;
pub const ACTIVE_LOGIC_MARGIN: f32 = 320.0;

// Input bitmask
const BTN_UP: u8 = 1 << 0;
const BTN_DOWN: u8 = 1 << 1;
const BTN_LEFT: u8 = 1 << 2;
const BTN_RIGHT: u8 = 1 << 3;

// Tile IDs (Wind Zone / Tile 3 permanently removed per 2.0 Master Design)
const TILE_GRASS: u8 = 0;  // Damp mossy Mount Fujikasane forest floor
const TILE_WALL: u8 = 1;   // Dense trees, mountain cliffs, boulders, building perimeter walls
const TILE_ICE: u8 = 2;    // Frozen Lake (momentum + smooth velocity interpolation)
const TILE_PATH: u8 = 4;   // Cramped winding dirt & mountain gravel trails
const TILE_FLOOR: u8 = 5;  // Enterable building dark timber interior planks
const TILE_WATER: u8 = 6;  // Flowing mountain river (non-walkable barrier + reflections/shimmer)
const TILE_BRIDGE: u8 = 7; // Walkable 3/4 wooden bridge planks crossing rivers
const TILE_PUDDLE: u8 = 8; // Walkable rain puddles (reflections + gentle shimmer)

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

// Teoni Boss 2-Phase Unique Attacks (Section 2.4)
const TEONI_ATK_NONE: u8 = 0;
const TEONI_ATK_FLURRY: u8 = 1; // 4-hit rapid alternating Multi-Arm Flurry Barrage
const TEONI_ATK_BURROW_GRAB: u8 = 2; // Subterranean Extending Arm Grab (hazard circles)
const TEONI_ATK_CRUSH_SLAM: u8 = 3; // Dual-Palm Crushing Slam (high-ATK AoE shockwave)
const TEONI_ATK_WHIP: u8 = 4; // Sweeping Tentacle-Arm Whip (180-degree sweeping arc)
const TEONI_ATK_ERUPT_BARRAGE: u8 = 5; // Phase 2: Rapid Ground-Eruption Arm Barrage tracking Tanjiro
const TEONI_ATK_CYCLONE: u8 = 6; // Phase 2: Spinning Multi-Arm Cyclone

// Multi-Stage Execution Choreography (`sleb` -> `srekk`, Section 2.5)
const EXEC_NONE: u8 = 0;
const EXEC_LEAD_IN: u8 = 1; // ~0.18s camera zoom + cinematic grading BEFORE strike launches
const EXEC_DASH: u8 = 2;    // Auto-dash through target (raycast + slide_along_wall safe)
const EXEC_SLEB: u8 = 3;    // Heavy ultra-slow-mo contact pause + vibration + `exec_sleb` SFX
const EXEC_SREKK: u8 = 4;   // Snap-through cleave burst + `exec_srekk` SFX + wide blood + disintegration

// Clock: 1 real second = 1 in-game minute
// 00:00 -> 05:00 Night, 05:00 Teoni spawns, 05:59 Boss hold, 06:00 -> 07:00 Atmospheric Sunrise Transition
const TEONI_TRIGGER_MIN: f32 = 300.0; // 05:00 (Teoni spawns)
const BOSS_CHECKPOINT_MIN: f32 = 240.0; // 04:00 (1 in-game hour before Teoni)
const BOSS_HOLD_MIN: f32 = 359.0; // 05:59 cap while Teoni is alive
const SUNRISE_START_MIN: f32 = 360.0; // 06:00 (Sunrise begins; no new demons; non-boss demons burn)
const MORNING_COMPLETE_MIN: f32 = 420.0; // 07:00 (1 full real minute sunrise transition)
const ULT_COOLDOWN_SEC: f32 = 10.0; // +10s Ultimate cooldown (Section 2.1)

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
    style: u8, // 0=Woodcutter Cabin, 1=Ruined Shrine, 2=Wisteria Guardhouse, 3=Weathered Tea Shed, 4=Mossy Watchtower
    interior_x: f32,
    interior_y: f32,
    interior_w: f32,
    interior_h: f32,
    roof_x: f32,
    roof_y: f32,
    roof_w: f32,
    roof_h: f32,
    door_x: f32,
    door_w: f32,
    roof_alpha: f32,
}

#[derive(Clone, Debug, Serialize)]
struct Bridge {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    horizontal: bool, // true = E-W crossing (top/bottom railings), false = N-S crossing (left/right railings)
}

#[derive(Clone, Debug, Serialize)]
struct WorldProp {
    x: f32,
    y: f32,      // Base/foot Y coordinate for strict 3/4 Y-Sorting!
    kind: u8,    // 0=Sapling, 1=MediumPine, 2=TallCedar, 3=GnarledOak, 4=WisteriaTree, 5=DenseBush, 6=TallGrass, 7=FallenLog, 8=MossyBoulder, 9=CrateFence, 10=Pebbles
    variant: u8, // 0..2 sub-variant
    flip_x: bool,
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
    proximity: f32,     // 0.0 (corridor edge) -> 1.0 (centerline) driving dynamic zoom/grade/slow-down
    progress_idx: usize, //Dissolved segments up to progress_idx; reforms smoothly on backtrack
    gold_timer: f32,    // 1.0s Golden Execution Window limit before demon snaps alert!
}

#[derive(Clone, Debug)]
struct PendingPlayerAttack {
    is_heavy: bool,
    is_dash: bool,
    combo_step: u8,
    startup_timer: f32,
    rhythm_bonus: bool,
    aim_dir: Vec2,
}

#[derive(Clone, Debug)]
struct ExecutionState {
    stage: u8,
    timer: f32,
    demon_id: u32,
    start_pos: Vec2,
    contact_pos: Vec2,
    exit_pos: Vec2,
    dash_dir: Vec2,
    win_damage: Option<f32>, // None => Clean Decapitation / Stealth Instant Death; Some(dmg) => Struggle Win
    sleb_sfx_played: bool,
}

impl Default for ExecutionState {
    fn default() -> Self {
        Self {
            stage: EXEC_NONE,
            timer: 0.0,
            demon_id: 0,
            start_pos: Vec2::new(0.0, 0.0),
            contact_pos: Vec2::new(0.0, 0.0),
            exit_pos: Vec2::new(0.0, 0.0),
            dash_dir: Vec2::new(1.0, 0.0),
            win_damage: None,
            sleb_sfx_played: false,
        }
    }
}

#[derive(Clone, Debug)]
struct ParryFlash {
    pos: Vec2,
    timer: f32,
    max_timer: f32,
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
    attack_is_heavy: bool,
    combo_hits_left: u8,
    counter_pending: bool,
    stun_timer: f32,
    posture_regen_delay: f32,
    dash_timer: f32,
    dash_cd: f32,
    dash_dir: Vec2,
    iframe_timer: f32,
    attack_hit_applied: bool,
    attack_posture_mult: f32,
    teoni_phase: u8,
    teoni_attack: u8,
    teoni_flurry_left: u8,
    teoni_next_atk_idx: u8,
    teoni_cyclone_tick: f32,
    teoni_barrage_left: u8,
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
    sun_burning: bool,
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
    element: u8, // 0=steel, 1=water, 2=fire, 3=heavy crimson, 4=boss whip, 5=demon normal claw, 6=demon heavy claw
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
    color: [u8; 3],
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
    telegraph_glint: u8, // 0 = none, 1 = red pinpoint (normal, 0.2s prior), 2 = orange pinpoint (heavy, 0.4s prior); Night-Only (<06:00)
    threat_aura: f32,    // 0.0 (weak/equal) -> 1.0 (much stronger than Tanjiro) animated purple aura opacity
    sun_burning: bool,   // Burning in post-06:00 sunrise light (cannot attack)
    vib_x: f32,
    vib_y: f32,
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
    phase: u8,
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
    player_vib_x: f32,
    player_vib_y: f32,
    player_facing: u8,
    player_moving: bool,
    player_anim: f32,
    attack_active: bool,
    aim_x: f32,
    aim_y: f32,
    move_dir_x: f32,
    move_dir_y: f32,
    hp: f32,
    max_hp: f32,
    sp: f32,
    max_sp: f32,
    posture: f32,
    max_posture: f32,
    posture_regen_delay: f32,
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
    constant_flux_max_duration: f32,
    constant_flux_angle: f32,
    constant_flux_target_id: Option<u32>,
    hinokami_timer: f32,
    hinokami_max_duration: f32,
    is_spotted: bool,

    // Combat, Execution, Struggle, Stealth & Boss
    exec_stage: u8,
    died_during_boss: bool,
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
    cd_r: f32,
    cd_r_max: f32,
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
    bridges: Vec<Bridge>,
    props: Vec<WorldProp>,
    lanterns: Vec<Lantern>,
    canopies: Vec<CanopyProp>,
    torii: [f32; 2],
    frozen_lake_center: [f32; 2],
}

fn generate_fujikasane_forest() -> (
    Vec<u8>,
    Vec<Building>,
    Vec<Bridge>,
    Vec<WorldProp>,
    Vec<Lantern>,
    Vec<CanopyProp>,
    Vec<MedicinalHerb>,
    [f32; 2],
    [f32; 2],
) {
    let mut tiles = vec![TILE_GRASS; MAP_W * MAP_H];
    let mut rng = Rng::new(0xF011_CA5A_1920);

    let set = |grid: &mut [u8], x: usize, y: usize, v: u8| {
        if x < MAP_W && y < MAP_H {
            grid[y * MAP_W + x] = v;
        }
    };

    // 1. Thick Mountain Perimeter Forest Border (4 tiles thick)
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            if x < 4 || y < 4 || x >= MAP_W - 4 || y >= MAP_H - 4 {
                set(&mut tiles, x, y, TILE_WALL);
            }
        }
    }

    // 2. Cramped, Claustrophobic Organic Forest Thickets (dense winding pockets instead of open boxy squares!)
    for y in 4..(MAP_H - 4) {
        for x in 4..(MAP_W - 4) {
            let fx = x as f32;
            let fy = y as f32;
            // Multi-frequency organic forest density field
            let n1 = (fx * 0.11 + (fy * 0.07).sin() * 1.6).sin()
                * (fy * 0.10 + (fx * 0.08).cos() * 1.5).cos();
            let n2 = ((fx * 0.23 - fy * 0.19).sin() + (fx * 0.17 + fy * 0.27).cos()) * 0.5;
            let edge_bias = {
                let dx = (fx - SPAWN_TILE_X) / (MAP_W as f32 * 0.5);
                let dy = (fy - SPAWN_TILE_Y) / (MAP_H as f32 * 0.5);
                ((dx * dx + dy * dy).sqrt() - 0.72).max(0.0) * 0.85
            };
            if n1 * 0.65 + n2 * 0.35 + edge_bias > 0.08 {
                set(&mut tiles, x, y, TILE_WALL);
            }
        }
    }

    // Scatter additional gnarled tree/rock thickets for cramped dark-forest silhouette
    for _ in 0..340 {
        let gx = rng.range(6.0, (MAP_W - 8) as f32) as usize;
        let gy = rng.range(6.0, (MAP_H - 8) as f32) as usize;
        let w = (rng.next_u64() % 3 + 2) as usize;
        let h = (rng.next_u64() % 3 + 2) as usize;
        for dy in 0..h {
            for dx in 0..w {
                if (dx == 0 || dx == w - 1) && (dy == 0 || dy == h - 1) && rng.next_f32() < 0.5 {
                    continue;
                }
                set(&mut tiles, gx + dx, gy + dy, TILE_WALL);
            }
        }
    }

    // Helper: Carve organic circle
    let carve_circle = |grid: &mut [u8], cx: i32, cy: i32, r: i32, tile_id: u8| {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    let tx = cx + dx;
                    let ty = cy + dy;
                    if tx >= 5 && ty >= 5 && tx < (MAP_W - 5) as i32 && ty < (MAP_H - 5) as i32 {
                        grid[ty as usize * MAP_W + tx as usize] = tile_id;
                    }
                }
            }
        }
    };

    // Helper: Carve narrow, organic winding mountain dirt trail bordered by tight grassy shoulders
    let carve_winding_trail = |grid: &mut [u8],
                               x0: i32,
                               y0: i32,
                               x1: i32,
                               y1: i32,
                               sway_amp: f32,
                               freq: f32,
                               phase: f32,
                               half_w: i32| {
        let dx_tot = (x1 - x0) as f32;
        let dy_tot = (y1 - y0) as f32;
        let len = (dx_tot * dx_tot + dy_tot * dy_tot).sqrt().max(1.0);
        let perp_x = -dy_tot / len;
        let perp_y = dx_tot / len;
        let steps = (len * 2.2) as i32;
        for s in 0..=steps {
            let t = s as f32 / steps.max(1) as f32;
            let env = (t * PI).sin(); // Pin start & end cleanly at landmarks
            let sway = ((t * PI * freq + phase).sin() * 0.72
                + (t * PI * freq * 2.1 - phase * 0.6).cos() * 0.28)
                * sway_amp
                * env;
            let px = (x0 as f32 + dx_tot * t + perp_x * sway).round() as i32;
            let py = (y0 as f32 + dy_tot * t + perp_y * sway).round() as i32;
            // Tight mossy clearing border (1 tile wider than narrow dirt tread)
            for oy in -(half_w + 1)..=(half_w + 1) {
                for ox in -(half_w + 1)..=(half_w + 1) {
                    let d2 = ox * ox + oy * oy;
                    let tx = px + ox;
                    let ty = py + oy;
                    if tx >= 5 && ty >= 5 && tx < (MAP_W - 5) as i32 && ty < (MAP_H - 5) as i32 {
                        let idx = ty as usize * MAP_W + tx as usize;
                        if d2 <= half_w * half_w {
                            grid[idx] = TILE_PATH;
                        } else if d2 <= (half_w + 1) * (half_w + 1) && grid[idx] == TILE_WALL {
                            grid[idx] = TILE_GRASS;
                        }
                    }
                }
            }
        }
    };

    // 3. Central Wisteria Torii Glade (96, 100) — cozy cramped sanctuary surrounded by ancient trees
    carve_circle(&mut tiles, 96, 100, 9, TILE_GRASS);
    carve_circle(&mut tiles, 96, 100, 6, TILE_PATH);
    carve_circle(&mut tiles, 96, 93, 5, TILE_PATH);

    // 4. Carve Cramped Winding Dirt Trails connecting all 5 landmarks & outer forest loops!
    // Central -> NW Frozen Lake (52, 54)
    carve_winding_trail(&mut tiles, 96, 94, 62, 62, 6.0, 2.2, 0.4, 1);
    // Central -> West Woodcutter's Cabin (48, 108)
    carve_winding_trail(&mut tiles, 92, 100, 48, 110, 5.5, 2.5, 1.1, 1);
    // Central -> East Ruined Mountain Shrine (142, 86)
    carve_winding_trail(&mut tiles, 100, 98, 142, 88, 6.0, 2.0, -0.7, 1);
    // Central -> SE Wisteria Guardhouse (131, 146)
    carve_winding_trail(&mut tiles, 98, 104, 131, 146, 6.5, 2.3, 0.9, 1);
    // Central -> SW Weathered Tea Shed (56, 152)
    carve_winding_trail(&mut tiles, 94, 104, 56, 152, 6.0, 2.4, -1.2, 1);
    // Central -> Northern Wisteria Ridge (96, 32)
    carve_winding_trail(&mut tiles, 96, 92, 96, 32, 6.5, 2.6, 0.3, 1);
    // Northern Ridge -> NE Mossy Watchtower (147, 46)
    carve_winding_trail(&mut tiles, 96, 36, 147, 46, 5.0, 2.0, 1.4, 1);
    // NE Watchtower -> East Ruined Shrine (142, 88)
    carve_winding_trail(&mut tiles, 147, 46, 142, 88, 4.5, 2.0, -0.5, 1);
    // East Shrine -> SE Guardhouse (131, 146)
    carve_winding_trail(&mut tiles, 142, 88, 131, 146, 5.5, 2.1, 0.8, 1);
    // SE Guardhouse -> SW Tea Shed (56, 152)
    carve_winding_trail(&mut tiles, 131, 148, 56, 154, 6.0, 2.4, -0.4, 1);
    // SW Tea Shed -> West Woodcutter's Cabin (48, 110)
    carve_winding_trail(&mut tiles, 56, 150, 48, 110, 5.0, 2.2, 1.3, 1);
    // West Cabin -> Frozen Lake South Shore (52, 66)
    carve_winding_trail(&mut tiles, 48, 104, 52, 66, 4.5, 2.1, -0.9, 1);
    // Frozen Lake East Shore -> Northern Ridge (96, 36)
    carve_winding_trail(&mut tiles, 64, 48, 96, 34, 4.5, 1.8, 0.6, 1);

    // 5. Flowing Mountain Rivers (TILE_WATER = 6, blocking via slide_along_wall + reflections/shimmer!)
    // Main River: NE Mountain Gorge (178, 18) -> winds south of Shrine & Central Torii -> SW Gorge (22, 180)
    let main_river_pts: &[(f32, f32)] = &[
        (178.0, 18.0),
        (164.0, 52.0),
        (158.0, 108.0),
        (138.0, 120.0),
        (112.0, 124.0),
        (82.0, 128.0),
        (76.0, 158.0),
        (46.0, 174.0),
        (20.0, 182.0),
    ];
    let carve_river = |grid: &mut [u8], pts: &[(f32, f32)], half_w: f32| {
        for seg in 0..(pts.len() - 1) {
            let (x0, y0) = pts[seg];
            let (x1, y1) = pts[seg + 1];
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let perp_x = -dy / len;
            let perp_y = dx / len;
            let steps = (len * 2.5) as i32;
            for s in 0..=steps {
                let t = s as f32 / steps.max(1) as f32;
                let meander = (t * PI * 2.0 + seg as f32 * 1.1).sin() * 2.2 * (t * PI).sin();
                let rx = x0 + dx * t + perp_x * meander;
                let ry = y0 + dy * t + perp_y * meander;
                let r_int = (half_w.ceil() as i32) + 1;
                for oy in -r_int..=r_int {
                    for ox in -r_int..=r_int {
                        let tx = rx.round() as i32 + ox;
                        let ty = ry.round() as i32 + oy;
                        if tx >= 4 && ty >= 4 && tx < (MAP_W - 4) as i32 && ty < (MAP_H - 4) as i32 {
                            let d = (ox as f32).hypot(oy as f32);
                            let idx = ty as usize * MAP_W + tx as usize;
                            if d <= half_w {
                                grid[idx] = TILE_WATER;
                            } else if d <= half_w + 1.1 && grid[idx] == TILE_WALL {
                                // Clear narrow muddy riverbank so water edges feel open and natural
                                grid[idx] = TILE_GRASS;
                            }
                        }
                    }
                }
            }
        }
    };
    carve_river(&mut tiles, main_river_pts, 1.85);

    // Secondary Western Mountain Stream: drains Frozen Lake South Shore -> flows between West Cabin & Central Glade -> joins Main River
    let west_stream_pts: &[(f32, f32)] = &[
        (56.0, 66.0),
        (68.0, 86.0),
        (73.0, 104.0),
        (82.0, 128.0),
    ];
    carve_river(&mut tiles, west_stream_pts, 1.35);

    // 6. Walkable 3/4 Wooden Bridges (TILE_BRIDGE = 7) cleanly spanning every trail/river crossing!
    let mut bridges = Vec::new();
    let bridge_specs: &[(usize, usize, usize, usize, bool)] = &[
        // (tx, ty, tw, th, horizontal)
        (67, 98, 11, 3, true),   // West Stream Bridge: Central Glade <-> Woodcutter's Cabin
        (106, 117, 4, 12, false), // South-East River Bridge: Central Glade <-> Wisteria Guardhouse
        (78, 121, 4, 12, false), // South-West River Bridge: Central Glade <-> Weathered Tea Shed
        (134, 114, 4, 12, false), // East River Bridge: Ruined Mountain Shrine <-> Wisteria Guardhouse
        (70, 151, 11, 3, true),   // Southern Loop Bridge: Tea Shed <-> Wisteria Guardhouse
        (156, 44, 12, 3, true),  // Northeast Gorge Bridge: near Mossy Watchtower
    ];
    for &(bx, by, bw, bh, horizontal) in bridge_specs {
        for dy in 0..bh {
            for dx in 0..bw {
                let tx = bx + dx;
                let ty = by + dy;
                if tx < MAP_W - 4 && ty < MAP_H - 4 {
                    set(&mut tiles, tx, ty, TILE_BRIDGE);
                }
            }
        }
        // Guarantee clear walkable dirt approaches at BOTH ends of every bridge!
        if horizontal {
            for dy in 0..bh {
                for pad in 1..=4 {
                    if bx >= pad {
                        set(&mut tiles, bx - pad, by + dy, TILE_PATH);
                    }
                    if bx + bw + pad - 1 < MAP_W - 4 {
                        set(&mut tiles, bx + bw + pad - 1, by + dy, TILE_PATH);
                    }
                }
            }
        } else {
            for dx in 0..bw {
                for pad in 1..=4 {
                    if by >= pad {
                        set(&mut tiles, bx + dx, by - pad, TILE_PATH);
                    }
                    if by + bh + pad - 1 < MAP_H - 4 {
                        set(&mut tiles, bx + dx, by + bh + pad - 1, TILE_PATH);
                    }
                }
            }
        }
        bridges.push(Bridge {
            x: bx as f32 * TILE_SIZE,
            y: by as f32 * TILE_SIZE,
            w: bw as f32 * TILE_SIZE,
            h: bh as f32 * TILE_SIZE,
            horizontal,
        });
    }
    // Short guaranteed dirt connectors linking bridgeheads cleanly into adjacent main trails
    carve_winding_trail(&mut tiles, 78, 99, 92, 100, 1.5, 1.0, 0.0, 1);
    carve_winding_trail(&mut tiles, 66, 99, 48, 108, 2.0, 1.2, 0.4, 1);
    carve_winding_trail(&mut tiles, 108, 116, 98, 104, 1.5, 1.0, 0.2, 1);
    carve_winding_trail(&mut tiles, 108, 130, 130, 145, 2.0, 1.2, -0.3, 1);
    carve_winding_trail(&mut tiles, 80, 120, 94, 104, 1.5, 1.0, 0.1, 1);
    carve_winding_trail(&mut tiles, 80, 134, 56, 152, 2.0, 1.3, 0.5, 1);
    carve_winding_trail(&mut tiles, 136, 113, 142, 88, 1.8, 1.0, -0.2, 1);
    carve_winding_trail(&mut tiles, 136, 127, 131, 144, 1.5, 1.0, 0.3, 1);

    // 7. Frozen Lake Landmark (Tile 2 — Preserves Momentum & Velocity Interpolation!)
    let lake_cx = 52i32;
    let lake_cy = 54i32;
    for dy in -13..=13 {
        for dx in -17..=17 {
            let nx = dx as f32 / 16.0;
            let ny = dy as f32 / 12.0;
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
    // Central mossy stone islet in Frozen Lake
    for dy in -1..=1 {
        for dx in -1..=1 {
            set(&mut tiles, (lake_cx + dx) as usize, (lake_cy + dy) as usize, TILE_WALL);
        }
    }
    carve_circle(&mut tiles, lake_cx + 12, lake_cy + 10, 4, TILE_PATH);

    // 8. Five Distinct 3/4 Enterable Forest Structures (with Roof Fade AABBs + Porch/Steps!)
    let mut buildings = Vec::new();
    let building_specs: &[(u8, u8, &str, usize, usize, usize, usize)] = &[
        (1, 0, "Woodcutter's Cabin", 43, 102, 10, 8),
        (2, 1, "Ruined Mountain Shrine", 136, 78, 12, 9),
        (3, 2, "Wisteria Guardhouse", 126, 138, 10, 8),
        (4, 3, "Weathered Tea Shed", 51, 146, 9, 7),
        (5, 4, "Mossy Watchtower Cottage", 142, 38, 10, 8),
    ];

    for &(id, style, name, bx, by, bw, bh) in building_specs {
        // Clear cramped courtyard around each building so walls, eaves, and porches are navigable
        for y in (by.saturating_sub(3))..=(by + bh + 3).min(MAP_H - 5) {
            for x in (bx.saturating_sub(3))..=(bx + bw + 3).min(MAP_W - 5) {
                let t = tiles[y * MAP_W + x];
                if t == TILE_WALL || t == TILE_WATER {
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
        // Front south doorway + dirt threshold porch
        let door_tx = bx + bw / 2 - 1;
        set(&mut tiles, door_tx, by + bh - 1, TILE_FLOOR);
        set(&mut tiles, door_tx + 1, by + bh - 1, TILE_FLOOR);
        set(&mut tiles, door_tx, by + bh, TILE_PATH);
        set(&mut tiles, door_tx + 1, by + bh, TILE_PATH);
        set(&mut tiles, door_tx, by + bh + 1, TILE_PATH);
        set(&mut tiles, door_tx + 1, by + bh + 1, TILE_PATH);

        // Side entrance doorway
        let side_y = by + bh / 2 - 1;
        let side_x = if bx < 96 { bx + bw - 1 } else { bx };
        set(&mut tiles, side_x, side_y, TILE_FLOOR);
        set(&mut tiles, side_x, side_y + 1, TILE_FLOOR);

        buildings.push(Building {
            id,
            name: name.to_string(),
            style,
            interior_x: (bx + 1) as f32 * TILE_SIZE,
            interior_y: (by + 1) as f32 * TILE_SIZE,
            interior_w: (bw - 2) as f32 * TILE_SIZE,
            interior_h: (bh - 2) as f32 * TILE_SIZE,
            roof_x: bx as f32 * TILE_SIZE,
            roof_y: by as f32 * TILE_SIZE,
            roof_w: bw as f32 * TILE_SIZE,
            roof_h: bh as f32 * TILE_SIZE,
            door_x: door_tx as f32 * TILE_SIZE,
            door_w: 2.0 * TILE_SIZE,
            roof_alpha: 1.0,
        });
    }

    // 9. Scattered Walkable Rain Puddles (TILE_PUDDLE = 8) along damp trails & clearings
    for _ in 0..78 {
        let px = rng.range(10.0, (MAP_W - 10) as f32) as usize;
        let py = rng.range(10.0, (MAP_H - 10) as f32) as usize;
        let base_t = tiles[py * MAP_W + px];
        if base_t != TILE_PATH && base_t != TILE_GRASS {
            continue;
        }
        // Keep exact spawn tile dry, allow puddles right nearby in the glade so reflections are immediately visible!
        if (px as f32 - SPAWN_TILE_X).abs() < 2.0 && (py as f32 - SPAWN_TILE_Y).abs() < 2.0 {
            continue;
        }
        let pw = (rng.next_u64() % 2 + 1) as usize;
        let ph = (rng.next_u64() % 2 + 1) as usize;
        for dy in 0..ph {
            for dx in 0..pw {
                let tx = px + dx;
                let ty = py + dy;
                if tx < MAP_W - 6 && ty < MAP_H - 6 {
                    let t = tiles[ty * MAP_W + tx];
                    if t == TILE_PATH || t == TILE_GRASS {
                        set(&mut tiles, tx, ty, TILE_PUDDLE);
                    }
                }
            }
        }
    }
    // Guarantee atmospheric rain puddles near the Central Torii Glade so reflections & shimmer shine right at start!
    set(&mut tiles, 92, 102, TILE_PUDDLE);
    set(&mut tiles, 93, 102, TILE_PUDDLE);
    set(&mut tiles, 92, 103, TILE_PUDDLE);
    set(&mut tiles, 100, 96, TILE_PUDDLE);
    set(&mut tiles, 101, 96, TILE_PUDDLE);

    // 10. Central Wisteria Torii Gate Pillars (94, 93) & (98, 93)
    set(&mut tiles, 94, 93, TILE_WALL);
    set(&mut tiles, 98, 93, TILE_WALL);
    let torii = [96.5 * TILE_SIZE, 93.5 * TILE_SIZE];

    // 11. Stone & Wisteria Lanterns guiding the narrow trails, bridges & shrines
    let lanterns = vec![
        // Central Wisteria Torii Glade
        Lantern { x: 93.5 * TILE_SIZE, y: 95.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 99.5 * TILE_SIZE, y: 95.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 91.5 * TILE_SIZE, y: 104.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 101.5 * TILE_SIZE, y: 104.5 * TILE_SIZE, kind: 1 },
        // West Stream Bridge & Woodcutter's Cabin
        Lantern { x: 78.5 * TILE_SIZE, y: 98.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 68.5 * TILE_SIZE, y: 98.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 47.5 * TILE_SIZE, y: 111.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 48.0 * TILE_SIZE, y: 105.5 * TILE_SIZE, kind: 0 },
        // NW Trail & Frozen Lake Shore
        Lantern { x: 78.5 * TILE_SIZE, y: 74.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 63.5 * TILE_SIZE, y: 63.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 42.5 * TILE_SIZE, y: 62.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 64.5 * TILE_SIZE, y: 46.5 * TILE_SIZE, kind: 1 },
        // East Trail & Ruined Mountain Shrine
        Lantern { x: 118.5 * TILE_SIZE, y: 94.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 141.5 * TILE_SIZE, y: 88.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 141.5 * TILE_SIZE, y: 82.5 * TILE_SIZE, kind: 1 },
        // South River Bridges & Wisteria Guardhouse
        Lantern { x: 108.0 * TILE_SIZE, y: 116.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 130.5 * TILE_SIZE, y: 147.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 131.0 * TILE_SIZE, y: 141.5 * TILE_SIZE, kind: 1 },
        // SW River Bridge & Weathered Tea Shed
        Lantern { x: 80.0 * TILE_SIZE, y: 120.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 55.5 * TILE_SIZE, y: 154.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 70.5 * TILE_SIZE, y: 151.5 * TILE_SIZE, kind: 1 },
        // Northern Ridge & NE Mossy Watchtower
        Lantern { x: 96.5 * TILE_SIZE, y: 62.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 96.5 * TILE_SIZE, y: 36.5 * TILE_SIZE, kind: 1 },
        Lantern { x: 146.5 * TILE_SIZE, y: 47.5 * TILE_SIZE, kind: 0 },
        Lantern { x: 156.5 * TILE_SIZE, y: 44.5 * TILE_SIZE, kind: 0 },
    ];

    // 12. Medicinal Forest Herbs at Landmarks
    let herb_coords: &[(f32, f32)] = &[
        (91.5, 99.5),   // West of Central Torii Glade
        (47.5, 106.5),  // Inside Woodcutter's Cabin
        (64.5, 65.5),   // Frozen Lake South Shore
        (39.5, 52.5),   // Frozen Lake West Bank
        (141.5, 82.5),  // Inside Ruined Mountain Shrine
        (131.5, 142.5), // Inside Wisteria Guardhouse
        (55.5, 149.5),  // Inside Weathered Tea Shed
        (147.5, 42.5),  // Inside Mossy Watchtower Cottage
        (96.5, 38.5),   // Northern Wisteria Ridge
        (110.5, 132.5), // Southern Riverbank Glade
    ];
    let mut herbs = Vec::new();
    for (idx, &(hx, hy)) in herb_coords.iter().enumerate() {
        let tx = hx as usize;
        let ty = hy as usize;
        let t = tiles[ty * MAP_W + tx];
        if t == TILE_WALL || t == TILE_WATER {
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

    // Helper to avoid placing forest tree props on top of buildings or Torii pillars
    let is_building_or_torii = |tx: usize, ty: usize| -> bool {
        if (tx == 94 || tx == 98) && ty == 93 {
            return true;
        }
        let wx = tx as f32 * TILE_SIZE + 8.0;
        let wy = ty as f32 * TILE_SIZE + 8.0;
        buildings.iter().any(|b| {
            wx >= b.roof_x - 8.0
                && wx <= b.roof_x + b.roof_w + 8.0
                && wy >= b.roof_y - 8.0
                && wy <= b.roof_y + b.roof_h + 10.0
        })
    };

    // 13. Rich Y-Sorted 3/4 World Props (5 Varied Trees + Bushes, Tall Grass, Fallen Logs, Boulders, Crates, Pebbles)
    let mut props = Vec::new();
    for ty in 3..(MAP_H - 3) {
        for tx in 3..(MAP_W - 3) {
            let t = tiles[ty * MAP_W + tx];
            if is_building_or_torii(tx, ty) {
                continue;
            }
            let h = ((tx as u64).wrapping_mul(73856093) ^ (ty as u64).wrapping_mul(19349663) ^ 0x5A17)
                & 0xFFFF_FFFF;

            if t == TILE_WALL {
                // Lake central islet gets mossy boulders instead of giant trees
                if (tx as i32 - lake_cx).abs() <= 2 && (ty as i32 - lake_cy).abs() <= 2 {
                    if tx as i32 == lake_cx && ty as i32 == lake_cy {
                        props.push(WorldProp {
                            x: (tx as f32 + 0.5) * TILE_SIZE,
                            y: (ty as f32 + 0.85) * TILE_SIZE,
                            kind: 8, // Mossy Boulder
                            variant: 0,
                            flip_x: false,
                        });
                    }
                    continue;
                }

                // Check if this wall tile borders walkable space (forest edge gets lush varied trees!)
                let borders_open = tiles[(ty - 1) * MAP_W + tx] != TILE_WALL
                    || tiles[(ty + 1) * MAP_W + tx] != TILE_WALL
                    || tiles[ty * MAP_W + (tx - 1)] != TILE_WALL
                    || tiles[ty * MAP_W + (tx + 1)] != TILE_WALL;

                // Staggered organic placement so tree trunks overlap naturally in 3/4 without noisy grid alignment
                let keep_prob = if borders_open {
                    (tx + ty) % 2 == 0 || (h % 5 == 0)
                } else {
                    (tx % 2 == 0 && ty % 2 == 0) || (h % 7 == 0)
                };
                if !keep_prob {
                    continue;
                }

                let jx = ((h % 9) as f32 - 4.0) * 0.7;
                let jy = (((h >> 4) % 7) as f32 - 3.0) * 0.6;
                let px = (tx as f32 + 0.5) * TILE_SIZE + jx;
                let py = (ty as f32 + 0.88) * TILE_SIZE + jy;

                // Occasional mossy boulder embedded in forest thickets
                let roll = h % 100;
                let kind = if roll < 9 {
                    8 // Mossy Boulder
                } else if roll < 22 {
                    0 // Short Sapling
                } else if roll < 48 {
                    1 // Medium Mountain Pine
                } else if roll < 72 {
                    2 // Tall Ancient Cedar
                } else if roll < 88 {
                    3 // Wide Gnarled Oak
                } else {
                    4 // Wisteria Tree!
                };

                props.push(WorldProp {
                    x: px,
                    y: py,
                    kind,
                    variant: ((h >> 8) % 3) as u8,
                    flip_x: ((h >> 12) & 1) == 1,
                });
            } else if t == TILE_GRASS {
                // Forest ground details: bushes, tall grass clusters, fallen logs, pebbles along edges!
                let near_wall = tiles[(ty - 1) * MAP_W + tx] == TILE_WALL
                    || tiles[(ty + 1) * MAP_W + tx] == TILE_WALL
                    || tiles[ty * MAP_W + (tx - 1)] == TILE_WALL
                    || tiles[ty * MAP_W + (tx + 1)] == TILE_WALL;
                let near_water = tiles[(ty - 1) * MAP_W + tx] == TILE_WATER
                    || tiles[(ty + 1) * MAP_W + tx] == TILE_WATER
                    || tiles[ty * MAP_W + (tx - 1)] == TILE_WATER
                    || tiles[ty * MAP_W + (tx + 1)] == TILE_WATER;

                let px = (tx as f32 + 0.5) * TILE_SIZE + ((h % 7) as f32 - 3.0);
                let py = (ty as f32 + 0.80) * TILE_SIZE + (((h >> 3) % 5) as f32 - 2.0);

                if near_wall && h % 7 == 0 {
                    let kind = match (h >> 6) % 5 {
                        0 | 1 => 5, // Dense Bush
                        2 => 7,     // Fallen Broken Log
                        3 => 6,     // Tall Grass Cluster
                        _ => 10,    // Pebbles & Forest Debris
                    };
                    props.push(WorldProp {
                        x: px,
                        y: py,
                        kind,
                        variant: ((h >> 10) % 3) as u8,
                        flip_x: ((h >> 13) & 1) == 1,
                    });
                } else if near_water && h % 6 == 0 {
                    props.push(WorldProp {
                        x: px,
                        y: py,
                        kind: if (h >> 5) % 2 == 0 { 6 } else { 10 }, // Riverbank reeds or pebbles
                        variant: ((h >> 9) % 3) as u8,
                        flip_x: ((h >> 12) & 1) == 1,
                    });
                } else if h % 23 == 0 {
                    props.push(WorldProp {
                        x: px,
                        y: py,
                        kind: if (h >> 7) % 3 == 0 { 6 } else { 10 },
                        variant: ((h >> 11) % 3) as u8,
                        flip_x: ((h >> 14) & 1) == 1,
                    });
                }
            } else if t == TILE_PATH && h % 29 == 0 {
                // Sparse trail pebbles & forest debris
                props.push(WorldProp {
                    x: (tx as f32 + 0.5) * TILE_SIZE + ((h % 7) as f32 - 3.0),
                    y: (ty as f32 + 0.72) * TILE_SIZE,
                    kind: 10,
                    variant: ((h >> 8) % 3) as u8,
                    flip_x: ((h >> 12) & 1) == 1,
                });
            }
        }
    }

    // Place wooden porch crates / split-rail fences beside each of the 5 buildings for lived-in 3/4 detail
    for b in &buildings {
        props.push(WorldProp {
            x: b.roof_x + 12.0,
            y: b.roof_y + b.roof_h + 7.0,
            kind: 9, // Wooden Crate / Fence
            variant: b.style % 3,
            flip_x: false,
        });
        props.push(WorldProp {
            x: b.roof_x + b.roof_w - 12.0,
            y: b.roof_y + b.roof_h + 7.0,
            kind: 9,
            variant: (b.style + 1) % 3,
            flip_x: true,
        });
    }

    // 14. Layer 3 Overhead Tree Canopies (1.22x Parallax — expanded across 192x192 forest)
    let mut canopies = Vec::new();
    for _ in 0..175 {
        let cx = rng.range(96.0, WORLD_W - 96.0);
        let cy = rng.range(96.0, WORLD_H - 96.0);
        let d_lake = Vec2::new(cx, cy)
            .sub(Vec2::new(lake_cx as f32 * TILE_SIZE, lake_cy as f32 * TILE_SIZE))
            .norm();
        if d_lake < 210.0 {
            continue;
        }
        let over_building = buildings.iter().any(|b| {
            cx >= b.roof_x - 36.0
                && cx <= b.roof_x + b.roof_w + 36.0
                && cy >= b.roof_y - 36.0
                && cy <= b.roof_y + b.roof_h + 36.0
        });
        if over_building {
            continue;
        }
        let d_spawn = Vec2::new(cx, cy)
            .sub(Vec2::new(SPAWN_TILE_X * TILE_SIZE, SPAWN_TILE_Y * TILE_SIZE))
            .norm();
        if d_spawn < 120.0 {
            continue;
        }
        // Only place overhead canopy silhouettes near dense forest wall zones
        let tx = (cx / TILE_SIZE).clamp(0.0, (MAP_W - 1) as f32) as usize;
        let ty = (cy / TILE_SIZE).clamp(0.0, (MAP_H - 1) as f32) as usize;
        if tiles[ty * MAP_W + tx] != TILE_WALL {
            continue;
        }
        canopies.push(CanopyProp {
            x: cx,
            y: cy,
            radius: rng.range(26.0, 44.0),
            kind: if rng.next_f32() < 0.30 { 1 } else { 0 },
        });
    }

    let lake_center = [lake_cx as f32 * TILE_SIZE, lake_cy as f32 * TILE_SIZE];
    (tiles, buildings, bridges, props, lanterns, canopies, herbs, torii, lake_center)
}

fn is_wall_only_tiles(tiles: &[u8], px: f32, py: f32) -> bool {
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
    let t = tiles[ty * MAP_W + tx];
    // Both forest walls/cliffs/building walls AND flowing rivers (TILE_WATER) block walking via slide_along_wall!
    t == TILE_WALL || t == TILE_WATER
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
    // Update 1 Section 2.1: +10 seconds added across all active & ultimate skill cooldowns!
    match skill_id {
        1 => 13.4,
        2 => 14.8,
        3 => 18.5,
        4 => 15.2,
        5 => 17.2,
        6 => 17.8,
        7 | 8 => ULT_COOLDOWN_SEC,
        _ => 11.0,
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
    // Seamless 192x192 Cramped Winding Mount Fujikasane Open World
    tiles: Vec<u8>,
    buildings: Vec<Building>,
    bridges: Vec<Bridge>,
    props: Vec<WorldProp>,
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
    move_dir: Vec2, // Strict WASD movement unit vector for Minimap directional triangle (Section 4.2)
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
    posture_regen_delay: f32, // Strict 5.0s delay after attacking/dashing/blocking/hit (Section 2.2)
    ult: f32,
    has_light_item: bool,
    dash_timer: f32,
    dash_attack_window: f32,
    dash_dir: Vec2,
    cd_dash: f32,
    player_dash_spam_count: u8,
    player_dash_spam_timer: f32,
    iframe_timer: f32,
    hurt_flash: f32,
    combo_step: u8,
    heavy_combo_step: u8,
    attack_timer: f32,
    attack_swing_anim: f32,
    pending_attack: Option<PendingPlayerAttack>,
    combo_reset_timer: f32,
    rhythm_window_timer: f32,
    lock_on_id: Option<u32>,

    // Active Skills & Cooldowns
    cd_q: f32,
    cd_q_max: f32,
    cd_e: f32,
    cd_e_max: f32,
    cd_r: f32,
    cd_r_max: f32,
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
    constant_flux_target_id: Option<u32>,
    hinokami_timer: f32,

    // Cinematic Execution, Struggle, Stealth, 30s Non-Interaction Escalation & Teoni Boss
    cinematic_timer: f32,
    cam_zoom: f32,
    cam_focus: Vec2,
    cinematic_grade: f32,
    exec_state: ExecutionState,
    parry_flashes: Vec<ParryFlash>,
    struggle: StruggleState,
    stealth_thread: StealthThread,
    camp_anchor: Vec2,
    camp_timer: f32,
    anti_camp_waves: u32,
    teoni_spawned: bool,
    teoni_defeated: bool,
    died_during_boss: bool,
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
        let (tiles, buildings, bridges, props, lanterns, canopies, herbs, torii, frozen_lake_center) =
            generate_fujikasane_forest();
        let spawn = Vec2::new(SPAWN_TILE_X * TILE_SIZE, SPAWN_TILE_Y * TILE_SIZE);

        let mut engine = Self {
            tiles,
            buildings,
            bridges,
            props,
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
            move_dir: Vec2::new(0.0, -1.0),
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
            posture_regen_delay: 0.0,
            ult: 20.0,
            has_light_item: false,
            dash_timer: 0.0,
            dash_attack_window: 0.0,
            dash_dir: Vec2::new(0.0, -1.0),
            cd_dash: 0.0,
            player_dash_spam_count: 0,
            player_dash_spam_timer: 0.0,
            iframe_timer: 0.0,
            hurt_flash: 0.0,
            combo_step: 0,
            heavy_combo_step: 0,
            attack_timer: 0.0,
            attack_swing_anim: 0.0,
            pending_attack: None,
            combo_reset_timer: 0.0,
            rhythm_window_timer: 0.0,
            lock_on_id: None,
            cd_q: 0.0,
            cd_q_max: 13.4,
            cd_e: 0.0,
            cd_e_max: 14.8,
            cd_r: 0.0,
            cd_r_max: ULT_COOLDOWN_SEC,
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
            constant_flux_target_id: None,
            hinokami_timer: 0.0,
            cinematic_timer: 0.0,
            cam_zoom: 1.0,
            cam_focus: spawn,
            cinematic_grade: 0.0,
            exec_state: ExecutionState::default(),
            parry_flashes: Vec::new(),
            struggle: StruggleState::default(),
            stealth_thread: StealthThread::default(),
            camp_anchor: spawn,
            camp_timer: 0.0,
            anti_camp_waves: 0,
            teoni_spawned: false,
            teoni_defeated: false,
            died_during_boss: false,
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
                self.player_pos = Vec2::new(SPAWN_TILE_X * TILE_SIZE, SPAWN_TILE_Y * TILE_SIZE);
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
            bridges: self.bridges.clone(),
            props: self.props.clone(),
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
            self.player_pos = Vec2::new(SPAWN_TILE_X * TILE_SIZE, SPAWN_TILE_Y * TILE_SIZE);
        }
        self.player_vel = Vec2::new(0.0, 0.0);
        self.hp = self.max_hp();
        self.sp = self.max_sp();
        self.posture = 10.0;
        self.posture_regen_delay = 0.0;
        self.ult = 20.0;
        self.has_light_item = false;
        self.dash_timer = 0.0;
        self.dash_attack_window = 0.0;
        self.cd_dash = 0.0;
        self.player_dash_spam_count = 0;
        self.player_dash_spam_timer = 0.0;
        self.iframe_timer = 0.5;
        self.hurt_flash = 0.0;
        self.combo_step = 0;
        self.heavy_combo_step = 0;
        self.attack_timer = 0.0;
        self.attack_swing_anim = 0.0;
        self.pending_attack = None;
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
        self.cd_r = 0.0;
        self.water_wheel_timer = 0.0;
        self.flowing_dance_timer = 0.0;
        self.pending_tides.clear();
        self.whirlpool_timer = 0.0;
        self.constant_flux_timer = 0.0;
        self.constant_flux_target_id = None;
        self.move_dir = Vec2::new(0.0, -1.0);
        self.hinokami_timer = 0.0;
        self.cinematic_timer = 0.0;
        self.cam_zoom = 1.0;
        self.cam_focus = self.player_pos;
        self.cinematic_grade = 0.0;
        self.exec_state = ExecutionState::default();
        self.parry_flashes.clear();
        self.struggle = StruggleState::default();
        self.stealth_thread = StealthThread::default();
        self.camp_anchor = self.player_pos;
        self.camp_timer = 0.0;
        self.anti_camp_waves = 0;
        self.teoni_spawned = false;
        self.teoni_defeated = false;
        self.died_during_boss = false;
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

        // Populate expanded 192x192 Mount Fujikasane Forest with 3 encounter personalities (Ambusher, Watcher, Unaware Patrol)
        // All initial demons kept > 165px from Central Torii Spawn (96, 100) so entry is calm and clean!
        let world_patrols: &[(u8, u8, (f32, f32), (f32, f32))] = &[
            // North & NW Winding Trail toward Frozen Lake
            (DEMON_NORMAL, PERS_PATROL, (84.0, 82.0), (76.0, 74.0)),
            (DEMON_NORMAL, PERS_WATCHER, (112.0, 94.0), (120.0, 94.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (96.0, 72.0), (96.0, 56.0)),
            // West Bridge & Woodcutter's Cabin
            (DEMON_NORMAL, PERS_PATROL, (62.0, 102.0), (54.0, 108.0)),
            (DEMON_SWIFT, PERS_PATROL, (48.0, 94.0), (48.0, 82.0)),
            (DEMON_BRUTE, PERS_WATCHER, (40.0, 112.0), (48.0, 118.0)),
            // Frozen Lake Shore (NW)
            (DEMON_NORMAL, PERS_PATROL, (64.0, 58.0), (66.0, 46.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (52.0, 68.0), (42.0, 64.0)),
            (DEMON_BRUTE, PERS_PATROL, (52.0, 38.0), (64.0, 40.0)),
            // East Trail & Ruined Mountain Shrine
            (DEMON_NORMAL, PERS_WATCHER, (128.0, 90.0), (144.0, 90.0)),
            (DEMON_BRUTE, PERS_PATROL, (142.0, 98.0), (136.0, 108.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (148.0, 72.0), (142.0, 62.0)),
            // South River Crossings & Wisteria Guardhouse (SE)
            (DEMON_NORMAL, PERS_PATROL, (114.0, 134.0), (124.0, 144.0)),
            (DEMON_SWIFT, PERS_PATROL, (138.0, 148.0), (146.0, 138.0)),
            // SW Weathered Tea Shed & Southern Trail
            (DEMON_NORMAL, PERS_PATROL, (64.0, 148.0), (54.0, 158.0)),
            (DEMON_BRUTE, PERS_WATCHER, (84.0, 146.0), (96.0, 152.0)),
            // Northern Ridge & NE Mossy Watchtower Cottage
            (DEMON_BRUTE, PERS_WATCHER, (96.0, 38.0), (108.0, 38.0)),
            (DEMON_SWIFT, PERS_AMBUSHER, (134.0, 42.0), (146.0, 50.0)),
        ];

        for &(kind, pers, (ax, ay), (bx, by)) in world_patrols {
            // Find nearest safe walkable tile around the patrol anchor so every demon spawns cleanly on winding trails!
            let mut p1 = Vec2::new(ax * TILE_SIZE, ay * TILE_SIZE);
            if self.hits_wall(p1.x, p1.y) {
                'search: for rad in 1..=6i32 {
                    for oy in -rad..=rad {
                        for ox in -rad..=rad {
                            let cand = Vec2::new((ax + ox as f32) * TILE_SIZE, (ay + oy as f32) * TILE_SIZE);
                            if !self.hits_wall(cand.x, cand.y) {
                                p1 = cand;
                                break 'search;
                            }
                        }
                    }
                }
            }
            let p2 = Vec2::new(bx * TILE_SIZE, by * TILE_SIZE);
            if !self.hits_wall(p1.x, p1.y) {
                self.spawn_demon_at(kind, pers, p1, p2);
            }
        }
    }

    /// Boss Death Checkpoint (Section 2.4): restart at 04:00 (1 in-game hour before Teoni appears!)
    pub fn restart_before_boss(&mut self) {
        self.start_world(true);
        self.game_minutes = BOSS_CHECKPOINT_MIN;
        self.died_during_boss = false;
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
        self.game_minutes = minutes.clamp(0.0, MORNING_COMPLETE_MIN);
    }

    pub fn set_ult(&mut self, val: f32) {
        self.ult = val.clamp(0.0, 100.0);
    }

    pub fn get_hinokami_duration(&self) -> f32 {
        self.hinokami_duration()
    }

    pub fn get_constant_flux_duration(&self) -> f32 {
        self.constant_flux_duration()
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
            // Dual input: RMB also drives Neck-Cutting Struggle clash!
            if self.struggle.active && !self.paused && self.stage_status == 0 {
                self.handle_struggle_click();
            }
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
            &format!("+{}", heal as i32),
            "#5ce09e",
            false,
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
        if self.paused
            || self.stage_status != 0
            || self.struggle.active
            || self.exec_state.stage != EXEC_NONE
            || self.player_stun_timer > 0.0
        {
            return;
        }
        // Neutral-state rule: cannot dash mid-attack or mid-dash
        if self.attack_timer > 0.0
            || self.pending_attack.is_some()
            || self.dash_timer > 0.0
            || self.water_wheel_timer > 0.0
        {
            return;
        }
        let sp_cost = 18.0;
        if self.cd_dash > 0.0 || self.sp < sp_cost {
            return;
        }
        self.sp -= sp_cost;
        self.posture_regen_delay = 5.0; // Section 2.2: dashing resets 5-second posture recovery delay!
        self.guard_held = false;
        self.parry_window_timer = 0.0;

        // Track consecutive player dashes for Anti-Dash-Spam Enemy Pursuit (Section 2.3)
        self.player_dash_spam_count = self.player_dash_spam_count.saturating_add(1);
        self.player_dash_spam_timer = 2.4;

        let input = self.read_input_vec();
        self.dash_dir = if input.norm() > 0.0 {
            input.normalize()
        } else {
            self.aim_dir.normalize()
        };
        if self.dash_dir.norm() < 1e-4 {
            self.dash_dir = Vec2::new(1.0, 0.0);
        }
        self.dash_timer = 0.20;
        self.dash_attack_window = 0.36; // Enables Dash-Light (1.5x) & Dash-Heavy (3.0x) without stopping dash momentum!
        self.cd_dash = (0.62 * self.cdr_mult()).max(0.32);
        self.iframe_timer = self
            .iframe_timer
            .max(0.24 + self.stats.agility as f32 * 0.015);
        self.pending_sfx.push("dodge".to_string());

        // Tanjiro haori palette dash particles (NO hardcoded blue, NO evade ULT gain!)
        let trail_col = if self.hinokami_timer > 0.0 {
            [255, 132, 42, 225]
        } else {
            [46, 158, 114, 215]
        };
        for _ in 0..8 {
            let jitter = Vec2::new(self.rng.range(-45.0, 45.0), self.rng.range(-45.0, 45.0));
            let v = self.dash_dir.scale(-70.0).add(jitter);
            self.particles.push(Particle {
                pos: self.player_pos,
                vel: v,
                size: 2.0,
                color: trail_col,
                emissive: self.hinokami_timer > 0.0,
                life: 0.25,
                max_life: 0.25,
            });
        }
    }

    pub fn trigger_skill_slot(&mut self, slot: u8) {
        if self.paused
            || self.stage_status != 0
            || self.struggle.active
            || self.exec_state.stage != EXEC_NONE
            || self.player_stun_timer > 0.0
        {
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
            if !is_ultimate_skill(id) || self.ult < 100.0 || self.cd_r > 0.0 {
                return;
            }
            self.ult = 0.0;
            self.cd_r = ULT_COOLDOWN_SEC;
            self.cd_r_max = ULT_COOLDOWN_SEC;
            self.posture_regen_delay = 5.0;
            self.attack_swing_anim = 0.28;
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
            self.posture_regen_delay = 5.0;
            self.attack_swing_anim = 0.25;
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

    /// Upgrade an unlocked Breathing Art (Lv. 1 -> Lv. 5).
    /// Global passive Ultimate Duration node (ID 9) removed per Section 4.4 — upgrading Skill 7 or Skill 8
    /// directly increases ONLY that specific Ultimate's duration and power!
    pub fn upgrade_skill(&mut self, skill_id: u8) -> bool {
        if self.skill_points == 0 {
            return false;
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

        // Smooth camera zoom & cinematic color grading (Execution, Struggle, AND Dynamic Stealth Thread Proximity!)
        let stealth_prox = if self.stealth_thread.active {
            self.stealth_thread.proximity
        } else {
            0.0
        };
        let in_exec = self.exec_state.stage != EXEC_NONE;
        let target_zoom = if in_exec {
            if self.exec_state.stage == EXEC_SLEB { 1.26 } else { 1.22 }
        } else if self.cinematic_timer > 0.0 || self.struggle.active {
            1.22
        } else if stealth_prox > 0.01 {
            1.0 + 0.14 * stealth_prox
        } else {
            1.0
        };
        let target_grade = if in_exec || self.cinematic_timer > 0.0 || self.struggle.active {
            1.0
        } else if stealth_prox > 0.01 {
            0.55 * stealth_prox
        } else {
            0.0
        };
        let zoom_rate = (8.5 * real_dt).min(1.0);
        self.cam_zoom += (target_zoom - self.cam_zoom) * zoom_rate;
        self.cinematic_grade += (target_grade - self.cinematic_grade) * zoom_rate;

        // Tick dynamic yellow Parry Flash WebGL2 lights (even during hit-stop/cinematics!)
        self.parry_flashes.retain_mut(|f| {
            f.timer -= real_dt;
            f.timer > 0.0
        });

        // Micro hit-stop (50ms on Perfect Parry)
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

        // Active Multi-Stage Cinematic Execution (`EXEC_LEAD_IN` -> `EXEC_DASH` -> `EXEC_SLEB` -> `EXEC_SREKK`)
        if self.exec_state.stage != EXEC_NONE {
            self.update_execution_choreography(real_dt);
            let vfx_scale = if self.exec_state.stage == EXEC_SLEB { 0.08 } else { 0.5 };
            self.update_vfx(real_dt * vfx_scale);
            self.update_camera(real_dt);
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

        // Time dilation: Post-execution slow-mo OR dynamic Stealth Red Thread proximity slow-down!
        let dt = if self.cinematic_timer > 0.0 {
            self.cinematic_timer = (self.cinematic_timer - real_dt).max(0.0);
            real_dt * 0.25
        } else if stealth_prox > 0.01 {
            real_dt * (1.0 - 0.35 * stealth_prox)
        } else {
            real_dt
        };

        // Dynamic Clock: 1 real sec = 1 in-game minute
        // Holds at 05:59 while Teoni is alive; resumes through 06:00 -> 07:00 atmospheric sunrise once Teoni falls!
        let clock_cap = if self.teoni_spawned && !self.teoni_defeated {
            BOSS_HOLD_MIN
        } else {
            MORNING_COMPLETE_MIN
        };
        self.game_minutes = (self.game_minutes + dt).min(clock_cap);

        // Trigger Teoni Boss Battle automatically at 05:00 wherever Tanjiro stands!
        if self.game_minutes >= TEONI_TRIGGER_MIN && !self.teoni_spawned {
            self.spawn_teoni_boss();
        }
        // Morning Complete (07:00) Dawn Victory after 1 full minute of sunrise (06:00 - 07:00)!
        if self.teoni_defeated && self.game_minutes >= MORNING_COMPLETE_MIN {
            self.stage_status = 1;
            self.highest_stage = self.highest_stage.max(2);
            self.hit_flash = 0.45;
            self.pending_sfx.push("dawn_victory".to_string());
            return;
        }

        // Lock-On target validation & Aim Vector update
        self.update_lock_on_and_aim();

        // Player timers & resources
        self.iframe_timer = (self.iframe_timer - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        self.cd_dash = (self.cd_dash - dt).max(0.0);
        self.dash_attack_window = (self.dash_attack_window - dt).max(0.0);
        if self.player_dash_spam_timer > 0.0 {
            self.player_dash_spam_timer = (self.player_dash_spam_timer - dt).max(0.0);
            if self.player_dash_spam_timer <= 0.0 {
                self.player_dash_spam_count = 0;
            }
        }
        self.cd_q = (self.cd_q - dt).max(0.0);
        self.cd_e = (self.cd_e - dt).max(0.0);
        self.cd_r = (self.cd_r - dt).max(0.0);
        self.attack_timer = (self.attack_timer - dt).max(0.0);
        self.attack_swing_anim = (self.attack_swing_anim - dt).max(0.0);
        self.combo_reset_timer = (self.combo_reset_timer - dt).max(0.0);
        self.rhythm_window_timer = (self.rhythm_window_timer - dt).max(0.0);
        self.parry_window_timer = (self.parry_window_timer - dt).max(0.0);
        self.parry_cooldown = (self.parry_cooldown - dt).max(0.0);
        if self.player_stun_timer > 0.0 {
            self.player_stun_timer = (self.player_stun_timer - dt).max(0.0);
            self.posture_regen_delay = 5.0;
            if self.player_stun_timer <= 0.0 && self.posture <= 0.1 {
                self.posture = 5.0; // Restore half posture when recovering from 3.0s stun
            }
        }
        if self.combo_reset_timer <= 0.0 {
            self.combo_step = 0;
            self.heavy_combo_step = 0;
        }

        // Deliberate, slower SP regeneration (Section 2.2)
        let sp_regen = 5.5 + self.stats.concentration as f32 * 1.1;
        self.sp = (self.sp + sp_regen * dt).min(self.max_sp());

        // Strict Passive Posture Recovery with 5.0-second Delay (Section 2.2):
        // Attacking, dashing, blocking, stunned, or hit resets delay to 5.0s; standing/walking ticks delay down!
        let posture_cancelling_action = self.attack_timer > 0.0
            || self.pending_attack.is_some()
            || self.dash_timer > 0.0
            || self.water_wheel_timer > 0.0
            || self.guard_held
            || self.parry_window_timer > 0.0
            || self.player_stun_timer > 0.0
            || self.hurt_flash > 0.0
            || self.struggle.active;
        if posture_cancelling_action {
            self.posture_regen_delay = 5.0;
        } else {
            self.posture_regen_delay = (self.posture_regen_delay - dt).max(0.0);
            if self.posture_regen_delay <= 0.0 {
                self.posture = (self.posture + 0.65 * dt).min(10.0);
            }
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

        // 4. Stealth Red-to-Gold Thread Corridor Tracking (Section 2.5)
        self.update_stealth_thread(dt);

        // 5. Player Combat Kit (Startup Frames, Light/Heavy/Dash Attacks + Stealth & Posture Executions)
        self.update_pending_player_attack(dt);
        self.update_manual_combat();
        self.update_active_skills(dt);
        self.update_projectiles(dt);

        // 6. Teoni Hazard Zones (Subterranean Arm Grab, Crushing Slam & Phase 2 Eruption Barrage)
        self.update_hazards(dt);

        // 7. Ambient Forest Spawner (disabled >= 06:00) & 30s Silent Non-Interaction Escalation
        self.update_spawner_and_anti_camp(dt);

        // 8. Aggressive Demon AI + Night-Only Pinpoint Glints + Teoni 2-Phase + Post-06:00 Sunlight Burn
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
        // Sunrise begins strictly at 06:00 (360.0) and spans 06:00 -> 07:00 (420.0)!
        let dawn_progress =
            ((self.game_minutes - SUNRISE_START_MIN) / (MORNING_COMPLETE_MIN - SUNRISE_START_MIN))
                .clamp(0.0, 1.0);

        // Clean concise Objective text (Section 4.2): "Survive until dawn" -> "Defeat Teoni" during Boss fight
        let objective = if self.teoni_defeated {
            "Survive until dawn".to_string()
        } else if self.game_minutes >= TEONI_TRIGGER_MIN || self.teoni_spawned {
            "Defeat Teoni".to_string()
        } else {
            "Survive until dawn".to_string()
        };

        // Visual Frustum Bounds (Viewport + 2-tile safety margin = 32px)
        let vis_min_x = self.cam_pos.x - 32.0;
        let vis_max_x = self.cam_pos.x + VIEW_W + 32.0;
        let vis_min_y = self.cam_pos.y - 32.0;
        let vis_max_y = self.cam_pos.y + VIEW_H + 32.0;

        // Night-Only Telegraph Glints: active strictly < 06:00 (Section 2.3)!
        let is_night = self.game_minutes < SUNRISE_START_MIN;
        let p_power = (self.player_atk() + self.player_def() + self.player_agi()).max(20.0);
        let (player_vib_x, player_vib_y) = if self.exec_state.stage == EXEC_SLEB {
            (
                (self.elapsed * 135.0).sin() * 1.4,
                (self.elapsed * 165.0).cos() * 1.2,
            )
        } else {
            (0.0, 0.0)
        };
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

        // Brief bright yellow WebGL2 dynamic point-light flashes on Player OR Enemy Parry (casting instant shadows!)
        for pf in &self.parry_flashes {
            if lights.len() >= 18 {
                break;
            }
            let frac = (pf.timer / pf.max_timer.max(0.01)).clamp(0.0, 1.0);
            lights.push(LightEmit {
                x: pf.pos.x,
                y: pf.pos.y - 6.0,
                radius: 175.0 * (0.75 + 0.35 * frac),
                r: 1.0,
                g: 0.88,
                b: 0.30,
                intensity: 2.35 * frac,
            });
        }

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
                    name: if d.teoni_phase >= 2 {
                        "TEONI — ENRAGED HAND DEMON (PHASE II)".to_string()
                    } else {
                        "TEONI — THE HAND DEMON".to_string()
                    },
                    phase: d.teoni_phase,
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

            // Night-Only Pinpoint Eye Glint (Section 2.3):
            // Normal attack (1.0x): RED glint 0.20s before impact (0.10s duration => 0.10..=0.20)
            // Heavy attack (1.5x): ORANGE glint 0.40s before impact (0.10s duration => 0.30..=0.40)
            let telegraph_glint = if is_night && d.ai_state == AI_WINDUP && !d.sun_burning {
                if d.attack_is_heavy {
                    if d.state_timer <= 0.40 && d.state_timer >= 0.30 { 2 } else { 0 }
                } else if d.state_timer <= 0.20 && d.state_timer >= 0.10 {
                    1
                } else {
                    0
                }
            } else {
                0
            };

            // Animated Purple Power-Gap Threat Aura (Section 2.3): scales smoothly with demon vs player stat gap!
            let d_power = d.atk + d.def + d.agi;
            let threat_aura = ((d_power - p_power) / (p_power * 0.65)).clamp(0.0, 1.0);
            let (vib_x, vib_y) = if self.exec_state.stage == EXEC_SLEB && self.exec_state.demon_id == d.id {
                (
                    (self.elapsed * 155.0).cos() * 1.6,
                    (self.elapsed * 185.0).sin() * 1.4,
                )
            } else {
                (0.0, 0.0)
            };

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
                    threat_aura,
                    sun_burning: d.sun_burning,
                    vib_x,
                    vib_y,
                    teoni_attack: d.teoni_attack,
                    spotted_player: d.spotted_player,
                    seeing_player: d.seeing_player,
                    alert_timer: d.alert_timer,
                    opening_thread_timer: d.opening_thread_timer,
                    hurt_flash: d.hurt_flash,
                    burning: d.burn_timer > 0.0 || d.sun_burning,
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
            player_vib_x,
            player_vib_y,
            player_facing: self.player_facing,
            player_moving: self.player_vel.norm() > 5.0,
            player_anim: self.player_anim,
            attack_active: self.pending_attack.is_some()
                || self.attack_swing_anim > 0.0
                || self.exec_state.stage != EXEC_NONE
                || self.constant_flux_timer > 0.0,
            aim_x: self.aim_dir.x,
            aim_y: self.aim_dir.y,
            move_dir_x: self.move_dir.x,
            move_dir_y: self.move_dir.y,
            hp: self.hp,
            max_hp: self.max_hp(),
            sp: self.sp,
            max_sp: self.max_sp(),
            posture: self.posture,
            max_posture: 10.0,
            posture_regen_delay: self.posture_regen_delay,
            player_stun_timer: self.player_stun_timer,
            guarding: self.guard_held && self.player_stun_timer <= 0.0 && self.attack_timer <= 0.0 && self.pending_attack.is_none(),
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
            constant_flux_max_duration: self.constant_flux_duration(),
            constant_flux_angle: self.constant_flux_angle,
            constant_flux_target_id: self.constant_flux_target_id,
            hinokami_timer: self.hinokami_timer,
            hinokami_max_duration: self.hinokami_duration(),
            is_spotted: self.spotted,
            exec_stage: self.exec_state.stage,
            died_during_boss: self.died_during_boss,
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
            cd_r: self.cd_r,
            cd_r_max: self.cd_r_max,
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

    // Per-Ultimate duration upgrades ONLY (Section 4.4 — global Breath Endurance passive removed!)
    fn hinokami_duration(&self) -> f32 {
        let lv = self.skill_level(8).max(1);
        8.0 + (lv - 1) as f32 * 2.0
    }

    fn constant_flux_duration(&self) -> f32 {
        let lv = self.skill_level(7).max(1);
        5.0 + (lv - 1) as f32 * 1.4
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
        // Forced tense walking pace while tracking Stealth Red Thread (Section 2.5)!
        if self.stealth_thread.active {
            return base * 0.46;
        }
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

    #[allow(dead_code)]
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
        let mult = 1.0 + self.stats.willpower as f32 * 0.12;
        self.ult = (self.ult + amount * mult).min(100.0);
    }

    fn is_player_neutral(&self) -> bool {
        self.attack_timer <= 0.0
            && self.pending_attack.is_none()
            && self.dash_timer <= 0.0
            && self.water_wheel_timer <= 0.0
            && self.player_stun_timer <= 0.0
            && !self.struggle.active
            && self.exec_state.stage == EXEC_NONE
    }

    fn demon_palette_color(kind: u8) -> [u8; 3] {
        match kind {
            DEMON_SWIFT => [178, 52, 82],
            DEMON_BRUTE => [136, 92, 62],
            DEMON_TEONI => [92, 148, 108],
            _ => [138, 72, 110],
        }
    }

    fn tanjiro_palette_color(&self) -> [u8; 3] {
        if self.hinokami_timer > 0.0 {
            [255, 132, 42]
        } else {
            [46, 158, 114]
        }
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
        // Track strict WASD movement direction for the Minimap directional arrow (NEVER cursor aim!)
        if input.norm() > 1e-4 {
            self.move_dir = input.normalize();
        }
        let tile = self.tile_at(self.player_pos.x, self.player_pos.y);

        // During Constant Flux omni-directional dash-slash blitz, movement is governed by auto-lock dashes!
        if self.constant_flux_timer > 0.0 && self.constant_flux_target_id.is_some() {
            self.player_vel = Vec2::new(0.0, 0.0);
            self.player_anim += dt * 14.0;
            return;
        }

        if self.water_wheel_timer > 0.0 {
            self.player_vel = self.water_wheel_dir.scale(310.0);
        } else if self.dash_timer > 0.0 {
            self.dash_timer = (self.dash_timer - dt).max(0.0);
            let dash_speed = 275.0 + self.stats.agility as f32 * 14.0;
            self.player_vel = self.dash_dir.scale(dash_speed);
            if self.rng.next_f32() < 0.72 {
                let col = self.tanjiro_palette_color();
                self.afterimages.push(AfterImage {
                    pos: self.player_pos,
                    facing: self.player_facing,
                    alpha: 0.65,
                    color: col,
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

    fn update_stealth_thread(&mut self, dt: f32) {
        if (self.teoni_spawned && !self.teoni_defeated) || self.game_minutes >= SUNRISE_START_MIN {
            self.stealth_thread.active = false;
            self.stealth_thread.proximity = 0.0;
            self.stealth_thread.gold_timer = 0.0;
            return;
        }
        let corridor_width = 20.0 + self.stats.olfactory as f32 * 2.5;
        let sense_range = 135.0 + self.stats.olfactory as f32 * 14.0;

        // Validate currently active Stealth Red-to-Gold Thread (Section 2.5)
        if self.stealth_thread.active {
            let target_id = self.stealth_thread.demon_id;
            let demon_idx = self.demons.iter().position(|d| d.id == target_id);
            let Some(idx) = demon_idx else {
                self.stealth_thread.active = false;
                self.stealth_thread.proximity = 0.0;
                return;
            };
            let d_pos = self.demons[idx].pos;
            let d_dir = self.demons[idx].dir;
            let d_spotted = self.demons[idx].spotted_player;
            let d_asleep = self.demons[idx].asleep;
            let d_kind = self.demons[idx].kind;
            if d_asleep || d_spotted || d_kind == DEMON_TEONI {
                self.stealth_thread.active = false;
                self.stealth_thread.proximity = 0.0;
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
            self.stealth_thread.proximity = (1.0 - dist_off_path / corridor_width.max(1.0)).clamp(0.0, 1.0);
            self.stealth_thread.in_kill_range = dist_to_demon <= 42.0;

            // Update dissolving segment index (advancing dissolves behind with crimson particles; backtracking reforms!)
            let mut closest_idx = 0usize;
            let mut closest_pt_dist = f32::MAX;
            for (pi, pt) in self.stealth_thread.points.iter().enumerate() {
                let dd = Vec2::new(pt[0], pt[1]).sub(self.player_pos).norm();
                if dd < closest_pt_dist {
                    closest_pt_dist = dd;
                    closest_idx = pi;
                }
            }
            let prev_idx = self.stealth_thread.progress_idx;
            if closest_idx > prev_idx {
                let emit_end = closest_idx.min(self.stealth_thread.points.len());
                for k in prev_idx..emit_end {
                    let pt = self.stealth_thread.points[k];
                    for _ in 0..4 {
                        let a = self.rng.range(0.0, PI * 2.0);
                        let spd = self.rng.range(12.0, 42.0);
                        self.particles.push(Particle {
                            pos: Vec2::new(pt[0], pt[1] - 4.0),
                            vel: Vec2::new(a.cos() * spd, a.sin() * spd - 14.0),
                            size: 1.8,
                            color: [255, 52, 82, 240],
                            emissive: true,
                            life: 0.34,
                            max_life: 0.34,
                        });
                    }
                }
            }
            self.stealth_thread.progress_idx = closest_idx;

            // Subtle camera focus pulled toward demon proportional to proximity
            let blend_focus = 0.35 * self.stealth_thread.proximity;
            self.cam_focus = self.player_pos.add(d_pos.sub(self.player_pos).scale(blend_focus));

            // Golden Execution Window (1.0s limit): lingering close > 1.0s snaps demon alert & attacks!
            if self.stealth_thread.in_kill_range {
                self.stealth_thread.gold_timer += dt;
                if self.stealth_thread.gold_timer > 1.0 {
                    self.stealth_thread.active = false;
                    self.stealth_thread.proximity = 0.0;
                    self.stealth_thread.gold_timer = 0.0;
                    let to_p = self.player_pos.sub(d_pos).normalize();
                    self.demons[idx].spotted_player = true;
                    self.demons[idx].alert_timer = 1.6;
                    self.demons[idx].dir = to_p;
                    self.demons[idx].lunge_dir = to_p;
                    self.demons[idx].ai_state = AI_WINDUP;
                    self.demons[idx].attack_is_heavy = false;
                    self.demons[idx].state_timer = 0.20;
                    self.demons[idx].windup_total = 0.20;
                    self.demons[idx].attack_hit_applied = false;
                    self.demons[idx].attack_posture_mult = 1.0;
                    self.spotted_count += 1;
                    self.pending_sfx.push("stealth_snap".to_string());
                    self.pending_sfx.push("alert".to_string());
                    return;
                }
            } else {
                self.stealth_thread.gold_timer = 0.0;
            }

            if dist_off_path > corridor_width {
                if dist_to_demon > sense_range + 45.0 {
                    // Cleanly left stealth sense radius
                    self.stealth_thread.active = false;
                    self.stealth_thread.proximity = 0.0;
                    self.stealth_thread.gold_timer = 0.0;
                } else {
                    // Stepped outside corridor -> SNAP Red Thread & immediately ALERT demon (NO arcade callout text!)
                    self.stealth_thread.active = false;
                    self.stealth_thread.proximity = 0.0;
                    self.stealth_thread.gold_timer = 0.0;
                    self.demons[idx].spotted_player = true;
                    self.demons[idx].alert_timer = 1.6;
                    self.demons[idx].ai_state = AI_CHASE;
                    self.spotted_count += 1;
                    self.pending_sfx.push("stealth_snap".to_string());
                    self.pending_sfx.push("alert".to_string());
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
            if d.asleep || d.kind == DEMON_TEONI || d.spotted_player || d.seeing_player || d.sun_burning {
                continue;
            }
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
                    in_kill_range: best_dist <= 42.0,
                    proximity: 1.0,
                    progress_idx: 0,
                    gold_timer: 0.0,
                };
            }
        }
    }

    // =========================================================================
    // PLAYER COMBAT KIT (Update 1 Section 2.1: Startup Frames, Anti-Spam Intervals,
    // Tighter Hitboxes, Zero Knockback, Momentum-Preserving Dash Attacks & Dual-Input Execution)
    // =========================================================================
    fn update_pending_player_attack(&mut self, dt: f32) {
        let Some(mut atk) = self.pending_attack.take() else {
            return;
        };
        if self.player_stun_timer > 0.0 || self.struggle.active || self.exec_state.stage != EXEC_NONE {
            return;
        }
        atk.startup_timer -= dt;
        if atk.startup_timer > 0.0 {
            self.pending_attack = Some(atk);
            return;
        }

        // Execute the active hit frame after startup completes!
        let dir = if self.aim_dir.norm() > 1e-4 {
            self.aim_dir.normalize()
        } else {
            atk.aim_dir
        };
        self.player_facing = Self::vec_to_facing(dir, self.player_facing);
        self.attack_swing_anim = if atk.is_heavy { 0.24 } else { 0.17 };
        let is_fire = self.hinokami_timer > 0.0;

        if atk.is_dash {
            let (mut range, fov, mut dmg_mult, posture_dmg, elem) = if atk.is_heavy {
                // Dash-Heavy (3.0x DMG, tighter hitbox, ZERO knockback, preserves dash velocity!)
                (42.0, 106.0, 3.00, 4.6, if is_fire { 2 } else { 3 })
            } else {
                // Dash-Light (1.5x DMG, tighter hitbox, ZERO knockback, preserves dash velocity!)
                (36.0, 92.0, 1.50, 2.3, if is_fire { 2 } else { 1 })
            };
            if is_fire {
                range *= 1.28;
                dmg_mult *= 1.55;
            }
            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir,
                radius: range,
                fov_deg: fov,
                combo_step: 3,
                element: elem,
                timer: if atk.is_heavy { 0.20 } else { 0.15 },
                duration: if atk.is_heavy { 0.20 } else { 0.15 },
            });
            self.pending_sfx.push(if atk.is_heavy { "heavy_slash" } else { "slash3" }.to_string());
            let dmg = self.base_slash_damage() * dmg_mult;
            let hit = self.apply_cone_slash(
                self.player_pos,
                dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk() * dmg_mult.min(2.0),
                0.0, // ZERO knockback (Section 2.1)!
                is_fire,
                false,
                false,
                true,
            );
            if hit > 0 {
                self.screen_shake = self.screen_shake.max(if atk.is_heavy { 4.2 } else { 2.4 });
            }
            return;
        }

        if atk.is_heavy {
            // Heavy Attack (2.5x DMG, 3 variations, reduced/tighter hitbox, ZERO knockback!)
            let (mut range, fov, posture_dmg) = match atk.combo_step {
                1 => (35.0, 92.0, 3.2),
                2 => (38.0, 100.0, 3.6),
                _ => (42.0, 112.0, 4.4),
            };
            let mut dmg_mult = 2.50;
            if is_fire {
                range *= 1.28;
                dmg_mult *= 1.55;
            }
            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir,
                radius: range,
                fov_deg: fov,
                combo_step: atk.combo_step,
                element: if is_fire { 2 } else { 3 },
                timer: 0.20,
                duration: 0.20,
            });
            self.pending_sfx.push("heavy_slash".to_string());
            let dmg = self.base_slash_damage() * dmg_mult;
            let hit = self.apply_cone_slash(
                self.player_pos,
                dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk(),
                0.0, // ZERO knockback (Section 2.1)!
                is_fire,
                false,
                false,
                true,
            );
            if hit > 0 {
                self.screen_shake = self.screen_shake.max(3.6);
            }
        } else {
            // Light Attack (1.0x DMG, 3 variations, reduced/tighter hitbox, ZERO knockback!)
            let (mut range, fov, posture_dmg) = match atk.combo_step {
                1 => (30.0, 84.0, 1.5),
                2 => (32.0, 90.0, 1.7),
                _ => (36.0, 102.0, 2.2),
            };
            let mut dmg_mult = 1.00;
            if is_fire {
                range *= 1.28;
                dmg_mult *= 1.55;
            }
            if atk.rhythm_bonus {
                dmg_mult *= 1.15;
                self.pending_sfx.push("rhythm_bonus".to_string());
            }
            let element = if is_fire {
                2
            } else if atk.combo_step == 3 {
                1
            } else {
                0
            };
            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir,
                radius: range,
                fov_deg: fov,
                combo_step: atk.combo_step,
                element,
                timer: 0.15,
                duration: 0.15,
            });
            self.pending_sfx.push(match atk.combo_step {
                1 => "slash1".to_string(),
                2 => "slash2".to_string(),
                _ => "slash3".to_string(),
            });

            if self.flowing_dance_timer > 0.0 {
                self.projectiles.push(Projectile {
                    pos: self.player_pos.add(dir.scale(12.0)),
                    vel: dir.scale(260.0),
                    radius: 12.0,
                    damage: self.base_slash_damage() * 0.72 * self.skill_damage_mult(),
                    element: if is_fire { 2 } else { 1 },
                    life: 0.55,
                    hit_ids: Vec::new(),
                });
            }

            for _ in 0..(if atk.combo_step == 3 { 8 } else { 4 }) {
                let ang = dir.y.atan2(dir.x)
                    + self.rng.range(-fov * 0.5, fov * 0.5) * PI / 180.0;
                let pdir = Vec2::new(ang.cos(), ang.sin());
                let dist = self.rng.range(range * 0.45, range * 1.0);
                let col = if is_fire {
                    [255, 130, 45, 255]
                } else if atk.combo_step == 3 || atk.rhythm_bonus {
                    [80, 225, 255, 255]
                } else {
                    [195, 235, 255, 230]
                };
                self.particles.push(Particle {
                    pos: self.player_pos.add(pdir.scale(dist)),
                    vel: pdir.scale(self.rng.range(30.0, 80.0)),
                    size: if atk.combo_step == 3 { 2.2 } else { 1.6 },
                    color: col,
                    emissive: true,
                    life: 0.22,
                    max_life: 0.22,
                });
            }

            let dmg = self.base_slash_damage() * dmg_mult;
            let hit_count = self.apply_cone_slash(
                self.player_pos,
                dir,
                range,
                fov,
                dmg,
                posture_dmg,
                self.player_atk(),
                0.0, // ZERO knockback (Section 2.1)!
                is_fire,
                false,
                atk.rhythm_bonus,
                true,
            );
            if hit_count > 0 && atk.combo_step == 3 {
                self.screen_shake = self.screen_shake.max(2.2);
            }
        }
    }

    fn update_manual_combat(&mut self) {
        if self.water_wheel_timer > 0.0
            || self.player_stun_timer > 0.0
            || self.struggle.active
            || self.exec_state.stage != EXEC_NONE
        {
            return;
        }

        let exec_pressed = self.attack_just_pressed || self.heavy_just_pressed;

        // 1. Dual-Input (LMB OR RMB) Instant Stealth Execution on Red-to-Gold Thread (Section 2.5)
        if exec_pressed && self.stealth_thread.active && self.stealth_thread.in_kill_range {
            let tid = self.stealth_thread.demon_id;
            if let Some(idx) = self.demons.iter().position(|d| d.id == tid && !d.asleep) {
                self.stealth_thread.active = false;
                self.stealth_thread.proximity = 0.0;
                self.stealth_thread.gold_timer = 0.0;
                self.pending_attack = None;
                self.start_execution_choreography(idx, None);
                return;
            }
        }

        // 2. Dual-Input (LMB OR RMB) Posture-Broken Execution (Section 2.5)
        if exec_pressed && self.attack_timer <= 0.10 {
            if let Some(exec_idx) = self.find_executable_demon() {
                self.guard_held = false;
                self.parry_window_timer = 0.0;
                self.pending_attack = None;
                self.trigger_execution(exec_idx, self.player_atk(), self.base_slash_damage(), false);
                return;
            }
        }

        if self.pending_attack.is_some() || self.attack_timer > 0.0 {
            return;
        }

        // 3. Dash-Light (1.5x) & Dash-Heavy (3.0x): DO NOT cancel self.dash_timer or self.player_vel! (Section 2.1)
        let in_dash_atk = self.dash_timer > 0.0 || self.dash_attack_window > 0.0;
        if in_dash_atk && (self.heavy_just_pressed || self.attack_just_pressed) {
            let is_heavy = self.heavy_just_pressed;
            self.dash_attack_window = 0.0;
            // NOTE: Intentionally keep self.dash_timer and self.player_vel untouched!
            self.guard_held = false;
            self.parry_window_timer = 0.0;
            self.posture_regen_delay = 5.0;
            self.attack_timer = if is_heavy { 0.60 } else { 0.30 };
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
            self.pending_attack = Some(PendingPlayerAttack {
                is_heavy,
                is_dash: true,
                combo_step: 3,
                startup_timer: if is_heavy { 0.14 } else { 0.08 },
                rhythm_bonus: false,
                aim_dir: self.aim_dir,
            });
            return;
        }

        // 4. Heavy Attack 3-Hit Combo (RMB / K): 0.60s cooldown interval, 0.30s startup! (Section 2.1)
        if self.heavy_just_pressed || self.heavy_held {
            self.guard_held = false;
            self.parry_window_timer = 0.0;
            self.posture_regen_delay = 5.0;
            self.heavy_combo_step = (self.heavy_combo_step % 3) + 1;
            self.attack_timer = 0.60;
            self.combo_reset_timer = 1.15;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
            self.pending_attack = Some(PendingPlayerAttack {
                is_heavy: true,
                is_dash: false,
                combo_step: self.heavy_combo_step,
                startup_timer: 0.30,
                rhythm_bonus: false,
                aim_dir: self.aim_dir,
            });
            return;
        }

        // 5. Light Attack 3-Hit Combo (LMB / J): 0.30s cooldown interval, 0.15s startup! (Section 2.1)
        if self.attack_just_pressed || self.attack_held {
            self.guard_held = false;
            self.parry_window_timer = 0.0;
            self.posture_regen_delay = 5.0;
            let rhythm_bonus =
                self.attack_just_pressed && self.rhythm_window_timer > 0.0 && self.combo_step > 0;
            self.combo_step = (self.combo_step % 3) + 1;
            self.attack_timer = 0.30;
            self.combo_reset_timer = 0.90;
            self.rhythm_window_timer = 0.56;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
            self.pending_attack = Some(PendingPlayerAttack {
                is_heavy: false,
                is_dash: false,
                combo_step: self.combo_step,
                startup_timer: 0.15,
                rhythm_bonus,
                aim_dir: self.aim_dir,
            });
        }
    }

    // =========================================================================
    // MULTI-STAGE EXECUTION (`sleb` -> `srekk`) & BALANCED STRUGGLE (Section 2.5)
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
        d.counter_pending = false;
        d.combo_hits_left = 0;
        self.pending_sfx.push("posture_break".to_string());
        // NO expanding red ring and NO floating arcade callout words (Section 2.5)!
    }

    fn compute_safe_dash_through(&self, origin: Vec2, target_pos: Vec2, dir: Vec2) -> Vec2 {
        // Short raycast + slide_along_wall pre-check so Tanjiro NEVER clips into solid walls/rivers!
        let mut pos = target_pos;
        let step_dist = 4.0;
        let total_through = 34.0;
        let steps = (total_through / step_dist) as usize;
        let mut vel = dir.normalize().scale(step_dist);
        if vel.norm() < 1e-4 {
            return origin;
        }
        for _ in 0..steps {
            let mut next = pos.add(vel);
            if self.hits_wall(next.x, pos.y) {
                vel = vel.slide_along_wall(Vec2::new(1.0, 0.0));
                next.x = pos.x;
            }
            if self.hits_wall(next.x, next.y) {
                vel = vel.slide_along_wall(Vec2::new(0.0, 1.0));
                next.y = pos.y;
            }
            if self.hits_wall(next.x, next.y) {
                break;
            }
            pos = next;
        }
        if self.hits_wall(pos.x, pos.y) {
            origin
        } else {
            pos
        }
    }

    fn start_execution_choreography(
        &mut self,
        idx: usize,
        win_damage: Option<f32>,
    ) {
        if idx >= self.demons.len() {
            return;
        }
        let d_pos = self.demons[idx].pos;
        let d_id = self.demons[idx].id;
        let raw_dir = d_pos.sub(self.player_pos);
        let dash_dir = if raw_dir.norm() > 1e-4 {
            raw_dir.normalize()
        } else {
            self.aim_dir.normalize()
        };
        let exit_pos = self.compute_safe_dash_through(self.player_pos, d_pos, dash_dir);

        self.aim_dir = dash_dir;
        self.player_facing = Self::vec_to_facing(dash_dir, self.player_facing);
        self.cam_focus = d_pos;
        self.iframe_timer = 1.6;
        self.camp_timer = 0.0;
        self.demons[idx].vel = Vec2::new(0.0, 0.0);
        self.demons[idx].ai_state = AI_STUNNED;
        self.demons[idx].stun_timer = 2.0;

        self.exec_state = ExecutionState {
            stage: EXEC_LEAD_IN,
            timer: 0.18, // Stage 1: ~0.18s smooth camera zoom + grading BEFORE strike launches!
            demon_id: d_id,
            start_pos: self.player_pos,
            contact_pos: d_pos,
            exit_pos,
            dash_dir,
            win_damage,
            sleb_sfx_played: false,
        };
    }

    fn update_execution_choreography(&mut self, real_dt: f32) {
        let Some(idx) = self.demons.iter().position(|d| d.id == self.exec_state.demon_id) else {
            self.exec_state.stage = EXEC_NONE;
            return;
        };

        self.exec_state.timer -= real_dt;
        self.cam_focus = self.demons[idx].pos;
        let dash_dir = self.exec_state.dash_dir;

        match self.exec_state.stage {
            EXEC_LEAD_IN => {
                // Stage 1 (~0.18s): Camera zooms in & grades smoothly BEFORE launch
                if self.exec_state.timer <= 0.0 {
                    self.exec_state.stage = EXEC_DASH;
                    self.exec_state.timer = 0.09;
                    self.pending_sfx.push("dodge".to_string());
                }
            }
            EXEC_DASH => {
                // Stage 2 (~0.09s): Auto-dash swiftly into target leaving palette afterimages
                let t = (1.0 - self.exec_state.timer / 0.09).clamp(0.0, 1.0);
                let next_p = self.exec_state.start_pos.add(
                    self.exec_state.contact_pos.sub(self.exec_state.start_pos).scale(t),
                );
                if !self.hits_wall(next_p.x, next_p.y) {
                    self.player_pos = next_p;
                }
                let col = self.tanjiro_palette_color();
                self.afterimages.push(AfterImage {
                    pos: self.player_pos,
                    facing: self.player_facing,
                    alpha: 0.72,
                    color: col,
                });

                if self.exec_state.timer <= 0.0 {
                    self.exec_state.stage = EXEC_SLEB;
                    self.exec_state.timer = 0.36; // Stage 3: Ultra-slow-mo heavy contact pause!
                    if !self.exec_state.sleb_sfx_played {
                        self.exec_state.sleb_sfx_played = true;
                        self.pending_sfx.push("exec_sleb".to_string());
                    }
                    self.screen_shake = self.screen_shake.max(2.4);
                }
            }
            EXEC_SLEB => {
                // Stage 3: Ultra-slow motion (NOT a dead freeze — creeps forward slightly!),
                // enemy slides slightly along Tanjiro's dash vector, BOTH vibrate!
                let creep = dash_dir.scale(22.0 * real_dt);
                let next_d = self.demons[idx].pos.add(creep);
                if !self.hits_wall(next_d.x, next_d.y) {
                    self.demons[idx].pos = next_d;
                }
                let next_p = self.player_pos.add(dash_dir.scale(14.0 * real_dt));
                if !self.hits_wall(next_p.x, next_p.y) {
                    self.player_pos = next_p;
                }

                if self.exec_state.timer <= 0.0 {
                    // Enter Stage 4: Snap-Through Cleave (`exec_srekk`)!
                    self.exec_state.stage = EXEC_SREKK;
                    self.exec_state.timer = 0.14;
                    self.exec_state.start_pos = self.player_pos;
                    self.pending_sfx.push("exec_srekk".to_string());
                    self.hit_flash = 0.18;
                    self.screen_shake = self.screen_shake.max(6.8);

                    let d_pos = self.demons[idx].pos;
                    self.slashes.push(SlashVfx {
                        pos: d_pos.sub(dash_dir.scale(14.0)),
                        dir: dash_dir,
                        radius: 62.0,
                        fov_deg: 155.0,
                        combo_step: 3,
                        element: 3,
                        timer: 0.24,
                        duration: 0.24,
                    });

                    // Wide, heavy directional blood splatter burst (persists 10 full minutes!)
                    for i in 0..14 {
                        let ang = dash_dir.y.atan2(dash_dir.x) + self.rng.range(-0.62, 0.62);
                        let sd = Vec2::new(ang.cos(), ang.sin());
                        let bpos = d_pos.add(sd.scale(self.rng.range(2.0, 38.0)));
                        let scale = if i < 4 {
                            self.rng.range(20.0, 32.0)
                        } else {
                            self.rng.range(11.0, 20.0)
                        };
                        self.pending_blood.push([
                            bpos.x,
                            bpos.y,
                            sd.x,
                            sd.y,
                            scale,
                            (self.rng.next_u64() % 4) as f32,
                        ]);
                    }

                    // Apply execution damage (floating damage NUMBER only — NO red ring, NO arcade words!)
                    let dealt = match self.exec_state.win_damage {
                        None => {
                            let lethal = self.demons[idx].hp.max(self.demons[idx].max_hp);
                            self.demons[idx].hp = 0.0;
                            lethal
                        }
                        Some(win_dmg) => {
                            self.demons[idx].hp -= win_dmg;
                            self.demons[idx].posture = 5.0;
                            self.demons[idx].ai_state = AI_CHASE;
                            self.demons[idx].stun_timer = 0.0;
                            self.demons[idx].opening_thread_timer = 0.0;
                            win_dmg
                        }
                    };
                    self.demons[idx].last_hit_dir = dash_dir;
                    self.demons[idx].hurt_flash = 0.25;
                    self.push_text(
                        d_pos.add(Vec2::new(0.0, -18.0)),
                        &format!("{}", dealt.round() as i32),
                        "#ff4b69",
                        true,
                    );
                    self.cleanup_dead_demons();
                }
            }
            EXEC_SREKK => {
                // Stage 4: Snap out the far side at high speed!
                let t = (1.0 - self.exec_state.timer / 0.14).clamp(0.0, 1.0);
                let next_p = self.exec_state.start_pos.add(
                    self.exec_state.exit_pos.sub(self.exec_state.start_pos).scale(t),
                );
                if !self.hits_wall(next_p.x, next_p.y) {
                    self.player_pos = next_p;
                }
                let col = self.tanjiro_palette_color();
                self.afterimages.push(AfterImage {
                    pos: self.player_pos,
                    facing: self.player_facing,
                    alpha: 0.78,
                    color: col,
                });
                if self.exec_state.timer <= 0.0 {
                    self.exec_state.stage = EXEC_NONE;
                    self.cinematic_timer = 0.12;
                }
            }
            _ => {
                self.exec_state.stage = EXEC_NONE;
            }
        }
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
        self.camp_timer = 0.0;

        if atk_effective >= d_def {
            // Outcome 1: Clean Decapitation -> Multi-stage `sleb` -> `srekk` choreography!
            self.start_execution_choreography(idx, None);
        } else {
            // Outcome 2: Neck-Cutting Struggle (Section 2.5 Fix: slow steady pull 0.14-0.22/s, reduced gain per click!)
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

            let delta_def = (d_def - atk_effective).max(0.5);
            // Slow steady downward resistance (0.14 - 0.22 / sec) so player clearly sees the clash
            let push_rate = (0.14 + 0.008 * delta_def).clamp(0.14, 0.22);
            // Primary difficulty scaling expressed via smaller bar gain per click
            let delta_click = (0.085 / (1.0 + 0.14 * delta_def)).clamp(0.018, 0.085);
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
        }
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
            // WIN: Launch `sleb` -> `srekk` snap-through cleave dealing 10x DMG (or 2x Skill DMG)!
            let win_dmg = self.struggle.win_damage;
            self.struggle.active = false;
            self.start_execution_choreography(idx, Some(win_dmg));
        } else if self.struggle.progress <= 0.0 {
            // LOSS (Section 2.5): 5x DMG + enemy Posture 5.0/10.0 + Tanjiro knockback & Posture 5.0/10.0!
            let loss_dmg = self.struggle.loss_damage;
            self.struggle.active = false;
            let d_pos = self.demons[idx].pos;
            let push_back = {
                let v = self.player_pos.sub(d_pos);
                if v.norm() > 1e-4 { v.normalize() } else { Vec2::new(-1.0, 0.0) }
            };
            self.demons[idx].hp -= loss_dmg;
            self.demons[idx].hurt_flash = 0.22;
            self.demons[idx].posture = 5.0;
            self.demons[idx].ai_state = AI_CHASE;
            self.demons[idx].state_timer = 0.15;
            self.demons[idx].stun_timer = 0.0;
            self.demons[idx].opening_thread_timer = 0.0;

            self.posture = 5.0;
            self.posture_regen_delay = 5.0;
            self.player_vel = push_back.scale(220.0);
            self.iframe_timer = 0.55;
            self.screen_shake = 5.0;
            self.pending_sfx.push("block_thud".to_string());
            self.push_text(
                d_pos.add(Vec2::new(0.0, -16.0)),
                &format!("{}", loss_dmg.round() as i32),
                "#e8c374",
                true,
            );
            self.cleanup_dead_demons();
        }
    }

    // =========================================================================
    // ENEMY REACTIVE DEFENSE AI (`AGI` Curve, Skill Mutual Recoil & Immediate Counter!)
    // =========================================================================
    fn trigger_enemy_immediate_counter(&mut self, idx: usize) {
        if idx >= self.demons.len() || self.demons[idx].sun_burning {
            return;
        }
        let to_p = self.player_pos.sub(self.demons[idx].pos).normalize();
        let dir = if to_p.norm() > 1e-4 { to_p } else { self.demons[idx].dir };
        // Randomly either a fast single counter strike (1) or a rapid 2-3 hit counter chain!
        let multi = self.rng.next_f32() < 0.45;
        let hits = if multi {
            2 + (self.rng.next_u64() % 2) as u8
        } else {
            1
        };
        let d = &mut self.demons[idx];
        d.dir = dir;
        d.lunge_dir = dir;
        d.counter_pending = false;
        d.combo_hits_left = hits;
        d.ai_state = AI_WINDUP;
        d.attack_is_heavy = false;
        d.state_timer = 0.20; // Fast pinpoint red-glint normal strike (0.20s)!
        d.windup_total = 0.20;
        d.attack_hit_applied = false;
        d.attack_posture_mult = 1.0;
    }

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

        self.camp_timer = 0.0; // Combat interaction resets 30s silent ambush timer!
        let player_agi = self.player_agi();
        let player_def = self.player_def();
        let mut any_hit = false;

        for idx in hit_indices {
            if idx >= self.demons.len() || self.demons[idx].hp <= 0.0 {
                continue;
            }
            // 1. Enemy Dash i-frames -> completely immune to HP and Posture damage!
            if self.demons[idx].iframe_timer > 0.0 || self.demons[idx].dash_timer > 0.0 {
                continue;
            }

            // 2. Skill Execution on Posture Broken enemy -> 2x skill effect & execution evaluation!
            if is_skill && self.demons[idx].ai_state == AI_STUNNED && self.demons[idx].stun_timer > 0.0 {
                self.trigger_execution(idx, atk_effective, base_dmg * 2.0, true);
                return 1;
            }

            // 3. Enemy Reactive Defense AI (Update 1 Section 2.3 Piecewise AGI Curve!)
            let is_enemy_neutral = matches!(
                self.demons[idx].ai_state,
                AI_PATROL | AI_WATCH | AI_CHASE
            ) && self.demons[idx].dash_timer <= 0.0
                && self.demons[idx].stun_timer <= 0.0
                && !self.demons[idx].sun_burning;

            if allow_reaction && is_enemy_neutral {
                let d_agi = self.demons[idx].agi;
                let d_def = self.demons[idx].def;
                let d_atk = self.demons[idx].atk;
                let h_ratio = (self.demons[idx].hp / self.demons[idx].max_hp.max(1.0)).clamp(0.0, 1.0);

                // Exact Section 2.3 piecewise AGI curve: r=1.0 -> 50%, r=2.0 -> 75%, r=3.0 -> 90%, clamped [10%, 90%]
                let r = d_agi / player_agi.max(1.0);
                let p_react_normal = if r < 1.0 {
                    (0.50 * r).clamp(0.10, 0.90)
                } else if r <= 2.0 {
                    (0.50 + 0.25 * (r - 1.0)).clamp(0.10, 0.90)
                } else {
                    (0.75 + 0.15 * (r - 2.0)).clamp(0.10, 0.90)
                };
                let p_react = if is_skill {
                    (p_react_normal * (d_def / atk_effective.max(1.0)).powf(1.25)).clamp(0.04, 0.65)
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
                        let evade = away.scale(0.45).add(side.scale(0.88 * dir_sign)).normalize();
                        let d = &mut self.demons[idx];
                        d.ai_state = AI_DASH;
                        d.dash_dir = evade;
                        d.dash_timer = if d.kind == DEMON_SWIFT { 0.24 } else { 0.18 };
                        d.iframe_timer = d.dash_timer + 0.04;
                        d.state_timer = d.dash_timer;
                        d.counter_pending = true; // Immediate Counter-Attack right after dash (Section 2.3)!
                        self.pending_sfx.push("dodge".to_string());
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
                            self.pending_sfx.push("block_thud".to_string());
                            self.spawn_sparks(d_pos, dir, false);
                            if self.demons[idx].posture <= 0.0 {
                                self.break_enemy_posture(idx);
                            }
                            continue;
                        } else {
                            // Enemy PERFECT PARRY: negates HP damage, drains Tanjiro posture, yellow WebGL2 flash,
                            // Mutual Recoil on Skill Parry (Section 2.1), and Immediate Counter-Attack (Section 2.3)!
                            let ratio = (d_atk / player_def.max(1.0)).clamp(0.4, 3.0);
                            let p_loss = 2.5 * ratio;
                            let d_pos = self.demons[idx].pos;
                            let collision_normal = {
                                let v = d_pos.sub(self.player_pos);
                                if v.norm() > 1e-4 { v.normalize() } else { dir }
                            };
                            self.posture = (self.posture - p_loss).max(0.0);
                            self.posture_regen_delay = 5.0;
                            self.hit_stop_timer = 0.05; // 50ms micro hit-stop
                            self.pending_sfx.push("parry_clang".to_string());
                            self.spawn_sparks(d_pos, collision_normal, true);

                            // Section 2.1: Skill Parry Mutual Recoil — BOTH Tanjiro and enemy knocked back!
                            if is_skill {
                                self.demons[idx].vel = self.demons[idx].vel.add(collision_normal.scale(175.0));
                                self.player_vel = self.player_vel.add(collision_normal.scale(-175.0));
                                self.screen_shake = self.screen_shake.max(4.5);
                            }

                            if self.posture <= 0.0 {
                                self.trigger_player_posture_break();
                            }
                            // Section 2.3: Immediate Counter-Attack after enemy Parry!
                            self.trigger_enemy_immediate_counter(idx);
                            continue;
                        }
                    }
                }
            }

            // 4. Direct Hit Connects! (ZERO knockback for player normal/heavy attacks!)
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
            if knockback > 0.0 {
                d.vel = d.vel.add(kb_dir.scale(knockback * kb_resist));
            }
            d.spotted_player = true;
            if apply_burn {
                d.burn_timer = 3.2;
            }

            let d_pos = d.pos;
            let broken_now = d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED;

            // Keep floating DAMAGE NUMBERS ONLY (Section 2.5)!
            let num_col = if is_crit {
                "#e09348"
            } else if rhythm_bonus {
                "#7dcfff"
            } else {
                "#eee4cf"
            };
            self.push_text(
                d_pos.add(Vec2::new(0.0, -14.0)),
                &format!("{}", final_dmg.round() as i32),
                num_col,
                is_crit,
            );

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
            // NO ULT gain on hits — ULT fills EXCLUSIVELY from killing enemies (Section 2.2)!
            self.pending_sfx.push("hit".to_string());
        }

        self.cleanup_dead_demons();
        if any_hit { 1 } else { 0 }
    }

    fn spawn_sparks(&mut self, pos: Vec2, normal_dir: Vec2, is_parry: bool) {
        // Section 2.2: NO expanding yellow ring! Bright directional sparks + dynamic yellow WebGL2 point-light flash!
        let base_ang = normal_dir.y.atan2(normal_dir.x);
        let count = if is_parry { 20 } else { 8 };
        for _ in 0..count {
            // Directional spark spray biased along perpendicular/forward deflection fan
            let spread = if is_parry {
                self.rng.range(-1.35, 1.35)
            } else {
                self.rng.range(-1.8, 1.8)
            };
            let a = base_ang + spread;
            let spd = if is_parry {
                self.rng.range(95.0, 235.0)
            } else {
                self.rng.range(40.0, 100.0)
            };
            let col = if is_parry {
                if self.rng.next_f32() < 0.25 {
                    [255, 250, 210, 255]
                } else {
                    [255, 214, 72, 255]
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
                life: if is_parry { 0.28 } else { 0.18 },
                max_life: if is_parry { 0.28 } else { 0.18 },
            });
        }
        if is_parry {
            // Brief dynamic yellow point-light flash casting real-time shadows in WebGL2!
            self.parry_flashes.push(ParryFlash {
                pos,
                timer: 0.16,
                max_timer: 0.16,
            });
        }
    }

    fn trigger_player_posture_break(&mut self) {
        self.posture = 0.0;
        self.player_stun_timer = 3.0; // Exact 3.0s Posture Break Stun
        self.posture_regen_delay = 5.0;
        self.guard_held = false;
        self.parry_window_timer = 0.0;
        self.pending_attack = None;
        self.screen_shake = self.screen_shake.max(5.5);
        self.pending_sfx.push("posture_break".to_string());
        // NO floating arcade callout words (Section 2.5)!
    }

    fn resolve_enemy_hit_on_player(
        &mut self,
        source_idx: Option<usize>,
        attacker_atk: f32,
        raw_damage: f32,
        posture_mult: f32,
        hit_knockback: Vec2,
    ) {
        // Complete immunity during Dash i-frames, Struggle, or Execution cinematics
        if self.iframe_timer > 0.0
            || self.dash_timer > 0.0
            || self.water_wheel_timer > 0.0
            || self.struggle.active
            || self.exec_state.stage != EXEC_NONE
            || self.cinematic_timer > 0.0
        {
            return;
        }

        self.camp_timer = 0.0; // Enemy interaction resets 30s silent ambush timer!
        let player_def = self.player_def();

        // Section 2.2: Directional Block & Parry (Front & Sides ONLY — ~200 deg hemisphere via Vec2::dot!)
        let incoming_dir = if let Some(idx) = source_idx {
            if idx < self.demons.len() {
                self.demons[idx].pos.sub(self.player_pos).normalize()
            } else {
                hit_knockback.scale(-1.0).normalize()
            }
        } else {
            hit_knockback.scale(-1.0).normalize()
        };
        let guard_facing = self.aim_dir.normalize();
        // 200 deg total arc => +/-100 deg half-angle => cos(100 deg) ≈ -0.1736
        let min_front_side_dot = (100.0_f32 * PI / 180.0).cos();
        let can_defend_direction = incoming_dir.norm() < 1e-4
            || guard_facing.dot(incoming_dir) >= min_front_side_dot;

        // 1. PERFECT PARRY (Pressed F within <= 0.30s before impact AND attack is in front/sides!)
        if can_defend_direction && self.parry_window_timer > 0.0 && self.player_stun_timer <= 0.0 {
            self.parry_window_timer = 0.0;
            self.posture = (self.posture + 1.0).min(10.0); // Immediate +1.0 Posture recovery
            self.hit_stop_timer = 0.05; // 50ms micro hit-stop
            self.screen_shake = self.screen_shake.max(3.8);
            self.pending_sfx.push("parry_clang".to_string());
            let spark_pos = self.player_pos.add(guard_facing.scale(10.0));
            self.spawn_sparks(spark_pos, incoming_dir, true);
            // NO ULT gain on parry (Section 2.2), NO arcade callout words (Section 2.5)!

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

        // 2. BLOCK (Holding F / Guard AND attack is in front/sides!)
        if can_defend_direction
            && self.guard_held
            && self.player_stun_timer <= 0.0
            && self.attack_timer <= 0.0
            && self.pending_attack.is_none()
        {
            let ratio = (attacker_atk / player_def.max(1.0)).clamp(0.4, 3.0);
            let p_block = (2.0 * posture_mult) * ratio;
            self.posture = (self.posture - p_block).max(0.0);
            self.posture_regen_delay = 5.0; // Blocking resets 5-second posture delay!
            self.player_vel = self.player_vel.add(hit_knockback.scale(85.0));
            self.iframe_timer = 0.18;
            self.pending_sfx.push("block_thud".to_string());
            self.spawn_sparks(self.player_pos.add(guard_facing.scale(8.0)), incoming_dir, false);
            if self.posture <= 0.0 {
                self.trigger_player_posture_break();
            }
            return;
        }

        // 3. UNGUARDED DIRECT HIT (Attacks from behind also land here! NO full-screen red flash!)
        let reduction = (self.stats.willpower as f32 * 0.04).min(0.40);
        let taken = (raw_damage * (1.0 - reduction)).max(1.0);
        self.hp = (self.hp - taken).max(0.0);
        self.posture = (self.posture - 1.4).max(0.0);
        self.posture_regen_delay = 5.0;
        self.iframe_timer = 0.52;
        self.hurt_flash = 0.25;
        self.pending_attack = None;
        self.player_vel = self.player_vel.add(hit_knockback.scale(145.0));
        self.screen_shake = self.screen_shake.max(4.0);
        self.pending_sfx.push("player_hit".to_string());

        // Section 2.5: Small persistent ground blood splatter whenever Tanjiro takes damage!
        let bdir = if hit_knockback.norm() > 1e-4 {
            hit_knockback.normalize()
        } else {
            Vec2::new(1.0, 0.0)
        };
        for _ in 0..3 {
            let ang = bdir.y.atan2(bdir.x) + self.rng.range(-0.7, 0.7);
            let sd = Vec2::new(ang.cos(), ang.sin());
            let bp = self.player_pos.add(sd.scale(self.rng.range(1.0, 9.0)));
            self.pending_blood.push([
                bp.x,
                bp.y,
                sd.x,
                sd.y,
                self.rng.range(6.0, 10.5),
                (self.rng.next_u64() % 4) as f32,
            ]);
        }

        self.push_text(
            self.player_pos.add(Vec2::new(0.0, -18.0)),
            &format!("-{}", taken.round() as i32),
            "#eb5e67",
            true,
        );
        if self.hp <= 0.0 {
            self.stage_status = 2;
            self.died_during_boss = self.teoni_spawned && !self.teoni_defeated;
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

        // Check if an executable Posture-Broken enemy is in skill reach -> 2x Skill Execution!
        if let Some(exec_idx) = self.find_executable_demon() {
            let sun_bonus = if is_fire && !is_ultimate_skill(skill_id) { 1.40 } else { 1.0 };
            let doubled = base * skill_atk_multiplier(skill_id) * sun_bonus * 2.0;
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
                } else {
                    self.pending_sfx.push("water_skill".to_string());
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
                }
            }
            4 => {
                self.pending_tides.clear();
                self.pending_tides.push(PendingTide { timer: 0.0, wave_index: 0 });
                self.pending_tides.push(PendingTide { timer: 0.12, wave_index: 1 });
                self.pending_tides.push(PendingTide { timer: 0.24, wave_index: 2 });
                if is_fire {
                    self.pending_sfx.push("hinokami_roar".to_string());
                } else {
                    self.pending_sfx.push("water_skill".to_string());
                }
            }
            5 => {
                self.whirlpool_timer = 0.52;
                self.whirlpool_burst_done = false;
                if is_fire {
                    self.pending_sfx.push("hinokami_roar".to_string());
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 92.0,
                        max_radius: 18.0,
                        color: [255, 128, 36, 245],
                        life: 0.36,
                        max_life: 0.36,
                    });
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
                // Water Breathing Ultimate — Tenth Form: Constant Flux (Section 4.4):
                // High-damage auto-locking omni-directional dash-slash assault!
                // Locks onto one target and rapidly dashes back-and-forth slicing it until DEAD, then chains to the next demon!
                self.constant_flux_timer = self.constant_flux_duration();
                self.constant_flux_tick = 0.02;
                self.constant_flux_hits = 0;
                self.constant_flux_angle = self.aim_dir.y.atan2(self.aim_dir.x);
                self.iframe_timer = self.iframe_timer.max(0.35);
                // Lock onto current lock-on target if alive, else nearest living demon within 340px
                let preferred = self
                    .lock_on_id
                    .filter(|&id| self.demons.iter().any(|d| d.id == id && d.hp > 0.0));
                self.constant_flux_target_id = preferred.or_else(|| {
                    self.demons
                        .iter()
                        .filter(|d| d.hp > 0.0 && d.pos.sub(self.player_pos).norm() <= 340.0)
                        .min_by(|a, b| {
                            let da = a.pos.sub(self.player_pos).norm();
                            let db = b.pos.sub(self.player_pos).norm();
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|d| d.id)
                });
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
                self.camp_timer = 0.0;
                // NO ULT gain on hits — ULT fills EXCLUSIVELY from killing enemies (Section 2.2)!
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
            self.constant_flux_angle += dt * 4.5;
            self.constant_flux_tick -= dt;
            self.iframe_timer = self.iframe_timer.max(0.20);

            // Validate locked target: NEVER switch to another demon until the current target is DEAD!
            let mut target_idx = self
                .constant_flux_target_id
                .and_then(|tid| self.demons.iter().position(|d| d.id == tid && d.hp > 0.0));

            if target_idx.is_none() {
                // Current target dead or none -> chain immediately to nearest living demon within 340px!
                let mut best_i = None;
                let mut best_dist = 340.0f32;
                for (i, d) in self.demons.iter().enumerate() {
                    if d.hp <= 0.0 {
                        continue;
                    }
                    let dist = d.pos.sub(self.player_pos).norm();
                    if dist < best_dist {
                        best_dist = dist;
                        best_i = Some(i);
                    }
                }
                if let Some(bi) = best_i {
                    self.demons[bi].asleep = false;
                    self.constant_flux_target_id = Some(self.demons[bi].id);
                    target_idx = Some(bi);
                } else {
                    self.constant_flux_target_id = None;
                }
            }

            // Swirling Water Dragon foam trail particles following Tanjiro
            for _ in 0..2 {
                let ang = self.constant_flux_angle + self.rng.range(-0.6, 0.6);
                let rad = self.rng.range(10.0, 26.0);
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(ang.cos() * rad, ang.sin() * rad)),
                    vel: Vec2::new(self.rng.range(-25.0, 25.0), self.rng.range(-25.0, 25.0)),
                    size: 2.6,
                    color: [65, 225, 255, 240],
                    emissive: true,
                    life: 0.30,
                    max_life: 0.30,
                });
            }

            if self.constant_flux_tick <= 0.0 {
                self.constant_flux_tick = 0.22;
                let lv7 = self.skill_level_dmg_mult(7);
                let escalating = 1.0 + (self.constant_flux_hits as f32 * 0.14).min(1.68);
                let blitz_dmg = base * lv7 * 2.15 * escalating;

                if let Some(ti) = target_idx {
                    let old_pos = self.player_pos;
                    let t_pos = self.demons[ti].pos;
                    let t_radius = self.demons[ti].radius;

                    // Omni-directional golden-angle dash-slash across target (alternating sides through center!)
                    let slash_ang = self.constant_flux_angle + 2.39996 * (self.constant_flux_hits as f32 + 1.0);
                    self.constant_flux_angle = slash_ang;
                    let slash_dir = Vec2::new(slash_ang.cos(), slash_ang.sin());

                    // Pick wall-safe exit point on the far side of the locked demon
                    let mut exit_pos = t_pos.add(slash_dir.scale(26.0 + t_radius * 0.5));
                    if self.hits_wall(exit_pos.x, exit_pos.y) {
                        let mut found = false;
                        for &try_dist in &[20.0f32, 14.0, -24.0, -16.0] {
                            let cand = t_pos.add(slash_dir.scale(try_dist));
                            if !self.hits_wall(cand.x, cand.y) {
                                exit_pos = cand;
                                found = true;
                                break;
                            }
                        }
                        if !found {
                            exit_pos = t_pos;
                        }
                    }

                    // Water-Dragon omni-directional afterimage streak from old_pos -> t_pos -> exit_pos!
                    for step in 0..4 {
                        let frac = step as f32 / 3.0;
                        let p = old_pos.add(exit_pos.sub(old_pos).scale(frac));
                        self.afterimages.push(AfterImage {
                            pos: p,
                            facing: self.player_facing,
                            alpha: 0.72 - frac * 0.25,
                            color: [48, 212, 255],
                        });
                    }
                    for _ in 0..10 {
                        let frac = self.rng.next_f32();
                        let p = old_pos.add(exit_pos.sub(old_pos).scale(frac));
                        self.particles.push(Particle {
                            pos: p.add(Vec2::new(self.rng.range(-4.0, 4.0), self.rng.range(-4.0, 4.0))),
                            vel: slash_dir.scale(self.rng.range(45.0, 125.0)),
                            size: 2.8,
                            color: if self.rng.next_f32() < 0.35 { [224, 252, 255, 255] } else { [42, 204, 255, 255] },
                            emissive: true,
                            life: 0.34,
                            max_life: 0.34,
                        });
                    }

                    self.player_pos = exit_pos;
                    self.camp_anchor = exit_pos;
                    self.camp_timer = 0.0;
                    let face_back = t_pos.sub(exit_pos);
                    if face_back.norm() > 1e-4 {
                        self.aim_dir = face_back.normalize();
                        self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
                    }

                    // High-impact Water Dragon cleave VFX right across target
                    self.slashes.push(SlashVfx {
                        pos: t_pos,
                        dir: slash_dir,
                        radius: 36.0 + t_radius * 0.5,
                        fov_deg: 175.0,
                        element: 1,
                        combo_step: ((self.constant_flux_hits % 3) + 1) as u8,
                        timer: 0.22,
                        duration: 0.22,
                    });

                    // Massive escalating damage & posture break on the locked demon!
                    let d = &mut self.demons[ti];
                    d.hp -= blitz_dmg;
                    d.posture = (d.posture - 2.4).max(0.0);
                    d.posture_regen_delay = 3.2;
                    d.hurt_flash = 0.14;
                    d.last_hit_dir = slash_dir;
                    d.spotted_player = true;
                    let target_posture_zero = d.posture <= 0.0 && d.hp > 0.0;
                    let blood_pos = d.pos;
                    let blood_scale = if d.kind == DEMON_TEONI { 24.0 } else { 18.0 };

                    self.pending_blood.push([
                        blood_pos.x,
                        blood_pos.y,
                        slash_dir.x,
                        slash_dir.y,
                        blood_scale,
                        (self.constant_flux_hits % 4) as f32,
                    ]);
                    let txt_ox = self.rng.range(-8.0, 8.0);
                    self.push_text(
                        blood_pos.add(Vec2::new(txt_ox, -16.0)),
                        &format!("{}", blitz_dmg.round() as i32),
                        "#44e2ff",
                        true,
                    );
                    self.screen_shake = self.screen_shake.max(4.5);
                    self.pending_sfx.push(if self.constant_flux_hits % 2 == 0 { "water_skill" } else { "slash3" }.to_string());
                    self.constant_flux_hits += 1;

                    if target_posture_zero {
                        self.break_enemy_posture(ti);
                    }
                    self.cleanup_dead_demons();
                    // Clear locked ID ONLY if target is dead/removed, ready to chain on next tick!
                    if let Some(tid) = self.constant_flux_target_id {
                        if !self.demons.iter().any(|d| d.id == tid && d.hp > 0.0) {
                            self.constant_flux_target_id = None;
                        }
                    }
                }
            }

            if self.constant_flux_timer <= 0.0 {
                self.constant_flux_target_id = None;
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
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", burst_dmg.round() as i32), "#ff9e3b", true);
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
            // Water/Fire Breathing slashes fly cleanly over mountain rivers (TILE_WATER) and stop only on solid walls!
            if is_wall_only_tiles(tiles_ref, p.pos.x, p.pos.y) {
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
    // AMBIENT SPAWN CAP (Disabled >= 06:00) & 30s SILENT NON-INTERACTION ESCALATION (Section 2.4 & 2.5)
    // =========================================================================
    fn update_spawner_and_anti_camp(&mut self, dt: f32) {
        // Section 2.4: No new demons can spawn after 06:00 sunrise OR during Teoni 1v1 Boss Battle!
        if self.game_minutes >= SUNRISE_START_MIN || (self.teoni_spawned && !self.teoni_defeated) {
            self.camp_timer = 0.0;
            return;
        }

        // Check if Tanjiro is currently engaged in active combat
        let in_active_combat = self.demons.iter().any(|d| {
            !d.asleep
                && (d.spotted_player || d.seeing_player || d.ai_state == AI_STUNNED)
                && d.pos.sub(self.player_pos).norm() <= 280.0
        });

        // Section 2.5: 30-Second Non-Interaction Escalation (Silent Ambush)
        // Counts up whenever NOT in active combat AND NOT walking the Stealth Red Thread!
        // Running in circles in empty forest does NOT reset this timer — only combat interaction resets it!
        if !in_active_combat && !self.stealth_thread.active {
            self.camp_timer += dt;
            if self.camp_timer >= 30.0 {
                // Silent ambush wave: NO audio warning cue, NO floating text warning!
                self.camp_timer = 0.0;
                self.anti_camp_waves += 1;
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
        // Section 2.3 & 2.4: Substantially thicker HP + Wide Randomized Spawn Stats (weak individuals to terrifying elites)!
        let (base_hp, base_atk, base_def, base_agi, base_speed, radius, base_damage, sight_range, sight_fov) = match kind {
            DEMON_SWIFT => (135.0, 12.0, 8.0, 20.0, 86.0, 7.5, 13.0, 136.0, 88.0),
            DEMON_BRUTE => (340.0, 18.0, 21.0, 8.0, 50.0, 10.5, 20.0, 116.0, 70.0),
            // Teoni: higher total HP (760), slightly lowered ATK/damage so mistakes punish hard without cheap one-shots!
            DEMON_TEONI => (760.0, 17.0, 22.0, 15.0, 60.0, 15.5, 18.0, 320.0, 140.0),
            _ => (170.0, 11.0, 11.0, 11.0, 64.0, 8.0, 14.0, 124.0, 78.0),
        };

        let (hp, atk, def, agi, speed, damage) = if kind == DEMON_TEONI {
            (base_hp, base_atk, base_def, base_agi, base_speed, base_damage)
        } else {
            // Wide randomized tier roll: 0.65x noticeably weak -> 1.85x terrifying elite (powers purple Threat Aura!)
            let tier_roll = self.rng.range(0.65, 1.85);
            let hp_r = base_hp * (tier_roll * self.rng.range(0.88, 1.15));
            let atk_r = base_atk * (tier_roll * self.rng.range(0.85, 1.15));
            let def_r = base_def * (tier_roll * self.rng.range(0.85, 1.15));
            let agi_r = base_agi * (tier_roll * self.rng.range(0.82, 1.18));
            let spd_r = base_speed * self.rng.range(0.92, 1.14);
            let dmg_r = base_damage * (0.75 + 0.35 * tier_roll);
            (hp_r, atk_r, def_r, agi_r, spd_r, dmg_r)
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
            windup_total: 0.20,
            attack_is_heavy: false,
            combo_hits_left: 0,
            counter_pending: false,
            stun_timer: 0.0,
            posture_regen_delay: 0.0,
            dash_timer: 0.0,
            dash_cd: 1.2,
            dash_dir: dir,
            iframe_timer: 0.0,
            attack_hit_applied: false,
            attack_posture_mult: 1.0,
            teoni_phase: 1,
            teoni_attack: TEONI_ATK_NONE,
            teoni_flurry_left: 0,
            teoni_next_atk_idx: 0,
            teoni_cyclone_tick: 0.0,
            teoni_barrage_left: 0,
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
            sun_burning: false,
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
    // 05:00 TEONI BOSS TRIGGER (Section 2.4 — Pure 1v1 2-Phase Duel!)
    // =========================================================================
    fn spawn_teoni_boss(&mut self) {
        self.teoni_spawned = true;
        self.teoni_defeated = false;
        self.died_during_boss = false;
        self.boss_banner = 3.4;
        self.camp_timer = 0.0;
        self.stealth_thread.active = false;
        self.stealth_thread.proximity = 0.0;
        self.lock_on_id = None;
        self.hazards.clear();

        // Pure 1v1 duel: clear nearby ambient demons around Tanjiro; distant demons sleep until Teoni falls
        // so surviving forest demons can visibly burn in post-06:00 sunlight (Section 2.4)!
        let p_pos = self.player_pos;
        self.demons.retain(|d| d.pos.sub(p_pos).norm() > 460.0);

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
    }

    // =========================================================================
    // AGGRESSIVE DEMON AI, ANTI-DASH-SPAM PURSUIT, TEONI 2-PHASE & POST-06:00 SUNLIGHT BURN
    // =========================================================================
    fn update_demons(&mut self, dt: f32) {
        let player_pos = self.player_pos;
        let player_vel = self.player_vel;
        let is_sunrise = self.game_minutes >= SUNRISE_START_MIN;
        let player_spamming_dash = self.player_dash_spam_count >= 2;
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
        let mut new_particles = Vec::new();
        let mut new_rings = Vec::new();
        let mut new_sfx = Vec::new();
        let mut trigger_phase2_shake = false;

        let teoni_duel_active = self.teoni_spawned && !self.teoni_defeated;
        let positions: Vec<(Vec2, bool)> = self
            .demons
            .iter()
            .map(|d| {
                if teoni_duel_active && d.kind != DEMON_TEONI {
                    return (d.pos, true); // Pure 1v1: non-boss demons sleep while Teoni duel is active!
                }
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
            d.anim_time += dt * 8.2;
            d.hurt_flash = (d.hurt_flash - dt).max(0.0);
            d.alert_timer = (d.alert_timer - dt).max(0.0);
            d.opening_thread_timer = (d.opening_thread_timer - dt).max(0.0);
            d.slow_timer = (d.slow_timer - dt).max(0.0);
            d.wheel_hit_cooldown = (d.wheel_hit_cooldown - dt).max(0.0);
            d.iframe_timer = (d.iframe_timer - dt).max(0.0);
            d.dash_cd = (d.dash_cd - dt).max(0.0);
            d.posture_regen_delay = (d.posture_regen_delay - dt).max(0.0);

            // Section 2.4: Post-06:00 Sunlight Burn — surviving non-boss demons visibly burn and CANNOT attack!
            if is_sunrise && d.kind != DEMON_TEONI {
                d.sun_burning = true;
                d.ai_state = AI_RECOVER;
                d.seeing_player = false;
                d.hp -= 44.0 * dt;
                d.hurt_flash = 0.08;
                d.vel = d.vel.scale(0.84);
                if self.rng.next_f32() < 0.72 {
                    new_particles.push(Particle {
                        pos: d.pos.add(Vec2::new(self.rng.range(-8.0, 8.0), self.rng.range(-14.0, 4.0))),
                        vel: Vec2::new(self.rng.range(-16.0, 16.0), self.rng.range(-52.0, -22.0)),
                        size: 2.2,
                        color: if self.rng.next_f32() < 0.55 { [255, 195, 72, 255] } else { [52, 42, 46, 235] },
                        emissive: true,
                        life: 0.40,
                        max_life: 0.40,
                    });
                }
                continue;
            }

            // Section 2.4: Teoni Phase 2 Enrage Surge at <= 50% HP!
            if d.kind == DEMON_TEONI && d.teoni_phase == 1 && d.hp > 0.0 && d.hp <= d.max_hp * 0.50 {
                d.teoni_phase = 2;
                d.speed = 80.0; // Higher movement speed & relentless Phase 2 aggression!
                d.state_timer = 0.25;
                d.ai_state = AI_CHASE;
                d.teoni_attack = TEONI_ATK_NONE;
                trigger_phase2_shake = true;
                new_sfx.push("teoni_roar".to_string());
                new_rings.push(RingVfx {
                    pos: d.pos,
                    radius: 10.0,
                    max_radius: 120.0,
                    color: [235, 58, 86, 255],
                    life: 0.48,
                    max_life: 0.48,
                });
                for _ in 0..24 {
                    let a = self.rng.range(0.0, PI * 2.0);
                    let spd = self.rng.range(50.0, 160.0);
                    new_particles.push(Particle {
                        pos: d.pos,
                        vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                        size: 2.8,
                        color: [196, 68, 224, 255],
                        emissive: true,
                        life: 0.42,
                        max_life: 0.42,
                    });
                }
            }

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

            // Posture Broken Stun (3.0s Execution Window)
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
                    d.spotted_player = true;
                    d.alert_timer = 1.6;
                    d.dir = to_player.normalize();
                    d.lunge_dir = d.dir;
                    d.ai_state = AI_WINDUP;
                    d.attack_is_heavy = false;
                    d.state_timer = 0.20;
                    d.windup_total = 0.20;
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
                && dist_to_player > d.sight_range * 2.8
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
                        desired_vel = move_dir.scale(d.speed * 0.62 * slow_mult);
                    }
                }
                AI_WATCH => {
                    desired_vel = Vec2::new(0.0, 0.0);
                }
                AI_DASH => {
                    // Invulnerable Dash (Reactive Evade, Swift Flank, or Anti-Dash-Spam Pursuit!)
                    d.dash_timer = (d.dash_timer - dt).max(0.0);
                    let dash_spd = if d.kind == DEMON_SWIFT { 260.0 } else { 225.0 };
                    desired_vel = d.dash_dir.scale(dash_spd * slow_mult);
                    d.vel = desired_vel;
                    if self.rng.next_f32() < 0.68 {
                        // Section 2.1: Palette-driven dash trail per demon archetype!
                        new_afterimages.push(AfterImage {
                            pos: d.pos,
                            facing: d.facing,
                            alpha: 0.58,
                            color: Self::demon_palette_color(d.kind),
                        });
                    }
                    if d.dash_timer <= 0.0 {
                        if d.counter_pending {
                            // Section 2.3: Immediate Counter-Attack right after Reactive Dash!
                            let cdir = to_player.normalize();
                            let dir_use = if cdir.norm() > 1e-4 { cdir } else { d.dir };
                            let multi = self.rng.next_f32() < 0.45;
                            d.dir = dir_use;
                            d.lunge_dir = dir_use;
                            d.counter_pending = false;
                            d.combo_hits_left = if multi { 2 + (self.rng.next_u64() % 2) as u8 } else { 1 };
                            d.ai_state = AI_WINDUP;
                            d.attack_is_heavy = false;
                            d.state_timer = 0.20;
                            d.windup_total = 0.20;
                            d.attack_hit_applied = false;
                            d.attack_posture_mult = 1.0;
                        } else {
                            d.ai_state = AI_CHASE;
                        }
                    }
                }
                AI_CHASE => {
                    let chase_dir = to_player.normalize();
                    if chase_dir.norm() > 1e-4 {
                        d.dir = chase_dir;
                    }
                    desired_vel = chase_dir.scale(d.speed * slow_mult).add(sep);

                    if d.kind == DEMON_TEONI {
                        // Teoni Boss 2-Phase Kit (Section 2.4): Phase 1 = 4 moves, Phase 2 = 6 moves + relentless cadence!
                        d.state_timer -= dt;
                        if d.state_timer <= 0.0 {
                            let move_count = if d.teoni_phase >= 2 { 6 } else { 4 };
                            let choice = d.teoni_next_atk_idx % move_count;
                            d.teoni_next_atk_idx = d.teoni_next_atk_idx.wrapping_add(1);
                            match choice {
                                0 if dist_to_player <= 82.0 => {
                                    // 1. Multi-Arm Flurry Barrage (4-hit alternating combo)
                                    d.teoni_attack = TEONI_ATK_FLURRY;
                                    d.teoni_flurry_left = if d.teoni_phase >= 2 { 5 } else { 4 };
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = false;
                                    d.state_timer = 0.20;
                                    d.windup_total = 0.20;
                                    d.lunge_dir = chase_dir;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 0.9;
                                }
                                1 => {
                                    // 2. Subterranean Extending Arm Grab
                                    d.teoni_attack = TEONI_ATK_BURROW_GRAB;
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.2;
                                }
                                2 if dist_to_player <= 92.0 => {
                                    // 3. Dual-Palm Crushing Slam
                                    d.teoni_attack = TEONI_ATK_CRUSH_SLAM;
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.6;
                                }
                                3 if dist_to_player <= 98.0 => {
                                    // 4. Sweeping Tentacle-Arm Whip
                                    d.teoni_attack = TEONI_ATK_WHIP;
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.lunge_dir = chase_dir;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.3;
                                }
                                4 => {
                                    // Phase 2 Unique #1: Rapid Ground-Eruption Arm Barrage tracking Tanjiro's path!
                                    d.teoni_attack = TEONI_ATK_ERUPT_BARRAGE;
                                    d.teoni_barrage_left = 5;
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.25;
                                }
                                5 if dist_to_player <= 115.0 => {
                                    // Phase 2 Unique #2: Spinning Multi-Arm Cyclone!
                                    d.teoni_attack = TEONI_ATK_CYCLONE;
                                    d.teoni_cyclone_tick = 0.0;
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.lunge_dir = chase_dir;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.15;
                                }
                                _ => {
                                    // Too far for melee -> Phase 2 launches Erupt Barrage, Phase 1 launches Burrow Grab!
                                    d.teoni_attack = if d.teoni_phase >= 2 {
                                        d.teoni_barrage_left = 5;
                                        TEONI_ATK_ERUPT_BARRAGE
                                    } else {
                                        TEONI_ATK_BURROW_GRAB
                                    };
                                    d.ai_state = AI_WINDUP;
                                    d.attack_is_heavy = true;
                                    d.state_timer = 0.40;
                                    d.windup_total = 0.40;
                                    d.attack_hit_applied = false;
                                    d.attack_posture_mult = 1.2;
                                }
                            }
                        }
                    } else if player_spamming_dash
                        && d.spotted_player
                        && d.dash_cd <= 0.0
                        && dist_to_player > 48.0
                        && dist_to_player < 230.0
                    {
                        // Section 2.3: Anti-Dash-Spam Pursuit — engaged demon dashes directly after kiting player!
                        d.ai_state = AI_DASH;
                        d.dash_dir = chase_dir;
                        d.dash_timer = 0.28;
                        d.iframe_timer = 0.30;
                        d.dash_cd = 1.6;
                        d.counter_pending = true;
                        new_sfx.push("dodge".to_string());
                    } else if d.kind == DEMON_SWIFT && d.dash_cd <= 0.0 && dist_to_player > 72.0 && dist_to_player < 165.0 {
                        // Swift Demon signature long-range invulnerable flanking dash!
                        let side = Vec2::new(-chase_dir.y, chase_dir.x);
                        let flank = chase_dir
                            .scale(0.82)
                            .add(side.scale(if self.rng.next_f32() < 0.5 { 0.55 } else { -0.55 }))
                            .normalize();
                        d.ai_state = AI_DASH;
                        d.dash_dir = flank;
                        d.dash_timer = 0.30;
                        d.iframe_timer = 0.32;
                        d.dash_cd = 2.4;
                        new_sfx.push("dodge".to_string());
                    } else {
                        let lunge_trigger = match d.kind {
                            DEMON_SWIFT => 62.0,
                            DEMON_BRUTE => 48.0,
                            _ => 48.0,
                        };
                        if dist_to_player <= lunge_trigger {
                            // Section 2.3 Dual Attack Types:
                            // Normal Attack (1.0x DMG): 0.20s startup + pinpoint RED eye glint!
                            // Heavy Attack (1.5x DMG): 0.40s startup + pinpoint ORANGE eye glint!
                            let heavy_chance = match d.kind {
                                DEMON_BRUTE => 0.55,
                                DEMON_SWIFT => 0.22,
                                _ => 0.32,
                            };
                            let is_heavy = self.rng.next_f32() < heavy_chance;
                            let wu = if is_heavy { 0.40 } else { 0.20 };
                            d.ai_state = AI_WINDUP;
                            d.attack_is_heavy = is_heavy;
                            d.combo_hits_left = 1;
                            d.state_timer = wu;
                            d.windup_total = wu;
                            d.lunge_dir = chase_dir;
                            d.attack_hit_applied = false;
                            d.attack_posture_mult = if is_heavy { 1.5 } else { 1.0 };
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
                                            timer: 0.65 + k as f32 * 0.14,
                                            max_timer: 0.65 + k as f32 * 0.14,
                                            erupted_timer: 0.0,
                                            damage: d.damage * 1.1,
                                            posture_mult: 1.35,
                                            kind: 0,
                                            source_demon_id: d.id,
                                            resolved: false,
                                        });
                                    }
                                    new_sfx.push("teoni_roar".to_string());
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = if d.teoni_phase >= 2 { 0.42 } else { 0.72 };
                                }
                                TEONI_ATK_ERUPT_BARRAGE => {
                                    // Phase 2: 5 rapid tracking ground-eruption arm pillars along Tanjiro's path!
                                    let lead_step = if player_vel.norm() > 15.0 {
                                        player_vel.normalize().scale(16.0)
                                    } else {
                                        Vec2::new(0.0, 0.0)
                                    };
                                    for k in 0..5 {
                                        let kf = k as f32;
                                        let jitter = Vec2::new(self.rng.range(-10.0, 10.0), self.rng.range(-10.0, 10.0));
                                        let pred = player_pos.add(lead_step.scale(kf)).add(jitter);
                                        new_hazards.push(HazardZone {
                                            x: pred.x.clamp(48.0, WORLD_W - 48.0),
                                            y: pred.y.clamp(48.0, WORLD_H - 48.0),
                                            radius: 24.0,
                                            timer: 0.42 + kf * 0.16,
                                            max_timer: 0.42 + kf * 0.16,
                                            erupted_timer: 0.0,
                                            damage: d.damage * 1.15,
                                            posture_mult: 1.3,
                                            kind: 0,
                                            source_demon_id: d.id,
                                            resolved: false,
                                        });
                                    }
                                    new_sfx.push("teoni_roar".to_string());
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = 0.55;
                                }
                                TEONI_ATK_CYCLONE => {
                                    // Phase 2: Spinning Multi-Arm Cyclone — enters spinning lunge chasing Tanjiro!
                                    d.ai_state = AI_LUNGE;
                                    d.state_timer = 0.92;
                                    d.teoni_cyclone_tick = 0.0;
                                    d.attack_hit_applied = false;
                                    new_sfx.push("teoni_roar".to_string());
                                }
                                TEONI_ATK_CRUSH_SLAM => {
                                    new_hazards.push(HazardZone {
                                        x: d.pos.x,
                                        y: d.pos.y,
                                        radius: 72.0,
                                        timer: 0.02,
                                        max_timer: 0.02,
                                        erupted_timer: 0.0,
                                        damage: d.damage * 1.35,
                                        posture_mult: 1.75,
                                        kind: 1,
                                        source_demon_id: d.id,
                                        resolved: false,
                                    });
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = if d.teoni_phase >= 2 { 0.48 } else { 0.80 };
                                }
                                TEONI_ATK_WHIP => {
                                    let whip_dir = d.lunge_dir.normalize();
                                    new_slashes.push(SlashVfx {
                                        pos: d.pos,
                                        dir: whip_dir,
                                        radius: 82.0,
                                        fov_deg: 180.0,
                                        combo_step: 3,
                                        element: 4,
                                        timer: 0.22,
                                        duration: 0.22,
                                    });
                                    new_sfx.push("heavy_slash".to_string());
                                    if trainer_can_see(d.pos, whip_dir, player_pos, 82.0, 180.0) {
                                        let kb = player_pos.sub(d.pos).normalize();
                                        pending_hits.push((i, d.atk, d.damage * 1.15, 1.35, kb));
                                    }
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = if d.teoni_phase >= 2 { 0.42 } else { 0.72 };
                                }
                                _ => {
                                    // TEONI_ATK_FLURRY: rapid alternating claw/arm strikes!
                                    d.ai_state = AI_LUNGE;
                                    d.state_timer = 0.14;
                                    d.vel = d.lunge_dir.scale(185.0 * slow_mult);
                                    d.attack_hit_applied = false;
                                    new_slashes.push(SlashVfx {
                                        pos: d.pos,
                                        dir: d.lunge_dir,
                                        radius: 44.0,
                                        fov_deg: 98.0,
                                        combo_step: (d.teoni_flurry_left % 2) + 1,
                                        element: 5,
                                        timer: 0.15,
                                        duration: 0.15,
                                    });
                                    new_sfx.push("slash2".to_string());
                                }
                            }
                        } else {
                            // Standard / Swift / Brute melee strike with compact jagged AoE claw-slash arc (Section 2.3)!
                            d.ai_state = AI_LUNGE;
                            d.state_timer = 0.15;
                            let lunge_spd = match d.kind {
                                DEMON_SWIFT => 225.0,
                                DEMON_BRUTE => 165.0,
                                _ => 185.0,
                            };
                            d.vel = d.lunge_dir.scale(lunge_spd * slow_mult);
                            d.attack_hit_applied = false;

                            let claw_radius = if d.kind == DEMON_BRUTE {
                                32.0
                            } else if d.attack_is_heavy {
                                30.0
                            } else {
                                25.0
                            };
                            new_slashes.push(SlashVfx {
                                pos: d.pos,
                                dir: d.lunge_dir,
                                radius: claw_radius,
                                fov_deg: if d.attack_is_heavy { 104.0 } else { 86.0 },
                                combo_step: if d.attack_is_heavy { 3 } else { 1 },
                                element: if d.attack_is_heavy { 6 } else { 5 }, // Jagged demon claw VFX!
                                timer: 0.16,
                                duration: 0.16,
                            });
                            new_sfx.push(if d.attack_is_heavy { "heavy_slash" } else { "slash1" }.to_string());
                        }
                    }
                }
                AI_LUNGE => {
                    d.state_timer -= dt;
                    if d.kind == DEMON_TEONI && d.teoni_attack == TEONI_ATK_CYCLONE {
                        // Phase 2 Spinning Multi-Arm Cyclone: chases Tanjiro while emitting 360-deg strikes every 0.24s!
                        let cdir = to_player.normalize();
                        desired_vel = cdir.scale(105.0 * slow_mult);
                        d.vel = desired_vel;
                        d.teoni_cyclone_tick -= dt;
                        if d.teoni_cyclone_tick <= 0.0 {
                            d.teoni_cyclone_tick = 0.24;
                            let spin_ang = self.elapsed * 14.0;
                            let spin_dir = Vec2::new(spin_ang.cos(), spin_ang.sin());
                            new_slashes.push(SlashVfx {
                                pos: d.pos,
                                dir: spin_dir,
                                radius: 58.0,
                                fov_deg: 360.0,
                                combo_step: 3,
                                element: 6,
                                timer: 0.18,
                                duration: 0.18,
                            });
                            new_sfx.push("slash3".to_string());
                            if dist_to_player <= 62.0 {
                                let kb = player_pos.sub(d.pos).normalize();
                                pending_hits.push((i, d.atk, d.damage * 0.85, 1.1, kb));
                            }
                        }
                        if d.state_timer <= 0.0 {
                            d.ai_state = AI_CHASE;
                            d.teoni_attack = TEONI_ATK_NONE;
                            d.state_timer = 0.45;
                        }
                    } else {
                        desired_vel = d.vel;
                        let hit_reach = if d.kind == DEMON_TEONI {
                            d.radius + 30.0
                        } else if d.attack_is_heavy {
                            d.radius + 20.0
                        } else {
                            d.radius + 15.0
                        };
                        if !d.attack_hit_applied && d.pos.sub(player_pos).norm() <= hit_reach {
                            d.attack_hit_applied = true;
                            let kb = player_pos.sub(d.pos).normalize();
                            // Section 2.3: Normal = 1.0x DMG, Heavy = 1.5x DMG!
                            let strike_dmg = if d.attack_is_heavy { d.damage * 1.5 } else { d.damage };
                            pending_hits.push((i, d.atk, strike_dmg, d.attack_posture_mult, kb));
                        }
                        if d.state_timer <= 0.0 {
                            if d.kind == DEMON_TEONI && d.teoni_attack == TEONI_ATK_FLURRY && d.teoni_flurry_left > 1 {
                                d.teoni_flurry_left -= 1;
                                d.ai_state = AI_WINDUP;
                                d.attack_is_heavy = false;
                                d.state_timer = 0.20;
                                d.windup_total = 0.20;
                                d.lunge_dir = player_pos.sub(d.pos).normalize();
                                d.attack_hit_applied = false;
                            } else if d.kind != DEMON_TEONI && d.combo_hits_left > 1 {
                                // Rapid multi-hit counter chain (Section 2.3)!
                                d.combo_hits_left -= 1;
                                d.ai_state = AI_WINDUP;
                                d.attack_is_heavy = false;
                                d.state_timer = 0.20;
                                d.windup_total = 0.20;
                                d.lunge_dir = player_pos.sub(d.pos).normalize();
                                d.attack_hit_applied = false;
                                d.attack_posture_mult = 1.0;
                            } else {
                                // Section 2.3 Relentless Aggression: ZERO long idle pauses! Immediate pivot back into pressure!
                                d.ai_state = AI_RECOVER;
                                d.teoni_attack = TEONI_ATK_NONE;
                                d.combo_hits_left = 0;
                                d.state_timer = match d.kind {
                                    DEMON_TEONI => if d.teoni_phase >= 2 { 0.16 } else { 0.28 },
                                    DEMON_BRUTE => 0.14,
                                    DEMON_SWIFT => 0.08,
                                    _ => 0.10,
                                };
                            }
                        }
                    }
                }
                _ => {
                    // Ultra-brief AI_RECOVER pivot (0.08-0.16s) -> immediately back to relentless AI_CHASE!
                    d.state_timer -= dt;
                    desired_vel = to_player.normalize().scale(d.speed * 0.45 * slow_mult).add(sep.scale(0.35));
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_CHASE;
                        if d.kind == DEMON_TEONI {
                            d.state_timer = if d.teoni_phase >= 2 { 0.30 } else { 0.55 };
                        }
                    }
                }
            }

            let blend = if d.ai_state == AI_LUNGE || d.ai_state == AI_DASH {
                0.0
            } else {
                (10.0 * dt).min(1.0)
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

        if trigger_phase2_shake {
            self.screen_shake = self.screen_shake.max(8.0);
            self.hit_flash = self.hit_flash.max(0.22);
        }

        self.hazards.extend(new_hazards);
        self.slashes.extend(new_slashes);
        self.afterimages.extend(new_afterimages);
        self.particles.extend(new_particles);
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

        // Resolve all incoming enemy hits through Directional Parry / Block / Direct Hit pipeline!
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
                self.stealth_thread.proximity = 0.0;
            }
            self.demons_slain += 1;
            self.run_kills += 1;
            self.camp_timer = 0.0;

            if kind == DEMON_TEONI {
                self.teoni_defeated = true;
                self.hazards.clear();
                self.pending_sfx.push("dawn_victory".to_string());
            }

            // Section 2.2: ULT fills EXCLUSIVELY from killing enemies (smaller, deliberate increment per kill!)
            self.add_ult(match kind {
                DEMON_TEONI => 25.0,
                DEMON_BRUTE => 7.5,
                DEMON_SWIFT => 4.5,
                _ => 3.5,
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

            // Section 2.5: Wider, heavier demon blood splatters persisting 10 full minutes in WebGL2 ring buffer!
            let dir = if hit_dir.norm() > 1e-4 {
                hit_dir.normalize()
            } else {
                self.aim_dir.normalize()
            };
            let splatter_count = match kind {
                DEMON_TEONI => 20,
                DEMON_BRUTE => 14,
                _ => 10,
            };
            for i in 0..splatter_count {
                let spread = self.rng.range(-0.68, 0.68);
                let ang = dir.y.atan2(dir.x) + spread;
                let s_dir = Vec2::new(ang.cos(), ang.sin());
                let dist = if i < 3 {
                    self.rng.range(0.0, 6.0)
                } else {
                    self.rng.range(5.0, 36.0)
                };
                let bpos = pos.add(s_dir.scale(dist));
                let scale = if i < 3 {
                    self.rng.range(20.0, 30.0)
                } else {
                    self.rng.range(11.0, 21.0)
                };
                let variant = (self.rng.next_u64() % 4) as f32;
                self.pending_blood
                    .push([bpos.x, bpos.y, s_dir.x, s_dir.y, scale, variant]);
            }

            // Section 2.5: Particle Disintegration — slain demons shatter & dissolve into dark ash + drifting embers!
            let ash_count = match kind {
                DEMON_TEONI => 64,
                DEMON_BRUTE => 48,
                _ => 36,
            };
            let spread_r = if kind == DEMON_TEONI { 18.0 } else { 10.0 };
            for k in 0..ash_count {
                let a = self.rng.range(0.0, PI * 2.0);
                let spd = self.rng.range(12.0, 72.0);
                let is_ember = k % 4 == 0;
                let col = if is_ember {
                    [235, 110, 52, 245]
                } else if k % 3 == 0 {
                    [62, 52, 68, 245]
                } else {
                    [26, 22, 28, 240]
                };
                self.particles.push(Particle {
                    pos: pos.add(Vec2::new(
                        self.rng.range(-spread_r, spread_r),
                        self.rng.range(-spread_r * 1.4, spread_r * 0.4),
                    )),
                    vel: Vec2::new(a.cos() * spd, a.sin() * spd - self.rng.range(22.0, 56.0)),
                    size: if is_ember { 2.0 } else { self.rng.range(2.0, 3.4) },
                    color: col,
                    emissive: is_ember,
                    life: self.rng.range(0.55, 1.05),
                    max_life: 1.05,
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
        // Section 4.1: ZERO mouse camera shifting (prevents motion sickness & allows cursor over Tanjiro's center!)
        // Camera tracks Tanjiro smoothly and ONLY zooms/shifts during executions, struggle, and stealth thread.
        let focus = if self.exec_state.stage != EXEC_NONE
            || self.cinematic_timer > 0.0
            || self.struggle.active
            || (self.stealth_thread.active && self.stealth_thread.proximity > 0.05)
        {
            self.cam_focus
        } else {
            self.player_pos
        };
        let target = Vec2::new(
            (focus.x - VIEW_W * 0.5).clamp(0.0, WORLD_W - VIEW_W),
            (focus.y - VIEW_H * 0.5).clamp(0.0, WORLD_H - VIEW_H),
        );
        let smooth = (11.0 * dt).min(1.0);
        self.cam_pos = self.cam_pos.add(target.sub(self.cam_pos).scale(smooth));
    }
}
