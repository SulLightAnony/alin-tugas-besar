/* tslint:disable */
/* eslint-disable */

export class GameEngine {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Menambah 1 poin pada stat (0=Olfactory, 1=Swordsmanship, 2=Concentration, 3=Agility, 4=Willpower).
     */
    allocate_stat(stat_idx: number): boolean;
    /**
     * Memasang skill yang sudah terbuka ke slot Q (0), E (1), atau Ultimate R (2).
     */
    equip_skill(skill_id: number, slot: number): boolean;
    get_buffer_ptr(): number;
    get_distance_walked(): number;
    /**
     * Mengembalikan data peta statis (tilemap, zona angin, lentera, dan AABB dinding untuk WebGL2 shadows).
     */
    get_map_init_json(): string;
    get_pos_x(): number;
    get_pos_y(): number;
    get_render_state_json(): string;
    /**
     * Mengekspor data progres saat ini untuk disimpan ke `/api/save` (SQLite).
     */
    get_save_payload_json(): string;
    get_spotted_count(): bigint;
    is_spotted(): boolean;
    /**
     * Memuat seluruh data progres SQLite ke dalam WASM engine.
     */
    load_profile_json(json: string): void;
    constructor(pos_x: number, pos_y: number);
    set_attack_state(held: boolean, just_pressed: boolean): void;
    set_input(mask: number): void;
    set_mouse_world(wx: number, wy: number): void;
    set_paused(paused: boolean): void;
    /**
     * Memulai atau mereset Stage Level 1: Moonlit Forest (Survive Until Dawn).
     */
    start_stage(stage_id: number, keep_saved_pos: boolean): void;
    /**
     * Langkah simulasi utama dengan delta time (detik).
     */
    step(dt_raw: number): void;
    trigger_dash(): void;
    /**
     * Memicu skill aktif pada slot Q (slot=0), E (slot=1), atau Ultimate R (slot=2).
     */
    trigger_skill_slot(slot: number): void;
    /**
     * Membuka skill di Skill Tree (ID 1..=8) dengan validasi prasyarat cabang.
     */
    unlock_skill(skill_id: number): boolean;
    /**
     * Kompatibilitas API starter kit (`update()` tanpa argumen menggunakan 1/60 detik).
     */
    update(): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_gameengine_free: (a: number, b: number) => void;
    readonly gameengine_allocate_stat: (a: number, b: number) => number;
    readonly gameengine_equip_skill: (a: number, b: number, c: number) => number;
    readonly gameengine_get_buffer_ptr: (a: number) => number;
    readonly gameengine_get_distance_walked: (a: number) => number;
    readonly gameengine_get_map_init_json: (a: number) => [number, number];
    readonly gameengine_get_pos_x: (a: number) => number;
    readonly gameengine_get_pos_y: (a: number) => number;
    readonly gameengine_get_render_state_json: (a: number) => [number, number];
    readonly gameengine_get_save_payload_json: (a: number) => [number, number];
    readonly gameengine_get_spotted_count: (a: number) => bigint;
    readonly gameengine_is_spotted: (a: number) => number;
    readonly gameengine_load_profile_json: (a: number, b: number, c: number) => void;
    readonly gameengine_new: (a: number, b: number) => number;
    readonly gameengine_set_attack_state: (a: number, b: number, c: number) => void;
    readonly gameengine_set_input: (a: number, b: number) => void;
    readonly gameengine_set_mouse_world: (a: number, b: number, c: number) => void;
    readonly gameengine_set_paused: (a: number, b: number) => void;
    readonly gameengine_start_stage: (a: number, b: number, c: number) => void;
    readonly gameengine_step: (a: number, b: number) => void;
    readonly gameengine_trigger_dash: (a: number) => void;
    readonly gameengine_trigger_skill_slot: (a: number, b: number) => void;
    readonly gameengine_unlock_skill: (a: number, b: number) => number;
    readonly gameengine_update: (a: number) => void;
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
