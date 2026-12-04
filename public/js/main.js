// Main Application Controller for Demon Slayer Counterfeit

import { LEVELS, STATS_META, SKILLS_META, SUPPORT_CORPS_PLACEHOLDERS, getSkillById } from './config.js';
import { AssetManager } from './assets.js';
import { SoundEngine } from './audio.js';
import { GameRenderer, VIEW_W, VIEW_H } from './renderer.js';

const $ = (id) => document.getElementById(id);

const TILE_NAMES = {
  0: 'Forest Grass',
  1: 'Wall Obstacle',
  2: 'Frozen Mist (Ice)',
  3: 'Demon Gust (Wind)',
  4: 'Moonlit Shrine',
};

const app = {
  user: null,
  engine: null,
  assets: new AssetManager(),
  sound: new SoundEngine(),
  renderer: null,
  mapInit: null,
  lastState: null,

  view: 'login', // 'login' | 'hub' | 'game'
  buildModalOpen: false,
  pauseModalOpen: false,
  resultShown: false,
  activeBuildTab: 'stats',
  selectedSkillId: 1,

  // Input state
  inputMask: 0,
  attackHeld: false,
  mouseScreen: { x: VIEW_W * 0.6, y: VIEW_H * 0.5 },
  lastFrameTime: 0,
  rafId: null,
  toastTimer: null,
};

const KEY_BITS = {
  KeyW: 1, ArrowUp: 1,
  KeyS: 2, ArrowDown: 2,
  KeyA: 4, ArrowLeft: 4,
  KeyD: 8, ArrowRight: 8,
};

// ======================== INITIALIZATION ========================
async function bootstrap() {
  await app.assets.init();
  app.renderer = new GameRenderer($('game-canvas'), $('overlay-canvas'), app.assets);
  await app.renderer.init();

  wireLoginEvents();
  wireHubEvents();
  wireHudAndModalEvents();
  wireGameplayInputs();
  renderSupportTab();
}

function showView(name) {
  app.view = name;
  $('login-screen').classList.toggle('hidden', name !== 'login');
  $('hub-screen').classList.toggle('hidden', name !== 'hub');
  $('game-screen').classList.toggle('hidden', name !== 'game');
}

function showToast(elId, msg, isError = false) {
  const el = $(elId);
  if (!el) return;
  el.style.color = isError ? '#fb7185' : '#6ee7b7';
  el.textContent = msg;
  clearTimeout(app.toastTimer);
  app.toastTimer = setTimeout(() => {
    if (el.textContent === msg) el.textContent = '';
  }, 2800);
}

// ======================== AUTHENTICATION & SQLITE SAVE ========================
function wireLoginEvents() {
  $('btn-fill-dsc').addEventListener('click', () => {
    $('uname').value = 'DSC';
    $('upass').value = '0216';
    $('uname').focus();
  });

  $('login-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    app.sound.unlock();
    const btn = $('btn-login');
    const errEl = $('login-error');
    if (btn.disabled) return;
    btn.disabled = true;
    errEl.textContent = '';

    try {
      const resp = await fetch('/api/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          username: $('uname').value.trim(),
          password: $('upass').value,
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        errEl.textContent = data.error || 'Login gagal.';
        return;
      }

      // Dynamically load compiled WASM module
      let wasmMod;
      try {
        wasmMod = await import('../pkg/game_wasm.js');
      } catch (impErr) {
        errEl.textContent =
          'WASM belum dikompilasi. Jalankan: cd game_wasm && wasm-pack build --target web --out-dir ../public/pkg';
        console.error(impErr);
        return;
      }

      await wasmMod.default();
      app.engine = new wasmMod.GameEngine(data.pos_x, data.pos_y);
      app.engine.load_profile_json(JSON.stringify(data));
      app.mapInit = JSON.parse(app.engine.get_map_init_json());
      app.renderer.setMapData(app.mapInit);

      app.user = data;
      $('upass').value = '';
      app.lastState = JSON.parse(app.engine.get_render_state_json());

      refreshHubUI();
      showView('hub');
    } catch (err) {
      errEl.textContent = `Gagal terhubung ke server: ${err.message}`;
      console.error(err);
    } finally {
      btn.disabled = false;
    }
  });
}

