/* @ts-self-types="./game_wasm.d.ts" */

export class GameEngine {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        GameEngineFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_gameengine_free(ptr, 0);
    }
    ack_camp_warning() {
        wasm.gameengine_ack_camp_warning(this.__wbg_ptr);
    }
    ack_focused_sense_interrupted() {
        wasm.gameengine_ack_focused_sense_interrupted(this.__wbg_ptr);
    }
    ack_parry_tutorial() {
        wasm.gameengine_ack_parry_tutorial(this.__wbg_ptr);
    }
    ack_phase_c_dirty() {
        wasm.gameengine_ack_phase_c_dirty(this.__wbg_ptr);
    }
    ack_talismans_dirty() {
        wasm.gameengine_ack_talismans_dirty(this.__wbg_ptr);
    }
    /**
     * @param {number} stat_idx
     * @returns {boolean}
     */
    allocate_stat(stat_idx) {
        const ret = wasm.gameengine_allocate_stat(this.__wbg_ptr, stat_idx);
        return ret !== 0;
    }
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 2]: Check whether two talisman IDs form a valid basis of R².
     * @param {string} id_a
     * @param {string} id_b
     * @returns {boolean}
     */
    check_basis_valid(id_a, id_b) {
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passStringToWasm0(id_a, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passStringToWasm0(id_b, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
            if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
            throw e;
        }
        const ret = wasm.gameengine_check_basis_valid(this.__wbg_ptr, ptr0, len0, ptr1, len1);
        return ret !== 0;
    }
    /**
     * Developer shortcut: adjust Will Power (+delta or set exact value, clamped 0..=1000).
     * @param {number} delta
     * @returns {number}
     */
    dev_add_will_power(delta) {
        const ret = wasm.gameengine_dev_add_will_power(this.__wbg_ptr, delta);
        return ret >>> 0;
    }
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 1]: Advance 3-state weather by one Markov step (P_weather * e_i) & sample next state.
     * @returns {number}
     */
    dev_advance_weather() {
        const ret = wasm.gameengine_dev_advance_weather(this.__wbg_ptr);
        return ret;
    }
    /**
     * [SPRINT 2 - BAB 4]: Collect all 4 canonical Vector Talismans (A, B, C, D).
     */
    dev_collect_all_talismans() {
        wasm.gameengine_dev_collect_all_talismans(this.__wbg_ptr);
    }
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 2]: Compute stationary eigenvector pi (P*pi = pi) and verify residual |P*pi - pi|.
     * @returns {string}
     */
    dev_compute_stationary_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_dev_compute_stationary_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Export full Developer Hub diagnostics snapshot (Bab 4 & Bab 5 matrices, states, history, progression).
     * @returns {string}
     */
    dev_get_diagnostics_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_dev_get_diagnostics_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Developer shortcut: jump directly to 05:00 and spawn Boss Teoni.
     */
    dev_jump_to_teoni() {
        wasm.gameengine_dev_jump_to_teoni(this.__wbg_ptr);
    }
    /**
     * Developer shortcut: defeat active Boss Teoni immediately.
     * @returns {boolean}
     */
    dev_kill_active_teoni() {
        const ret = wasm.gameengine_dev_kill_active_teoni(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * [SPRINT 2 - BAB 4]: Reset Exit Bridge seal and collected talismans.
     */
    dev_reset_bridge_seal() {
        wasm.gameengine_dev_reset_bridge_seal(this.__wbg_ptr);
    }
    /**
     * [SPRINT 3 - BAB 5]: Reset enemy Markov chain back to x(0) = [1.0, 0.0].
     */
    dev_reset_enemy_markov() {
        wasm.gameengine_dev_reset_enemy_markov(this.__wbg_ptr);
    }
    /**
     * [SPRINT 3 - BAB 5]: Force-set weather state (0=Clear, 1=Foggy, 2=Rain) for testing.
     * @param {number} weather
     */
    dev_set_weather(weather) {
        wasm.gameengine_dev_set_weather(this.__wbg_ptr, weather);
    }
    /**
     * @param {number} value
     * @returns {number}
     */
    dev_set_will_power(value) {
        const ret = wasm.gameengine_dev_set_will_power(this.__wbg_ptr, value);
        return ret >>> 0;
    }
    /**
     * Developer shortcut: skip to 07:00 daytime state and activate the 4-Talisman Quest.
     */
    dev_skip_to_0700() {
        wasm.gameengine_dev_skip_to_0700(this.__wbg_ptr);
    }
    /**
     * Developer shortcut: skip to 18:00 Nightfall Swarm to verify relentless endless demon waves.
     */
    dev_skip_to_1800() {
        wasm.gameengine_dev_skip_to_1800(this.__wbg_ptr);
    }
    /**
     * [SPRINT 3 - BAB 5 - TUGAS 1]: Step 2-state enemy Markov distribution x(k+1) = P_enemy * x(k) & sample action.
     * @returns {string}
     */
    dev_step_enemy_markov() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_dev_step_enemy_markov(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * [SPRINT 2 - BAB 4]: Teleport Tanjiro directly to the South Bridgehead of the Fog-Blocked Exit Bridge.
     */
    dev_teleport_exit_bridge() {
        wasm.gameengine_dev_teleport_exit_bridge(this.__wbg_ptr);
    }
    /**
     * [SPRINT 3 - BAB 5 - HYBRID CAPTURE]: Enforces 0 < HP <= 50% max_HP before recording into player_catches.
     * @param {number} catch_id
     * @param {number} current_hp
     * @param {number} max_hp
     * @returns {boolean}
     */
    dev_test_capture_check(catch_id, current_hp, max_hp) {
        const ret = wasm.gameengine_dev_test_capture_check(this.__wbg_ptr, catch_id, current_hp, max_hp);
        return ret !== 0;
    }
    /**
     * Developer shortcut: toggle story lock for Support Corps characters.
     * @returns {boolean}
     */
    dev_toggle_story_supports() {
        const ret = wasm.gameengine_dev_toggle_story_supports(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Developer shortcut: unlock a specific Support character ("nezuko" | "zenitsu" | "inosuke").
     * @param {string} support_id
     * @returns {boolean}
     */
    dev_unlock_support(support_id) {
        const ptr0 = passStringToWasm0(support_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gameengine_dev_unlock_support(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    /**
     * @param {number} skill_id
     * @param {number} slot
     * @returns {boolean}
     */
    equip_skill(skill_id, slot) {
        const ret = wasm.gameengine_equip_skill(this.__wbg_ptr, skill_id, slot);
        return ret !== 0;
    }
    /**
     * Return from Map 2 blank placeholder back to the South Bridgehead of Map 1.
     */
    exit_map_2_to_forest() {
        wasm.gameengine_exit_map_2_to_forest(this.__wbg_ptr);
    }
    /**
     * @returns {number}
     */
    get_buffer_ptr() {
        const ret = wasm.gameengine_get_buffer_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get_constant_flux_duration() {
        const ret = wasm.gameengine_get_constant_flux_duration(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get_distance_walked() {
        const ret = wasm.gameengine_get_distance_walked(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get_hinokami_duration() {
        const ret = wasm.gameengine_get_hinokami_duration(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {string}
     */
    get_location_name() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_get_location_name(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_map_init_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_get_map_init_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {number}
     */
    get_pos_x() {
        const ret = wasm.gameengine_get_pos_x(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get_pos_y() {
        const ret = wasm.gameengine_get_pos_y(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {string}
     */
    get_render_state_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_get_render_state_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_save_payload_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_get_save_payload_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * 20-Slot Save: export full run snapshot (superset of PersistData).
     * @returns {string}
     */
    get_slot_snapshot_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_get_slot_snapshot_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {bigint}
     */
    get_spotted_count() {
        const ret = wasm.gameengine_get_spotted_count(this.__wbg_ptr);
        return BigInt.asUintN(64, ret);
    }
    /**
     * @returns {boolean}
     */
    is_spotted() {
        const ret = wasm.gameengine_is_spotted(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {string} json
     */
    load_profile_json(json) {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.gameengine_load_profile_json(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * 20-Slot Load: restore complete run state from a saved slot snapshot JSON.
     * @param {string} json
     * @returns {boolean}
     */
    load_slot_snapshot_json(json) {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gameengine_load_slot_snapshot_json(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    /**
     * @param {number} pos_x
     * @param {number} pos_y
     */
    constructor(pos_x, pos_y) {
        const ret = wasm.gameengine_new(pos_x, pos_y);
        this.__wbg_ptr = ret;
        GameEngineFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Normal Mode (Developer Mode OFF): directly dispel the mystical fog once all 4 talismans are collected.
     * @returns {boolean}
     */
    open_exit_bridge_normal() {
        const ret = wasm.gameengine_open_exit_bridge_normal(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Tab 2 Reset: resets active playthrough back to fresh New Run (00:00, Lv.1, default stats/skills,
     * Will Power 0, quest/bridge reset) WITHOUT touching any of the 20 SQLite save slots.
     */
    reset_new_run() {
        wasm.gameengine_reset_new_run(this.__wbg_ptr);
    }
    /**
     * Boss Death Checkpoint (Phase 1.1): restart at 04:30 (30 real seconds before Teoni appears at 05:00!)
     */
    restart_before_boss() {
        wasm.gameengine_restart_before_boss(this.__wbg_ptr);
    }
    /**
     * Phase 1.3: Reveal/materialize 1 random uncollected talisman upon successful Focused Sense (T) completion!
     * @returns {string}
     */
    reveal_next_talisman() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gameengine_reveal_next_talisman(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {boolean} held
     * @param {boolean} just_pressed
     */
    set_attack_state(held, just_pressed) {
        wasm.gameengine_set_attack_state(this.__wbg_ptr, held, just_pressed);
    }
    /**
     * Toggle Focused Sense (T) cinematic slow-motion & camera zoom in Rust.
     * @param {boolean} active
     */
    set_focused_sense_active(active) {
        wasm.gameengine_set_focused_sense_active(this.__wbg_ptr, active);
    }
    /**
     * @param {number} minutes
     */
    set_game_minutes(minutes) {
        wasm.gameengine_set_game_minutes(this.__wbg_ptr, minutes);
    }
    /**
     * @param {boolean} held
     * @param {boolean} just_pressed
     */
    set_guard_state(held, just_pressed) {
        wasm.gameengine_set_guard_state(this.__wbg_ptr, held, just_pressed);
    }
    /**
     * @param {boolean} held
     * @param {boolean} just_pressed
     */
    set_heavy_attack_state(held, just_pressed) {
        wasm.gameengine_set_heavy_attack_state(this.__wbg_ptr, held, just_pressed);
    }
    /**
     * @param {number} mask
     */
    set_input(mask) {
        wasm.gameengine_set_input(this.__wbg_ptr, mask);
    }
    /**
     * @param {string} json
     */
    set_keybinds_json(json) {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.gameengine_set_keybinds_json(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {number} wx
     * @param {number} wy
     */
    set_mouse_world(wx, wy) {
        wasm.gameengine_set_mouse_world(this.__wbg_ptr, wx, wy);
    }
    /**
     * @param {boolean} seen
     */
    set_parry_tutorial_seen(seen) {
        wasm.gameengine_set_parry_tutorial_seen(this.__wbg_ptr, seen);
    }
    /**
     * @param {boolean} paused
     */
    set_paused(paused) {
        wasm.gameengine_set_paused(this.__wbg_ptr, paused);
    }
    /**
     * @param {number} x
     * @param {number} y
     */
    set_player_position(x, y) {
        wasm.gameengine_set_player_position(this.__wbg_ptr, x, y);
    }
    /**
     * Phase 1.2: Seed per-run RNG from true JS runtime entropy so initial/ongoing demon spawns vary every run!
     * @param {number} seed_lo
     * @param {number} seed_hi
     */
    set_rng_seed(seed_lo, seed_hi) {
        wasm.gameengine_set_rng_seed(this.__wbg_ptr, seed_lo, seed_hi);
    }
    /**
     * @param {number} val
     */
    set_ult(val) {
        wasm.gameengine_set_ult(this.__wbg_ptr, val);
    }
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Evaluate determinant, spans_plane, and Cramer coordinates for target (4, 2).
     * @param {string} id_a
     * @param {string} id_b
     * @returns {string}
     */
    solve_basis_coordinates_json(id_a, id_b) {
        let deferred3_0;
        let deferred3_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(id_a, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(id_b, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.gameengine_solve_basis_coordinates_json(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            deferred3_0 = ret[0];
            deferred3_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {number} _stage_id
     * @param {boolean} keep_saved_pos
     */
    start_stage(_stage_id, keep_saved_pos) {
        wasm.gameengine_start_stage(this.__wbg_ptr, _stage_id, keep_saved_pos);
    }
    start_teoni_phase2_transform() {
        wasm.gameengine_start_teoni_phase2_transform(this.__wbg_ptr);
    }
    /**
     * @param {boolean} keep_saved_pos
     */
    start_world(keep_saved_pos) {
        wasm.gameengine_start_world(this.__wbg_ptr, keep_saved_pos);
    }
    /**
     * @param {number} dt_raw
     */
    step(dt_raw) {
        wasm.gameengine_step(this.__wbg_ptr, dt_raw);
    }
    /**
     * Lock-On Toggle (Section 5.5 — MMB / Tab)
     */
    toggle_lock_on() {
        wasm.gameengine_toggle_lock_on(this.__wbg_ptr);
    }
    /**
     * Context-aware F key (Section 4): prioritizes Parrying incoming threat > Consuming nearby Herb (when injured) > Block/Parry
     * @param {boolean} held
     * @param {boolean} just_pressed
     */
    trigger_context_f(held, just_pressed) {
        wasm.gameengine_trigger_context_f(this.__wbg_ptr, held, just_pressed);
    }
    trigger_dash() {
        wasm.gameengine_trigger_dash(this.__wbg_ptr);
    }
    /**
     * @returns {boolean}
     */
    trigger_interact() {
        const ret = wasm.gameengine_trigger_interact(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} slot
     */
    trigger_skill_slot(slot) {
        wasm.gameengine_trigger_skill_slot(this.__wbg_ptr, slot);
    }
    /**
     * [SPRINT 2 - BAB 4 - TUGAS 1, 2, 3]: Developer Mode ON — verify basis span + coordinates for target (4, 2).
     * @param {string} id_a
     * @param {string} id_b
     * @param {number} c1
     * @param {number} c2
     * @returns {string}
     */
    try_open_exit_bridge(id_a, id_b, c1, c2) {
        let deferred5_0;
        let deferred5_1;
        try {
            const val3 = +c1;
            const val4 = +c2;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(id_a, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(id_b, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.gameengine_try_open_exit_bridge(this.__wbg_ptr, ptr0, len0, ptr1, len1, val3, val4);
            deferred5_0 = ret[0];
            deferred5_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
        }
    }
    /**
     * @param {number} skill_id
     * @returns {boolean}
     */
    unlock_skill(skill_id) {
        const ret = wasm.gameengine_unlock_skill(this.__wbg_ptr, skill_id);
        return ret !== 0;
    }
    /**
     * Unlock a Support Corps ally using 1000 Will Power (requires story lock lifted; resets Will Power to 0!).
     * @param {string} support_id
     * @returns {boolean}
     */
    unlock_support_with_will_power(support_id) {
        const ptr0 = passStringToWasm0(support_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gameengine_unlock_support_with_will_power(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    update() {
        wasm.gameengine_update(this.__wbg_ptr);
    }
    /**
     * Upgrade an unlocked Breathing Art (Lv. 1 -> Lv. 5).
     * Global passive Ultimate Duration node (ID 9) removed per Section 4.4 — upgrading Skill 7 or Skill 8
     * directly increases ONLY that specific Ultimate's duration and power!
     * @param {number} skill_id
     * @returns {boolean}
     */
    upgrade_skill(skill_id) {
        const ret = wasm.gameengine_upgrade_skill(this.__wbg_ptr, skill_id);
        return ret !== 0;
    }
}
if (Symbol.dispose) GameEngine.prototype[Symbol.dispose] = GameEngine.prototype.free;
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg___wbindgen_throw_4c88d8bf264fd984: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./game_wasm_bg.js": import0,
    };
}

const GameEngineFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_gameengine_free(ptr, 1));

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('game_wasm_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
