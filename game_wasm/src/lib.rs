mod basis;
mod linalg;
mod markov;

use basis::{
    coordinates_in_basis, determinant, spans_plane, BRIDGE_TARGET, BRIDGE_TOLERANCE,
    VECTOR_TALISMANS,
};
use linalg::{trainer_can_see, Vec2};
use markov::{
    advance as markov_advance, sample as markov_sample, stationary as markov_stationary,
    ENEMY_TRANSITION, WEATHER_STATES, WEATHER_TRANSITION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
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
const BOSS_CHECKPOINT_MIN: f32 = 270.0; // 04:30 (30 real seconds before Teoni arrives at 05:00!)
const BOSS_HOLD_MIN: f32 = 359.0; // 05:59 cap while Teoni is alive
const SUNRISE_START_MIN: f32 = 360.0; // 06:00 (Sunrise begins; no new demons; non-boss demons burn)
const MORNING_COMPLETE_MIN: f32 = 420.0; // 07:00 (Daytime Talisman Quest activates!)
const DUSK_START_MIN: f32 = 1020.0; // 17:00 (Sunset / Dusk begins)
const NIGHTFALL_SWARM_MIN: f32 = 1080.0; // 18:00 (Nightfall endless demon swarm!)
const MAX_DAY_MIN: f32 = 1440.0; // 24:00 clock upper bound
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

/// [SPRINT 2 - BAB 4 - PERSISTENSI]: Record item vektor untuk sinkronisasi `player_vectors`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VectorItemRecord {
    pub item_id: String,
    pub vec_x: f32,
    pub vec_y: f32,
}

/// [SPRINT 3 - BAB 5 - PERSISTENSI]: Record log giliran Rantai Markov untuk `battle_logs`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BattleLogRecord {
    pub battle_id: String,
    pub turn_no: u32,
    pub enemy_action: String,
    pub prob_attack: f64,
    pub prob_defend: f64,
}

