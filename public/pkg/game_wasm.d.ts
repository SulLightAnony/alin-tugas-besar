/* tslint:disable */
/* eslint-disable */

export class GameEngine {
    free(): void;
    [Symbol.dispose](): void;
    allocate_stat(stat_idx: number): boolean;
    equip_skill(skill_id: number, slot: number): boolean;
    get_buffer_ptr(): number;
    get_constant_flux_duration(): number;
    get_distance_walked(): number;
    get_hinokami_duration(): number;
    get_map_init_json(): string;
    get_pos_x(): number;
    get_pos_y(): number;
    get_render_state_json(): string;
    get_save_payload_json(): string;
    get_spotted_count(): bigint;
    is_spotted(): boolean;
    load_profile_json(json: string): void;
    constructor(pos_x: number, pos_y: number);
    /**
     * Boss Death Checkpoint (Section 2.4): restart at 04:00 (1 in-game hour before Teoni appears!)
     */
    restart_before_boss(): void;
    set_attack_state(held: boolean, just_pressed: boolean): void;
    set_game_minutes(minutes: number): void;
    set_guard_state(held: boolean, just_pressed: boolean): void;
    set_heavy_attack_state(held: boolean, just_pressed: boolean): void;
    set_input(mask: number): void;
    set_keybinds_json(json: string): void;
    set_mouse_world(wx: number, wy: number): void;
    set_paused(paused: boolean): void;
    set_player_position(x: number, y: number): void;
    set_ult(val: number): void;
    start_stage(_stage_id: number, keep_saved_pos: boolean): void;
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
    unlock_skill(skill_id: number): boolean;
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
    readonly gameengine_allocate_stat: (a: number, b: number) => number;
    readonly gameengine_equip_skill: (a: number, b: number, c: number) => number;
    readonly gameengine_get_buffer_ptr: (a: number) => number;
    readonly gameengine_get_constant_flux_duration: (a: number) => number;
    readonly gameengine_get_distance_walked: (a: number) => number;
    readonly gameengine_get_hinokami_duration: (a: number) => number;
    readonly gameengine_get_map_init_json: (a: number) => [number, number];
    readonly gameengine_get_pos_x: (a: number) => number;
    readonly gameengine_get_pos_y: (a: number) => number;
    readonly gameengine_get_render_state_json: (a: number) => [number, number];
    readonly gameengine_get_save_payload_json: (a: number) => [number, number];
    readonly gameengine_get_spotted_count: (a: number) => bigint;
    readonly gameengine_is_spotted: (a: number) => number;
    readonly gameengine_load_profile_json: (a: number, b: number, c: number) => void;
    readonly gameengine_new: (a: number, b: number) => number;
    readonly gameengine_restart_before_boss: (a: number) => void;
    readonly gameengine_set_attack_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_game_minutes: (a: number, b: number) => void;
    readonly gameengine_set_guard_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_heavy_attack_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_input: (a: number, b: number) => void;
    readonly gameengine_set_keybinds_json: (a: number, b: number, c: number) => void;
    readonly gameengine_set_mouse_world: (a: number, b: number, c: number) => void;
    readonly gameengine_set_paused: (a: number, b: number) => void;
    readonly gameengine_set_player_position: (a: number, b: number, c: number) => void;
    readonly gameengine_set_ult: (a: number, b: number) => void;
    readonly gameengine_start_stage: (a: number, b: number, c: number) => void;
    readonly gameengine_start_world: (a: number, b: number) => void;
    readonly gameengine_step: (a: number, b: number) => void;
    readonly gameengine_toggle_lock_on: (a: number) => void;
    readonly gameengine_trigger_context_f: (a: number, b: number, c: number) => void;
    readonly gameengine_trigger_dash: (a: number) => void;
    readonly gameengine_trigger_interact: (a: number) => number;
    readonly gameengine_trigger_skill_slot: (a: number, b: number) => void;
    readonly gameengine_unlock_skill: (a: number, b: number) => number;
    readonly gameengine_update: (a: number) => void;
    readonly gameengine_upgrade_skill: (a: number, b: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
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