async function saveToSqlite(toastElId) {
  if (!app.engine) return false;
  try {
    const payload = JSON.parse(app.engine.get_save_payload_json());
    const resp = await fetch('/api/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });

    if (resp.status === 401) {
      stopLoop();
      app.engine = null;
      app.user = null;
      closeAllModals();
      showView('login');
      $('login-error').textContent = 'Sesi berakhir. Silakan login kembali.';
      return false;
    }

    if (!resp.ok) {
      const err = await resp.json().catch(() => ({}));
      showToast(toastElId, err.error || 'Gagal menyimpan ke SQLite.', true);
      return false;
    }

    showToast(toastElId, 'Progres tersimpan di server/game.db!');
    return true;
  } catch (err) {
    showToast(toastElId, `Error jaringan: ${err.message}`, true);
    return false;
  }
}

// ======================== HUB / LEVEL SELECT ========================
function wireHubEvents() {
  $('hub-btn-build').addEventListener('click', () => {
    app.sound.unlock();
    openBuildModal();
  });

  $('hub-btn-save').addEventListener('click', () => {
    app.sound.unlock();
    saveToSqlite('hub-save-msg');
  });

  $('hub-btn-logout').addEventListener('click', async () => {
    await fetch('/api/logout', { method: 'POST' }).catch(() => {});
    stopLoop();
    app.engine = null;
    app.user = null;
    closeAllModals();
    showView('login');
  });
}

function refreshHubUI() {
  if (!app.engine || !app.user) return;
  const save = JSON.parse(app.engine.get_save_payload_json());
  $('hub-username').textContent = app.user.username;
  $('hub-level').textContent = save.player_level;
  $('hub-kills').textContent = save.demons_slain;
  $('hub-spotted').textContent = save.spotted_count;
  $('hub-dist').textContent = `${Math.round(save.distance_walked)}px`;
  $('hub-stage').textContent = save.highest_stage;

  const grid = $('level-grid');
  grid.innerHTML = '';

  for (const lvl of LEVELS) {
    const card = document.createElement('div');
    card.className = `level-card ${lvl.playable ? 'playable' : 'locked'}`;
    const tagsHtml = lvl.tags.map((t) => `<span class="tag">${t}</span>`).join('');

    card.innerHTML = `
      <div class="level-top">
        <span class="level-num">Stage ${lvl.id} • ${lvl.mode}</span>
        <span class="badge ${lvl.playable ? 'badge-live' : 'badge-soon'}">
          ${lvl.playable ? 'PLAYABLE' : 'COMING SOON'}
        </span>
      </div>
      <h3>${lvl.name}</h3>
      <div class="level-sub">${lvl.subtitle}</div>
      <p class="level-desc">${lvl.description}</p>
      <div class="level-tags">${tagsHtml}</div>
      <div class="level-footer"></div>
    `;

    const footer = card.querySelector('.level-footer');
    if (lvl.playable) {
      const btnContinue = document.createElement('button');
      btnContinue.className = 'btn btn-primary';
      btnContinue.textContent =
        save.distance_walked > 5 ? 'Mulai / Lanjutkan Posisi Tersimpan' : 'Mulai Misi Stage 1';
      btnContinue.addEventListener('click', () => startStage(lvl.id, true));

      const btnFresh = document.createElement('button');
      btnFresh.className = 'btn btn-ghost';
      btnFresh.textContent = 'Spawn Shrine';
      btnFresh.title = 'Mulai dari pusat Moonlit Shrine';
      btnFresh.addEventListener('click', () => startStage(lvl.id, false));

      footer.appendChild(btnContinue);
      footer.appendChild(btnFresh);
    } else {
      const btnLocked = document.createElement('button');
      btnLocked.className = 'btn btn-ghost';
      btnLocked.disabled = true;
      btnLocked.textContent = `Terkunci (${lvl.mode})`;
      footer.appendChild(btnLocked);
    }

    grid.appendChild(card);
  }
}

function startStage(stageId, keepSavedPos) {
  app.sound.unlock();
  closeAllModals();
  app.resultShown = false;
  app.inputMask = 0;
  app.attackHeld = false;

  app.engine.start_stage(stageId, keepSavedPos);
  app.lastState = JSON.parse(app.engine.get_render_state_json());
  showView('game');
  startLoop();
}

// ======================== GAME LOOP ========================
function startLoop() {
  stopLoop();
  app.lastFrameTime = performance.now();

  const tick = (now) => {
    const dt = Math.min(0.05, Math.max(0.001, (now - app.lastFrameTime) / 1000));
    app.lastFrameTime = now;

    if (app.engine && app.view === 'game') {
      // Update world mouse coordinates using latest camera
      if (app.lastState) {
        const wx = app.lastState.cam_x + app.mouseScreen.x;
        const wy = app.lastState.cam_y + app.mouseScreen.y;
        app.engine.set_mouse_world(wx, wy);
      }

      app.engine.set_input(app.inputMask);
      app.engine.set_attack_state(app.attackHeld, false);
      app.engine.step(dt);

      const state = JSON.parse(app.engine.get_render_state_json());
      app.lastState = state;

      app.sound.playList(state.sfx);
      app.renderer.render(state, app.mouseScreen, dt);
      updateGameHud(state);

      if (state.stage_status !== 0 && !app.resultShown) {
        app.resultShown = true;
        showResultModal(state);
      }
    }

    app.rafId = requestAnimationFrame(tick);
  };

  app.rafId = requestAnimationFrame(tick);
}

function stopLoop() {
  if (app.rafId !== null) {
    cancelAnimationFrame(app.rafId);
    app.rafId = null;
  }
}

// ======================== INPUT HANDLING ========================
function wireGameplayInputs() {
  const canvas = $('game-canvas');

  const updateMousePos = (clientX, clientY) => {
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const nx = (clientX - rect.left) / rect.width;
    const ny = (clientY - rect.top) / rect.height;
    app.mouseScreen.x = Math.max(0, Math.min(VIEW_W, nx * VIEW_W));
    app.mouseScreen.y = Math.max(0, Math.min(VIEW_H, ny * VIEW_H));
  };

  canvas.addEventListener('mousemove', (e) => updateMousePos(e.clientX, e.clientY));
  canvas.addEventListener('mousedown', (e) => {
    if (e.button !== 0 || app.view !== 'game' || app.buildModalOpen || app.pauseModalOpen) return;
    app.sound.unlock();
    updateMousePos(e.clientX, e.clientY);
    app.attackHeld = true;
    if (app.engine) {
      app.engine.set_attack_state(true, true);
    }
  });
  window.addEventListener('mouseup', (e) => {
    if (e.button === 0) app.attackHeld = false;
  });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  window.addEventListener('keydown', (e) => {
    if (app.view === 'login') return;
    app.sound.unlock();

    // Character & Skill Tree toggle (C or Tab)
    if (e.code === 'KeyC' || e.code === 'Tab') {
      e.preventDefault();
      if (app.pauseModalOpen || app.resultShown) return;
      if (app.buildModalOpen) closeBuildModal();
      else openBuildModal();
      return;
    }

    // Pause / Close modal (Escape)
    if (e.code === 'Escape') {
      e.preventDefault();
      if (app.buildModalOpen) {
        closeBuildModal();
      } else if (app.view === 'game' && !app.resultShown) {
        if (app.pauseModalOpen) closePauseModal();
        else openPauseModal();
      }
      return;
    }

    // Vector Debug Overlay + Live Math HUD toggle (V)
    if (e.code === 'KeyV' && app.view === 'game') {
      e.preventDefault();
      toggleVectorDebug();
      return;
    }

    if (app.view !== 'game' || app.buildModalOpen || app.pauseModalOpen || app.resultShown) return;

    if (KEY_BITS[e.code]) {
      e.preventDefault();
      app.inputMask |= KEY_BITS[e.code];
    } else if (e.code === 'KeyJ') {
      e.preventDefault();
      app.attackHeld = true;
      if (!e.repeat && app.engine) {
        app.engine.set_attack_state(true, true);
      }
    } else if (e.code === 'Space' || e.code === 'ShiftLeft' || e.code === 'ShiftRight') {
      e.preventDefault();
      if (!e.repeat && app.engine) app.engine.trigger_dash();
    } else if (e.code === 'KeyQ') {
      if (!e.repeat && app.engine) app.engine.trigger_skill_slot(0);
    } else if (e.code === 'KeyE') {
      if (!e.repeat && app.engine) app.engine.trigger_skill_slot(1);
    } else if (e.code === 'KeyR') {
      if (!e.repeat && app.engine) app.engine.trigger_skill_slot(2);
    }
  });

  window.addEventListener('keyup', (e) => {
    if (KEY_BITS[e.code]) {
      app.inputMask &= ~KEY_BITS[e.code];
    } else if (e.code === 'KeyJ') {
      app.attackHeld = false;
    }
  });

  window.addEventListener('blur', () => {
    app.inputMask = 0;
    app.attackHeld = false;
  });
}

// ======================== IN-GAME HUD & TELEMETRY ========================
function toggleVectorDebug() {
  app.renderer.showVectors = !app.renderer.showVectors;
  $('math-hud').classList.toggle('hidden', !app.renderer.showVectors);
  $('hud-btn-vec').classList.toggle('active', app.renderer.showVectors);
}

function updateGameHud(s) {
  // Top-left resource bars
  const hpPct = Math.max(0, Math.min(100, (s.hp / s.max_hp) * 100));
  const spPct = Math.max(0, Math.min(100, (s.sp / s.max_sp) * 100));
  const ultPct = Math.max(0, Math.min(100, s.ult));
  const expPct = Math.max(0, Math.min(100, (s.player_exp / Math.max(1, s.exp_to_next)) * 100));

  $('hud-hp-txt').textContent = `${Math.ceil(s.hp)} / ${Math.round(s.max_hp)}`;
  $('hud-hp-fill').style.width = `${hpPct}%`;
  $('hud-sp-txt').textContent = `${Math.floor(s.sp)} / ${Math.round(s.max_sp)}`;
  $('hud-sp-fill').style.width = `${spPct}%`;
  $('hud-ult-txt').textContent = `${Math.floor(ultPct)}%`;
  $('hud-ult-fill').style.width = `${ultPct}%`;
  $('hud-ult-fill').classList.toggle('ready', ultPct >= 100);
  $('hud-exp-fill').style.width = `${expPct}%`;
  $('hud-lvl').textContent = s.player_level;

  const unspent = s.stat_points + s.skill_points;
  const ptsEl = $('hud-pts-alert');
  ptsEl.classList.toggle('hidden', unspent === 0);
  if (unspent > 0) {
    ptsEl.textContent = `[C] +${s.stat_points}S / +${s.skill_points}K`;
  }

  // Top-center Dawn Countdown & Sun/Moon Arc
  const totalSec = Math.ceil(s.time_remaining);
  const mm = String(Math.floor(totalSec / 60)).padStart(2, '0');
  const ss = String(totalSec % 60).padStart(2, '0');
  $('hud-timer').textContent = `${mm}:${ss}`;
  $('hud-wave').textContent = `${s.wave}/4`;
  $('hud-kills').textContent = s.run_kills;

  const p = s.dawn_progress;
  const orb = $('dawn-orb');
  // Quadratic Bezier point along M 8 15 Q 55 -2 102 15
  const u = 1 - p;
  const ox = u * u * 8 + 2 * u * p * 55 + p * p * 102;
  const oy = u * u * 15 + 2 * u * p * -2 + p * p * 15;
  orb.setAttribute('cx', ox.toFixed(1));
  orb.setAttribute('cy', oy.toFixed(1));
  orb.setAttribute('fill', p > 0.72 ? '#fbbf24' : p > 0.45 ? '#c4b5fd' : '#93c5fd');

  const phaseEl = $('hud-phase-label');
  if (p < 0.35) {
    phaseEl.textContent = 'Midnight';
    phaseEl.style.color = '#93c5fd';
  } else if (p < 0.7) {
    phaseEl.textContent = 'Deep Night';
    phaseEl.style.color = '#c4b5fd';
  } else if (p < 0.92) {
    phaseEl.textContent = 'Pre-Dawn';
    phaseEl.style.color = '#f9a8d4';
  } else {
    phaseEl.textContent = 'Sunrise!';
    phaseEl.style.color = '#fde047';
  }

  // Top-right spotted badge & level-up banner
  $('hud-spotted-badge').classList.toggle('hidden', !s.is_spotted);
  $('level-up-toast').classList.toggle('hidden', s.level_up_banner <= 0);

  // Bottom Combat Action Bar
  $('slot-lmb').classList.toggle('rhythm-glow', s.rhythm_ready);
  $('pip-1').classList.toggle('on', s.combo_step >= 1);
  $('pip-2').classList.toggle('on', s.combo_step >= 2);
  $('pip-3').classList.toggle('on', s.combo_step >= 3);

  updateSlotCooldown('cd-dash', s.cd_dash);
  updateSkillSlotUI('q', s.skills.equip_q, s.cd_q, s.sp, false, s.ult);
  updateSkillSlotUI('e', s.skills.equip_e, s.cd_e, s.sp, false, s.ult);
  updateSkillSlotUI('r', s.skills.equip_r, 0, s.sp, true, s.ult);

  // Live Linear Algebra Telemetry HUD (when V is active)
  if (app.renderer.showVectors && s.telemetry) {
    const t = s.telemetry;
    $('mh-pos').textContent = `(${s.player_x.toFixed(1)}, ${s.player_y.toFixed(1)})`;
    $('mh-vel').textContent = `(${t.player_vel[0].toFixed(1)}, ${t.player_vel[1].toFixed(1)}) | ${t.player_speed.toFixed(1)}`;
    $('mh-aim').textContent = `(${t.aim_dir[0].toFixed(2)}, ${t.aim_dir[1].toFixed(2)})`;

    const tileName = TILE_NAMES[t.current_tile] || 'Ground';
    const windStr =
      Math.hypot(t.wind_vec[0], t.wind_vec[1]) > 0.1
        ? ` w=(${t.wind_vec[0].toFixed(0)},${t.wind_vec[1].toFixed(0)})`
        : '';
    $('mh-tile').textContent = tileName + windStr;

    if (t.nearest_demon_dist >= 0) {
      $('mh-dist').textContent = `${t.nearest_demon_dist.toFixed(1)} px`;
      const dotEl = $('mh-dot');
      dotEl.textContent = `${t.nearest_demon_dot.toFixed(2)} ${t.nearest_demon_in_los ? '≥' : '<'} ${t.nearest_demon_cos_threshold.toFixed(2)} ${t.nearest_demon_in_los ? '[LOS!]' : ''}`;
      dotEl.className = `mh-val ${t.nearest_demon_in_los ? 'hot' : ''}`;
    } else {
      $('mh-dist').textContent = 'None';
      $('mh-dot').textContent = '-';
    }

    if (t.wall_contact_active) {
      $('mh-proj').textContent = `n=(${t.last_wall_normal[0].toFixed(0)},${t.last_wall_normal[1].toFixed(0)}) proj=(${t.last_wall_proj[0].toFixed(1)},${t.last_wall_proj[1].toFixed(1)})`;
      $('mh-slide').textContent = `(${t.last_wall_slide[0].toFixed(1)}, ${t.last_wall_slide[1].toFixed(1)})`;
    } else {
      $('mh-proj').textContent = 'No wall contact';
      $('mh-slide').textContent = '-';
    }

    $('mh-meta').textContent = `${t.spotted_count} spots | ${t.active_opening_threads} threads | ${Math.round(t.distance_walked)}px`;
  }
}

function updateSlotCooldown(elId, cd) {
  const el = $(elId);
  if (cd > 0.05) {
    el.classList.remove('hidden');
    el.textContent = cd.toFixed(1);
  } else {
    el.classList.add('hidden');
  }
}

function updateSkillSlotUI(key, skillId, cd, sp, isUlt, ultVal) {
  const iconEl = $(`icon-${key}`);
  const labelEl = $(`label-${key}`);
  const costEl = $(`cost-${key}`);
  const slotEl = $(`slot-${key}`);
  const cdEl = $(`cd-${key}`);

  const meta = skillId ? getSkillById(skillId) : null;
  if (!meta) {
    iconEl.style.visibility = 'hidden';
    labelEl.textContent = isUlt ? 'No ULT' : 'Empty';
    if (!isUlt && costEl) costEl.textContent = '';
    slotEl.classList.remove('ult-ready');
    cdEl.classList.add('hidden');
    return;
  }

  iconEl.style.visibility = 'visible';
  const url = app.assets.getSkillIconUrl(meta.id);
  if (iconEl.src !== url) iconEl.src = url;
  labelEl.textContent = meta.short;

  if (isUlt) {
    const ready = ultVal >= 100;
    slotEl.classList.toggle('ult-ready', ready);
    if (!ready) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = `${Math.floor(ultVal)}%`;
    } else {
      cdEl.classList.add('hidden');
    }
  } else {
    costEl.textContent = `${meta.sp}`;
    costEl.style.color = sp >= meta.sp ? '#44d4ff' : '#fb7185';
    updateSlotCooldown(`cd-${key}`, cd);
  }
}