fn default_json_arr() -> String {
    "[]".to_string()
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
    // [SPRINT 2 - BAB 4]: Status segel jembatan & vektor jimat
    #[serde(default)]
    pub bridge_open: bool,
    #[serde(default)]
    pub vectors: Vec<VectorItemRecord>,
    // [SPRINT 3 - BAB 5]: Cuaca Markov, Will Power, Support, player_catches & battle_logs
    #[serde(default)]
    pub current_weather: u8,
    #[serde(default)]
    pub will_power: u32,
    #[serde(default = "default_json_arr")]
    pub unlocked_supports_json: String,
    #[serde(default)]
    pub catches: Vec<u8>,
    #[serde(default)]
    pub battle_logs: Vec<BattleLogRecord>,
    // 20-Slot full snapshot fields (optional on legacy player_saves rows)
    #[serde(default)]
    pub game_minutes: Option<f32>,
    #[serde(default)]
    pub hp: Option<f32>,
    #[serde(default)]
    pub sp: Option<f32>,
    #[serde(default)]
    pub ult: Option<f32>,
    #[serde(default)]
    pub teoni_spawned: Option<bool>,
    #[serde(default)]
    pub teoni_defeated: Option<bool>,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Bridge {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    horizontal: bool, // true = E-W crossing (top/bottom railings), false = N-S crossing (left/right railings)
}

/// [SPRINT 2 - BAB 4 - TALISMAN]: Randomized BFS-reachable Vector Talisman revealed 1-by-1 via Focused Sense (T).
#[derive(Clone, Debug, Serialize, Deserialize)]
struct TalismanPickup {
    id: String,
    x: f32,
    y: f32,
    vec_x: f32,
    vec_y: f32,
    collected: bool,
    revealed: bool,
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
    skill_element: u8,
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
    // [SPRINT 3 - BAB 5]: Pre-execution HP snapshot for Will Power + Hybrid HP <= 50% player_catches
    pre_exec_hp: f32,
    pre_exec_max_hp: f32,
    target_kind: u8,
    skill_element: u8, // 0=normal, 1=water 2x skill exec, 2=flame 2x skill exec
    skill_scale: f32,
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
            pre_exec_hp: 0.0,
            pre_exec_max_hp: 1.0,
            target_kind: DEMON_NORMAL,
            skill_element: 0,
            skill_scale: 1.0,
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
    attack_cooldown: f32,
    stealth_seed: f32,
    asleep: bool,
}

impl Demon {
    /// AGI & Type-Based Enemy Aggression Factor A in [0.08, 1.00].
    /// Lowered min floor (0.08) gives weaker/low-AGI demons calmer pacing (~2.4s cooldown)
    /// while fast high-AGI Swift demons stay dangerous near MAX (1.00).
    fn aggression(&self) -> f32 {
        if self.kind == DEMON_TEONI {
            return if self.teoni_phase >= 2 { 1.00 } else { 0.72 };
        }
        let agi_norm = ((self.agi - 6.0) / 18.0).clamp(0.0, 1.0);
        let type_bias = match self.kind {
            DEMON_BRUTE => 0.75,
            DEMON_SWIFT => 1.20,
            _ => 0.95,
        };
        ((0.12 + 0.83 * agi_norm) * type_bias).clamp(0.08, 1.00)
    }

    fn inter_attack_cooldown(&self) -> f32 {
        let a = self.aggression();
        2.58 - (2.58 - 0.35) * a
    }

    fn followup_chain_chance(&self) -> f32 {
        let a = self.aggression();
        0.08 + 0.52 * a
    }

    fn stalk_pause_duration(&self) -> f32 {
        let a = self.aggression();
        1.35 - 1.10 * a
    }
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
    style: u8,   // 0=normal, 1=heavy, 2=dash, 3=skill, 4=ultimate, 5=execution
    scale: f32,  // 1.0 normal, up to 2.0 for enhanced/2x skill execution & ult finishers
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
    kind: u8, // 0=pixel, 1=directional spark, 2=water droplet/foam, 3=rising flame ember, 4=water mist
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
    // Phase 2.1: Exact Frame-Synced Tanjiro Combat Animation Telemetry
    attack_anim_active: bool,
    attack_anim_elapsed: f32,
    attack_anim_duration: f32,
    attack_anim_hit_time: f32,
    attack_anim_heavy: bool,
    attack_anim_dash: bool,
    attack_anim_variation: u8,
    parry_flash_timer: f32,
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
    death_timer: f32,
    death_hit_dir_x: f32,
    death_hit_dir_y: f32,
    teoni_defeated: bool,
    teoni_phase2_dialogue_pending: bool,
    teoni_phase2_transforming: bool,
    struggle: StruggleState,
    stealth_thread: StealthThread,
    boss: Option<BossRenderInfo>,
    camp_timer: f32,
    camp_warning_trigger: bool,
    parry_tutorial_trigger: bool,

    // [SPRINT 2 - BAB 4 & SPRINT 3 - BAB 5]: Academic & Progression Snapshot
    bridge_open: bool,
    collected_vectors: Vec<String>,
    talisman_quest_active: bool,
    talismans: Vec<TalismanPickup>,
    active_sensed_talisman_id: Option<String>,
    talismans_dirty: bool,
    near_exit_bridge: bool,
    exit_bridge: Bridge,
    in_map_2: bool,
    teoni_save_prompt_timer: f32,
    nightfall_swarm_active: bool,
    focused_sense_active: bool,
    focused_sense_interrupted: bool,
    current_weather: u8,
    weather_dirty: bool,
    battle_logs_dirty: bool,
    catches_dirty: bool,
    will_power_dirty: bool,
    will_power: u32,
    unlocked_supports: Vec<String>,
    story_supports_unlocked: bool,
    catches: Vec<u8>,
    location_name: String,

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
    exit_bridge: Bridge,
    props: Vec<WorldProp>,
    lanterns: Vec<Lantern>,
    canopies: Vec<CanopyProp>,
    torii: [f32; 2],
    frozen_lake_center: [f32; 2],
}

type ForestMapData = (
    Vec<u8>,
    Vec<Building>,
    Vec<Bridge>,
    Bridge,
    Vec<WorldProp>,
    Vec<Lantern>,
    Vec<CanopyProp>,
    Vec<MedicinalHerb>,
    [f32; 2],
    [f32; 2],
);

fn generate_fujikasane_forest() -> ForestMapData {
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

    // Dedicated Northern Exit Gorge (water chasm sealing the far northern forest boundary until Exit Bridge is opened!)
    for ty in 12..=19usize {
        for tx in 78..=114usize {
            set(&mut tiles, tx, ty, TILE_WATER);
        }
    }
    // North Exit Sanctuary landing pad beyond the Exit Bridge (crossing here enters Map 2!)
    for ty in 6..=10usize {
        for tx in 92..=100usize {
            set(&mut tiles, tx, ty, TILE_PATH);
        }
    }

    // 6. Walkable 3/4 Wooden Bridges (TILE_BRIDGE = 7) cleanly spanning every trail/river crossing!
    let mut bridges = Vec::new();
    let bridge_specs: &[(usize, usize, usize, usize, bool)] = &[
        // (tx, ty, tw, th, horizontal)
        (67, 98, 11, 3, true),    // West Stream Bridge: Central Glade <-> Woodcutter's Cabin
        (106, 117, 4, 12, false), // South-East River Bridge: Central Glade <-> Wisteria Guardhouse
        (78, 121, 4, 12, false),  // South-West River Bridge: Central Glade <-> Weathered Tea Shed
        (134, 114, 4, 12, false), // East River Bridge: Ruined Mountain Shrine <-> Wisteria Guardhouse
        (70, 151, 11, 3, true),   // Southern Loop Bridge: Tea Shed <-> Wisteria Guardhouse
        (156, 44, 12, 3, true),   // Northeast Gorge Bridge: near Mossy Watchtower
        (94, 11, 4, 10, false),   // [SPRINT 2 - BAB 4]: Dedicated Fog-Blocked Northern Exit Bridge -> Map 2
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
    // Guaranteed walkable dirt connector from Northern Wisteria Ridge (96, 32) straight to the Exit Bridge south approach (96, 22)!
    carve_winding_trail(&mut tiles, 96, 34, 96, 22, 0.8, 1.0, 0.0, 2);
    let exit_bridge = bridges
        .last()
        .cloned()
        .expect("Exit Bridge must exist");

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

    // 13. Rich Y-Sorted 3/4 World Props (5 Varied 2x Trees + Bushes, Tall Grass, Fallen Logs, Boulders, Crates, Pebbles)
    // Phase 2.2: Rebalanced tree spacing & density so towering 2x trees frame trails organically without chaotic overlap!
    let mut props = Vec::new();
    let mut placed_trees: Vec<(f32, f32)> = Vec::new();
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

                // Check if this wall tile borders walkable space (forest edge gets lush varied 2x trees!)
                let borders_open = tiles[(ty - 1) * MAP_W + tx] != TILE_WALL
                    || tiles[(ty + 1) * MAP_W + tx] != TILE_WALL
                    || tiles[ty * MAP_W + (tx - 1)] != TILE_WALL
                    || tiles[ty * MAP_W + (tx + 1)] != TILE_WALL;

                // Phase 2.2: Spaced organic placement calibrated for towering 2x tree canopies
                let keep_prob = if borders_open {
                    (tx.is_multiple_of(3) && ty.is_multiple_of(2)) || h.is_multiple_of(9)
                } else {
                    (tx.is_multiple_of(4) && ty.is_multiple_of(3)) || h.is_multiple_of(17)
                };
                if !keep_prob {
                    continue;
                }

                let jx = ((h % 9) as f32 - 4.0) * 0.7;
                let jy = (((h >> 4) % 7) as f32 - 3.0) * 0.6;
                let px = (tx as f32 + 0.5) * TILE_SIZE + jx;
                let py = (ty as f32 + 0.88) * TILE_SIZE + jy;

                // Ensure minimum spacing between neighboring 2x tree trunks so canopies never tangle chaotically!
                let min_tree_sep = if borders_open { 32.0 } else { 42.0 };
                if placed_trees.iter().any(|&(ox, oy)| {
                    let dx = px - ox;
                    let dy = py - oy;
                    dx * dx + dy * dy < min_tree_sep * min_tree_sep
                }) {
                    continue;
                }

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

                if kind <= 4 {
                    placed_trees.push((px, py));
                }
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

                if near_wall && h.is_multiple_of(7) {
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
                } else if near_water && h.is_multiple_of(6) {
                    props.push(WorldProp {
                        x: px,
                        y: py,
                        kind: if (h >> 5).is_multiple_of(2) { 6 } else { 10 }, // Riverbank reeds or pebbles
                        variant: ((h >> 9) % 3) as u8,
                        flip_x: ((h >> 12) & 1) == 1,
                    });
                } else if h.is_multiple_of(23) {
                    props.push(WorldProp {
                        x: px,
                        y: py,
                        kind: if (h >> 7).is_multiple_of(3) { 6 } else { 10 },
                        variant: ((h >> 11) % 3) as u8,
                        flip_x: ((h >> 14) & 1) == 1,
                    });
                }
            } else if t == TILE_PATH && h.is_multiple_of(29) {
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
    (tiles, buildings, bridges, exit_bridge, props, lanterns, canopies, herbs, torii, lake_center)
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

fn hits_bridge_railing(bridges: &[Bridge], px: f32, py: f32) -> bool {
    let rail_thick = 4.5_f32;
    for br in bridges {
        if px >= br.x && px <= br.x + br.w && py >= br.y && py <= br.y + br.h {
            if br.horizontal {
                if py < br.y + rail_thick || py > br.y + br.h - rail_thick {
                    return true;
                }
            } else if px < br.x + rail_thick || px > br.x + br.w - rail_thick {
                return true;
            }
        }
    }
    false
}

fn is_solid_world(tiles: &[u8], bridges: &[Bridge], px: f32, py: f32) -> bool {
    is_solid_tiles(tiles, px, py) || hits_bridge_railing(bridges, px, py)
}

fn hits_wall_world(tiles: &[u8], bridges: &[Bridge], cx: f32, cy: f32) -> bool {
    let half = 6.0;
    is_solid_world(tiles, bridges, cx - half, cy - half)
        || is_solid_world(tiles, bridges, cx + half, cy - half)
        || is_solid_world(tiles, bridges, cx - half, cy + half)
        || is_solid_world(tiles, bridges, cx + half, cy + half)
}

/// 2D line-of-sight tile/obstacle raycast against solid walls (tree trunks, rocks, buildings)
/// and bridge railings. Returns Some(impact_point) if an obstacle blocks the segment.
fn wall_blocks_segment_raw(tiles: &[u8], bridges: &[Bridge], from: Vec2, to: Vec2) -> Option<Vec2> {
    let diff = to.sub(from);
    let dist = diff.norm();
    if dist < 2.0 {
        return None;
    }
    let steps = (dist / 3.5).ceil() as usize;
    let steps = steps.max(1);
    for s in 1..steps {
        let t = s as f32 / steps as f32;
        let p = from.add(diff.scale(t));
        if is_wall_only_tiles(tiles, p.x, p.y) || hits_bridge_railing(bridges, p.x, p.y) {
            return Some(p);
        }
    }
    None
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
    exit_bridge: Bridge,
    props: Vec<WorldProp>,
    lanterns: Vec<Lantern>,
    collider_grid: Vec<Vec<[f32; 3]>>, // Spatial 12x12 chunk grid of solid lantern & prop circle hitboxes [x, y, r]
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
    attack_anim_elapsed: f32,
    attack_anim_duration: f32,
    attack_anim_hit_time: f32,
    attack_anim_heavy: bool,
    attack_anim_dash: bool,
    attack_anim_variation: u8,
    parry_flash_timer: f32,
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
    flame_burst_light_timer: f32,
    flame_burst_light_pos: Vec2,
    flame_burst_light_scale: f32,

    // Cinematic Execution, Struggle, Stealth, 40s Non-Interaction Escalation & Teoni Boss
    cinematic_timer: f32,
    cam_zoom: f32,
    cam_focus: Vec2,
    cam_focus_weight: f32,
    cinematic_grade: f32,
    stealth_prox_smooth: f32,
    time_scale_smooth: f32,
    exec_state: ExecutionState,
    parry_flashes: Vec<ParryFlash>,
    struggle: StruggleState,
    stealth_thread: StealthThread,
    camp_anchor: Vec2,
    camp_timer: f32,
    camp_warning_shown: bool,
    camp_warning_trigger: bool,
    parry_tutorial_shown: bool,
    parry_tutorial_trigger: bool,
    anti_camp_waves: u32,
    teoni_spawned: bool,
    teoni_defeated: bool,
    teoni_phase2_dialogue_pending: bool,
    teoni_phase2_transform_timer: f32,
    teoni_phase2_shockwave_done: bool,
    demon_groan_cd: f32,
    died_during_boss: bool,
    death_timer: f32,
    death_hit_dir: Vec2,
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

    // [SPRINT 2 - BAB 4]: Vector Talismans & Exit Bridge Seal
    bridge_open: bool,
    collected_vectors: Vec<String>,
    talisman_quest_active: bool,
    talismans: Vec<TalismanPickup>,
    active_sensed_talisman_id: Option<String>,
    talismans_dirty: bool,
    in_map_2: bool,
    teoni_save_prompt_timer: f32,
    focused_sense_active: bool,
    focused_sense_interrupted: bool,
    nightfall_swarm_timer: f32,

    // [SPRINT 3 - BAB 5]: Dynamic 3-State Weather, 2-State Enemy Markov, Will Power, Supports & Catches
    current_weather: u8,
    weather_probs: [f64; 3],
    last_weather_half_day: i32,
    weather_dirty: bool,
    enemy_markov_probs: [f64; 2],
    enemy_markov_history: Vec<[f64; 2]>,
    enemy_markov_last_action: String,
    markov_seed: u32,
    will_power: u32,
    will_power_dirty: bool,
    unlocked_supports: Vec<String>,
    story_supports_unlocked: bool,
    catches: Vec<u8>,
    catches_dirty: bool,
    battle_logs: Vec<BattleLogRecord>,
    battle_logs_dirty: bool,
    dev_battle_turn: u32,
    live_battle_turn: u32,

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
        let (tiles, buildings, bridges, exit_bridge, props, lanterns, canopies, herbs, torii, frozen_lake_center) =
            generate_fujikasane_forest();
        let spawn = Vec2::new(SPAWN_TILE_X * TILE_SIZE, SPAWN_TILE_Y * TILE_SIZE);

        // Phase 2.6: Build solid collision hitboxes for stone/wisteria lanterns and solid environmental props
        // (Fallen Log kind=7, Mossy Boulder kind=8, Wooden Crate/Fence kind=9); herbal heal items stay untouched & walkable!
        let mut solid_colliders: Vec<[f32; 3]> = Vec::new();
        for l in &lanterns {
            solid_colliders.push([l.x, l.y + 1.0, 5.2]);
        }
        for p in &props {
            let rad = match p.kind {
                7 => 7.0, // Fallen Broken Log
                8 => 8.5, // Mossy Mountain Boulder
                9 => 6.8, // Porch Crate / Split Fence
                _ => 0.0, // Trees sit on TILE_WALL; bushes/grass/pebbles stay walkable!
            };
            if rad > 0.0 {
                let p_vec = Vec2::new(p.x, p.y);
                let near_spawn = p_vec.sub(spawn).norm() < 32.0;
                let near_door = buildings.iter().any(|b| {
                    let door = Vec2::new(b.door_x, b.roof_y + b.roof_h);
                    p_vec.sub(door).norm() < 26.0
                });
                if !near_spawn && !near_door {
                    solid_colliders.push([p.x, p.y - 2.0, rad]);
                }
            }
        }

        // Build 12x12 chunk spatial grid (256px/cell) so circle collision lookup is O(1) instead of O(N)!
        let grid_w = MAP_W / CHUNK_TILES;
        let grid_h = MAP_H / CHUNK_TILES;
        let cell_px = (CHUNK_TILES as f32) * TILE_SIZE;
        let mut collider_grid: Vec<Vec<[f32; 3]>> = vec![Vec::new(); grid_w * grid_h];
        for c in &solid_colliders {
            let pad = c[2] + 10.0;
            let x0 = ((c[0] - pad) / cell_px).floor().clamp(0.0, (grid_w - 1) as f32) as usize;
            let x1 = ((c[0] + pad) / cell_px).floor().clamp(0.0, (grid_w - 1) as f32) as usize;
            let y0 = ((c[1] - pad) / cell_px).floor().clamp(0.0, (grid_h - 1) as f32) as usize;
            let y1 = ((c[1] + pad) / cell_px).floor().clamp(0.0, (grid_h - 1) as f32) as usize;
            for gy in y0..=y1 {
                for gx in x0..=x1 {
                    collider_grid[gy * grid_w + gx].push(*c);
                }
            }
        }

        let mut engine = Self {
            tiles,
            buildings,
            bridges,
            exit_bridge,
            props,
            lanterns,
            collider_grid,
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
            attack_anim_elapsed: 0.0,
            attack_anim_duration: 0.0,
            attack_anim_hit_time: 0.15,
            attack_anim_heavy: false,
            attack_anim_dash: false,
            attack_anim_variation: 0,
            parry_flash_timer: 0.0,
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
            flame_burst_light_timer: 0.0,
            flame_burst_light_pos: spawn,
            flame_burst_light_scale: 1.0,
            cinematic_timer: 0.0,
            cam_zoom: 1.15,
            cam_focus: spawn,
            cam_focus_weight: 0.0,
            cinematic_grade: 0.0,
            stealth_prox_smooth: 0.0,
            time_scale_smooth: 1.0,
            exec_state: ExecutionState::default(),
            parry_flashes: Vec::new(),
            struggle: StruggleState::default(),
            stealth_thread: StealthThread::default(),
            camp_anchor: spawn,
            camp_timer: 0.0,
            camp_warning_shown: false,
            camp_warning_trigger: false,
            parry_tutorial_shown: false,
            parry_tutorial_trigger: false,
            anti_camp_waves: 0,
            teoni_spawned: false,
            teoni_defeated: false,
            teoni_phase2_dialogue_pending: false,
            teoni_phase2_transform_timer: 0.0,
            teoni_phase2_shockwave_done: false,
            demon_groan_cd: 2.5,
            died_during_boss: false,
            death_timer: 0.0,
            death_hit_dir: Vec2::new(1.0, 0.0),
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
            bridge_open: false,
            collected_vectors: Vec::new(),
            talisman_quest_active: false,
            talismans: Vec::new(),
            active_sensed_talisman_id: None,
            talismans_dirty: false,
            in_map_2: false,
            teoni_save_prompt_timer: 0.0,
            focused_sense_active: false,
            focused_sense_interrupted: false,
            nightfall_swarm_timer: 0.0,
            current_weather: 0,
            weather_probs: WEATHER_STATES[0],
            last_weather_half_day: 0,
            weather_dirty: false,
            enemy_markov_probs: [1.0, 0.0],
            enemy_markov_history: vec![[1.0, 0.0]],
            enemy_markov_last_action: "attack".to_string(),
            markov_seed: 20260216,
            will_power: 0,
            will_power_dirty: false,
            unlocked_supports: Vec::new(),
            story_supports_unlocked: false,
            catches: Vec::new(),
            catches_dirty: false,
            battle_logs: Vec::new(),
            battle_logs_dirty: false,
            dev_battle_turn: 0,
            live_battle_turn: 0,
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

            // [SPRINT 2 - BAB 4]: Muat status segel jembatan & jimat vektor dari SQLite
            self.bridge_open = data.bridge_open;
            self.collected_vectors = data
                .vectors
                .iter()
                .map(|v| v.item_id.clone())
                .collect();

            // [SPRINT 3 - BAB 5]: Muat cuaca Markov, Will Power, support, catches & battle logs
            self.current_weather = data.current_weather.min(2);
            self.weather_probs = WEATHER_STATES[usize::from(self.current_weather)];
            self.will_power = data.will_power.min(1000);
            if let Ok(parsed_supports) = serde_json::from_str::<Vec<String>>(&data.unlocked_supports_json) {
                self.unlocked_supports = parsed_supports;
            }
            self.catches = data
                .catches
                .into_iter()
                .filter(|&c| (1..=3).contains(&c))
                .collect();
            self.battle_logs = data.battle_logs;

            if let Ok(mut parsed_stats) = serde_json::from_str::<PlayerStats>(&data.stats_json) {
                parsed_stats.olfactory = parsed_stats.olfactory.min(100);
                parsed_stats.swordsmanship = parsed_stats.swordsmanship.min(100);
                parsed_stats.concentration = parsed_stats.concentration.min(100);
                parsed_stats.agility = parsed_stats.agility.min(100);
                parsed_stats.willpower = parsed_stats.willpower.min(100);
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

    fn build_vector_records(&self) -> Vec<VectorItemRecord> {
        self.collected_vectors
            .iter()
            .filter_map(|id| {
                VECTOR_TALISMANS
                    .iter()
                    .find(|&&(lbl, _, _)| lbl == id.as_str())
                    .map(|&(lbl, vx, vy)| VectorItemRecord {
                        item_id: lbl.to_string(),
                        vec_x: vx,
                        vec_y: vy,
                    })
            })
            .collect()
    }

    pub fn get_location_name(&self) -> String {
        let p = self.player_pos;
        if p.sub(Vec2::new(self.torii[0], self.torii[1])).norm() < 180.0 {
            return "Wisteria Torii Glade".to_string();
        }
        if p.sub(Vec2::new(self.frozen_lake_center[0], self.frozen_lake_center[1])).norm() < 260.0 {
            return "Frozen Lake".to_string();
        }
        for b in &self.buildings {
            let bc = Vec2::new(b.roof_x + b.roof_w * 0.5, b.roof_y + b.roof_h * 0.5);
            if p.sub(bc).norm() < 220.0 {
                return b.name.clone();
            }
        }
        "Mount Fujikasane Forest".to_string()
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
            bridge_open: self.bridge_open,
            vectors: self.build_vector_records(),
            current_weather: self.current_weather,
            will_power: self.will_power,
            unlocked_supports_json: serde_json::to_string(&self.unlocked_supports)
                .unwrap_or_else(|_| "[]".to_string()),
            catches: self.catches.clone(),
            battle_logs: self.battle_logs.clone(),
            game_minutes: Some(self.game_minutes),
            hp: Some(self.hp),
            sp: Some(self.sp),
            ult: Some(self.ult),
            teoni_spawned: Some(self.teoni_spawned),
            teoni_defeated: Some(self.teoni_defeated),
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    /// 20-Slot Save: export full run snapshot (superset of PersistData).
    pub fn get_slot_snapshot_json(&self) -> String {
        self.get_save_payload_json()
    }

    /// 20-Slot Load: restore complete run state from a saved slot snapshot JSON.
    pub fn load_slot_snapshot_json(&mut self, json: &str) -> bool {
        let Ok(data) = serde_json::from_str::<PersistData>(json) else {
            return false;
        };
        self.load_profile_json(json);
        self.start_world(true);
        if let Some(gm) = data.game_minutes {
            self.game_minutes = gm.clamp(0.0, 1440.0);
            self.last_weather_half_day = (self.game_minutes / 720.0).floor() as i32;
        }
        if let Some(hp) = data.hp {
            self.hp = hp.clamp(1.0, self.max_hp());
        }
        if let Some(sp) = data.sp {
            self.sp = sp.clamp(0.0, self.max_sp());
        }
        if let Some(ult) = data.ult {
            self.ult = ult.clamp(0.0, 100.0);
        }
        self.teoni_spawned = data.teoni_spawned.unwrap_or(false);
        self.teoni_defeated = data.teoni_defeated.unwrap_or(false);
        if self.teoni_spawned && !self.teoni_defeated {
            self.spawn_teoni_boss();
        }
        if self.teoni_defeated && self.game_minutes >= MORNING_COMPLETE_MIN {
            self.activate_talisman_quest();
        }
        self.snap_camera();
        true
    }

    /// Phase 1.2: Seed per-run RNG from true JS runtime entropy so initial/ongoing demon spawns vary every run!
    pub fn set_rng_seed(&mut self, seed_lo: u32, seed_hi: u32) {
        let combined = ((seed_hi as u64) << 32) | (seed_lo as u64);
        self.rng = Rng::new(combined ^ 0x9E37_79B9_7F4A_7C15);
    }

    /// Tab 2 Reset: resets active playthrough back to fresh New Run (00:00, Lv.1, default stats/skills,
    /// Will Power 0, quest/bridge reset) WITHOUT touching any of the 20 SQLite save slots.
    pub fn reset_new_run(&mut self) {
        self.spotted_count = 0;
        self.distance_walked = 0.0;
        self.demons_slain = 0;
        self.run_kills = 0;
        self.player_level = 1;
        self.player_exp = 0;
        self.stat_points = 0;
        self.skill_points = 1;
        self.highest_stage = 1;
        self.stats = PlayerStats::default();
        self.skills = SkillLoadout::default();
        self.bridge_open = false;
        self.collected_vectors.clear();
        self.talisman_quest_active = false;
        self.talismans.clear();
        self.active_sensed_talisman_id = None;
        self.talismans_dirty = false;
        self.in_map_2 = false;
        self.teoni_save_prompt_timer = 0.0;
        self.focused_sense_active = false;
        self.focused_sense_interrupted = false;
        self.nightfall_swarm_timer = 0.0;
        self.current_weather = 0;
        self.weather_probs = WEATHER_STATES[0];
        self.last_weather_half_day = 0;
        self.weather_dirty = false;
        self.enemy_markov_probs = [1.0, 0.0];
        self.enemy_markov_history = vec![[1.0, 0.0]];
        self.enemy_markov_last_action = "attack".to_string();
        self.will_power = 0;
        self.will_power_dirty = false;
        self.unlocked_supports.clear();
        self.catches.clear();
        self.catches_dirty = false;
        self.battle_logs.clear();
        self.battle_logs_dirty = false;
        self.dev_battle_turn = 0;
        self.live_battle_turn = 0;
        self.parry_tutorial_shown = false;
        self.start_world(false);
    }

    // =========================================================================
    // [SPRINT 2 - BAB 4 & SPRINT 3 - BAB 5]: DEVELOPER HUB & ACADEMIC APIs
    // =========================================================================

    /// [SPRINT 2 - BAB 4]: Collect all 4 canonical Vector Talismans (A, B, C, D).
    pub fn dev_collect_all_talismans(&mut self) {
        self.collected_vectors = VECTOR_TALISMANS
            .iter()
            .map(|&(lbl, _, _)| lbl.to_string())
            .collect();
        for t in &mut self.talismans {
            t.revealed = true;
            t.collected = true;
        }
        self.active_sensed_talisman_id = None;
        self.talismans_dirty = true;
        self.pending_sfx.push("ui_upgrade".to_string());
    }

    /// [SPRINT 2 - BAB 4]: Reset Exit Bridge seal and collected talismans.
    pub fn dev_reset_bridge_seal(&mut self) {
        self.bridge_open = false;
        self.in_map_2 = false;
        self.collected_vectors.clear();
        for t in &mut self.talismans {
            t.revealed = false;
            t.collected = false;
        }
        self.active_sensed_talisman_id = None;
        self.talismans_dirty = true;
        self.pending_sfx.push("ui_back".to_string());
    }

    /// Phase 1.3: Reveal/materialize 1 random uncollected talisman upon successful Focused Sense (T) completion!
    pub fn reveal_next_talisman(&mut self) -> String {
        if !self.talisman_quest_active {
            return "{}".to_string();
        }
        if self.talismans.is_empty() {
            self.spawn_reachable_talismans();
        }
        if let Some(active_id) = &self.active_sensed_talisman_id {
            if let Some(t) = self.talismans.iter().find(|t| &t.id == active_id && !t.collected) {
                return serde_json::to_string(t).unwrap_or_else(|_| "{}".to_string());
            }
        }
        let unrevealed_indices: Vec<usize> = self
            .talismans
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.collected && !t.revealed)
            .map(|(i, _)| i)
            .collect();
        let fallback_indices: Vec<usize> = if unrevealed_indices.is_empty() {
            self.talismans
                .iter()
                .enumerate()
                .filter(|(_, t)| !t.collected)
                .map(|(i, _)| i)
                .collect()
        } else {
            unrevealed_indices
        };
        if fallback_indices.is_empty() {
            self.active_sensed_talisman_id = None;
            return "{}".to_string();
        }
        let pick_idx = fallback_indices[(self.rng.next_u64() as usize) % fallback_indices.len()];
        self.talismans[pick_idx].revealed = true;
        self.active_sensed_talisman_id = Some(self.talismans[pick_idx].id.clone());
        serde_json::to_string(&self.talismans[pick_idx]).unwrap_or_else(|_| "{}".to_string())
    }

    /// [SPRINT 2 - BAB 4]: Teleport Tanjiro directly to the South Bridgehead of the Fog-Blocked Exit Bridge.
    pub fn dev_teleport_exit_bridge(&mut self) {
        let eb = self.exit_bridge.clone();
        self.in_map_2 = false;
        let tx = (eb.x + eb.w * 0.5).clamp(64.0, WORLD_W - 64.0);
        let ty = (eb.y + eb.h + 18.0).clamp(64.0, WORLD_H - 64.0);
        self.player_pos = Vec2::new(tx, ty);
        self.player_facing = DIR_UP;
        self.aim_dir = Vec2::new(0.0, -1.0);
        self.camp_anchor = self.player_pos;
        self.snap_camera();
        self.pending_sfx.push("dodge".to_string());
    }

    /// Normal Mode (Developer Mode OFF): directly dispel the mystical fog once all 4 talismans are collected.
    pub fn open_exit_bridge_normal(&mut self) -> bool {
        if self.bridge_open || self.collected_vectors.len() < 4 {
            return false;
        }
        self.unlock_exit_bridge_with_vfx();
        true
    }

    /// [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Developer Mode ON — verify basis span + coordinates for target (4, 2).
    pub fn try_open_exit_bridge(&mut self, id_a: &str, id_b: &str, c1: f32, c2: f32) -> String {
        #[derive(Serialize)]
        struct BridgeSolveRes {
            ok: bool,
            reason: String,
            det: f32,
            spans_plane: bool,
            message: String,
        }
        if id_a == id_b {
            return serde_json::to_string(&BridgeSolveRes {
                ok: false,
                reason: "same_vector".to_string(),
                det: 0.0,
                spans_plane: false,
                message: "Select two distinct talisman vectors.".to_string(),
            })
            .unwrap_or_else(|_| "{}".to_string());
        }
        if !self.collected_vectors.iter().any(|v| v == id_a)
            || !self.collected_vectors.iter().any(|v| v == id_b)
        {
            return serde_json::to_string(&BridgeSolveRes {
                ok: false,
                reason: "not_collected".to_string(),
                det: 0.0,
                spans_plane: false,
                message: "You must collect both talismans first.".to_string(),
            })
            .unwrap_or_else(|_| "{}".to_string());
        }
        let Some(&(_, ax, ay)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_a) else {
            return "{}".to_string();
        };
        let Some(&(_, bx, by)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_b) else {
            return "{}".to_string();
        };
        let a = Vec2::new(ax, ay);
        let b = Vec2::new(bx, by);
        let det = determinant(a, b);
        let valid = spans_plane(a, b);
        if !valid {
            return serde_json::to_string(&BridgeSolveRes {
                ok: false,
                reason: "dependent".to_string(),
                det,
                spans_plane: false,
                message: format!(
                    "Linearly dependent pair ({id_a}, {id_b}): det(B) = 0 — cannot span R²."
                ),
            })
            .unwrap_or_else(|_| "{}".to_string());
        }
        let Some(exact) = coordinates_in_basis(a, b, BRIDGE_TARGET) else {
            return "{}".to_string();
        };
        if (c1 - exact.x).abs() <= BRIDGE_TOLERANCE && (c2 - exact.y).abs() <= BRIDGE_TOLERANCE {
            self.unlock_exit_bridge_with_vfx();
            return serde_json::to_string(&BridgeSolveRes {
                ok: true,
                reason: "opened".to_string(),
                det,
                spans_plane: true,
                message: "Coordinates match (4, 2)! The mystical fog parts.".to_string(),
            })
            .unwrap_or_else(|_| "{}".to_string());
        }
        serde_json::to_string(&BridgeSolveRes {
            ok: false,
            reason: "wrong_coords".to_string(),
            det,
            spans_plane: true,
            message: format!(
                "c1·{id_a} + c2·{id_b} = ({:.2}, {:.2}), does not reach target (4, 2).",
                c1 * a.x + c2 * b.x,
                c1 * a.y + c2 * b.y
            ),
        })
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// Return from Map 2 blank placeholder back to the South Bridgehead of Map 1.
    pub fn exit_map_2_to_forest(&mut self) {
        self.in_map_2 = false;
        let eb = self.exit_bridge.clone();
        self.player_pos = Vec2::new(eb.x + eb.w * 0.5, eb.y + eb.h + 22.0);
        self.player_facing = DIR_DOWN;
        self.aim_dir = Vec2::new(0.0, 1.0);
        self.camp_anchor = self.player_pos;
        self.snap_camera();
    }

    /// Toggle Focused Sense (T) cinematic slow-motion & camera zoom in Rust.
    pub fn set_focused_sense_active(&mut self, active: bool) {
        self.focused_sense_active = active;
        if active {
            self.focused_sense_interrupted = false;
        }
    }

    pub fn ack_talismans_dirty(&mut self) {
        self.talismans_dirty = false;
    }

    pub fn ack_focused_sense_interrupted(&mut self) {
        self.focused_sense_interrupted = false;
    }

    /// [SPRINT 2 - BAB 4 - TUGAS 2]: Check whether two talisman IDs form a valid basis of R².
    pub fn check_basis_valid(&self, id_a: &str, id_b: &str) -> bool {
        let Some(&(_, ax, ay)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_a) else {
            return false;
        };
        let Some(&(_, bx, by)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_b) else {
            return false;
        };
        spans_plane(Vec2::new(ax, ay), Vec2::new(bx, by))
    }

    /// [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Evaluate determinant, spans_plane, and Cramer coordinates for target (4, 2).
    pub fn solve_basis_coordinates_json(&self, id_a: &str, id_b: &str) -> String {
        let Some(&(_, ax, ay)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_a) else {
            return "{}".to_string();
        };
        let Some(&(_, bx, by)) = VECTOR_TALISMANS.iter().find(|&&(l, _, _)| l == id_b) else {
            return "{}".to_string();
        };
        let a = Vec2::new(ax, ay);
        let b = Vec2::new(bx, by);
        let det = determinant(a, b);
        let valid = spans_plane(a, b);
        let coords = coordinates_in_basis(a, b, BRIDGE_TARGET);
        #[derive(Serialize)]
        struct BasisEval {
            det: f32,
            spans_plane: bool,
            c1: Option<f32>,
            c2: Option<f32>,
            target: [f32; 2],
        }
        serde_json::to_string(&BasisEval {
            det,
            spans_plane: valid,
            c1: coords.map(|c| c.x),
            c2: coords.map(|c| c.y),
            target: [BRIDGE_TARGET.x, BRIDGE_TARGET.y],
        })
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// [SPRINT 3 - BAB 5 - TUGAS 1]: Advance 3-state weather by one Markov step (P_weather * e_i) & sample next state.
    pub fn dev_advance_weather(&mut self) -> u8 {
        let basis_vec = WEATHER_STATES[usize::from(self.current_weather.min(2))];
        let next_probs = markov_advance(basis_vec, WEATHER_TRANSITION);
        let (next_state, next_seed) = markov_sample(next_probs, self.markov_seed);
        self.markov_seed = next_seed;
        self.weather_probs = next_probs;
        self.current_weather = (next_state as u8).min(2);
        self.current_weather
    }

    /// [SPRINT 3 - BAB 5]: Force-set weather state (0=Clear, 1=Foggy, 2=Rain) for testing.
    pub fn dev_set_weather(&mut self, weather: u8) {
        self.current_weather = weather.min(2);
        self.weather_probs = markov_advance(
            WEATHER_STATES[usize::from(self.current_weather)],
            WEATHER_TRANSITION,
        );
    }

    /// [SPRINT 3 - BAB 5 - TUGAS 1]: Step 2-state enemy Markov distribution x(k+1) = P_enemy * x(k) & sample action.
    pub fn dev_step_enemy_markov(&mut self) -> String {
        let next_probs = markov_advance(self.enemy_markov_probs, ENEMY_TRANSITION);
        let (state_idx, next_seed) = markov_sample(next_probs, self.markov_seed);
        self.markov_seed = next_seed;
        self.enemy_markov_probs = next_probs;
        self.enemy_markov_history.push(next_probs);
        if self.enemy_markov_history.len() > 6 {
            self.enemy_markov_history.remove(0);
        }
        let action = if state_idx == 0 { "attack" } else { "defend" };
        self.enemy_markov_last_action = action.to_string();
        self.dev_battle_turn += 1;

        let rec = BattleLogRecord {
            battle_id: "dev_markov_duel".to_string(),
            turn_no: self.dev_battle_turn,
            enemy_action: action.to_string(),
            prob_attack: next_probs[0],
            prob_defend: next_probs[1],
        };
        self.battle_logs.push(rec.clone());
        if self.battle_logs.len() > 40 {
            self.battle_logs.remove(0);
        }
        serde_json::to_string(&rec).unwrap_or_else(|_| "{}".to_string())
    }

    /// [SPRINT 3 - BAB 5]: Reset enemy Markov chain back to x(0) = [1.0, 0.0].
    pub fn dev_reset_enemy_markov(&mut self) {
        self.enemy_markov_probs = [1.0, 0.0];
        self.enemy_markov_history = vec![[1.0, 0.0]];
        self.enemy_markov_last_action = "attack".to_string();
        self.dev_battle_turn = 0;
    }

    /// [SPRINT 3 - BAB 5 - TUGAS 2]: Compute stationary eigenvector pi (P*pi = pi) and verify residual |P*pi - pi|.
    pub fn dev_compute_stationary_json(&self) -> String {
        let pi = markov_stationary(ENEMY_TRANSITION);
        let p_pi = markov_advance(pi, ENEMY_TRANSITION);
        let max_diff = (p_pi[0] - pi[0]).abs().max((p_pi[1] - pi[1]).abs());
        #[derive(Serialize)]
        struct StationaryRes {
            pi: [f64; 2],
            p_pi: [f64; 2],
            max_diff: f64,
        }
        serde_json::to_string(&StationaryRes { pi, p_pi, max_diff })
            .unwrap_or_else(|_| "{}".to_string())
    }

    /// [SPRINT 3 - BAB 5 - HYBRID CAPTURE]: Enforces 0 < HP <= 50% max_HP before recording into player_catches.
    pub fn dev_test_capture_check(&mut self, catch_id: u8, current_hp: f32, max_hp: f32) -> bool {
        if !(1..=3).contains(&catch_id) || max_hp <= 0.0 {
            return false;
        }
        let eligible = current_hp > 0.0 && current_hp <= max_hp * 0.5;
        if eligible && !self.catches.contains(&catch_id) {
            self.catches.push(catch_id);
            self.catches.sort();
        }
        eligible
    }

    /// Export full Developer Hub diagnostics snapshot (Bab 4 & Bab 5 matrices, states, history, progression).
    pub fn dev_get_diagnostics_json(&self) -> String {
        let next_weather_probs = markov_advance(
            WEATHER_STATES[usize::from(self.current_weather.min(2))],
            WEATHER_TRANSITION,
        );
        let pi = markov_stationary(ENEMY_TRANSITION);
        #[derive(Serialize)]
        struct DevDiag {
            bridge_open: bool,
            collected_vectors: Vec<String>,
            current_weather: u8,
            weather_matrix: [[f64; 3]; 3],
            weather_next_probs: [f64; 3],
            enemy_matrix: [[f64; 2]; 2],
            enemy_probs: [f64; 2],
            enemy_history: Vec<[f64; 2]>,
            enemy_last_action: String,
            enemy_stationary: [f64; 2],
            dev_battle_turn: u32,
            battle_logs_count: usize,
            will_power: u32,
            unlocked_supports: Vec<String>,
            story_supports_unlocked: bool,
            catches: Vec<u8>,
            game_minutes: f32,
            teoni_spawned: bool,
            teoni_defeated: bool,
        }
        serde_json::to_string(&DevDiag {
            bridge_open: self.bridge_open,
            collected_vectors: self.collected_vectors.clone(),
            current_weather: self.current_weather,
            weather_matrix: WEATHER_TRANSITION,
            weather_next_probs: next_weather_probs,
            enemy_matrix: ENEMY_TRANSITION,
            enemy_probs: self.enemy_markov_probs,
            enemy_history: self.enemy_markov_history.clone(),
            enemy_last_action: self.enemy_markov_last_action.clone(),
            enemy_stationary: pi,
            dev_battle_turn: self.dev_battle_turn,
            battle_logs_count: self.battle_logs.len(),
            will_power: self.will_power,
            unlocked_supports: self.unlocked_supports.clone(),
            story_supports_unlocked: self.story_supports_unlocked,
            catches: self.catches.clone(),
            game_minutes: self.game_minutes,
            teoni_spawned: self.teoni_spawned,
            teoni_defeated: self.teoni_defeated,
        })
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// Developer shortcut: jump directly to 05:00 and spawn Boss Teoni.
    pub fn dev_jump_to_teoni(&mut self) {
        self.game_minutes = TEONI_TRIGGER_MIN;
        self.stage_status = 0;
        if !self.teoni_spawned || self.teoni_defeated {
            self.teoni_spawned = false;
            self.teoni_defeated = false;
            self.spawn_teoni_boss();
        }
    }

    /// Developer shortcut: defeat active Boss Teoni immediately.
    pub fn dev_kill_active_teoni(&mut self) -> bool {
        let mut killed = false;
        for d in &mut self.demons {
            if d.kind == DEMON_TEONI && d.hp > 0.0 {
                d.hp = 0.0;
                killed = true;
            }
        }
        if killed {
            self.cleanup_dead_demons();
            self.will_power = (self.will_power + 50).min(1000);
        }
        killed
    }

    /// Developer shortcut: skip to 07:00 daytime state and activate the 4-Talisman Quest.
    pub fn dev_skip_to_0700(&mut self) {
        self.teoni_spawned = true;
        self.teoni_defeated = true;
        self.stage_status = 0;
        self.in_map_2 = false;
        self.game_minutes = MORNING_COMPLETE_MIN;
        self.hazards.clear();
        self.demons.clear();
        self.activate_talisman_quest();
    }

    /// Developer shortcut: skip to 18:00 Nightfall Swarm to verify relentless endless demon waves.
    pub fn dev_skip_to_1800(&mut self) {
        self.teoni_spawned = true;
        self.teoni_defeated = true;
        self.stage_status = 0;
        self.in_map_2 = false;
        self.game_minutes = NIGHTFALL_SWARM_MIN;
        self.hazards.clear();
        self.activate_talisman_quest();
        self.nightfall_swarm_timer = 0.25;
    }

    /// Developer shortcut: adjust Will Power (+delta or set exact value, clamped 0..=1000).
    pub fn dev_add_will_power(&mut self, delta: i32) -> u32 {
        let next = (self.will_power as i32 + delta).clamp(0, 1000);
        self.will_power = next as u32;
        self.will_power
    }

    pub fn dev_set_will_power(&mut self, value: u32) -> u32 {
        self.will_power = value.min(1000);
        self.will_power
    }

    /// Developer shortcut: toggle story lock for Support Corps characters.
    pub fn dev_toggle_story_supports(&mut self) -> bool {
        self.story_supports_unlocked = !self.story_supports_unlocked;
        self.story_supports_unlocked
    }

    /// Unlock a Support Corps ally using 1000 Will Power (requires story lock lifted; resets Will Power to 0!).
    pub fn unlock_support_with_will_power(&mut self, support_id: &str) -> bool {
        let id = support_id.to_lowercase();
        if !matches!(id.as_str(), "nezuko" | "zenitsu" | "inosuke") {
            return false;
        }
        if !self.story_supports_unlocked || self.will_power < 1000 {
            return false;
        }
        if self.unlocked_supports.contains(&id) {
            return false;
        }
        self.will_power = 0;
        self.unlocked_supports.push(id);
        self.will_power_dirty = true;
        self.pending_sfx.push("level_up".to_string());
        true
    }

    pub fn ack_phase_c_dirty(&mut self) {
        self.weather_dirty = false;
        self.battle_logs_dirty = false;
        self.catches_dirty = false;
        self.will_power_dirty = false;
    }

    /// Developer shortcut: unlock a specific Support character ("nezuko" | "zenitsu" | "inosuke").
    pub fn dev_unlock_support(&mut self, support_id: &str) -> bool {
        let id = support_id.to_lowercase();
        if !matches!(id.as_str(), "nezuko" | "zenitsu" | "inosuke") {
            return false;
        }
        if !self.unlocked_supports.contains(&id) {
            self.unlocked_supports.push(id);
            self.pending_sfx.push("level_up".to_string());
        }
        true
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
            exit_bridge: self.exit_bridge.clone(),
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
        self.attack_anim_elapsed = 0.0;
        self.attack_anim_duration = 0.0;
        self.attack_anim_hit_time = 0.15;
        self.attack_anim_heavy = false;
        self.attack_anim_dash = false;
        self.attack_anim_variation = 0;
        self.parry_flash_timer = 0.0;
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
        self.flame_burst_light_timer = 0.0;
        self.flame_burst_light_pos = self.player_pos;
        self.flame_burst_light_scale = 1.0;
        self.cinematic_timer = 0.0;
        self.cam_zoom = 1.15;
        self.cam_focus = self.player_pos;
        self.cam_focus_weight = 0.0;
        self.cinematic_grade = 0.0;
        self.stealth_prox_smooth = 0.0;
        self.time_scale_smooth = 1.0;
        self.exec_state = ExecutionState::default();
        self.parry_flashes.clear();
        self.struggle = StruggleState::default();
        self.stealth_thread = StealthThread::default();
        self.camp_anchor = self.player_pos;
        self.camp_timer = 0.0;
        self.camp_warning_shown = false;
        self.camp_warning_trigger = false;
        self.parry_tutorial_trigger = false;
        self.anti_camp_waves = 0;
        self.teoni_spawned = false;
        self.teoni_defeated = false;
        self.teoni_phase2_dialogue_pending = false;
        self.teoni_phase2_transform_timer = 0.0;
        self.teoni_phase2_shockwave_done = false;
        self.demon_groan_cd = 2.5;
        self.died_during_boss = false;
        self.death_timer = 0.0;
        self.death_hit_dir = Vec2::new(1.0, 0.0);
        self.iframe_timer = 0.0;
        self.died_during_boss = false;
        self.boss_banner = 0.0;
        self.talisman_quest_active = false;
        self.talismans.clear();
        self.active_sensed_talisman_id = None;
        self.talismans_dirty = false;
        self.in_map_2 = false;
        self.teoni_save_prompt_timer = 0.0;
        self.focused_sense_active = false;
        self.focused_sense_interrupted = false;
        self.nightfall_swarm_timer = 0.0;
        self.game_minutes = 0.0;
        self.last_weather_half_day = 0;
        self.weather_dirty = false;
        self.battle_logs_dirty = false;
        self.catches_dirty = false;
        self.will_power_dirty = false;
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

        // Phase 1.2: True Per-Run Randomized Forest Demon Spawning across validated walkable tiles!
        // Never spawns inside trees, water, houses, lanterns, or within 210px of Tanjiro/Central Torii.
        let mut spawned_anchors: Vec<Vec2> = Vec::with_capacity(18);
        let torii_p = Vec2::new(self.torii[0], self.torii[1]);
        let desired_initial = 18usize;
        let mut attempts = 0usize;
        while spawned_anchors.len() < desired_initial && attempts < 1800 {
            attempts += 1;
            // First 5 demons spawn in a randomized mid-ring (215..420px from player) so early exploration is lively
            // while remaining 13 span the entire 192x192 forest — all strictly randomized per run!
            let p1 = if spawned_anchors.len() < 5 && attempts < 700 {
                let ang = self.rng.range(0.0, PI * 2.0);
                let rad = self.rng.range(215.0, 420.0);
                let tx = ((self.player_pos.x + ang.cos() * rad) / TILE_SIZE).floor().clamp(16.0, (MAP_W - 16) as f32);
                let ty = ((self.player_pos.y + ang.sin() * rad) / TILE_SIZE).floor().clamp(28.0, (MAP_H - 14) as f32);
                Vec2::new((tx + 0.5) * TILE_SIZE, (ty + 0.5) * TILE_SIZE)
            } else {
                let tx = self.rng.range(16.0, (MAP_W - 16) as f32).floor();
                let ty = self.rng.range(28.0, (MAP_H - 14) as f32).floor();
                Vec2::new((tx + 0.5) * TILE_SIZE, (ty + 0.5) * TILE_SIZE)
            };
            if p1.sub(self.player_pos).norm() < 210.0 || p1.sub(torii_p).norm() < 180.0 {
                continue;
            }
            if self.hits_wall(p1.x, p1.y)
                || self.hits_wall(p1.x + 8.0, p1.y)
                || self.hits_wall(p1.x - 8.0, p1.y)
                || self.hits_wall(p1.x, p1.y + 8.0)
                || self.hits_wall(p1.x, p1.y - 8.0)
            {
                continue;
            }
            let in_building = self.buildings.iter().any(|b| {
                p1.x >= b.roof_x - 12.0
                    && p1.x <= b.roof_x + b.roof_w + 12.0
                    && p1.y >= b.roof_y - 12.0
                    && p1.y <= b.roof_y + b.roof_h + 12.0
            });
            if in_building {
                continue;
            }
            let near_lantern = self
                .lanterns
                .iter()
                .any(|l| Vec2::new(l.x, l.y).sub(p1).norm() < 24.0);
            if near_lantern {
                continue;
            }
            let min_spacing = if attempts < 900 { 130.0 } else { 75.0 };
            if spawned_anchors.iter().any(|&o| o.sub(p1).norm() < min_spacing) {
                continue;
            }

            let roll_k = self.rng.next_f32();
            let kind = if roll_k < 0.46 {
                DEMON_NORMAL
            } else if roll_k < 0.78 {
                DEMON_SWIFT
            } else {
                DEMON_BRUTE
            };
            let pers = match self.rng.next_u64() % 3 {
                0 => PERS_AMBUSHER,
                1 => PERS_WATCHER,
                _ => PERS_PATROL,
            };
            let patrol_ang = self.rng.range(0.0, PI * 2.0);
            let patrol_dist = self.rng.range(72.0, 148.0);
            let p2 = Vec2::new(
                (p1.x + patrol_ang.cos() * patrol_dist).clamp(64.0, WORLD_W - 64.0),
                (p1.y + patrol_ang.sin() * patrol_dist).clamp(64.0, WORLD_H - 64.0),
            );
            spawned_anchors.push(p1);
            self.spawn_demon_at(kind, pers, p1, p2);
        }
    }

    /// Boss Death Checkpoint (Phase 1.1): restart at 04:30 (30 real seconds before Teoni appears at 05:00!)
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
        self.game_minutes = minutes.clamp(0.0, MAX_DAY_MIN);
        if self.teoni_defeated && self.game_minutes >= MORNING_COMPLETE_MIN && !self.talisman_quest_active {
            self.activate_talisman_quest();
        }
    }

    pub fn ack_camp_warning(&mut self) {
        self.camp_warning_trigger = false;
    }

    pub fn ack_parry_tutorial(&mut self) {
        self.parry_tutorial_trigger = false;
    }

    pub fn set_parry_tutorial_seen(&mut self, seen: bool) {
        self.parry_tutorial_shown = seen;
        if seen {
            self.parry_tutorial_trigger = false;
        }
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
            if !imminent_threat && self.find_nearby_talisman(38.0).is_some() && self.trigger_interact() {
                return;
            }
            if !imminent_threat
                && self.hp < self.max_hp() - 0.5
                && self.find_nearby_herb().is_some()
                && self.trigger_interact()
            {
                return;
            }
        }
        self.set_guard_state(held, just_pressed);
    }

    pub fn trigger_interact(&mut self) -> bool {
        if self.paused || self.stage_status != 0 || self.struggle.active || self.player_stun_timer > 0.0 {
            return false;
        }
        if let Some(t_idx) = self.find_nearby_talisman(38.0) {
            self.collect_talisman_idx(t_idx);
            return true;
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
                kind: 0,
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
            .max(0.24 + self.stats.agility as f32 * 0.0025);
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
                kind: if self.hinokami_timer > 0.0 { 3 } else { 0 },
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

    pub fn start_teoni_phase2_transform(&mut self) {
        self.teoni_phase2_dialogue_pending = false;
        self.teoni_phase2_transform_timer = 1.35;
        self.teoni_phase2_shockwave_done = false;
        if let Some(t) = self.demons.iter().find(|d| d.kind == DEMON_TEONI) {
            self.cam_focus = t.pos;
        }
    }

    pub fn allocate_stat(&mut self, stat_idx: u8) -> bool {
        const STAT_CAP: u32 = 100;
        if self.stat_points == 0 {
            return false;
        }
        match stat_idx {
            0 => {
                if self.stats.olfactory >= STAT_CAP {
                    return false;
                }
                self.stats.olfactory += 1;
            }
            1 => {
                if self.stats.swordsmanship >= STAT_CAP {
                    return false;
                }
                self.stats.swordsmanship += 1;
            }
            2 => {
                if self.stats.concentration >= STAT_CAP {
                    return false;
                }
                self.stats.concentration += 1;
                self.sp = (self.sp + 3.0).min(self.max_sp());
            }
            3 => {
                if self.stats.agility >= STAT_CAP {
                    return false;
                }
                self.stats.agility += 1;
            }
            4 => {
                if self.stats.willpower >= STAT_CAP {
                    return false;
                }
                self.stats.willpower += 1;
                self.hp = (self.hp + 4.5).min(self.max_hp());
            }
            _ => return false,
        }
        self.stat_points -= 1;
        self.pending_sfx.push("ui_upgrade".to_string());
        true
    }

    pub fn unlock_skill(&mut self, skill_id: u8) -> bool {
        let cost = if is_ultimate_skill(skill_id) { 5 } else { 3 };
        if !(1..=8).contains(&skill_id) || self.skill_points < cost {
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
        self.skill_points -= cost;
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
        if !(1..=8).contains(&skill_id) || !self.skills.unlocked.contains(&skill_id) {
            return false;
        }
        let is_ult = is_ultimate_skill(skill_id);
        let cost = if is_ult { 2 } else { 1 };
        let max_lv = if is_ult { 10 } else { 20 };
        if self.skill_points < cost {
            return false;
        }
        let cur = self.skill_level(skill_id);
        if cur >= max_lv {
            return false;
        }
        self.skill_points -= cost;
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
        self.teoni_save_prompt_timer = (self.teoni_save_prompt_timer - real_dt).max(0.0);
        self.hit_flash = (self.hit_flash - real_dt).max(0.0);
        self.screen_shake = (self.screen_shake - real_dt * 18.0).max(0.0);
        self.wall_contact_timer = (self.wall_contact_timer - real_dt).max(0.0);

        // Map 2 blank placeholder pauses Map 1 world simulation cleanly while keeping ESC / Return accessible
        if self.in_map_2 {
            self.attack_just_pressed = false;
            self.heavy_just_pressed = false;
            self.guard_just_pressed = false;
            return;
        }

        // Frame-rate-independent exponential smoothing for camera zoom, cinematic grade,
        // stealth proximity, and time-scale (silky smooth across Red Thread, Focused Sense & Stealth Kill!)
        let raw_stealth_prox = if self.stealth_thread.active {
            self.stealth_thread.proximity
        } else {
            0.0
        };
        let prox_alpha = 1.0 - (-7.5 * real_dt).exp();
        self.stealth_prox_smooth += (raw_stealth_prox - self.stealth_prox_smooth) * prox_alpha;
        if !self.stealth_thread.active && self.stealth_prox_smooth < 0.002 {
            self.stealth_prox_smooth = 0.0;
        }

        let in_exec = self.exec_state.stage != EXEC_NONE;
        let in_death = self.stage_status == 2;
        let in_phase2_seq = self.teoni_phase2_transform_timer > 0.0;
        // Phase 2.2: Slight default camera zoom-in (1.15x) so Tanjiro's animations, 2x trees & buildings shine!
        let target_zoom = if in_death {
            1.56
        } else if in_phase2_seq {
            1.36
        } else if in_exec {
            if self.exec_state.stage == EXEC_SLEB { 1.36 } else { 1.32 }
        } else if self.cinematic_timer > 0.0 || self.struggle.active || self.focused_sense_active {
            1.32
        } else if self.stealth_prox_smooth > 0.005 {
            1.15 + 0.14 * self.stealth_prox_smooth
        } else {
            1.15
        };
        let target_grade = if in_death || in_exec || in_phase2_seq || self.cinematic_timer > 0.0 || self.struggle.active {
            1.0
        } else if self.stealth_prox_smooth > 0.005 {
            0.55 * self.stealth_prox_smooth
        } else {
            0.0
        };
        let zoom_alpha = 1.0 - (-(if in_death { 3.2 } else { 6.8 }) * real_dt).exp();
        self.cam_zoom += (target_zoom - self.cam_zoom) * zoom_alpha;
        self.cinematic_grade += (target_grade - self.cinematic_grade) * zoom_alpha;

        let target_time_scale = if in_death {
            0.28
        } else if in_phase2_seq {
            0.42
        } else if in_exec {
            match self.exec_state.stage {
                EXEC_LEAD_IN => 0.45,
                EXEC_SLEB => 0.22,
                _ => 0.65,
            }
        } else if self.cinematic_timer > 0.0 {
            0.28
        } else if self.focused_sense_active {
            0.22
        } else if self.stealth_prox_smooth > 0.005 {
            1.0 - 0.35 * self.stealth_prox_smooth
        } else {
            1.0
        };
        let ts_alpha = 1.0 - (-7.2 * real_dt).exp();
        self.time_scale_smooth += (target_time_scale - self.time_scale_smooth) * ts_alpha;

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
            if self.stage_status == 2 {
                self.death_timer += real_dt;
                self.cam_focus = self.player_pos;
                self.cam_focus_weight = (self.cam_focus_weight + real_dt * 3.5).min(1.0);
                self.update_vfx(real_dt * 0.28);
                self.update_camera(real_dt);
            } else {
                self.update_vfx(real_dt);
            }
            self.attack_just_pressed = false;
            self.heavy_just_pressed = false;
            self.guard_just_pressed = false;
            return;
        }

        // Dramatic Teoni Phase 2 Transformation Sequence (violent tremble -> purple aura shockwave!)
        if self.teoni_phase2_transform_timer > 0.0 {
            self.teoni_phase2_transform_timer = (self.teoni_phase2_transform_timer - real_dt).max(0.0);
            self.cam_focus_weight = (self.cam_focus_weight + real_dt * 5.0).min(1.0);
            let refill_frac = (1.0 - self.teoni_phase2_transform_timer / 1.35).clamp(0.0, 1.0);
            if let Some(t) = self.demons.iter_mut().find(|d| d.kind == DEMON_TEONI) {
                t.hp = t.max_hp * refill_frac;
            }
            if let Some(t_pos) = self.demons.iter().find(|d| d.kind == DEMON_TEONI).map(|d| d.pos) {
                self.cam_focus = t_pos;
                if self.teoni_phase2_transform_timer > 0.58 {
                    // Building violent tremor + gathering purple miasma wisps
                    self.screen_shake = self.screen_shake.max(2.6);
                    if self.rng.next_f32() < 0.7 {
                        let a = self.rng.range(0.0, PI * 2.0);
                        let r = self.rng.range(18.0, 44.0);
                        self.particles.push(Particle {
                            pos: t_pos.add(Vec2::new(a.cos() * r, a.sin() * r)),
                            vel: Vec2::new(-a.cos() * 48.0, -a.sin() * 48.0 - 18.0),
                            size: 2.4,
                            color: [178, 72, 245, 245],
                            emissive: true,
                            life: 0.32,
                            max_life: 0.32,
                            kind: 3,
                        });
                    }
                } else if !self.teoni_phase2_shockwave_done {
                    // Unleash massive purple aura shockwave + Teoni roar!
                    self.teoni_phase2_shockwave_done = true;
                    self.screen_shake = self.screen_shake.max(9.2);
                    self.hit_flash = self.hit_flash.max(0.16);
                    self.pending_sfx.push("teoni_roar".to_string());
                    for (ri, max_r) in [(0, 148.0), (1, 108.0), (2, 74.0)] {
                        self.rings.push(RingVfx {
                            pos: t_pos,
                            radius: 10.0 + ri as f32 * 6.0,
                            max_radius: max_r,
                            color: if ri == 0 { [186, 62, 255, 255] } else { [130, 32, 210, 245] },
                            life: 0.55 - ri as f32 * 0.06,
                            max_life: 0.55 - ri as f32 * 0.06,
                        });
                    }
                    for k in 0..48 {
                        let a = (k as f32 / 48.0) * PI * 2.0 + self.rng.range(-0.08, 0.08);
                        let spd = self.rng.range(75.0, 225.0);
                        self.particles.push(Particle {
                            pos: t_pos,
                            vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                            size: if k % 3 == 0 { 3.2 } else { 2.4 },
                            color: if k % 4 == 0 {
                                [238, 178, 255, 255]
                            } else if k % 2 == 0 {
                                [178, 62, 255, 255]
                            } else {
                                [112, 28, 188, 245]
                            },
                            emissive: true,
                            life: 0.55,
                            max_life: 0.55,
                            kind: if k % 3 == 0 { 1 } else { 3 },
                        });
                    }
                }
            }
            self.update_vfx(real_dt);
            self.update_camera(real_dt);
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

        // Time dilation: smooth exponential ramp for Post-execution slow-mo & Stealth Red Thread slow-down!
        if self.cinematic_timer > 0.0 {
            self.cinematic_timer = (self.cinematic_timer - real_dt).max(0.0);
        }
        let dt = real_dt * self.time_scale_smooth.clamp(0.18, 1.0);

        // Dynamic Clock: 1 real sec = 1 in-game minute
        // Holds at 05:59 while Teoni is alive; resumes continuously through Dawn (06:00-07:00),
        // Daytime Talisman Quest (07:00-18:00), and Nightfall Swarm (18:00+) with NO 07:00 cutoff!
        let clock_cap = if self.teoni_spawned && !self.teoni_defeated {
            BOSS_HOLD_MIN
        } else {
            MAX_DAY_MIN
        };
        self.game_minutes = (self.game_minutes + dt).min(clock_cap);

        // Trigger Teoni Boss Battle automatically at 05:00 wherever Tanjiro stands!
        if self.game_minutes >= TEONI_TRIGGER_MIN && !self.teoni_spawned {
            self.spawn_teoni_boss();
        }
        // [SPRINT 2 - BAB 4]: Activate Daytime Talisman Quest strictly at 07:00 (after 06:00-07:00 sunrise burn!)
        if self.teoni_defeated && self.game_minutes >= MORNING_COMPLETE_MIN && !self.talisman_quest_active {
            self.highest_stage = self.highest_stage.max(2);
            self.activate_talisman_quest();
        }

        // [SPRINT 3 - BAB 5 - TUGAS 1]: 0.5-Day Automatic 3-State Weather Markov Scheduler (triggers at 00:00 & 12:00!)
        // Phase 2.5: No natural daytime Fog (06:00-17:59) — if daytime transition samples Foggy (1),
        // redirect cleanly to Clear (0) or Rain (2) proportional to their Markov probabilities!
        // (`markov.rs` remains 100% untouched; Developer menu `dev_set_weather(1)` still overrides at any hour!)
        let cur_half_day = (self.game_minutes / 720.0).floor() as i32;
        if cur_half_day != self.last_weather_half_day {
            self.last_weather_half_day = cur_half_day;
            let basis_vec = WEATHER_STATES[usize::from(self.current_weather.min(2))];
            let next_probs = markov_advance(basis_vec, WEATHER_TRANSITION);
            let (mut next_state, mut next_seed) = markov_sample(next_probs, self.markov_seed);
            let is_daytime = self.game_minutes >= SUNRISE_START_MIN && self.game_minutes < NIGHTFALL_SWARM_MIN;
            if is_daytime && next_state == 1 {
                let p_clear = next_probs[0].max(0.0);
                let p_rain = next_probs[2].max(0.0);
                let denom = (p_clear + p_rain).max(1e-9);
                let (day_pick, seed2) = markov_sample([p_clear / denom, p_rain / denom], next_seed);
                next_seed = seed2;
                next_state = if day_pick == 0 { 0 } else { 2 };
            }
            self.markov_seed = next_seed;
            self.weather_probs = next_probs;
            self.current_weather = (next_state as u8).min(2);
            self.weather_dirty = true;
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
        self.parry_flash_timer = (self.parry_flash_timer - dt).max(0.0);
        if self.attack_anim_duration > 0.0 {
            self.attack_anim_elapsed += dt;
            if self.attack_anim_elapsed >= self.attack_anim_duration {
                self.attack_anim_elapsed = 0.0;
                self.attack_anim_duration = 0.0;
            }
        }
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
        self.demon_groan_cd = (self.demon_groan_cd - dt).max(0.0);
        let sp_regen = 5.5 + self.stats.concentration as f32 * 0.055;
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
                self.posture = (self.posture + 0.85 * dt).min(10.0);
            }
        }

        // 1. Movement & Wall Slide + Frozen Lake Momentum
        self.update_player_movement(dt);

        // 1b. Talisman Walkover Pickup & Opened Exit Bridge -> Map 2 Transition
        if self.talisman_quest_active {
            if let Some(t_idx) = self.find_nearby_talisman(22.0) {
                self.collect_talisman_idx(t_idx);
            }
        }
        if self.bridge_open && !self.in_map_2 {
            let eb = &self.exit_bridge;
            if self.player_pos.x >= eb.x - 16.0
                && self.player_pos.x <= eb.x + eb.w + 16.0
                && self.player_pos.y <= eb.y + 12.0
            {
                self.in_map_2 = true;
                self.focused_sense_active = false;
                self.pending_sfx.push("ui_upgrade".to_string());
                return;
            }
        }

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
        // Sunrise 06:00->07:00 (0->1), bright daytime 07:00->17:00 (1.0), sunset/dusk 17:00->18:00 (1->0), night >= 18:00 (0.0)
        let dawn_progress = if self.game_minutes < SUNRISE_START_MIN {
            0.0
        } else if self.game_minutes < MORNING_COMPLETE_MIN {
            ((self.game_minutes - SUNRISE_START_MIN) / (MORNING_COMPLETE_MIN - SUNRISE_START_MIN))
                .clamp(0.0, 1.0)
        } else if self.game_minutes < DUSK_START_MIN {
            1.0
        } else if self.game_minutes < NIGHTFALL_SWARM_MIN {
            (1.0 - (self.game_minutes - DUSK_START_MIN) / (NIGHTFALL_SWARM_MIN - DUSK_START_MIN))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Dynamic live Objective text tracking Survival -> Teoni -> 07:00 Talisman Quest -> Fog Exit Bridge -> Map 2
        let objective = if self.in_map_2 {
            "Area Under Development — Map 2".to_string()
        } else if self.talisman_quest_active {
            if self.bridge_open {
                "Cross the Exit Bridge to Map 2".to_string()
            } else if self.collected_vectors.len() >= 4 {
                "Clear the Fog at the Exit Bridge".to_string()
            } else {
                format!(
                    "Find the 4 Talismans ({}/4)",
                    self.collected_vectors.len().min(4)
                )
            }
        } else if self.teoni_defeated {
            "Wait for Sunrise (07:00)".to_string()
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

        // Night-Only Telegraph Glints: active strictly < 06:00 or >= 18:00 Nightfall Swarm!
        let is_night = self.game_minutes < SUNRISE_START_MIN || self.game_minutes >= NIGHTFALL_SWARM_MIN;
        let p_power = (self.player_atk() + self.player_def() + self.player_agi()).max(20.0);
        let (player_vib_x, player_vib_y) = if self.exec_state.stage == EXEC_SLEB {
            (
                (self.elapsed * 135.0).sin() * 1.4,
                (self.elapsed * 165.0).cos() * 1.2,
            )
        } else {
            (0.0, 0.0)
        };
        let olf_radius = 210.0;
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

        // Subtle toned-down warm amber WebGL2 point-light flash on Parry (not blinding!)
        for pf in &self.parry_flashes {
            if lights.len() >= 18 {
                break;
            }
            let frac = (pf.timer / pf.max_timer.max(0.01)).clamp(0.0, 1.0);
            lights.push(LightEmit {
                x: pf.pos.x,
                y: pf.pos.y - 6.0,
                radius: 122.0 * (0.75 + 0.25 * frac),
                r: 0.90,
                g: 0.70,
                b: 0.22,
                intensity: 1.05 * frac,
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
                intensity: 1.38,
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
        // Brief warm Flame/Hinokami skill burst light (intensity capped <= 1.50 so sprites never wash out!)
        if self.flame_burst_light_timer > 0.0 && lights.len() < 18 {
            let frac = (self.flame_burst_light_timer / 0.36).clamp(0.0, 1.0);
            let sc = self.flame_burst_light_scale.clamp(1.0, 2.0);
            lights.push(LightEmit {
                x: self.flame_burst_light_pos.x,
                y: self.flame_burst_light_pos.y - 6.0,
                radius: (135.0 + 40.0 * sc) * (0.75 + 0.25 * frac),
                r: 1.0,
                g: 0.42,
                b: 0.10,
                intensity: (1.10 + 0.20 * sc) * frac,
            });
        }

        // Frustum-culled Vector Talisman warm golden lights (STRICTLY revealed & uncollected talismans only!)
        if self.talisman_quest_active {
            for t in &self.talismans {
                if !t.revealed || t.collected || lights.len() >= 18 {
                    continue;
                }
                if t.x + 90.0 < self.cam_pos.x
                    || t.x - 90.0 > self.cam_pos.x + VIEW_W
                    || t.y + 90.0 < self.cam_pos.y
                    || t.y - 90.0 > self.cam_pos.y + VIEW_H
                {
                    continue;
                }
                let pulse = 1.0 + (self.elapsed * 4.5).sin() * 0.14;
                lights.push(LightEmit {
                    x: t.x,
                    y: t.y - 4.0,
                    radius: 82.0 * pulse,
                    r: 0.96,
                    g: 0.82,
                    b: 0.42,
                    intensity: 1.05 * pulse,
                });
            }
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
                    name: "Teoni".to_string(),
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

            // Animated Purple Power-Gap Threat Aura: Teoni Phase 2 locks to maximum 1.0 after shockwave!
            let d_power = d.atk + d.def + d.agi;
            let threat_aura = if d.kind == DEMON_TEONI && d.teoni_phase >= 2 && self.teoni_phase2_shockwave_done {
                1.0
            } else {
                ((d_power - p_power) / (p_power * 0.65)).clamp(0.0, 1.0)
            };
            let (vib_x, vib_y) = if d.kind == DEMON_TEONI && self.teoni_phase2_transform_timer > 0.55 {
                (
                    (self.elapsed * 185.0).cos() * 2.8,
                    (self.elapsed * 210.0).sin() * 2.4,
                )
            } else if self.exec_state.stage == EXEC_SLEB && self.exec_state.demon_id == d.id {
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
            attack_anim_active: self.attack_anim_duration > 0.0,
            attack_anim_elapsed: self.attack_anim_elapsed,
            attack_anim_duration: self.attack_anim_duration,
            attack_anim_hit_time: self.attack_anim_hit_time,
            attack_anim_heavy: self.attack_anim_heavy,
            attack_anim_dash: self.attack_anim_dash,
            attack_anim_variation: self.attack_anim_variation,
            parry_flash_timer: self.parry_flash_timer,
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
            death_timer: self.death_timer,
            death_hit_dir_x: self.death_hit_dir.x,
            death_hit_dir_y: self.death_hit_dir.y,
            teoni_defeated: self.teoni_defeated,
            teoni_phase2_dialogue_pending: self.teoni_phase2_dialogue_pending,
            teoni_phase2_transforming: self.teoni_phase2_transform_timer > 0.0,
            struggle: self.struggle.clone(),
            stealth_thread: self.stealth_thread.clone(),
            boss: boss_info,
            camp_timer: self.camp_timer,
            camp_warning_trigger: self.camp_warning_trigger,
            parry_tutorial_trigger: self.parry_tutorial_trigger,
            bridge_open: self.bridge_open,
            collected_vectors: self.collected_vectors.clone(),
            talisman_quest_active: self.talisman_quest_active,
            talismans: self.talismans.clone(),
            active_sensed_talisman_id: self.active_sensed_talisman_id.clone(),
            talismans_dirty: self.talismans_dirty,
            near_exit_bridge: self.is_near_exit_bridge(),
            exit_bridge: self.exit_bridge.clone(),
            in_map_2: self.in_map_2,
            teoni_save_prompt_timer: self.teoni_save_prompt_timer,
            nightfall_swarm_active: self.game_minutes >= NIGHTFALL_SWARM_MIN && !self.in_map_2,
            focused_sense_active: self.focused_sense_active,
            focused_sense_interrupted: self.focused_sense_interrupted,
            current_weather: self.current_weather,
            weather_dirty: self.weather_dirty,
            battle_logs_dirty: self.battle_logs_dirty,
            catches_dirty: self.catches_dirty,
            will_power_dirty: self.will_power_dirty,
            will_power: self.will_power,
            unlocked_supports: self.unlocked_supports.clone(),
            story_supports_unlocked: self.story_supports_unlocked,
            catches: self.catches.clone(),
            location_name: self.get_location_name(),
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
        let base = 10.0 + self.stats.swordsmanship as f32 * 0.65;
        if self.hinokami_timer > 0.0 {
            base * 1.45
        } else {
            base
        }
    }

    fn player_def(&self) -> f32 {
        10.0 + self.stats.willpower as f32 * 0.65
    }

    fn player_agi(&self) -> f32 {
        12.0 + self.stats.agility as f32 * 0.75
    }

    fn skill_level(&self, skill_id: u8) -> u8 {
        let max_lv = if is_ultimate_skill(skill_id) { 10 } else { 20 };
        if let Some(&lv) = self.skills.levels.get(&skill_id) {
            lv.clamp(1, max_lv)
        } else if self.skills.unlocked.contains(&skill_id) {
            1
        } else {
            0
        }
    }

    fn skill_level_dmg_mult(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        let step = if is_ultimate_skill(skill_id) { 0.08 } else { 0.04 };
        1.0 + (lv - 1) as f32 * step
    }

    fn skill_sp_cost_for(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        (skill_sp_cost(skill_id) - (lv - 1) as f32 * 0.5).max(10.0)
    }

    fn skill_cd_for(&self, skill_id: u8) -> f32 {
        let lv = self.skill_level(skill_id).max(1);
        let lv_cdr = (1.0 - (lv - 1) as f32 * 0.015).max(0.70);
        (skill_base_cd(skill_id) * lv_cdr * self.cdr_mult()).max(1.2)
    }

    // Per-Ultimate duration upgrades ONLY (Section 4.4 — global Breath Endurance passive removed!)
    fn hinokami_duration(&self) -> f32 {
        let lv = self.skill_level(8).max(1);
        8.0 + (lv - 1) as f32 * 0.90
    }

    fn constant_flux_duration(&self) -> f32 {
        let lv = self.skill_level(7).max(1);
        5.0 + (lv - 1) as f32 * 0.65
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
        100.0 + self.stats.willpower as f32 * 4.5
    }

    fn max_sp(&self) -> f32 {
        100.0 + self.stats.concentration as f32 * 1.0
    }

    fn move_speed(&self) -> f32 {
        let base = 98.0;
        // Forced tense walking pace while tracking Stealth Red Thread (Section 2.5)!
        if self.stealth_thread.active {
            return base * 0.46;
        }
        let flow_mult = if self.flowing_dance_timer > 0.0 { 1.32 } else { 1.0 };
        let guard_mult = if self.guard_held { 0.52 } else { 1.0 };
        base * flow_mult * guard_mult
    }

    fn base_slash_damage(&self) -> f32 {
        20.0 + self.stats.swordsmanship as f32 * 0.30
    }

    fn skill_damage_mult(&self) -> f32 {
        1.0
    }

    fn cdr_mult(&self) -> f32 {
        (1.0 / (1.0 + self.stats.concentration as f32 * 0.012)).max(0.50)
    }

    #[allow(dead_code)]
    fn attack_speed_mult(&self) -> f32 {
        1.0 + self.stats.agility as f32 * 0.01
    }

    fn crit_chance(&self) -> f32 {
        (0.10 + self.stats.olfactory as f32 * 0.003).min(0.40)
    }

    fn exp_to_next_level(&self) -> u32 {
        60 + (self.player_level.saturating_sub(1)) * 45
    }

    fn add_ult(&mut self, amount: f32) {
        let mult = 1.0 + self.stats.willpower as f32 * 0.015;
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
            if self.wall_blocks_segment(self.player_pos, d.pos).is_some() {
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

    fn hits_solid_prop_in_grid(grid: &[Vec<[f32; 3]>], cx: f32, cy: f32) -> bool {
        const ENTITY_R: f32 = 5.0;
        let grid_w = MAP_W / CHUNK_TILES;
        let grid_h = MAP_H / CHUNK_TILES;
        let cell_px = (CHUNK_TILES as f32) * TILE_SIZE;
        let gx = (cx / cell_px).floor().clamp(0.0, (grid_w - 1) as f32) as usize;
        let gy = (cy / cell_px).floor().clamp(0.0, (grid_h - 1) as f32) as usize;
        for c in &grid[gy * grid_w + gx] {
            let dx = cx - c[0];
            let dy = cy - c[1];
            let r = c[2] + ENTITY_R;
            if dx * dx + dy * dy < r * r {
                return true;
            }
        }
        false
    }

    fn hits_solid_prop(&self, cx: f32, cy: f32) -> bool {
        Self::hits_solid_prop_in_grid(&self.collider_grid, cx, cy)
    }

    fn hits_wall(&self, cx: f32, cy: f32) -> bool {
        if hits_wall_world(&self.tiles, &self.bridges, cx, cy) {
            return true;
        }
        // Phase 2.6: Solid collision hitboxes for Stone/Wisteria Lanterns & Solid Environmental Decorations!
        // (Medicinal herbs stay completely walkable & untouched!)
        if self.hits_solid_prop(cx, cy) {
            return true;
        }
        // Dense mystical fog wall strictly blocks the Northern Exit Bridge until opened!
        if !self.bridge_open {
            let eb = &self.exit_bridge;
            if cx + 6.0 >= eb.x - 4.0
                && cx - 6.0 <= eb.x + eb.w + 4.0
                && cy - 6.0 <= eb.y + eb.h - 2.0
                && cy + 6.0 >= eb.y - 24.0
            {
                return true;
            }
        }
        false
    }

    /// [SPRINT 2 - BAB 4]: Activate 07:00 Daytime Talisman Quest and spawn 4 BFS-reachable Vector Talismans.
    fn activate_talisman_quest(&mut self) {
        self.talisman_quest_active = true;
        if self.talismans.is_empty() {
            self.spawn_reachable_talismans();
        } else {
            for t in &mut self.talismans {
                t.collected = self.collected_vectors.iter().any(|id| id == &t.id);
            }
        }
        self.pending_sfx.push("ui_upgrade".to_string());
    }

    /// Flood-fill BFS from the main forest trail to guarantee all 4 Vector Talismans spawn
    /// strictly on reachable, non-water, non-building, non-blocked forest tiles!
    fn spawn_reachable_talismans(&mut self) {
        let mut visited = vec![false; MAP_W * MAP_H];
        let mut queue = VecDeque::new();
        let start_tx = (SPAWN_TILE_X as usize).clamp(4, MAP_W - 5);
        let start_ty = (SPAWN_TILE_Y as usize).clamp(4, MAP_H - 5);
        visited[start_ty * MAP_W + start_tx] = true;
        queue.push_back((start_tx, start_ty));

        let mut reachable_quads: [Vec<(f32, f32)>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut all_reachable: Vec<(f32, f32)> = Vec::new();
        let torii = Vec2::new(self.torii[0], self.torii[1]);

        while let Some((tx, ty)) = queue.pop_front() {
            let cx = (tx as f32 + 0.5) * TILE_SIZE;
            let cy = (ty as f32 + 0.5) * TILE_SIZE;

            // Eligible spawn spot: open walkable forest ground (not inside buildings, props/lanterns, exit gorge, or Torii)
            if (26..=MAP_H - 12).contains(&ty) && (14..=MAP_W - 14).contains(&tx) {
                let inside_building = self.buildings.iter().any(|b| {
                    cx >= b.roof_x - 12.0
                        && cx <= b.roof_x + b.roof_w + 12.0
                        && cy >= b.roof_y - 12.0
                        && cy <= b.roof_y + b.roof_h + 12.0
                });
                let on_bridge = self.bridges.iter().any(|br| {
                    cx >= br.x - 10.0 && cx <= br.x + br.w + 10.0 && cy >= br.y - 10.0 && cy <= br.y + br.h + 10.0
                });
                let dist_torii = Vec2::new(cx, cy).sub(torii).norm();
                if !inside_building
                    && !on_bridge
                    && dist_torii > 140.0
                    && !self.hits_solid_prop(cx, cy)
                    && !hits_wall_world(&self.tiles, &self.bridges, cx + 6.0, cy)
                    && !hits_wall_world(&self.tiles, &self.bridges, cx - 6.0, cy)
                    && !hits_wall_world(&self.tiles, &self.bridges, cx, cy + 6.0)
                    && !hits_wall_world(&self.tiles, &self.bridges, cx, cy - 6.0)
                {
                    let qx = usize::from(tx >= MAP_W / 2);
                    let qy = usize::from(ty >= MAP_H / 2);
                    reachable_quads[qy * 2 + qx].push((cx, cy));
                    all_reachable.push((cx, cy));
                }
            }

            const DIRS: [(isize, isize); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            for (dx, dy) in DIRS {
                let nx = tx as isize + dx;
                let ny = ty as isize + dy;
                if nx < 4 || ny < 22 || nx >= (MAP_W - 4) as isize || ny >= (MAP_H - 4) as isize {
                    continue;
                }
                let (ux, uy) = (nx as usize, ny as usize);
                let idx = uy * MAP_W + ux;
                if visited[idx] {
                    continue;
                }
                let ncx = (ux as f32 + 0.5) * TILE_SIZE;
                let ncy = (uy as f32 + 0.5) * TILE_SIZE;
                if !hits_wall_world(&self.tiles, &self.bridges, ncx, ncy) {
                    visited[idx] = true;
                    queue.push_back((ux, uy));
                }
            }
        }

        let mut chosen: Vec<(f32, f32)> = Vec::with_capacity(4);
        let min_dists = [420.0f32, 260.0, 120.0, 0.0];
        // Try picking one randomized spot per quadrant so the 4 talismans span the entire forest!
        for quad in &reachable_quads {
            let pool = if !quad.is_empty() {
                quad
            } else {
                &all_reachable
            };
            if pool.is_empty() {
                continue;
            }
            let mut picked = None;
            'dist_try: for &min_d in &min_dists {
                for _ in 0..64 {
                    let cand = pool[(self.rng.next_u64() as usize) % pool.len()];
                    let ok = chosen
                        .iter()
                        .all(|&(ox, oy)| Vec2::new(cand.0 - ox, cand.1 - oy).norm() >= min_d);
                    if ok {
                        picked = Some(cand);
                        break 'dist_try;
                    }
                }
            }
            if let Some(pos) = picked {
                chosen.push(pos);
            }
        }

        // Fallback safety in case any quadrant was empty
        while chosen.len() < 4 && !all_reachable.is_empty() {
            let cand = all_reachable[(self.rng.next_u64() as usize) % all_reachable.len()];
            chosen.push(cand);
        }

        self.talismans.clear();
        for (i, &(lbl, vx, vy)) in VECTOR_TALISMANS.iter().enumerate() {
            let (px, py) = chosen.get(i).copied().unwrap_or((
                (SPAWN_TILE_X + (i as f32 - 1.5) * 4.0) * TILE_SIZE,
                (SPAWN_TILE_Y - 6.0) * TILE_SIZE,
            ));
            let already = self.collected_vectors.iter().any(|id| id == lbl);
            self.talismans.push(TalismanPickup {
                id: lbl.to_string(),
                x: px,
                y: py,
                vec_x: vx,
                vec_y: vy,
                collected: already,
                revealed: already, // Phase 1.3: Uncollected talismans stay hidden until revealed 1-by-1 via Focused Sense (T)!
            });
        }
    }

    fn find_nearby_talisman(&self, max_dist: f32) -> Option<usize> {
        if !self.talisman_quest_active {
            return None;
        }
        let mut best = None;
        let mut best_d = max_dist;
        for (i, t) in self.talismans.iter().enumerate() {
            if !t.revealed || t.collected {
                continue;
            }
            let d = Vec2::new(t.x, t.y).sub(self.player_pos).norm();
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    fn collect_talisman_idx(&mut self, idx: usize) {
        if idx >= self.talismans.len() || !self.talismans[idx].revealed || self.talismans[idx].collected {
            return;
        }
        self.talismans[idx].collected = true;
        let id = self.talismans[idx].id.clone();
        if self.active_sensed_talisman_id.as_deref() == Some(id.as_str()) {
            self.active_sensed_talisman_id = None;
        }
        let vx = self.talismans[idx].vec_x;
        let vy = self.talismans[idx].vec_y;
        let pos = Vec2::new(self.talismans[idx].x, self.talismans[idx].y);
        if !self.collected_vectors.iter().any(|v| v == &id) {
            self.collected_vectors.push(id.clone());
        }
        self.talismans_dirty = true;
        self.pending_sfx.push("ui_upgrade".to_string());
        self.push_text(
            pos.add(Vec2::new(0.0, -18.0)),
            &format!("Talisman {id} ({}, {})", vx as i32, vy as i32),
            "#f4d27a",
            true,
        );
        self.rings.push(RingVfx {
            pos,
            radius: 4.0,
            max_radius: 42.0,
            color: [244, 210, 122, 240],
            life: 0.42,
            max_life: 0.42,
        });
        for _ in 0..18 {
            let a = self.rng.range(0.0, PI * 2.0);
            let spd = self.rng.range(24.0, 74.0);
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - 22.0),
                size: 2.4,
                color: [244, 210, 122, 255],
                emissive: true,
                life: 0.55,
                max_life: 0.55,
                kind: 1,
            });
        }
    }

    fn is_near_exit_bridge(&self) -> bool {
        let eb = &self.exit_bridge;
        self.player_pos.x >= eb.x - 28.0
            && self.player_pos.x <= eb.x + eb.w + 28.0
            && self.player_pos.y >= eb.y + eb.h - 16.0
            && self.player_pos.y <= eb.y + eb.h + 52.0
    }

    fn unlock_exit_bridge_with_vfx(&mut self) {
        self.bridge_open = true;
        self.pending_sfx.push("dawn_victory".to_string());
        self.screen_shake = self.screen_shake.max(4.5);
        let eb = self.exit_bridge.clone();
        let center = Vec2::new(eb.x + eb.w * 0.5, eb.y + eb.h * 0.65);
        self.rings.push(RingVfx {
            pos: center,
            radius: 10.0,
            max_radius: 110.0,
            color: [195, 232, 255, 245],
            life: 0.65,
            max_life: 0.65,
        });
        for _ in 0..42 {
            let a = self.rng.range(0.0, PI * 2.0);
            let spd = self.rng.range(36.0, 118.0);
            self.particles.push(Particle {
                pos: Vec2::new(
                    eb.x + self.rng.range(0.0, eb.w),
                    eb.y + self.rng.range(0.0, eb.h),
                ),
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - 16.0),
                size: 3.4,
                color: [215, 235, 255, 230],
                emissive: true,
                life: 0.85,
                max_life: 0.85,
                kind: 4,
            });
        }
    }

    fn wall_blocks_segment(&self, from: Vec2, to: Vec2) -> Option<Vec2> {
        wall_blocks_segment_raw(&self.tiles, &self.bridges, from, to)
    }

    fn spawn_wall_impact_sparks(&mut self, pos: Vec2, dir: Vec2) {
        let rev = dir.scale(-1.0);
        let base_ang = rev.y.atan2(rev.x);
        for _ in 0..6 {
            let a = base_ang + self.rng.range(-1.1, 1.1);
            let spd = self.rng.range(55.0, 130.0);
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                size: 2.0,
                color: [255, 234, 172, 245],
                emissive: true,
                life: 0.17,
                max_life: 0.17,
                kind: 1,
            });
        }
    }

    fn spawn_water_burst(
        &mut self,
        pos: Vec2,
        dir: Vec2,
        spread_rad: f32,
        droplets: usize,
        mists: usize,
        scale: f32,
    ) {
        let base_ang = dir.y.atan2(dir.x);
        let sc = scale.clamp(0.8, 2.2);
        for i in 0..droplets {
            let a = base_ang + self.rng.range(-spread_rad, spread_rad);
            let spd = self.rng.range(48.0, 148.0) * (0.82 + 0.25 * sc);
            let foam = i % 3 == 0;
            let col = if foam {
                [226, 252, 255, 255]
            } else if i % 2 == 0 {
                [76, 224, 255, 255]
            } else {
                [24, 138, 232, 245]
            };
            self.particles.push(Particle {
                pos: pos.add(Vec2::new(self.rng.range(-4.0, 4.0) * sc, self.rng.range(-4.0, 4.0) * sc)),
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - self.rng.range(8.0, 26.0)),
                size: if foam { 2.0 } else { 2.2 * (0.9 + 0.15 * sc) },
                color: col,
                emissive: true,
                life: self.rng.range(0.24, 0.42),
                max_life: 0.42,
                kind: 2,
            });
        }
        for _ in 0..mists {
            let a = base_ang + self.rng.range(-spread_rad, spread_rad);
            let spd = self.rng.range(18.0, 56.0) * (0.85 + 0.2 * sc);
            self.particles.push(Particle {
                pos: pos.add(Vec2::new(self.rng.range(-6.0, 6.0) * sc, self.rng.range(-6.0, 6.0) * sc)),
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - 12.0),
                size: 3.0 * (0.85 + 0.2 * sc),
                color: [142, 232, 255, 190],
                emissive: false,
                life: self.rng.range(0.32, 0.54),
                max_life: 0.54,
                kind: 4,
            });
        }
    }

    fn spawn_flame_embers(
        &mut self,
        pos: Vec2,
        dir: Vec2,
        spread_rad: f32,
        count: usize,
        scale: f32,
    ) {
        let base_ang = dir.y.atan2(dir.x);
        let sc = scale.clamp(0.8, 2.2);
        for i in 0..count {
            let a = base_ang + self.rng.range(-spread_rad, spread_rad);
            let spd = self.rng.range(36.0, 138.0) * (0.82 + 0.25 * sc);
            let col = if i % 4 == 0 {
                [255, 240, 152, 255]
            } else if i % 3 == 0 {
                [235, 62, 28, 255]
            } else {
                [255, 132, 34, 255]
            };
            self.particles.push(Particle {
                pos: pos.add(Vec2::new(self.rng.range(-5.0, 5.0) * sc, self.rng.range(-5.0, 5.0) * sc)),
                vel: Vec2::new(a.cos() * spd, a.sin() * spd - self.rng.range(24.0, 62.0)),
                size: if i % 4 == 0 { 2.4 } else { 2.0 },
                color: col,
                emissive: true,
                life: self.rng.range(0.34, 0.62),
                max_life: 0.62,
                kind: 3,
            });
        }
    }

    fn trigger_flame_burst_light(&mut self, pos: Vec2, scale: f32) {
        self.flame_burst_light_pos = pos;
        self.flame_burst_light_scale = scale.clamp(1.0, 2.0);
        self.flame_burst_light_timer = 0.36;
    }

    fn cancel_stealth_thread(&mut self) {
        self.stealth_thread.active = false;
        self.stealth_thread.in_kill_range = false;
        self.stealth_thread.proximity = 0.0;
        self.stealth_thread.gold_timer = 0.0;
    }

    fn break_stealth_and_alert(&mut self, idx: usize) {
        if self.stealth_thread.active {
            self.cancel_stealth_thread();
        }
        if idx >= self.demons.len() {
            return;
        }
        let newly = !self.demons[idx].spotted_player;
        self.demons[idx].spotted_player = true;
        self.demons[idx].alert_timer = self.demons[idx].alert_timer.max(1.6);
        if matches!(self.demons[idx].ai_state, AI_PATROL | AI_WATCH) {
            self.demons[idx].ai_state = AI_CHASE;
            self.demons[idx].attack_cooldown = self.demons[idx].attack_cooldown.min(0.25);
        }
        if newly {
            self.spotted_count += 1;
            self.pending_sfx.push("alert".to_string());
        }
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
            let dash_speed = 275.0;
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
                // [SPRINT 1 - BAB 3 - TUGAS 2 & 3]: Frozen Lake (Tile 2) — vector momentum preserved on release, unit-normalized steering!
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
                        kind: 2,
                    });
                }
            } else {
                // [SPRINT 3 - BAB 5]: Rain (weather == 2) adds mild wet ground inertia (gentler than Ice Lake Tile 2!)
                let target = input.normalize().scale(speed);
                let traction = if self.current_weather == 2 { 9.5 } else { 18.0 };
                let alpha = (traction * dt).min(1.0);
                self.player_vel = self
                    .player_vel
                    .add(target.sub(self.player_vel).scale(alpha));
                if input.norm() < 1e-4 && self.player_vel.norm() < 6.0 {
                    self.player_vel = Vec2::new(0.0, 0.0);
                }
            }
        }

        // [SPRINT 1 - BAB 3 - TUGAS 4 & 5]: Solid obstacle collision via orthogonal projection (`project_onto` & `slide_along_wall`)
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
        let corridor_width = 20.0 + self.stats.olfactory as f32 * 0.40;
        let sense_range = 135.0 + self.stats.olfactory as f32 * 2.2;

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
            self.stealth_thread.in_kill_range =
                dist_to_demon <= 42.0 && self.wall_blocks_segment(self.player_pos, d_pos).is_none();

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
                            kind: 0,
                        });
                    }
                }
            }
            self.stealth_thread.progress_idx = closest_idx;

            // Smooth camera focus anchored on demon (camera blends smoothly via cam_focus_weight!)
            self.cam_focus = d_pos;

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
                    self.pending_sfx.push("stealth_thread_snap".to_string());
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
                    self.pending_sfx.push("stealth_thread_snap".to_string());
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
                            kind: 1,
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
                let clear_los = self.wall_blocks_segment(self.player_pos, d_clone.pos).is_none();
                self.stealth_thread = StealthThread {
                    active: true,
                    demon_id: d_clone.id,
                    points: pts,
                    corridor_width,
                    in_kill_range: best_dist <= 42.0 && clear_los,
                    proximity: 0.0,
                    progress_idx: 0,
                    gold_timer: 0.0,
                };
                self.cam_focus = d_clone.pos;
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
            let is_water_aura = self.flowing_dance_timer > 0.0;
            let (mut range, fov, mut dmg_mult, posture_dmg, elem) = if atk.is_heavy {
                // Dash-Heavy (3.0x DMG, tighter hitbox, ZERO knockback, preserves dash velocity!)
                (42.0, 106.0, 3.00, 4.6, if is_fire { 2 } else if is_water_aura { 1 } else { 3 })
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
                style: 2, // Dash piercing thrust/cleave trail
                scale: if atk.is_heavy { 1.25 } else { 1.05 },
                timer: if atk.is_heavy { 0.24 } else { 0.18 },
                duration: if atk.is_heavy { 0.24 } else { 0.18 },
            });
            self.pending_sfx.push("dash_attack_slash".to_string());
            if is_fire {
                self.pending_sfx.push("flame_slash_2".to_string());
                self.spawn_flame_embers(self.player_pos.add(dir.scale(14.0)), dir, 0.72, 10, 1.1);
                self.trigger_flame_burst_light(self.player_pos.add(dir.scale(16.0)), 1.0);
            } else if elem == 1 {
                self.pending_sfx.push("water_slash_2".to_string());
                self.spawn_water_burst(self.player_pos.add(dir.scale(14.0)), dir, 0.70, 9, 3, 1.05);
            }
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
                if atk.is_heavy {
                    self.pending_sfx.push("heavy_slash_impact".to_string());
                }
                self.screen_shake = self.screen_shake.max(if atk.is_heavy { 4.2 } else { 2.4 });
            }
            return;
        }

        if atk.is_heavy {
            // Heavy Attack (2.5x DMG, 3 variations, reduced/tighter hitbox, ZERO knockback!)
            let is_water_aura = self.flowing_dance_timer > 0.0;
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
            let elem = if is_fire {
                2
            } else if is_water_aura {
                1
            } else {
                3
            };
            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir,
                radius: range,
                fov_deg: fov,
                combo_step: atk.combo_step,
                element: elem,
                style: 1, // Heavy weighty deceleration crescent
                scale: 1.18 + if atk.combo_step == 3 { 0.14 } else { 0.0 },
                timer: 0.28,
                duration: 0.28,
            });
            self.pending_sfx.push("heavy_slash".to_string());
            if is_fire {
                self.pending_sfx.push(format!("flame_slash_{}", atk.combo_step.clamp(1, 3)));
                self.spawn_flame_embers(self.player_pos.add(dir.scale(range * 0.55)), dir, 1.05, 12, 1.2);
                self.trigger_flame_burst_light(self.player_pos.add(dir.scale(range * 0.45)), 1.1);
            } else if elem == 1 {
                self.pending_sfx.push(format!("water_slash_{}", atk.combo_step.clamp(1, 3)));
                self.spawn_water_burst(self.player_pos.add(dir.scale(range * 0.55)), dir, 1.05, 10, 4, 1.15);
            } else {
                // Crisp heavy steel/crimson arc sparks
                for _ in 0..7 {
                    let ang = dir.y.atan2(dir.x) + self.rng.range(-fov * 0.48, fov * 0.48) * PI / 180.0;
                    let pdir = Vec2::new(ang.cos(), ang.sin());
                    let dist = self.rng.range(range * 0.55, range * 1.02);
                    self.particles.push(Particle {
                        pos: self.player_pos.add(pdir.scale(dist)),
                        vel: pdir.scale(self.rng.range(55.0, 130.0)),
                        size: 2.2,
                        color: [255, 224, 152, 245],
                        emissive: true,
                        life: 0.22,
                        max_life: 0.22,
                        kind: 1,
                    });
                }
            }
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
                self.pending_sfx.push("heavy_slash_impact".to_string());
                self.screen_shake = self.screen_shake.max(3.6);
            }
        } else {
            // Light Attack (1.0x DMG, 3 variations, reduced/tighter hitbox, ZERO knockback!)
            let is_water_aura = self.flowing_dance_timer > 0.0;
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
            } else if atk.combo_step == 3 || is_water_aura {
                1
            } else {
                0
            };
            let slash_dur = if atk.combo_step == 3 { 0.18 } else { 0.15 };
            self.slashes.push(SlashVfx {
                pos: self.player_pos,
                dir,
                radius: range,
                fov_deg: fov,
                combo_step: atk.combo_step,
                element,
                style: 0, // Snappy normal combo swing
                scale: if atk.combo_step == 3 { 1.12 } else { 1.0 },
                timer: slash_dur,
                duration: slash_dur,
            });
            let step = atk.combo_step.clamp(1, 3);
            if is_fire {
                self.pending_sfx.push(format!("flame_slash_{step}"));
                self.spawn_flame_embers(
                    self.player_pos.add(dir.scale(range * 0.55)),
                    dir,
                    (fov * 0.5).to_radians(),
                    if step == 3 { 10 } else { 6 },
                    1.0,
                );
            } else if element == 1 {
                self.pending_sfx.push(format!("water_slash_{step}"));
                self.spawn_water_burst(
                    self.player_pos.add(dir.scale(range * 0.55)),
                    dir,
                    (fov * 0.5).to_radians(),
                    if step == 3 { 9 } else { 6 },
                    if step == 3 { 3 } else { 1 },
                    1.0,
                );
            } else {
                self.pending_sfx.push(match step {
                    1 => "slash1".to_string(),
                    2 => "slash2".to_string(),
                    _ => "slash3".to_string(),
                });
                for _ in 0..(if step == 3 { 7 } else { 4 }) {
                    let ang = dir.y.atan2(dir.x)
                        + self.rng.range(-fov * 0.5, fov * 0.5) * PI / 180.0;
                    let pdir = Vec2::new(ang.cos(), ang.sin());
                    let dist = self.rng.range(range * 0.45, range * 1.0);
                    let col = if atk.rhythm_bonus {
                        [110, 232, 255, 255]
                    } else {
                        [215, 240, 255, 235]
                    };
                    self.particles.push(Particle {
                        pos: self.player_pos.add(pdir.scale(dist)),
                        vel: pdir.scale(self.rng.range(45.0, 95.0)),
                        size: 1.8,
                        color: col,
                        emissive: true,
                        life: 0.20,
                        max_life: 0.20,
                        kind: 1,
                    });
                }
            }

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
                if self.wall_blocks_segment(self.player_pos, self.demons[idx].pos).is_none() {
                    self.cancel_stealth_thread();
                    self.pending_attack = None;
                    self.trigger_execution(idx, self.player_atk(), self.base_slash_damage(), false, 0);
                    return;
                }
            }
        }

        // 2. Dual-Input (LMB OR RMB) Posture-Broken Execution (Section 2.5)
        if exec_pressed && self.attack_timer <= 0.10 {
            if let Some(exec_idx) = self.find_executable_demon() {
                self.guard_held = false;
                self.parry_window_timer = 0.0;
                self.pending_attack = None;
                self.trigger_execution(exec_idx, self.player_atk(), self.base_slash_damage(), false, 0);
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
            let startup = if is_heavy { 0.14 } else { 0.08 };
            self.attack_anim_elapsed = 0.0;
            self.attack_anim_duration = self.attack_timer;
            self.attack_anim_hit_time = startup;
            self.attack_anim_heavy = is_heavy;
            self.attack_anim_dash = true;
            self.attack_anim_variation = 2;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
            self.pending_attack = Some(PendingPlayerAttack {
                is_heavy,
                is_dash: true,
                combo_step: 3,
                startup_timer: startup,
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
            self.attack_anim_elapsed = 0.0;
            self.attack_anim_duration = 0.60;
            self.attack_anim_hit_time = 0.30;
            self.attack_anim_heavy = true;
            self.attack_anim_dash = false;
            self.attack_anim_variation = self.heavy_combo_step.saturating_sub(1);
            self.combo_reset_timer = 1.15;
            self.player_facing = Self::vec_to_facing(self.aim_dir, self.player_facing);
            self.pending_sfx.push("heavy_slash_windup".to_string());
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
            self.attack_anim_elapsed = 0.0;
            self.attack_anim_duration = 0.30;
            self.attack_anim_hit_time = 0.15;
            self.attack_anim_heavy = false;
            self.attack_anim_dash = false;
            self.attack_anim_variation = self.combo_step.saturating_sub(1);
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
        self.pending_sfx.push("posture_break_enemy".to_string());
        // NO expanding red ring and NO floating arcade callout words (Section 2.5)!
    }

    fn trace_walkable_step(&self, from: Vec2, delta: Vec2) -> Vec2 {
        let dist = delta.norm();
        if dist < 1e-4 {
            return from;
        }
        let step_len = 3.0_f32;
        let steps = (dist / step_len).ceil().max(1.0) as usize;
        let mut pos = from;
        let mut step_vec = delta.scale(1.0 / steps as f32);
        for _ in 0..steps {
            let mut next = pos.add(step_vec);
            if self.hits_wall(next.x, pos.y) {
                step_vec = step_vec.slide_along_wall(Vec2::new(1.0, 0.0));
                next.x = pos.x;
            }
            if self.hits_wall(next.x, next.y) {
                step_vec = step_vec.slide_along_wall(Vec2::new(0.0, 1.0));
                next.y = pos.y;
            }
            if self.hits_wall(next.x, next.y) {
                break;
            }
            pos = next;
        }
        pos
    }

    fn compute_safe_dash_through(&self, origin: Vec2, target_pos: Vec2, dir: Vec2) -> (Vec2, Vec2) {
        // Step-by-step raycast + slide_along_wall from origin -> target_pos -> far side
        // so Tanjiro NEVER teleports through or clips behind solid walls/railings/rivers!
        let safe_contact = self.trace_walkable_step(origin, target_pos.sub(origin));
        let unit = if dir.norm() > 1e-4 {
            dir.normalize()
        } else {
            return (safe_contact, safe_contact);
        };
        let safe_exit = self.trace_walkable_step(safe_contact, unit.scale(34.0));
        (safe_contact, safe_exit)
    }

    fn start_execution_choreography(
        &mut self,
        idx: usize,
        win_damage: Option<f32>,
        skill_element: u8,
        skill_scale: f32,
    ) {
        if idx >= self.demons.len() {
            return;
        }
        let d_pos = self.demons[idx].pos;
        let d_id = self.demons[idx].id;
        let pre_exec_hp = self.demons[idx].hp;
        let pre_exec_max_hp = self.demons[idx].max_hp.max(1.0);
        let target_kind = self.demons[idx].kind;
        let raw_dir = d_pos.sub(self.player_pos);
        let dash_dir = if raw_dir.norm() > 1e-4 {
            raw_dir.normalize()
        } else {
            self.aim_dir.normalize()
        };
        let (safe_contact, exit_pos) = self.compute_safe_dash_through(self.player_pos, d_pos, dash_dir);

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
            contact_pos: safe_contact,
            exit_pos,
            dash_dir,
            win_damage,
            sleb_sfx_played: false,
            pre_exec_hp,
            pre_exec_max_hp,
            target_kind,
            skill_element,
            skill_scale: skill_scale.clamp(1.0, 2.0),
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
                // Stage 2 (~0.09s): Auto-dash swiftly into target via wall-safe step trace!
                let t = (1.0 - self.exec_state.timer / 0.09).clamp(0.0, 1.0);
                let desired_p = self.exec_state.start_pos.add(
                    self.exec_state.contact_pos.sub(self.exec_state.start_pos).scale(t),
                );
                self.player_pos = self.trace_walkable_step(self.player_pos, desired_p.sub(self.player_pos));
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
                let next_d = self.trace_walkable_step(self.demons[idx].pos, creep);
                self.demons[idx].pos = next_d;
                self.player_pos = self.trace_walkable_step(self.player_pos, dash_dir.scale(14.0 * real_dt));

                if self.exec_state.timer <= 0.0 {
                    // Enter Stage 4: Snap-Through Cleave (`exec_srekk`)!
                    self.exec_state.stage = EXEC_SREKK;
                    self.exec_state.timer = 0.14;
                    self.exec_state.start_pos = self.player_pos;
                    self.exec_state.exit_pos = self.trace_walkable_step(self.player_pos, dash_dir.scale(34.0));
                    self.pending_sfx.push("exec_srekk".to_string());
                    self.hit_flash = 0.18;
                    self.screen_shake = self.screen_shake.max(6.8);

                    let d_pos = self.demons[idx].pos;
                    let sk_elem = self.exec_state.skill_element;
                    let sk_scale = self.exec_state.skill_scale;
                    let exec_elem = if sk_elem == 1 || sk_elem == 2 { sk_elem } else { 3 };
                    let exec_rad = 62.0 * (0.75 + 0.25 * sk_scale);
                    self.slashes.push(SlashVfx {
                        pos: d_pos.sub(dash_dir.scale(14.0)),
                        dir: dash_dir,
                        radius: exec_rad,
                        fov_deg: if sk_scale > 1.5 { 220.0 } else { 155.0 },
                        combo_step: 3,
                        element: exec_elem,
                        style: if sk_scale > 1.5 { 4 } else { 5 },
                        scale: sk_scale,
                        timer: 0.28,
                        duration: 0.28,
                    });
                    if sk_elem == 1 {
                        self.pending_sfx.push("water_ult_finish".to_string());
                        self.spawn_water_burst(d_pos, dash_dir, PI, 20, 8, sk_scale);
                    } else if sk_elem == 2 {
                        self.pending_sfx.push("flame_ember_burst".to_string());
                        self.spawn_flame_embers(d_pos, dash_dir, PI, 24, sk_scale);
                        self.trigger_flame_burst_light(d_pos, sk_scale);
                    } else {
                        self.spawn_sparks(d_pos, dash_dir, false);
                    }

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
                            if self.demons[idx].kind == DEMON_TEONI {
                                self.demons[idx].max_posture =
                                    (self.demons[idx].max_posture + 1.0).min(20.0);
                                self.demons[idx].posture = self.demons[idx].max_posture;
                            } else {
                                self.demons[idx].posture = 5.0;
                            }
                            self.demons[idx].ai_state = AI_CHASE;
                            self.demons[idx].stun_timer = 0.0;
                            self.demons[idx].opening_thread_timer = 0.0;
                            win_dmg
                        }
                    };
                    let mut exec_killed = self.demons[idx].hp <= 0.0;
                    let pre_hp = self.exec_state.pre_exec_hp;
                    let pre_max_hp = self.exec_state.pre_exec_max_hp;
                    let exec_kind = self.exec_state.target_kind;
                    self.posture = (self.posture + 10.0 * 0.25).min(10.0);
                    if exec_kind == DEMON_TEONI {
                        let max_hp = self.max_hp();
                        self.hp = (self.hp + max_hp * 0.10).min(max_hp);
                        if self.demons[idx].teoni_phase == 1 && self.demons[idx].hp <= 0.0 {
                            self.demons[idx].hp = 0.0;
                            self.demons[idx].teoni_phase = 2;
                            self.demons[idx].speed = 80.0;
                            self.demons[idx].state_timer = 0.45;
                            self.demons[idx].ai_state = AI_CHASE;
                            self.demons[idx].teoni_attack = TEONI_ATK_NONE;
                            self.teoni_phase2_dialogue_pending = true;
                            self.teoni_phase2_shockwave_done = false;
                            exec_killed = false;
                        }
                    }
                    self.demons[idx].last_hit_dir = dash_dir;
                    self.demons[idx].hurt_flash = 0.25;
                    self.push_text(
                        d_pos.add(Vec2::new(0.0, -18.0)),
                        &format!("{}", dealt.round() as i32),
                        "#ff4b69",
                        true,
                    );
                    if exec_killed {
                        self.grant_execution_will_power_and_catch(d_pos, exec_kind, pre_hp, pre_max_hp);
                    }
                    self.cleanup_dead_demons();
                }
            }
            EXEC_SREKK => {
                // Stage 4: Snap out the far side at high speed via wall-safe step trace!
                let t = (1.0 - self.exec_state.timer / 0.14).clamp(0.0, 1.0);
                let desired_p = self.exec_state.start_pos.add(
                    self.exec_state.exit_pos.sub(self.exec_state.start_pos).scale(t),
                );
                self.player_pos = self.trace_walkable_step(self.player_pos, desired_p.sub(self.player_pos));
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

    /// [SPRINT 3 - BAB 5 - WILL POWER & HYBRID CAPTURE]:
    /// Execution kills grant randomized Will Power (5-20 base demons, 20-100 Boss Teoni, capped at 1000)
    /// with clean small white floating text. If a base demon had 0 < HP <= 50% max_HP right before
    /// the killing Execution, automatically records its catch_id (1=Normal, 2=Swift, 3=Brute) into player_catches!
    fn grant_execution_will_power_and_catch(
        &mut self,
        pos: Vec2,
        kind: u8,
        pre_exec_hp: f32,
        pre_exec_max_hp: f32,
    ) {
        let gain: u32 = if kind == DEMON_TEONI {
            10 + (self.rng.next_u64() % 41) as u32 // 10..=50
        } else {
            5 + (self.rng.next_u64() % 6) as u32 // 5..=10
        };
        self.will_power = (self.will_power + gain).min(1000);
        self.will_power_dirty = true;
        self.push_text(
            pos.add(Vec2::new(0.0, -6.0)),
            &format!("+{gain} Will Power"),
            "#f5f5f5",
            false,
        );

        // Phase 1.1: Execution Kill Heal Reward — heal Tanjiro for 10% of Max HP!
        let max_hp = self.max_hp();
        let exec_heal = (max_hp * 0.10).round().max(1.0);
        if self.hp < max_hp - 0.1 {
            self.hp = (self.hp + exec_heal).min(max_hp);
            self.push_text(
                self.player_pos.add(Vec2::new(0.0, -22.0)),
                &format!("+{} HP", exec_heal as i32),
                "#5ce09e",
                false,
            );
        }

        // Hybrid player_catches compliance (0 < HP <= 50% max_HP strictly before killing Execution!)
        if kind <= DEMON_BRUTE && pre_exec_max_hp > 0.0 && pre_exec_hp > 0.0 && pre_exec_hp <= pre_exec_max_hp * 0.5 {
            let catch_id = kind + 1; // 1=Normal, 2=Swift, 3=Brute
            if !self.catches.contains(&catch_id) {
                self.catches.push(catch_id);
                self.catches.sort();
                self.catches_dirty = true;
            }
        }
    }

    fn trigger_execution(
        &mut self,
        idx: usize,
        atk_effective: f32,
        skill_doubled_dmg: f32,
        from_skill: bool,
        skill_element: u8,
    ) {
        if idx >= self.demons.len() {
            return;
        }
        let d_def = self.demons[idx].def;
        let d_pos = self.demons[idx].pos;
        let d_id = self.demons[idx].id;
        self.camp_timer = 0.0;
        let exec_scale = if from_skill { 2.0 } else { 1.0 };

        if atk_effective >= d_def {
            // Outcome 1: Clean Decapitation -> Multi-stage `sleb` -> `srekk` choreography!
            self.start_execution_choreography(idx, None, skill_element, exec_scale);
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
                skill_element,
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
                kind: 1,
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
            let sk_elem = self.struggle.skill_element;
            let sk_scale = if self.struggle.from_skill { 2.0 } else { 1.0 };
            self.struggle.active = false;
            self.start_execution_choreography(idx, Some(win_dmg), sk_elem, sk_scale);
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
    // ENEMY REACTIVE DEFENSE AI (`AGI` Curve & Skill Mutual Recoil; Instant Counter Removed in Phase 1.1)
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
        let mut wall_hits = Vec::new();
        for (idx, d) in self.demons.iter().enumerate() {
            if !d.asleep && trainer_can_see(origin, dir, d.pos, range + d.radius, fov_deg) {
                if let Some(hit_pt) = self.wall_blocks_segment(origin, d.pos) {
                    wall_hits.push(hit_pt);
                } else {
                    hit_indices.push(idx);
                }
            }
        }
        for wp in wall_hits {
            self.spawn_wall_impact_sparks(wp, dir);
        }
        if hit_indices.is_empty() {
            return 0;
        }

        self.camp_timer = 0.0; // Combat interaction resets 40s silent ambush timer!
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
                let sk_elem = if apply_burn || self.hinokami_timer > 0.0 { 2 } else { 1 };
                self.trigger_execution(idx, atk_effective, base_dmg * 2.0, true, sk_elem);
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
                    self.break_stealth_and_alert(idx);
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
                        // Phase 1.1: Enemy instant counter-attack removed — demon returns cleanly to AI_CHASE after dash!
                        d.counter_pending = false;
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
                            // Phase 1.1: Enemy instant counter-attack after parry completely removed!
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
            if apply_burn {
                d.burn_timer = 3.2;
            }

            let d_pos = d.pos;
            let broken_now = d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED;
            self.break_stealth_and_alert(idx);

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

            // Crisp directional pixel-art sparks + elemental hit droplets/embers on impact!
            for i in 0..7 {
                let v = kb_dir
                    .scale(self.rng.range(60.0, 145.0))
                    .add(Vec2::new(self.rng.range(-48.0, 48.0), self.rng.range(-48.0, 48.0)));
                let (col, kind, emissive) = if apply_burn {
                    (
                        if i % 2 == 0 { [255, 224, 118, 255] } else { [255, 108, 34, 255] },
                        if i < 3 { 1 } else { 3 },
                        true,
                    )
                } else if is_skill || rhythm_bonus {
                    (
                        if i < 3 { [255, 246, 200, 255] } else { [82, 226, 255, 255] },
                        if i < 3 { 1 } else { 2 },
                        true,
                    )
                } else if i < 3 {
                    ([255, 238, 178, 255], 1, true)
                } else {
                    ([205, 36, 52, 255], 0, false)
                };
                self.particles.push(Particle {
                    pos: d_pos,
                    vel: v,
                    size: if kind == 1 { 2.0 } else { 2.2 },
                    color: col,
                    emissive,
                    life: if kind == 3 { 0.36 } else { 0.24 },
                    max_life: if kind == 3 { 0.36 } else { 0.24 },
                    kind,
                });
            }

            if broken_now {
                self.break_enemy_posture(idx);
            }
        }

        if any_hit {
            // NO ULT gain on hits — ULT fills EXCLUSIVELY from killing enemies (Section 2.2)!
            self.pending_sfx.push("hit".to_string());
            self.pending_sfx.push("pixel_spark_hit".to_string());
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
                kind: 1,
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
        self.attack_anim_elapsed = 0.0;
        self.attack_anim_duration = 0.0;
        self.screen_shake = self.screen_shake.max(5.5);
        self.pending_sfx.push("posture_break_player".to_string());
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

        self.camp_timer = 0.0; // Enemy interaction resets 40s silent ambush timer!
        let player_def = self.player_def();

        // Full 360-degree Parry & Guard (including attacks from behind!)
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
        let spark_dir = if incoming_dir.norm() > 1e-4 {
            incoming_dir
        } else {
            guard_facing
        };

        // 1. PERFECT PARRY (Pressed Parry within <= 0.30s before impact — works from ANY 360° angle!)
        if self.parry_window_timer > 0.0 && self.player_stun_timer <= 0.0 {
            self.parry_window_timer = 0.0;
            self.parry_flash_timer = 0.26; // Phase 2.1: Crisp Parry Flash stance animation cue on Tanjiro!
            self.posture = (self.posture + 1.0).min(10.0); // Immediate +1.0 Posture recovery
            self.hit_stop_timer = 0.05; // 50ms micro hit-stop
            self.screen_shake = self.screen_shake.max(3.8);
            self.pending_sfx.push("parry_clang".to_string());
            let spark_pos = self.player_pos.add(spark_dir.scale(10.0));
            self.spawn_sparks(spark_pos, spark_dir, true);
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

        // 2. BLOCK (Holding Parry/Guard — works from ANY 360° angle!)
        if self.guard_held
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
            self.spawn_sparks(self.player_pos.add(spark_dir.scale(8.0)), spark_dir, false);
            if self.posture <= 0.0 {
                self.trigger_player_posture_break();
            }
            return;
        }

        // 3. UNGUARDED DIRECT HIT (Attacks from behind also land here! NO full-screen red flash!)
        // Taking damage immediately cancels Focused Sense and restores normal camera & time!
        if self.focused_sense_active {
            self.focused_sense_active = false;
            self.focused_sense_interrupted = true;
        }
        let reduction = (self.stats.willpower as f32 * 0.0045).min(0.45);
        let taken = (raw_damage * (1.0 - reduction)).max(1.0);
        self.hp = (self.hp - taken).max(0.0);
        self.posture = (self.posture - 1.4).max(0.0);
        self.posture_regen_delay = 5.0;
        self.iframe_timer = 0.52;
        self.hurt_flash = 0.25;
        self.pending_attack = None;
        self.attack_anim_elapsed = 0.0;
        self.attack_anim_duration = 0.0;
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
            self.death_timer = 0.0;
            self.death_hit_dir = bdir;
            self.cam_focus = self.player_pos;
            self.screen_shake = self.screen_shake.max(7.2);
            self.pending_sfx.push("blood_splatter".to_string());
            self.pending_sfx.push("execution_slash".to_string());
            // Expressive directional blood burst from neck separation + ground droplets!
            for i in 0..22 {
                let ang = bdir.y.atan2(bdir.x) + self.rng.range(-0.95, 0.95);
                let spd = self.rng.range(45.0, 155.0);
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(0.0, -8.0)),
                    vel: Vec2::new(ang.cos() * spd, ang.sin() * spd - self.rng.range(10.0, 42.0)),
                    size: if i % 3 == 0 { 2.6 } else { 1.8 },
                    color: if i % 4 == 0 { [235, 34, 52, 255] } else { [168, 16, 30, 245] },
                    emissive: false,
                    life: self.rng.range(0.45, 0.95),
                    max_life: 0.95,
                    kind: 2,
                });
            }
            for i in 0..9 {
                let ang = bdir.y.atan2(bdir.x) + self.rng.range(-0.85, 0.85);
                let sd = Vec2::new(ang.cos(), ang.sin());
                let bp = self.player_pos.add(sd.scale(self.rng.range(2.0, 26.0)));
                self.pending_blood.push([
                    bp.x,
                    bp.y,
                    sd.x,
                    sd.y,
                    if i < 3 { self.rng.range(14.0, 22.0) } else { self.rng.range(7.0, 13.0) },
                    (self.rng.next_u64() % 4) as f32,
                ]);
            }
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

        // Casting an active combat skill while on the Red Thread immediately breaks stealth
        // and alerts the tracked demon if within earshot/attack reach!
        if self.stealth_thread.active {
            let tid = self.stealth_thread.demon_id;
            self.cancel_stealth_thread();
            if let Some(s_idx) = self.demons.iter().position(|d| d.id == tid && !d.asleep) {
                if self.demons[s_idx].pos.sub(self.player_pos).norm() <= 160.0 {
                    self.break_stealth_and_alert(s_idx);
                }
            }
        }

        // Check if an executable Posture-Broken enemy is in skill reach -> 2x Skill Execution!
        if let Some(exec_idx) = self.find_executable_demon() {
            let sun_bonus = if is_fire && !is_ultimate_skill(skill_id) { 1.40 } else { 1.0 };
            let doubled = base * skill_atk_multiplier(skill_id) * sun_bonus * 2.0;
            let sk_elem = if is_fire || skill_id == 8 { 2 } else { 1 };
            self.pending_sfx.push(if sk_elem == 2 { "flame_skill_cast" } else { "water_skill_cast" }.to_string());
            self.trigger_execution(exec_idx, atk_skill, doubled, true, sk_elem);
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
                        style: 3,
                        scale: 1.35,
                        timer: 0.30,
                        duration: 0.30,
                    });
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 12.0,
                        max_radius: 90.0,
                        color: [255, 132, 36, 255],
                        life: 0.36,
                        max_life: 0.36,
                    });
                    self.spawn_flame_embers(self.player_pos, self.aim_dir, PI, 24, 1.45);
                    self.trigger_flame_burst_light(self.player_pos, 1.4);
                    self.screen_shake = self.screen_shake.max(6.2);
                    self.pending_sfx.push("flame_skill_cast".to_string());
                    self.pending_sfx.push("flame_ember_burst".to_string());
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
                        style: 3,
                        scale: 1.25,
                        timer: 0.26,
                        duration: 0.26,
                    });
                    self.spawn_water_burst(self.player_pos.add(self.aim_dir.scale(28.0)), self.aim_dir, 1.15, 16, 6, 1.25);
                    self.screen_shake = self.screen_shake.max(4.5);
                    self.pending_sfx.push("water_skill_cast".to_string());
                    self.pending_sfx.push("water_slash_3".to_string());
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
                        style: 3,
                        scale: 1.30,
                        timer: 0.28,
                        duration: 0.28,
                    });
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos.add(self.water_wheel_dir.scale(16.0)),
                        dir: self.water_wheel_dir.scale(-1.0),
                        radius: 62.0,
                        fov_deg: 155.0,
                        combo_step: 3,
                        element: 2,
                        style: 3,
                        scale: 1.20,
                        timer: 0.26,
                        duration: 0.26,
                    });
                    self.spawn_flame_embers(self.player_pos, self.water_wheel_dir, 1.35, 16, 1.3);
                    self.trigger_flame_burst_light(self.player_pos, 1.25);
                    self.screen_shake = self.screen_shake.max(5.5);
                    self.pending_sfx.push("flame_skill_cast".to_string());
                } else {
                    self.slashes.push(SlashVfx {
                        pos: self.player_pos,
                        dir: self.water_wheel_dir,
                        radius: 56.0,
                        fov_deg: 360.0,
                        combo_step: 2,
                        element: 1,
                        style: 3,
                        scale: 1.15,
                        timer: 0.28,
                        duration: 0.28,
                    });
                    self.spawn_water_burst(self.player_pos, self.water_wheel_dir, PI, 14, 5, 1.15);
                    self.pending_sfx.push("water_skill_cast".to_string());
                }
            }
            3 => {
                if is_fire {
                    // Hinokami Kagura: Burning Bones, Summer Sun — flame vortex steps + scorching burst!
                    self.flowing_dance_timer = 6.8;
                    self.pending_sfx.push("flame_skill_cast".to_string());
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
                        style: 3,
                        scale: 1.30,
                        timer: 0.26,
                        duration: 0.26,
                    });
                    self.spawn_flame_embers(self.player_pos, self.aim_dir, PI, 18, 1.3);
                    self.trigger_flame_burst_light(self.player_pos, 1.3);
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
                    self.pending_sfx.push("water_skill_cast".to_string());
                    self.spawn_water_burst(self.player_pos, self.aim_dir, PI, 14, 6, 1.15);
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
                    self.pending_sfx.push("flame_skill_cast".to_string());
                } else {
                    self.pending_sfx.push("water_skill_cast".to_string());
                }
            }
            5 => {
                self.whirlpool_timer = 0.52;
                self.whirlpool_burst_done = false;
                if is_fire {
                    self.pending_sfx.push("flame_skill_cast".to_string());
                    self.trigger_flame_burst_light(self.player_pos, 1.3);
                    self.rings.push(RingVfx {
                        pos: self.player_pos,
                        radius: 92.0,
                        max_radius: 18.0,
                        color: [255, 128, 36, 245],
                        life: 0.36,
                        max_life: 0.36,
                    });
                } else {
                    self.pending_sfx.push("water_skill_cast".to_string());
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
                let raw_impact = self.player_pos.add(self.aim_dir.scale(if is_fire { 52.0 } else { 48.0 }));
                let impact = if let Some(wp) = self.wall_blocks_segment(self.player_pos, raw_impact) {
                    self.spawn_wall_impact_sparks(wp, self.aim_dir);
                    wp.sub(self.aim_dir.scale(4.0))
                } else {
                    raw_impact
                };
                let radius = if is_fire { 78.0 } else { 64.0 };
                let slam_dmg = base * if is_fire { 4.2 } else { 3.1 };
                let posture_shatter = if is_fire { 5.8 } else { 4.2 };
                self.screen_shake = self.screen_shake.max(if is_fire { 8.4 } else { 6.8 });
                self.pending_sfx.push(if is_fire { "flame_ember_burst" } else { "water_skill_cast" }.to_string());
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
                    self.trigger_flame_burst_light(impact, 1.55);
                    self.slashes.push(SlashVfx {
                        pos: impact,
                        dir: self.aim_dir,
                        radius,
                        fov_deg: 360.0,
                        combo_step: 3,
                        element: 2,
                        style: 3,
                        scale: 1.55,
                        timer: 0.30,
                        duration: 0.30,
                    });
                } else {
                    self.slashes.push(SlashVfx {
                        pos: impact,
                        dir: self.aim_dir,
                        radius,
                        fov_deg: 360.0,
                        combo_step: 3,
                        element: 1,
                        style: 3,
                        scale: 1.35,
                        timer: 0.28,
                        duration: 0.28,
                    });
                }
                let mut broken_list = Vec::new();
                let mut hit_positions = Vec::new();
                let mut hit_indices = Vec::new();
                let mut wall_hits = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let diff = d.pos.sub(impact);
                    if diff.norm() <= radius + d.radius {
                        if let Some(wp) = wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos)
                            .or_else(|| wall_blocks_segment_raw(&self.tiles, &self.bridges, impact, d.pos))
                        {
                            wall_hits.push(wp);
                            continue;
                        }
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
                        hit_indices.push(i);
                        if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                            broken_list.push(i);
                        }
                    }
                }
                for wp in wall_hits {
                    self.spawn_wall_impact_sparks(wp, self.aim_dir);
                }
                if !hit_indices.is_empty() {
                    self.camp_timer = 0.0;
                    for idx in hit_indices {
                        self.break_stealth_and_alert(idx);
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
                if is_fire {
                    self.spawn_flame_embers(impact, self.aim_dir, PI, 28, 1.5);
                } else {
                    self.spawn_water_burst(impact, self.aim_dir, PI, 20, 8, 1.4);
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
                // Lock onto current lock-on target if alive & in clear LOS, else nearest living demon within 340px
                let preferred = self.lock_on_id.filter(|&id| {
                    self.demons.iter().any(|d| {
                        d.id == id
                            && d.hp > 0.0
                            && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                    })
                });
                self.constant_flux_target_id = preferred.or_else(|| {
                    self.demons
                        .iter()
                        .filter(|d| {
                            d.hp > 0.0
                                && d.pos.sub(self.player_pos).norm() <= 340.0
                                && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                        })
                        .min_by(|a, b| {
                            let da = a.pos.sub(self.player_pos).norm();
                            let db = b.pos.sub(self.player_pos).norm();
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|d| d.id)
                });
                self.hit_flash = 0.14;
                self.screen_shake = self.screen_shake.max(6.0);
                self.pending_sfx.push("water_skill_cast".to_string());
                self.spawn_water_burst(self.player_pos, self.aim_dir, PI, 20, 8, 1.45);
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: 64.0,
                    fov_deg: 360.0,
                    combo_step: 3,
                    element: 1,
                    style: 4,
                    scale: 1.4,
                    timer: 0.28,
                    duration: 0.28,
                });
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
                self.hit_flash = 0.16;
                self.screen_shake = self.screen_shake.max(7.0);
                self.pending_sfx.push("flame_ult_ignite".to_string());
                self.spawn_flame_embers(self.player_pos, self.aim_dir, PI, 26, 1.6);
                self.trigger_flame_burst_light(self.player_pos, 1.6);
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: 78.0,
                    fov_deg: 360.0,
                    combo_step: 3,
                    element: 2,
                    style: 4,
                    scale: 1.55,
                    timer: 0.32,
                    duration: 0.32,
                });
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
                    size: if is_fire { 2.6 } else { 2.3 },
                    color: if is_fire { [255, 132, 34, 255] } else { [75, 220, 255, 255] },
                    emissive: true,
                    life: 0.24,
                    max_life: 0.24,
                    kind: if is_fire { 3 } else { 2 },
                });
            }
            let lv2 = self.skill_level_dmg_mult(2);
            let dmg = base * lv2 * if is_fire { 2.85 } else { 2.05 };
            let posture_hit = if is_fire { 3.3 } else { 2.4 };
            let mut hits = Vec::new();
            let mut hit_indices = Vec::new();
            let mut broken = Vec::new();
            let mut wall_hits = Vec::new();
            for (i, d) in self.demons.iter_mut().enumerate() {
                if !d.asleep
                    && d.iframe_timer <= 0.0
                    && d.wheel_hit_cooldown <= 0.0
                    && d.pos.sub(self.player_pos).norm() <= (if is_fire { 40.0 } else { 34.0 }) + d.radius
                {
                    if let Some(wp) = wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos) {
                        wall_hits.push(wp);
                        continue;
                    }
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
                    hit_indices.push(i);
                    if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                        broken.push(i);
                    }
                }
            }
            for wp in wall_hits {
                self.spawn_wall_impact_sparks(wp, self.water_wheel_dir);
            }
            if !hits.is_empty() {
                self.camp_timer = 0.0;
                for idx in hit_indices {
                    self.break_stealth_and_alert(idx);
                }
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
                    size: if is_fire { 2.2 } else { 1.8 },
                    color: if is_fire { [255, 128, 36, 235] } else { [95, 230, 255, 210] },
                    emissive: true,
                    life: 0.32,
                    max_life: 0.32,
                    kind: if is_fire { 3 } else { 2 },
                });
            }
            // Burning Bones, Summer Sun scorches enemies brushed during high-speed flame steps!
            if is_fire && self.player_vel.norm() > 45.0 {
                let burn_aura = base * self.skill_level_dmg_mult(3) * 0.45 * dt;
                let mut scorched_indices = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if !d.asleep
                        && d.pos.sub(self.player_pos).norm() <= 32.0 + d.radius
                        && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                    {
                        d.hp -= burn_aura;
                        d.burn_timer = d.burn_timer.max(3.0);
                        scorched_indices.push(i);
                    }
                }
                for idx in scorched_indices {
                    self.break_stealth_and_alert(idx);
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
                let step = (wave_idx % 3) + 1;
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: range,
                    fov_deg: fov,
                    combo_step: step,
                    element: if is_fire { 2 } else { 1 },
                    style: 3,
                    scale: 1.12 + wave_idx as f32 * 0.14,
                    timer: 0.22,
                    duration: 0.22,
                });
                if is_fire {
                    self.pending_sfx.push(format!("flame_slash_{step}"));
                    self.spawn_flame_embers(self.player_pos.add(self.aim_dir.scale(range * 0.45)), self.aim_dir, 1.1, 10, 1.15);
                    self.trigger_flame_burst_light(self.player_pos, 1.15);
                } else {
                    self.pending_sfx.push(format!("water_slash_{step}"));
                    self.spawn_water_burst(self.player_pos.add(self.aim_dir.scale(range * 0.45)), self.aim_dir, 1.0, 10, 4, 1.15);
                }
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
                    size: if is_fire { 2.4 } else { 2.2 },
                    color: if is_fire { [255, 134, 34, 245] } else { [70, 210, 255, 240] },
                    emissive: true,
                    life: 0.26,
                    max_life: 0.26,
                    kind: if is_fire { 3 } else { 2 },
                });
            }

            if self.whirlpool_timer > 0.16 {
                let mut pulled_indices = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.kind == DEMON_TEONI {
                        continue;
                    }
                    let to_center = self.player_pos.sub(d.pos);
                    let dist = to_center.norm();
                    if dist <= vortex_r
                        && dist > 18.0
                        && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                    {
                        let pull = to_center.normalize().scale(185.0 * dt);
                        let cand = d.pos.add(pull);
                        if !hits_wall_world(&self.tiles, &self.bridges, cand.x, cand.y) {
                            d.pos = cand;
                        }
                        pulled_indices.push(i);
                    }
                }
                for idx in pulled_indices {
                    self.break_stealth_and_alert(idx);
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
                let mut hit_indices = Vec::new();
                let mut broken = Vec::new();
                let mut wall_hits = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= vortex_r + d.radius {
                        if let Some(wp) = wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos) {
                            wall_hits.push(wp);
                            continue;
                        }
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
                        hit_indices.push(i);
                        if d.hp > 0.0 && d.posture <= 0.0 && d.ai_state != AI_STUNNED {
                            broken.push(i);
                        }
                    }
                }
                for wp in wall_hits {
                    self.spawn_wall_impact_sparks(wp, self.aim_dir);
                }
                if !hit_indices.is_empty() {
                    self.camp_timer = 0.0;
                    for idx in hit_indices {
                        self.break_stealth_and_alert(idx);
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
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: vortex_r,
                    fov_deg: 360.0,
                    combo_step: 3,
                    element: if is_fire { 2 } else { 1 },
                    style: 3,
                    scale: 1.45,
                    timer: 0.28,
                    duration: 0.28,
                });
                if is_fire {
                    self.spawn_flame_embers(self.player_pos, self.aim_dir, PI, 20, 1.45);
                    self.trigger_flame_burst_light(self.player_pos, 1.45);
                } else {
                    self.spawn_water_burst(self.player_pos, self.aim_dir, PI, 18, 7, 1.35);
                }
                self.pending_sfx.push(if is_fire { "flame_ember_burst" } else { "water_ult_finish" }.to_string());
                self.cleanup_dead_demons();
            }
        }

        if self.constant_flux_timer > 0.0 {
            self.constant_flux_timer = (self.constant_flux_timer - dt).max(0.0);
            self.constant_flux_angle += dt * 4.5;
            self.constant_flux_tick -= dt;
            self.iframe_timer = self.iframe_timer.max(0.20);

            // Validate locked target: NEVER switch unless dead or occluded behind solid wall!
            let mut target_idx = self.constant_flux_target_id.and_then(|tid| {
                self.demons.iter().position(|d| {
                    d.id == tid
                        && d.hp > 0.0
                        && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                })
            });

            if target_idx.is_none() {
                // Current target dead/blocked or none -> chain immediately to nearest living demon in clear LOS within 340px!
                let mut best_i = None;
                let mut best_dist = 340.0f32;
                for (i, d) in self.demons.iter().enumerate() {
                    if d.hp <= 0.0 {
                        continue;
                    }
                    if wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_some() {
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

            // Swirling Water Dragon foam & mist trail particles following Tanjiro
            for k in 0..2 {
                let ang = self.constant_flux_angle + self.rng.range(-0.6, 0.6);
                let rad = self.rng.range(10.0, 26.0);
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(ang.cos() * rad, ang.sin() * rad)),
                    vel: Vec2::new(self.rng.range(-25.0, 25.0), self.rng.range(-25.0, 25.0)),
                    size: if k == 0 { 2.4 } else { 3.0 },
                    color: if k == 0 { [72, 228, 255, 245] } else { [180, 244, 255, 200] },
                    emissive: k == 0,
                    life: 0.30,
                    max_life: 0.30,
                    kind: if k == 0 { 2 } else { 4 },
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

                    // Wall-safe step-traced exit point on the far side of the locked demon
                    let (_, exit_pos) = self.compute_safe_dash_through(old_pos, t_pos, slash_dir);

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
                    for idx_p in 0..10 {
                        let frac = self.rng.next_f32();
                        let p = old_pos.add(exit_pos.sub(old_pos).scale(frac));
                        let is_mist = idx_p % 4 == 0;
                        self.particles.push(Particle {
                            pos: p.add(Vec2::new(self.rng.range(-4.0, 4.0), self.rng.range(-4.0, 4.0))),
                            vel: slash_dir.scale(self.rng.range(45.0, 125.0)),
                            size: if is_mist { 3.0 } else { 2.4 },
                            color: if self.rng.next_f32() < 0.35 { [228, 252, 255, 255] } else { [42, 204, 255, 255] },
                            emissive: !is_mist,
                            life: 0.34,
                            max_life: 0.34,
                            kind: if is_mist { 4 } else { 2 },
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

                    // High-impact Water Dragon swirling torrent cleave VFX right across target
                    let ult_scale = (1.30 + (self.constant_flux_hits as f32 * 0.08)).min(1.85);
                    self.slashes.push(SlashVfx {
                        pos: t_pos,
                        dir: slash_dir,
                        radius: 38.0 + t_radius * 0.55,
                        fov_deg: 190.0,
                        element: 1,
                        combo_step: ((self.constant_flux_hits % 3) + 1) as u8,
                        style: 4,
                        scale: ult_scale,
                        timer: 0.24,
                        duration: 0.24,
                    });
                    self.spawn_water_burst(t_pos, slash_dir, 1.35, 10, 4, ult_scale);

                    // Massive escalating damage & posture break on the locked demon!
                    let d = &mut self.demons[ti];
                    d.hp -= blitz_dmg;
                    d.posture = (d.posture - 2.4).max(0.0);
                    d.posture_regen_delay = 3.2;
                    d.hurt_flash = 0.14;
                    d.last_hit_dir = slash_dir;
                    let target_posture_zero = d.posture <= 0.0 && d.hp > 0.0;
                    let blood_pos = d.pos;
                    let blood_scale = if d.kind == DEMON_TEONI { 24.0 } else { 18.0 };
                    self.break_stealth_and_alert(ti);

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
                    self.pending_sfx.push("water_ult_strike".to_string());
                    self.pending_sfx.push("pixel_spark_hit".to_string());
                    self.constant_flux_hits += 1;

                    if target_posture_zero {
                        self.break_enemy_posture(ti);
                    }
                    self.cleanup_dead_demons();
                    // Clear locked ID ONLY if target is dead/removed, ready to chain on next tick!
                    if let Some(tid) = self.constant_flux_target_id {
                        if !self.demons.iter().any(|d| d.id == tid && d.hp > 0.0) {
                            self.constant_flux_target_id = None;
                            // Target killed during Water Ult -> crisp torrent finisher release!
                            self.pending_sfx.push("water_ult_finish".to_string());
                            self.slashes.push(SlashVfx {
                                pos: t_pos,
                                dir: slash_dir,
                                radius: 56.0,
                                fov_deg: 360.0,
                                element: 1,
                                combo_step: 3,
                                style: 4,
                                scale: 1.75,
                                timer: 0.28,
                                duration: 0.28,
                            });
                            self.spawn_water_burst(t_pos, slash_dir, PI, 16, 7, 1.6);
                        }
                    }
                }
            }

            if self.constant_flux_timer <= 0.0 {
                self.constant_flux_target_id = None;
                self.pending_sfx.push("water_ult_finish".to_string());
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: 66.0,
                    fov_deg: 360.0,
                    element: 1,
                    combo_step: 3,
                    style: 4,
                    scale: 1.8,
                    timer: 0.30,
                    duration: 0.30,
                });
                self.spawn_water_burst(self.player_pos, self.aim_dir, PI, 18, 8, 1.65);
            }
        }

        if self.hinokami_timer > 0.0 {
            let prev = self.hinokami_timer;
            self.hinokami_timer = (self.hinokami_timer - dt).max(0.0);
            if self.rng.next_f32() < 0.65 {
                self.particles.push(Particle {
                    pos: self.player_pos.add(Vec2::new(self.rng.range(-10.0, 10.0), self.rng.range(-12.0, 4.0))),
                    vel: Vec2::new(self.rng.range(-18.0, 18.0), self.rng.range(-55.0, -25.0)),
                    size: 2.2,
                    color: [255, 130, 35, 255],
                    emissive: true,
                    life: 0.38,
                    max_life: 0.38,
                    kind: 3,
                });
            }

            if prev > 0.0 && self.hinokami_timer <= 0.0 {
                let burst_r = 112.0;
                let burst_dmg = base * self.skill_level_dmg_mult(8) * 4.4;
                self.screen_shake = 8.5;
                self.hit_flash = 0.20;
                self.pending_sfx.push("flame_ember_burst".to_string());
                self.trigger_flame_burst_light(self.player_pos, 1.85);
                self.slashes.push(SlashVfx {
                    pos: self.player_pos,
                    dir: self.aim_dir,
                    radius: burst_r,
                    fov_deg: 360.0,
                    combo_step: 3,
                    element: 2,
                    style: 4,
                    scale: 1.9,
                    timer: 0.34,
                    duration: 0.34,
                });
                self.rings.push(RingVfx {
                    pos: self.player_pos,
                    radius: 10.0,
                    max_radius: burst_r,
                    color: [255, 135, 35, 255],
                    life: 0.45,
                    max_life: 0.45,
                });

                let mut hit_pos = Vec::new();
                let mut hit_indices = Vec::new();
                for (i, d) in self.demons.iter_mut().enumerate() {
                    if d.asleep || d.iframe_timer > 0.0 {
                        continue;
                    }
                    let away = d.pos.sub(self.player_pos);
                    if away.norm() <= burst_r + d.radius
                        && wall_blocks_segment_raw(&self.tiles, &self.bridges, self.player_pos, d.pos).is_none()
                    {
                        let push_dir = away.normalize();
                        d.hp -= burst_dmg;
                        d.posture = (d.posture - 4.0).max(0.0);
                        d.posture_regen_delay = 3.0;
                        d.hurt_flash = 0.24;
                        d.burn_timer = 4.0;
                        d.last_hit_dir = push_dir;
                        d.vel = d.vel.add(push_dir.scale(240.0));
                        hit_pos.push(d.pos);
                        hit_indices.push(i);
                    }
                }
                if !hit_indices.is_empty() {
                    self.camp_timer = 0.0;
                    for idx in hit_indices {
                        self.break_stealth_and_alert(idx);
                    }
                }
                for p in hit_pos {
                    self.push_text(p.add(Vec2::new(0.0, -14.0)), &format!("{}", burst_dmg.round() as i32), "#ff9e3b", true);
                }
                self.spawn_flame_embers(self.player_pos, self.aim_dir, PI, 34, 1.9);
                self.cleanup_dead_demons();
            }
        }
    }

    fn update_projectiles(&mut self, dt: f32) {
        let mut hit_texts = Vec::new();
        let mut hit_indices = Vec::new();
        let tiles_ref = &self.tiles;
        let bridges_ref = &self.bridges;
        for p in &mut self.projectiles {
            p.life -= dt;
            p.pos = p.pos.add(p.vel.scale(dt));
            // Water/Fire Breathing slashes fly cleanly over mountain rivers (TILE_WATER) and stop on solid walls or bridge railings!
            if is_wall_only_tiles(tiles_ref, p.pos.x, p.pos.y)
                || hits_bridge_railing(bridges_ref, p.pos.x, p.pos.y)
            {
                p.life = 0.0;
                continue;
            }
            for (i, d) in self.demons.iter_mut().enumerate() {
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
                    hit_indices.push(i);
                }
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);
        if !hit_texts.is_empty() {
            self.camp_timer = 0.0;
            for idx in hit_indices {
                self.break_stealth_and_alert(idx);
            }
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
                    kind: 0,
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
        // 18:00 Nightfall Swarm (Phase B): endless relentless waves of aggressive demons from all directions
        // with NO failure modal — naturally overwhelms any player who failed to cross the Exit Bridge!
        if self.game_minutes >= NIGHTFALL_SWARM_MIN && !self.in_map_2 {
            self.camp_timer = 0.0;
            self.nightfall_swarm_timer -= dt;
            if self.nightfall_swarm_timer <= 0.0 && self.demons.len() < 48 {
                self.nightfall_swarm_timer = 1.15;
                let wave = [DEMON_SWIFT, DEMON_NORMAL, DEMON_BRUTE];
                for &k in &wave {
                    if self.demons.len() < 48 {
                        self.spawn_demon_around_player(k, PERS_AMBUSHER, true);
                    }
                }
            }
            return;
        }

        // Section 2.4: No new demons spawn during safe daytime (06:00-18:00) OR during Teoni 1v1 Boss Battle!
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

        // Section 3.1: 40-Second Non-Interaction Escalation (with one-shot 30s Tanjiro warning dialogue!)
        // Counts up whenever NOT in active combat AND NOT walking the Stealth Red Thread!
        // Running in circles in empty forest does NOT reset this timer — only combat interaction resets it!
        if !in_active_combat && !self.stealth_thread.active {
            self.camp_timer += dt;
            if self.camp_timer >= 30.0 && !self.camp_warning_shown {
                self.camp_warning_shown = true;
                self.camp_warning_trigger = true;
            }
            if self.camp_timer >= 40.0 {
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
        // Phase 1.1: Further reduced enemy HP damage (~13-14% lower across all demon types for fair, tense fights)
        let (base_hp, base_atk, base_def, base_agi, base_speed, radius, base_damage, sight_range, sight_fov) = match kind {
            DEMON_SWIFT => (135.0, 12.0, 8.0, 20.0, 86.0, 7.5, 9.0, 136.0, 88.0),
            DEMON_BRUTE => (340.0, 18.0, 21.0, 8.0, 50.0, 10.5, 13.8, 116.0, 70.0),
            DEMON_TEONI => (460.0, 17.0, 22.0, 15.0, 60.0, 15.5, 12.6, 320.0, 140.0),
            _ => (170.0, 11.0, 11.0, 11.0, 64.0, 8.0, 9.6, 124.0, 78.0),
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
            attack_cooldown: 0.0,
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
        let is_sunrise = self.game_minutes >= SUNRISE_START_MIN && self.game_minutes < NIGHTFALL_SWARM_MIN;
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
        let mut new_sfx = Vec::new();
        // [SPRINT 3 - BAB 5]: Background 2-State Enemy Markov combat exchanges (is_teoni, demon_idx)
        let mut markov_exchanges: Vec<(bool, usize)> = Vec::new();
        // [SPRINT 3 - BAB 5]: Foggy weather (weather == 1) noticeably reduces demon sight range & awareness!
        let fog_sight_mult = if self.current_weather == 1 { 0.62 } else { 1.0 };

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
            d.attack_cooldown = (d.attack_cooldown - dt).max(0.0);
            d.iframe_timer = (d.iframe_timer - dt).max(0.0);
            d.dash_cd = (d.dash_cd - dt).max(0.0);
            d.posture_regen_delay = (d.posture_regen_delay - dt).max(0.0);

            // Section 2.4: Post-06:00 Sunlight Burn (06:00-18:00 daytime ONLY — 18:00 Nightfall Swarm does NOT burn!)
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
                        kind: 3,
                    });
                }
                continue;
            } else {
                d.sun_burning = false;
            }

            // Section 2.4: Teoni Phase 2 Enrage Surge when Phase 1 HP hits 0 -> Dialogue first, then tremble + purple shockwave + HP refill!
            if d.kind == DEMON_TEONI && d.teoni_phase == 1 && d.hp <= 0.0 {
                d.hp = 0.0; // Zero overkill carryover into Phase 2!
                d.teoni_phase = 2;
                d.speed = 80.0; // Higher movement speed & relentless Phase 2 aggression!
                d.state_timer = 0.45;
                d.ai_state = AI_CHASE;
                d.teoni_attack = TEONI_ATK_NONE;
                self.teoni_phase2_dialogue_pending = true;
                self.teoni_phase2_shockwave_done = false;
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

            // [SPRINT 1 - BAB 3 - TUGAS 6 & SPRINT 3 - BAB 5]: Line-of-Sight check via `trainer_can_see`
            // (suppressed while inside Stealth Red Thread; sight range scaled down during Foggy weather!)
            let eff_sight = d.sight_range * fog_sight_mult;
            let can_see = if under_stealth {
                false
            } else {
                trainer_can_see(d.pos, d.dir, player_pos, eff_sight, d.sight_fov)
            };
            d.seeing_player = can_see;

            if can_see {
                any_seeing = true;
                if !d.spotted_player {
                    d.spotted_player = true;
                    d.alert_timer = 1.6;
                    d.ai_state = AI_CHASE;
                    newly_spotted += 1;
                    if d.kind != DEMON_TEONI && self.demon_groan_cd <= 0.0 {
                        new_sfx.push("demon_groan".to_string());
                        self.demon_groan_cd = self.rng.range(4.2, 7.8);
                    }
                }
            }
            // Occasional atmospheric demon groan when regular demons prowl/chase nearby (strict cooldown, no spam)
            if d.kind != DEMON_TEONI
                && !d.asleep
                && dist_to_player < 235.0
                && self.demon_groan_cd <= 0.0
                && self.rng.next_f32() < dt * 0.42
            {
                new_sfx.push("demon_groan".to_string());
                self.demon_groan_cd = self.rng.range(5.2, 9.5);
            }

            // Personality-specific detection (also dimmed in Foggy weather)
            if !d.spotted_player && !under_stealth {
                if d.personality == PERS_AMBUSHER && dist_to_player <= 110.0 * fog_sight_mult {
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
                        // Phase 1.1: Enemy instant counter-attack removed — always resume AI_CHASE after dash!
                        d.counter_pending = false;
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
                        // Teoni Boss 2-Phase Kit (Section 2.4): Phase 1 = 4 moves, Phase 2 = 6 moves + relentless cadence!
                        d.state_timer -= dt;
                        if d.state_timer <= 0.0 {
                            let move_count = if d.teoni_phase >= 2 { 6 } else { 4 };
                            let choice = d.teoni_next_atk_idx % move_count;
                            d.teoni_next_atk_idx = d.teoni_next_atk_idx.wrapping_add(1);
                            markov_exchanges.push((true, i));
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
                        d.counter_pending = false;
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
                            if d.attack_cooldown <= 0.0
                                && wall_blocks_segment_raw(&self.tiles, &self.bridges, d.pos, player_pos).is_none()
                            {
                                // Dual Attack Types:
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
                                markov_exchanges.push((false, i));
                            } else {
                                // While inter-attack cooldown ticks down, circle/stalk at readable spacing!
                                let perp = Vec2::new(-chase_dir.y, chase_dir.x);
                                let side_sign = if d.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                                let keep_dist = if dist_to_player < lunge_trigger * 0.72 { -0.35 } else { 0.15 };
                                desired_vel = chase_dir
                                    .scale(d.speed * keep_dist * slow_mult)
                                    .add(perp.scale(d.speed * 0.55 * side_sign * slow_mult))
                                    .add(sep);
                            }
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
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = d.inter_attack_cooldown();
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
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = 0.55;
                                }
                                TEONI_ATK_CYCLONE => {
                                    // Phase 2: Spinning Multi-Arm Cyclone — enters spinning lunge chasing Tanjiro!
                                    d.ai_state = AI_LUNGE;
                                    d.state_timer = 0.92;
                                    d.teoni_cyclone_tick = 0.0;
                                    d.attack_hit_applied = false;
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
                                    d.state_timer = d.inter_attack_cooldown();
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
                                        style: 1,
                                        scale: 1.25,
                                        timer: 0.22,
                                        duration: 0.22,
                                    });
                                    new_sfx.push("demon_claw_attack".to_string());
                                    if trainer_can_see(d.pos, whip_dir, player_pos, 82.0, 180.0)
                                        && wall_blocks_segment_raw(&self.tiles, &self.bridges, d.pos, player_pos).is_none()
                                    {
                                        let kb = player_pos.sub(d.pos).normalize();
                                        pending_hits.push((i, d.atk, d.damage * 1.15, 1.35, kb));
                                    }
                                    d.ai_state = AI_CHASE;
                                    d.state_timer = d.inter_attack_cooldown();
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
                                        style: 0,
                                        scale: 1.0,
                                        timer: 0.15,
                                        duration: 0.15,
                                    });
                                    new_sfx.push("demon_claw_attack".to_string());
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
                                style: if d.attack_is_heavy { 1 } else { 0 },
                                scale: 1.0,
                                timer: 0.16,
                                duration: 0.16,
                            });
                            new_sfx.push("demon_claw_attack".to_string());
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
                                style: 1,
                                scale: 1.2,
                                timer: 0.18,
                                duration: 0.18,
                            });
                            new_sfx.push("demon_claw_attack".to_string());
                            if dist_to_player <= 62.0
                                && wall_blocks_segment_raw(&self.tiles, &self.bridges, d.pos, player_pos).is_none()
                            {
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
                        if !d.attack_hit_applied
                            && d.pos.sub(player_pos).norm() <= hit_reach
                            && wall_blocks_segment_raw(&self.tiles, &self.bridges, d.pos, player_pos).is_none()
                        {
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
                                // Rapid multi-hit counter chain
                                d.combo_hits_left -= 1;
                                d.ai_state = AI_WINDUP;
                                d.attack_is_heavy = false;
                                d.state_timer = 0.20;
                                d.windup_total = 0.20;
                                d.lunge_dir = player_pos.sub(d.pos).normalize();
                                d.attack_hit_applied = false;
                                d.attack_posture_mult = 1.0;
                            } else if d.kind != DEMON_TEONI
                                && d.combo_hits_left == 1
                                && dist_to_player <= 68.0
                                && self.rng.next_f32() < d.followup_chain_chance()
                                && wall_blocks_segment_raw(&self.tiles, &self.bridges, d.pos, player_pos).is_none()
                            {
                                // Aggression-scaled follow-up combo chain (0.10 + 0.55 * A)!
                                d.combo_hits_left = 0;
                                d.ai_state = AI_WINDUP;
                                d.attack_is_heavy = false;
                                d.state_timer = 0.20;
                                d.windup_total = 0.20;
                                d.lunge_dir = player_pos.sub(d.pos).normalize();
                                d.attack_hit_applied = false;
                                d.attack_posture_mult = 1.0;
                            } else {
                                // AGI & Type-based Aggression pacing:
                                // Stalk/reposition pause = 1.20 - 0.95 * A; inter-attack cooldown = 1.85 - 1.50 * A
                                d.ai_state = AI_RECOVER;
                                d.teoni_attack = TEONI_ATK_NONE;
                                d.combo_hits_left = 0;
                                d.state_timer = d.stalk_pause_duration();
                                d.attack_cooldown = d.inter_attack_cooldown();
                            }
                        }
                    }
                }
                _ => {
                    // Stalk / reposition pause between lunges (1.20 - 0.95 * A) -> lateral strafe & spacing!
                    d.state_timer -= dt;
                    let cdir = to_player.normalize();
                    let perp = Vec2::new(-cdir.y, cdir.x);
                    let side_sign = if d.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    let radial = if dist_to_player < 42.0 { -0.28 } else { 0.30 };
                    desired_vel = cdir
                        .scale(d.speed * radial * slow_mult)
                        .add(perp.scale(d.speed * 0.48 * side_sign * slow_mult))
                        .add(sep.scale(0.45));
                    if d.state_timer <= 0.0 {
                        d.ai_state = AI_CHASE;
                        if d.kind == DEMON_TEONI {
                            d.state_timer = d.inter_attack_cooldown();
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
            let hit_x = hits_wall_world(&self.tiles, &self.bridges, next.x, d.pos.y)
                || Self::hits_solid_prop_in_grid(&self.collider_grid, next.x, d.pos.y);
            if hit_x {
                d.vel = d.vel.slide_along_wall(Vec2::new(1.0, 0.0));
                next.x = d.pos.x;
                if d.ai_state == AI_PATROL {
                    d.patrol_to_b = !d.patrol_to_b;
                }
            }
            let hit_y = hits_wall_world(&self.tiles, &self.bridges, next.x, next.y)
                || Self::hits_solid_prop_in_grid(&self.collider_grid, next.x, next.y);
            if hit_y {
                d.vel = d.vel.slide_along_wall(Vec2::new(0.0, 1.0));
                next.y = d.pos.y;
                if d.ai_state == AI_PATROL {
                    d.patrol_to_b = !d.patrol_to_b;
                }
            }
            d.pos = next;
            d.facing = Self::vec_to_facing(d.dir, d.facing);
        }

        // [SPRINT 3 - BAB 5 - TUGAS 1]: Background 2-State Enemy Markov combat exchanges & battle_logs!
        // Steps x(k+1) = ENEMY_TRANSITION * x(k), samples Attack/Defend to gently nudge cadence
        // without overriding the AGI aggression curve, and queues idempotent battle_logs records.
        for (is_teoni, d_idx) in markov_exchanges {
            let next_probs = markov_advance(self.enemy_markov_probs, ENEMY_TRANSITION);
            let (action_idx, next_seed) = markov_sample(next_probs, self.markov_seed);
            self.markov_seed = next_seed;
            self.enemy_markov_probs = next_probs;
            self.enemy_markov_history.push(next_probs);
            if self.enemy_markov_history.len() > 6 {
                self.enemy_markov_history.remove(0);
            }
            let action = if action_idx == 0 { "attack" } else { "defend" };
            self.enemy_markov_last_action = action.to_string();
            if action_idx == 1 && d_idx < self.demons.len() {
                // Subtle defensive cadence nudge (+0.12s caution) preserving AGI pacing!
                self.demons[d_idx].attack_cooldown += 0.12;
            }
            self.live_battle_turn += 1;
            let rec = BattleLogRecord {
                battle_id: if is_teoni {
                    "teoni_duel".to_string()
                } else {
                    "forest_skirmish".to_string()
                },
                turn_no: self.live_battle_turn,
                enemy_action: action.to_string(),
                prob_attack: next_probs[0],
                prob_defend: next_probs[1],
            };
            self.battle_logs.push(rec);
            if self.battle_logs.len() > 40 {
                self.battle_logs.remove(0);
            }
            self.battle_logs_dirty = true;
        }

        // Phase C.4: Mid-combat Parry Tutorial trigger removed — tutorial now plays cleanly
        // right after Tanjiro's opening monologue and before the gameplay HUD fades in!

        self.hazards.extend(new_hazards);
        self.slashes.extend(new_slashes);
        self.afterimages.extend(new_afterimages);
        self.particles.extend(new_particles);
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
        let phase2_transitioning =
            self.teoni_phase2_dialogue_pending || self.teoni_phase2_transform_timer > 0.0;
        let mut dead_list = Vec::new();
        self.demons.retain(|d| {
            let keep_teoni_p2 = d.kind == DEMON_TEONI && (d.teoni_phase == 1 || phase2_transitioning);
            if d.hp <= 0.0 && !keep_teoni_p2 {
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
                self.teoni_save_prompt_timer = 9.0;
                self.hazards.clear();
                self.pending_sfx.push("teoni_roar".to_string());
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
                    kind: if is_ember { 3 } else { 0 },
                });
            }
        }
    }

    fn update_orbs(&mut self, dt: f32) {
        let magnet_radius = 58.0 + self.stats.olfactory as f32 * 1.5;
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
                // Phase 1.1: Level Up Heal Reward — heal Tanjiro for 50% of Max HP!
                let lvl_heal = (self.max_hp() * 0.50).round();
                self.hp = (self.hp + lvl_heal).min(self.max_hp());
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
                    kind: 3,
                });
            }
        }

        if self.flame_burst_light_timer > 0.0 {
            self.flame_burst_light_timer = (self.flame_burst_light_timer - dt).max(0.0);
        }

        self.slashes.retain_mut(|s| {
            s.timer -= dt;
            s.timer > 0.0
        });
        if self.slashes.len() > 48 {
            let excess = self.slashes.len() - 48;
            self.slashes.drain(0..excess);
        }

        self.particles.retain_mut(|p| {
            p.life -= dt;
            match p.kind {
                1 => {
                    // Directional pixel sparks: fast crisp drag
                    p.pos = p.pos.add(p.vel.scale(dt));
                    p.vel = p.vel.scale(0.89);
                }
                2 => {
                    // Water droplets / spray: subtle gravity arc
                    p.vel.y += 52.0 * dt;
                    p.pos = p.pos.add(p.vel.scale(dt));
                    p.vel = p.vel.scale(0.94);
                }
                3 => {
                    // Rising flame embers / cinders: gentle upward buoyancy
                    p.vel.y -= 36.0 * dt;
                    p.pos = p.pos.add(p.vel.scale(dt));
                    p.vel = p.vel.scale(0.95);
                }
                4 => {
                    // Water mist puff: slow floaty dissipation
                    p.pos = p.pos.add(p.vel.scale(dt));
                    p.vel = p.vel.scale(0.91);
                }
                _ => {
                    p.pos = p.pos.add(p.vel.scale(dt));
                    p.vel = p.vel.scale(0.95);
                }
            }
            p.life > 0.0
        });
        if self.particles.len() > 300 {
            let excess = self.particles.len() - 300;
            self.particles.drain(0..excess);
        }

        self.texts.retain_mut(|t| {
            t.life -= dt;
            t.pos.y -= 24.0 * dt;
            t.life > 0.0
        });
        if self.texts.len() > 64 {
            let excess = self.texts.len() - 64;
            self.texts.drain(0..excess);
        }

        self.afterimages.retain_mut(|a| {
            a.alpha -= dt * 3.0;
            a.alpha > 0.0
        });
        if self.afterimages.len() > 48 {
            let excess = self.afterimages.len() - 48;
            self.afterimages.drain(0..excess);
        }

        self.rings.retain_mut(|r| {
            r.life -= dt;
            let frac = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
            r.radius = r.radius + (r.max_radius - r.radius) * frac.min(1.0);
            r.life > 0.0
        });
        if self.rings.len() > 32 {
            let excess = self.rings.len() - 32;
            self.rings.drain(0..excess);
        }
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
        // ZERO mouse camera shifting; frame-rate-independent exponential smoothing for
        // camera focus blending & tracking across Red Thread, Stealth Kill, and Execution!
        let target_weight = if self.exec_state.stage != EXEC_NONE
            || self.cinematic_timer > 0.0
            || self.struggle.active
        {
            1.0
        } else if self.stealth_prox_smooth > 0.005 {
            0.35 * self.stealth_prox_smooth
        } else {
            0.0
        };
        let w_alpha = 1.0 - (-7.0 * dt).exp();
        self.cam_focus_weight += (target_weight - self.cam_focus_weight) * w_alpha;

        let focus = self
            .player_pos
            .add(self.cam_focus.sub(self.player_pos).scale(self.cam_focus_weight));
        let target = Vec2::new(
            (focus.x - VIEW_W * 0.5).clamp(0.0, WORLD_W - VIEW_W),
            (focus.y - VIEW_H * 0.5).clamp(0.0, WORLD_H - VIEW_H),
        );
        let cam_alpha = 1.0 - (-10.0 * dt).exp();
        self.cam_pos = self.cam_pos.add(target.sub(self.cam_pos).scale(cam_alpha));
    }
}
