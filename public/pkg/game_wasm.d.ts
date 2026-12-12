/* tslint:disable */
/* eslint-disable */

export class GameEngine {
    free(): void;
    [Symbol.dispose](): void;
    ack_camp_warning(): void;
    ack_focused_sense_interrupted(): void;
    ack_parry_tutorial(): void;
    ack_phase_c_dirty(): void;
    ack_talismans_dirty(): void;
    allocate_stat(stat_idx: number): boolean;
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 2]: Check whether two talisman IDs form a valid basis of R².
     */
    check_basis_valid(id_a: string, id_b: string): boolean;
    /**
     * Developer shortcut: adjust Will Power (+delta or set exact value, clamped 0..=1000).
     */
    dev_add_will_power(delta: number): number;
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 1]: Advance 3-state weather by one Markov step (P_weather * e_i) & sample next state.
     */
    dev_advance_weather(): number;
    /**
     * [SPRINT 2 - BAB 4]: Collect all 4 canonical Vector Talismans (A, B, C, D).
     */
    dev_collect_all_talismans(): void;
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 2]: Compute stationary eigenvector pi (P*pi = pi) and verify residual |P*pi - pi|.
     */
    dev_compute_stationary_json(): string;
    /**
     * Export full Developer Hub diagnostics snapshot (Bab 4 & Bab 5 matrices, states, history, progression).
     */
    dev_get_diagnostics_json(): string;
    /**
     * Developer shortcut: jump directly to 05:00 and spawn Boss Teoni.
     */
    dev_jump_to_teoni(): void;
    /**
     * Developer shortcut: defeat active Boss Teoni immediately.
     */
    dev_kill_active_teoni(): boolean;
    /**
     * [SPRINT 2 - BAB 4]: Reset Exit Bridge seal and collected talismans.
     */
    dev_reset_bridge_seal(): void;
    /**
     * [SPRINT 3 - BAB 5]: Reset enemy Markov chain back to x(0) = [1.0, 0.0].
     */
    dev_reset_enemy_markov(): void;
    /**
     * [SPRINT 3 - BAB 5]: Force-set weather state (0=Clear, 1=Foggy, 2=Rain) for testing.
     */
    dev_set_weather(weather: number): void;
    dev_set_will_power(value: number): number;
    /**
     * Developer shortcut: skip to 07:00 daytime state and activate the 4-Talisman Quest.
     */
    dev_skip_to_0700(): void;
    /**
     * Developer shortcut: skip to 18:00 Nightfall Swarm to verify relentless endless demon waves.
     */
    dev_skip_to_1800(): void;
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 1]: Step 2-state enemy Markov distribution x(k+1) = P_enemy * x(k) & sample action.
     */
    dev_step_enemy_markov(): string;
    /**
     * [SPRINT 2 - BAB 4]: Teleport Tanjiro directly to the South Bridgehead of the Fog-Blocked Exit Bridge.
     */
    dev_teleport_exit_bridge(): void;
    /**
     * [SPRINT 3 - BAB 5 - HYBRID CAPTURE]: Enforces 0 < HP <= 50% max_HP before recording into player_catches.
     */
    dev_test_capture_check(catch_id: number, current_hp: number, max_hp: number): boolean;
    /**
     * Developer shortcut: toggle story lock for Support Corps characters.
     */
    dev_toggle_story_supports(): boolean;
    /**
     * Developer shortcut: unlock a specific Support character ("nezuko" | "zenitsu" | "inosuke").
     */
    dev_unlock_support(support_id: string): boolean;
    equip_skill(skill_id: number, slot: number): boolean;
    /**
     * Return from Map 2 blank placeholder back to the South Bridgehead of Map 1.
     */
    exit_map_2_to_forest(): void;
    get_buffer_ptr(): number;
    get_constant_flux_duration(): number;
    get_distance_walked(): number;
    get_hinokami_duration(): number;
    get_location_name(): string;
    get_map_init_json(): string;
    get_pos_x(): number;
    get_pos_y(): number;
    get_render_state_json(): string;
    get_save_payload_json(): string;
    /**
     * 20-Slot Save: export full run snapshot (superset of PersistData).
     */
    get_slot_snapshot_json(): string;
    get_spotted_count(): bigint;
    is_spotted(): boolean;
    load_profile_json(json: string): void;
    /**
     * 20-Slot Load: restore complete run state from a saved slot snapshot JSON.
     */
    load_slot_snapshot_json(json: string): boolean;
    constructor(pos_x: number, pos_y: number);
    /**
     * Normal Mode (Developer Mode OFF): directly dispel the mystical fog once all 4 talismans are collected.
     */
    open_exit_bridge_normal(): boolean;
    /**
     * Tab 2 Reset: resets active playthrough back to fresh New Run (00:00, Lv.1, default stats/skills,
     * Will Power 0, quest/bridge reset) WITHOUT touching any of the 20 SQLite save slots.
     */
    reset_new_run(): void;
    /**
     * Boss Death Checkpoint (Phase 1.1): restart at 04:30 (30 real seconds before Teoni appears at 05:00!)
     */
    restart_before_boss(): void;
    /**
     * Phase 1.3: Reveal/materialize 1 random uncollected talisman upon successful Focused Sense (T) completion!
     */
    reveal_next_talisman(): string;
    set_attack_state(held: boolean, just_pressed: boolean): void;
    /**
     * Toggle Focused Sense (T) cinematic slow-motion & camera zoom in Rust.
     */
    set_focused_sense_active(active: boolean): void;
    set_game_minutes(minutes: number): void;
    set_guard_state(held: boolean, just_pressed: boolean): void;
    set_heavy_attack_state(held: boolean, just_pressed: boolean): void;
    set_input(mask: number): void;
    set_keybinds_json(json: string): void;
    set_mouse_world(wx: number, wy: number): void;
    set_parry_tutorial_seen(seen: boolean): void;
    set_paused(paused: boolean): void;
    set_player_position(x: number, y: number): void;
    /**
     * Phase 1.2: Seed per-run RNG from true JS runtime entropy so initial/ongoing demon spawns vary every run!
     */
    set_rng_seed(seed_lo: number, seed_hi: number): void;
    set_ult(val: number): void;
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Evaluate determinant, spans_plane, and Cramer coordinates for target (4, 2).
     */
    solve_basis_coordinates_json(id_a: string, id_b: string): string;
    start_stage(_stage_id: number, keep_saved_pos: boolean): void;
    start_teoni_phase2_transform(): void;
    start_world(keep_saved_pos: boolean): void;
    step(dt_raw: number): void;
    /**
     * Lock-On Toggle (Section 5.5 — MMB / Tab)
     */
    toggle_lock_on(): void;
    /**
     * Context-aware F key (Section 4): prioritizes Parrying incoming threat > Consuming nearby Herb (when injured) > Block/Parry
     */
    trigger_context_f(held: boolean, just_pressed: boolean): void;
    trigger_dash(): void;
    trigger_interact(): boolean;
    trigger_skill_slot(slot: number): void;
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Developer Mode ON — verify basis span + coordinates for target (4, 2).
     */
    try_open_exit_bridge(id_a: string, id_b: string, c1: number, c2: number): string;
    unlock_skill(skill_id: number): boolean;
    /**
     * Unlock a Support Corps ally using 1000 Will Power (requires story lock lifted; resets Will Power to 0!).
     */
    unlock_support_with_will_power(support_id: string): boolean;
    update(): void;
    /**
     * Upgrade an unlocked Breathing Art (Lv. 1 -> Lv. 5).
     * Global passive Ultimate Duration node (ID 9) removed per Section 4.4 — upgrading Skill 7 or Skill 8
     * directly increases ONLY that specific Ultimate's duration and power!
     */
    upgrade_skill(skill_id: number): boolean;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_gameengine_free: (a: number, b: number) => void;
    readonly gameengine_ack_camp_warning: (a: number) => void;
    readonly gameengine_ack_focused_sense_interrupted: (a: number) => void;
    readonly gameengine_ack_parry_tutorial: (a: number) => void;
    readonly gameengine_ack_phase_c_dirty: (a: number) => void;
    readonly gameengine_ack_talismans_dirty: (a: number) => void;
    readonly gameengine_allocate_stat: (a: number, b: number) => number;
    readonly gameengine_check_basis_valid: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly gameengine_dev_add_will_power: (a: number, b: number) => number;
    readonly gameengine_dev_advance_weather: (a: number) => number;
    readonly gameengine_dev_collect_all_talismans: (a: number) => void;
    readonly gameengine_dev_compute_stationary_json: (a: number) => [number, number];
    readonly gameengine_dev_get_diagnostics_json: (a: number) => [number, number];
    readonly gameengine_dev_jump_to_teoni: (a: number) => void;
    readonly gameengine_dev_kill_active_teoni: (a: number) => number;
    readonly gameengine_dev_reset_bridge_seal: (a: number) => void;
    readonly gameengine_dev_reset_enemy_markov: (a: number) => void;
    readonly gameengine_dev_set_weather: (a: number, b: number) => void;
    readonly gameengine_dev_set_will_power: (a: number, b: number) => number;
    readonly gameengine_dev_skip_to_0700: (a: number) => void;
    readonly gameengine_dev_skip_to_1800: (a: number) => void;
    readonly gameengine_dev_step_enemy_markov: (a: number) => [number, number];
    readonly gameengine_dev_teleport_exit_bridge: (a: number) => void;
    readonly gameengine_dev_test_capture_check: (a: number, b: number, c: number, d: number) => number;
    readonly gameengine_dev_toggle_story_supports: (a: number) => number;
    readonly gameengine_dev_unlock_support: (a: number, b: number, c: number) => number;
    readonly gameengine_equip_skill: (a: number, b: number, c: number) => number;
    readonly gameengine_exit_map_2_to_forest: (a: number) => void;
    readonly gameengine_get_buffer_ptr: (a: number) => number;
    readonly gameengine_get_constant_flux_duration: (a: number) => number;
    readonly gameengine_get_distance_walked: (a: number) => number;
    readonly gameengine_get_hinokami_duration: (a: number) => number;
    readonly gameengine_get_location_name: (a: number) => [number, number];
    readonly gameengine_get_map_init_json: (a: number) => [number, number];
    readonly gameengine_get_pos_x: (a: number) => number;
    readonly gameengine_get_pos_y: (a: number) => number;
    readonly gameengine_get_render_state_json: (a: number) => [number, number];
    readonly gameengine_get_save_payload_json: (a: number) => [number, number];
    readonly gameengine_get_slot_snapshot_json: (a: number) => [number, number];
    readonly gameengine_get_spotted_count: (a: number) => bigint;
    readonly gameengine_is_spotted: (a: number) => number;
    readonly gameengine_load_profile_json: (a: number, b: number, c: number) => void;
    readonly gameengine_load_slot_snapshot_json: (a: number, b: number, c: number) => number;
    readonly gameengine_new: (a: number, b: number) => number;
    readonly gameengine_open_exit_bridge_normal: (a: number) => number;
    readonly gameengine_reset_new_run: (a: number) => void;
    readonly gameengine_restart_before_boss: (a: number) => void;
    readonly gameengine_reveal_next_talisman: (a: number) => [number, number];
    readonly gameengine_set_attack_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_focused_sense_active: (a: number, b: number) => void;
    readonly gameengine_set_game_minutes: (a: number, b: number) => void;
    readonly gameengine_set_guard_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_heavy_attack_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_input: (a: number, b: number) => void;
    readonly gameengine_set_keybinds_json: (a: number, b: number, c: number) => void;
    readonly gameengine_set_mouse_world: (a: number, b: number, c: number) => void;
    readonly gameengine_set_parry_tutorial_seen: (a: number, b: number) => void;
    readonly gameengine_set_paused: (a: number, b: number) => void;
    readonly gameengine_set_player_position: (a: number, b: number, c: number) => void;
    readonly gameengine_set_rng_seed: (a: number, b: number, c: number) => void;
    readonly gameengine_set_ult: (a: number, b: number) => void;
    readonly gameengine_solve_basis_coordinates_json: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly gameengine_start_stage: (a: number, b: number, c: number) => void;
    readonly gameengine_start_teoni_phase2_transform: (a: number) => void;
    readonly gameengine_start_world: (a: number, b: number) => void;
    readonly gameengine_step: (a: number, b: number) => void;
    readonly gameengine_toggle_lock_on: (a: number) => void;
    readonly gameengine_trigger_context_f: (a: number, b: number, c: number) => void;
    readonly gameengine_trigger_dash: (a: number) => void;
    readonly gameengine_trigger_interact: (a: number) => number;
    readonly gameengine_trigger_skill_slot: (a: number, b: number) => void;
    readonly gameengine_try_open_exit_bridge: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly gameengine_unlock_skill: (a: number, b: number) => number;
    readonly gameengine_unlock_support_with_will_power: (a: number, b: number, c: number) => number;
    readonly gameengine_update: (a: number) => void;
    readonly gameengine_upgrade_skill: (a: number, b: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