// ======================== MODALS (BUILD, PAUSE, RESULT) ========================
function wireHudAndModalEvents() {
  $('hud-btn-build').addEventListener('click', () => openBuildModal());
  $('hud-btn-vec').addEventListener('click', () => toggleVectorDebug());
  $('hud-btn-audio').addEventListener('click', () => {
    app.sound.unlock();
    app.sound.setMuted(!app.sound.muted);
    $('hud-btn-audio').textContent = app.sound.muted ? 'SFX: OFF' : 'SFX: ON';
  });
  $('hud-btn-save').addEventListener('click', () => saveToSqlite('hud-toast'));
  $('hud-btn-menu').addEventListener('click', () => openPauseModal());

  // Clickable combat action bar slots
  $('slot-dash').addEventListener('click', () => app.engine && app.engine.trigger_dash());
  $('slot-q').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(0));
  $('slot-e').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(1));
  $('slot-r').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(2));

  // Build Modal Tabs & Close
  $('btn-close-build').addEventListener('click', () => closeBuildModal());
  document.querySelectorAll('.tab-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      app.activeBuildTab = btn.dataset.tab;
      document.querySelectorAll('.tab-btn').forEach((b) => b.classList.toggle('active', b === btn));
      $('tab-stats').classList.toggle('hidden', app.activeBuildTab !== 'stats');
      $('tab-skills').classList.toggle('hidden', app.activeBuildTab !== 'skills');
      $('tab-support').classList.toggle('hidden', app.activeBuildTab !== 'support');
      refreshBuildModal();
    });
  });

  // Pause Modal buttons
  $('btn-resume').addEventListener('click', () => closePauseModal());
  $('btn-pause-build').addEventListener('click', () => {
    $('pause-modal').classList.add('hidden');
    app.pauseModalOpen = false;
    openBuildModal();
  });
  $('btn-pause-save').addEventListener('click', () => saveToSqlite('pause-msg'));
  $('btn-pause-hub').addEventListener('click', () => {
    closeAllModals();
    stopLoop();
    refreshHubUI();
    showView('hub');
  });

  // Victory / Game Over Modal buttons
  $('btn-res-retry').addEventListener('click', () => {
    $('result-modal').classList.add('hidden');
    startStage(1, false);
  });
  $('btn-res-save-hub').addEventListener('click', async () => {
    await saveToSqlite('res-msg');
    closeAllModals();
    stopLoop();
    refreshHubUI();
    showView('hub');
  });
}

function openBuildModal() {
  if (!app.engine) return;
  app.buildModalOpen = true;
  app.inputMask = 0;
  app.attackHeld = false;
  if (app.view === 'game') app.engine.set_paused(true);
  $('build-modal').classList.remove('hidden');
  refreshBuildModal();
}

function closeBuildModal() {
  app.buildModalOpen = false;
  $('build-modal').classList.add('hidden');
  if (app.engine && app.view === 'game' && !app.pauseModalOpen) {
    app.engine.set_paused(false);
  }
  if (app.view === 'hub') refreshHubUI();
}

function openPauseModal() {
  if (!app.engine) return;
  app.pauseModalOpen = true;
  app.inputMask = 0;
  app.attackHeld = false;
  app.engine.set_paused(true);
  $('pause-msg').textContent = '';
  $('pause-modal').classList.remove('hidden');
}

function closePauseModal() {
  app.pauseModalOpen = false;
  $('pause-modal').classList.add('hidden');
  if (app.engine && app.view === 'game' && !app.buildModalOpen) {
    app.engine.set_paused(false);
  }
}

function closeAllModals() {
  app.buildModalOpen = false;
  app.pauseModalOpen = false;
  $('build-modal').classList.add('hidden');
  $('pause-modal').classList.add('hidden');
  $('result-modal').classList.add('hidden');
  if (app.engine) app.engine.set_paused(false);
}

function refreshBuildModal() {
  if (!app.engine) return;
  const state = JSON.parse(app.engine.get_render_state_json());
  app.lastState = state;
  $('modal-stat-pts').textContent = state.stat_points;
  $('modal-skill-pts').textContent = state.skill_points;

  if (app.activeBuildTab === 'stats') {
    renderStatsTab(state);
  } else if (app.activeBuildTab === 'skills') {
    renderSkillTreeTab(state);
  }
}

function renderStatsTab(state) {
  const container = $('tab-stats');
  container.innerHTML = '';

  for (const meta of STATS_META) {
    const val = state.stats[meta.key] || 0;
    const row = document.createElement('div');
    row.className = 'stat-row';
    row.innerHTML = `
      <div>
        <div class="stat-title" style="color:${meta.color};">
          ${meta.name} <span class="stat-jp">(${meta.jp})</span>
        </div>
        <div class="stat-effect">${meta.formatEffect(val)}</div>
        <div class="stat-desc">${meta.desc}</div>
      </div>
      <div class="stat-ctrl">
        <span class="stat-val" style="color:${meta.color};">${val}</span>
        <button class="btn btn-primary" ${state.stat_points <= 0 ? 'disabled' : ''}>+1</button>
      </div>
    `;
    row.querySelector('button').addEventListener('click', () => {
      if (app.engine.allocate_stat(meta.idx)) {
        app.sound.play('ui_upgrade');
        refreshBuildModal();
      }
    });
    container.appendChild(row);
  }
}

function renderSkillTreeTab(state) {
  const treeEl = $('skill-tree-nodes');
  const unlocked = new Set(state.skills.unlocked || [1]);

  const makeNode = (id) => {
    const m = getSkillById(id);
    const isUnlocked = unlocked.has(id);
    const prereqOk = m.prereq === null || unlocked.has(m.prereq);
    let eqTag = '';
    if (state.skills.equip_q === id) eqTag = '<span class="equip-tag">Q</span>';
    else if (state.skills.equip_e === id) eqTag = '<span class="equip-tag">E</span>';
    else if (state.skills.equip_r === id) eqTag = '<span class="equip-tag" style="background:#d97706;">R</span>';

    const classes = [
      'skill-node',
      isUnlocked ? 'unlocked' : prereqOk ? '' : 'locked',
      id === 8 ? 'ult-fire' : '',
      app.selectedSkillId === id ? 'selected' : '',
    ].join(' ');

    return `
      <div class="${classes}" data-skill-id="${id}">
        <img src="${app.assets.getSkillIconUrl(id)}" alt="${m.name}" />
        <div class="skill-node-info">
          <div class="skill-node-form">${m.form}</div>
          <div class="skill-node-name">${m.short}</div>
        </div>
        ${eqTag}
      </div>
    `;
  };

  const conn = (id) => `<div class="tree-connector ${unlocked.has(id) ? 'unlocked' : ''}"></div>`;

  treeEl.innerHTML = `
    <div style="font-size:10px;color:var(--border-gold);letter-spacing:0.12em;">WATER BREATHING ROOT</div>
    ${makeNode(1)}
    <div class="branch-columns">
      <div class="branch-col">
        <div class="branch-head flow">Branch 1: Flow &amp; Mobility</div>
        ${conn(1)}
        ${makeNode(2)}
        ${conn(2)}
        ${makeNode(3)}
        ${conn(3)}
        ${makeNode(7)}
      </div>
      <div class="branch-col">
        <div class="branch-head burst">Branch 2: Tide &amp; Burst</div>
        ${conn(1)}
        ${makeNode(4)}
        ${conn(4)}
        ${makeNode(5)}
        ${conn(5)}
        ${makeNode(6)}
        ${conn(6)}
        ${makeNode(8)}
      </div>
    </div>
  `;

  treeEl.querySelectorAll('.skill-node').forEach((node) => {
    node.addEventListener('click', () => {
      app.selectedSkillId = Number(node.dataset.skillId);
      renderSkillTreeTab(state);
    });
  });

  // Detail Panel on Right
  const sel = getSkillById(app.selectedSkillId) || SKILLS_META[0];
  const isUnlocked = unlocked.has(sel.id);
  const prereqMeta = sel.prereq ? getSkillById(sel.prereq) : null;
  const prereqMet = !prereqMeta || unlocked.has(prereqMeta.id);

  const detail = $('skill-detail-box');
  detail.innerHTML = `
    <div class="skill-detail-head">
      <img src="${app.assets.getSkillIconUrl(sel.id)}" alt="${sel.name}" />
      <div>
        <div style="font-size:10px;color:${sel.color};text-transform:uppercase;">${sel.form}</div>
        <div style="font-size:14px;font-weight:700;">${sel.name}</div>
      </div>
    </div>
    <p style="font-size:11.5px;color:#cbd5e1;line-height:1.5;">${sel.desc}</p>
    <div style="font-size:11px;color:var(--text-muted);display:flex;flex-direction:column;gap:4px;">
      <div>Tipe: <strong style="color:#f8fafc;">${sel.type === 'ultimate' ? 'Ultimate (Slot R — 100% ULT)' : 'Active Skill (Slot Q / E)'}</strong></div>
      ${sel.type === 'active' ? `<div>Biaya SP: <strong style="color:#44d4ff;">${sel.sp} SP</strong> • Cooldown: <strong style="color:#f8fafc;">${sel.cd}s</strong></div>` : ''}
      ${prereqMeta ? `<div>Prasyarat: <strong style="color:${prereqMet ? '#6ee7b7' : '#fb7185'};">${prereqMeta.form}: ${prereqMeta.short}</strong></div>` : ''}
    </div>
    <div id="skill-detail-actions" style="display:flex;flex-wrap:wrap;gap:8px;margin-top:auto;"></div>
  `;

  const act = $('skill-detail-actions');
  if (!isUnlocked) {
    const btnUnlock = document.createElement('button');
    btnUnlock.className = 'btn btn-primary';
    btnUnlock.disabled = !prereqMet || state.skill_points <= 0;
    btnUnlock.textContent = !prereqMet
      ? 'Buka Prasyarat Dulu'
      : state.skill_points <= 0
        ? 'Butuh 1 Skill Point'
        : 'Unlock Skill (1 Skill Pt)';
    btnUnlock.addEventListener('click', () => {
      if (app.engine.unlock_skill(sel.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
      }
    });
    act.appendChild(btnUnlock);
  } else if (sel.type === 'ultimate') {
    const btnR = document.createElement('button');
    btnR.className = 'btn btn-gold';
    btnR.disabled = state.skills.equip_r === sel.id;
    btnR.textContent = state.skills.equip_r === sel.id ? 'Terpasang di Slot R' : 'Pasang ke Ultimate [R]';
    btnR.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 2)) {
        app.sound.play('ui_upgrade');
        refreshBuildModal();
      }
    });
    act.appendChild(btnR);
  } else {
    const btnQ = document.createElement('button');
    btnQ.className = 'btn btn-cyan';
    btnQ.disabled = state.skills.equip_q === sel.id;
    btnQ.textContent = state.skills.equip_q === sel.id ? 'Terpasang di [Q]' : 'Pasang ke Slot [Q]';
    btnQ.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 0)) {
        app.sound.play('ui_upgrade');
        refreshBuildModal();
      }
    });

    const btnE = document.createElement('button');
    btnE.className = 'btn btn-cyan';
    btnE.disabled = state.skills.equip_e === sel.id;
    btnE.textContent = state.skills.equip_e === sel.id ? 'Terpasang di [E]' : 'Pasang ke Slot [E]';
    btnE.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 1)) {
        app.sound.play('ui_upgrade');
        refreshBuildModal();
      }
    });

    act.appendChild(btnQ);
    act.appendChild(btnE);
  }
}

function renderSupportTab() {
  const grid = $('support-grid');
  grid.innerHTML = '';
  for (const sup of SUPPORT_CORPS_PLACEHOLDERS) {
    const card = document.createElement('div');
    card.className = 'support-card';
    card.style.borderTop = `2px solid ${sup.accent}`;
    card.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:center;">
        <strong style="color:${sup.accent};font-size:13px;">${sup.name}</strong>
        <span class="badge badge-soon">${sup.badge}</span>
      </div>
      <div style="font-size:11px;color:#f8fafc;">${sup.title}</div>
      <p style="font-size:10.5px;color:var(--text-muted);line-height:1.45;flex:1;">${sup.desc}</p>
      <div class="support-meta">
        <span>Trigger: <strong>${sup.energyCost}</strong></span>
        <span>Cooldown: <strong>${sup.cooldown}</strong></span>
        <span>Support EXP: <strong>${sup.supportExp}</strong></span>
      </div>
    `;
    grid.appendChild(card);
  }
}

async function showResultModal(state) {
  const victory = state.stage_status === 1;
  $('result-title').textContent = victory
    ? 'FAJAR MENYINGSING — VICTORY!'
    : 'GUGUR DALAM MALAM — GAME OVER';
  $('result-title').style.color = victory ? '#fde047' : '#fb7185';
  $('result-desc').textContent = victory
    ? 'Sinar matahari fajar menyapu Moonlit Forest dan membakar habis seluruh iblis yang tersisa! Stage 2 terbuka dalam progres akunmu.'
    : 'HP Tanjiro mencapai 0 sebelum fajar tiba. Simpan level & statistik yang sudah didapat atau coba kembali!';
  $('res-kills').textContent = state.run_kills;
  $('res-lvl').textContent = state.player_level;
  $('res-spotted').textContent = state.telemetry.spotted_count;
  $('res-dist').textContent = `${Math.round(state.telemetry.distance_walked)} px`;
  $('res-msg').textContent = '';
  $('result-modal').classList.remove('hidden');

  // Auto-save automatically upon Victory so progression & Highest Stage persist immediately!
  if (victory) {
    await saveToSqlite('res-msg');
  }
}

bootstrap();
