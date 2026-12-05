// Main Application Controller for Demon Slayer Counterfeit
// Handcrafted Pixel-Art UI Controller with full Keyboard/Mouse Parity & Tactile SFX Hooks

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

// Deterministic keyboard traversal map for the 2-Branch Breathing Skill Tree
const SKILL_NAV = {
  1: { down: 2, left: 2, right: 4 },
  2: { up: 1, down: 3, right: 4 },
  3: { up: 2, down: 7, right: 5 },
  7: { up: 3, right: 6 },
  4: { up: 1, down: 5, left: 2 },
  5: { up: 4, down: 6, left: 3 },
  6: { up: 5, down: 8, left: 7 },
  8: { up: 6, left: 7 },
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
  selectedStageId: 1,
  focusedStatIdx: 0,
  selectedSkillId: 1,

  // Input state
  inputMask: 0,
  attackHeld: false,
  mouseScreen: { x: VIEW_W * 0.6, y: VIEW_H * 0.5 },
  lastFrameTime: 0,
  rafId: null,
  titleRafId: null,
  toastTimer: null,
  reducedMotion: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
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
  startTitleBackdrop();
}

function showView(name) {
  app.view = name;
  $('login-screen').classList.toggle('hidden', name !== 'login');
  $('hub-screen').classList.toggle('hidden', name !== 'hub');
  $('game-screen').classList.toggle('hidden', name !== 'game');

  if (name === 'login') {
    startTitleBackdrop();
  } else {
    stopTitleBackdrop();
  }
}

function showToast(elId, msg, isError = false) {
  const el = $(elId);
  if (!el) return;
  el.style.color = isError ? '#eb5e67' : '#52b88d';
  el.textContent = msg;
  clearTimeout(app.toastTimer);
  app.toastTimer = setTimeout(() => {
    if (el.textContent === msg) el.textContent = '';
  }, 2800);
}

function pulseEquipFlash(el) {
  if (!el || app.reducedMotion) return;
  el.classList.remove('equip-flash');
  void el.offsetWidth;
  el.classList.add('equip-flash');
}

// ======================== PROCEDURAL PIXEL-ART TITLE BACKDROP (240x135) ========================
function startTitleBackdrop() {
  stopTitleBackdrop();
  const canvas = $('title-bg-canvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  const W = 240;
  const H = 135;

  const stars = [];
  for (let i = 0; i < 36; i++) {
    const h = ((i * 73856093) ^ 0x5f3759df) >>> 0;
    stars.push({ x: h % W, y: 4 + ((h >> 8) % 58), phase: i * 0.7 });
  }

  let frameCount = 0;
  const drawFrame = (tSec) => {
    // Stepped dithered night sky bands (warm midnight slate — zero purple/indigo gradients)
    const bands = ['#111012', '#171518', '#1d1a1c', '#24201f', '#2b2522'];
    const bandH = Math.ceil(92 / bands.length);
    for (let i = 0; i < bands.length; i++) {
      ctx.fillStyle = bands[i];
      ctx.fillRect(0, i * bandH, W, bandH);
      // 1px checker dither seam
      if (i > 0) {
        ctx.fillStyle = bands[i - 1];
        for (let x = 0; x < W; x += 2) {
          ctx.fillRect(x, i * bandH, 1, 1);
        }
      }
    }

    // Crisp 1px stars
    for (const s of stars) {
      const blink = Math.floor(tSec * 2 + s.phase) % 5 !== 0;
      ctx.fillStyle = blink ? '#d9cfb8' : '#7a7060';
      ctx.fillRect(s.x, s.y, 1, 1);
    }

    // Harvest Pixel Moon (stepped octogonal disc, bone vellum tint)
    const mx = 186;
    const my = 26;
    ctx.fillStyle = '#38312b';
    ctx.fillRect(mx - 14, my - 10, 28, 20);
    ctx.fillRect(mx - 10, my - 14, 20, 28);
    ctx.fillStyle = '#eee4cf';
    ctx.fillRect(mx - 10, my - 8, 20, 16);
    ctx.fillRect(mx - 8, my - 10, 16, 20);
    ctx.fillStyle = '#d4c6ab';
    ctx.fillRect(mx - 5, my - 4, 4, 3);
    ctx.fillRect(mx + 2, my + 2, 5, 3);

    // Distant Mountain Ridge
    ctx.fillStyle = '#181515';
    for (let x = 0; x < W; x += 4) {
      const mh = Math.floor(20 + Math.sin(x * 0.045) * 10 + Math.cos(x * 0.09) * 6);
      ctx.fillRect(x, 96 - mh, 4, mh + 40);
    }

    // Pine Silhouette Canopy
    ctx.fillStyle = '#12100f';
    for (let x = 0; x < W; x += 12) {
      const th = 22 + ((x * 13) % 16);
      const base = 104;
      ctx.fillRect(x + 4, base - th, 4, th);
      ctx.fillRect(x + 2, base - th + 6, 8, th - 6);
      ctx.fillRect(x, base - th + 12, 12, th - 12);
    }

    // Taisho Shrine Torii Gate Silhouette (Left Horizon)
    const gx = 32;
    const gy = 54;
    ctx.fillStyle = '#5e2124';
    ctx.fillRect(gx - 6, gy, 54, 4);     // Kasagi top lintel
    ctx.fillRect(gx - 8, gy - 2, 58, 2); // Upturned eaves
    ctx.fillRect(gx, gy + 9, 42, 3);     // Nuki lower tie beam
    ctx.fillStyle = '#1c1514';
    ctx.fillRect(gx + 5, gy + 4, 5, 52);  // Left pillar
    ctx.fillRect(gx + 32, gy + 4, 5, 52); // Right pillar
    ctx.fillStyle = '#c79a4b';
    ctx.fillRect(gx + 19, gy + 4, 4, 5);  // Center brass plaque

    // Flickering Stone Lanterns beside Torii (stepped 2-frame flicker)
    const flick = Math.floor(tSec * 5) % 2;
    for (const lx of [gx - 4, gx + 42]) {
      ctx.fillStyle = '#2d2724';
      ctx.fillRect(lx, 90, 6, 16);
      ctx.fillRect(lx - 1, 88, 8, 2);
      ctx.fillStyle = flick ? '#e8c374' : '#de7535';
      ctx.fillRect(lx + 1, 91, 4, 4);
    }

    // Ground & Stepped Drifting Mist Strips
    ctx.fillStyle = '#0e0c0b';
    ctx.fillRect(0, 102, W, 33);
    const mistShift = Math.floor(tSec * 6) % 48;
    ctx.fillStyle = '#262220';
    for (let i = -1; i < 6; i++) {
      ctx.fillRect(i * 48 + mistShift, 98, 26, 2);
      ctx.fillRect(i * 48 - mistShift + 24, 106, 32, 2);
    }
  };

  drawFrame(0);
  if (app.reducedMotion) return;

  const loop = (now) => {
    frameCount++;
    if (frameCount % 6 === 0) {
      drawFrame(now / 1000);
    }
    app.titleRafId = requestAnimationFrame(loop);
  };
  app.titleRafId = requestAnimationFrame(loop);
}

function stopTitleBackdrop() {
  if (app.titleRafId !== null) {
    cancelAnimationFrame(app.titleRafId);
    app.titleRafId = null;
  }
}

// ======================== AUTHENTICATION & SQLITE SAVE ========================
function wireLoginEvents() {
  $('btn-fill-dsc').addEventListener('click', () => {
    app.sound.unlock();
    app.sound.play('ui_focus');
    $('uname').value = 'DSC';
    $('upass').value = '0216';
    $('btn-login').focus();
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
        app.sound.play('ui_back');
        errEl.textContent = data.error || 'Seal verification failed. Check username and password.';
        return;
      }

      let wasmMod;
      try {
        wasmMod = await import('../pkg/game_wasm.js');
      } catch (impErr) {
        errEl.textContent =
          'WASM binary missing in public/pkg. Run: cd game_wasm && wasm-pack build --target web --out-dir ../public/pkg';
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
      app.sound.play('ui_confirm');

      refreshHubUI();
      showView('hub');
    } catch (err) {
      errEl.textContent = `Server unreachable: ${err.message}. Start backend via cd server && cargo run.`;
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
      $('login-error').textContent = 'Session expired. Re-enter Slayer Mark and Seal Phrase.';
      return false;
    }

    if (!resp.ok) {
      const err = await resp.json().catch(() => ({}));
      showToast(toastElId, err.error || 'Failed to write Corps ledger to SQLite.', true);
      return false;
    }

    app.sound.play('ui_confirm');
    showToast(toastElId, 'Ledger saved to server/game.db.');
    return true;
  } catch (err) {
    showToast(toastElId, `Network fault: ${err.message}`, true);
    return false;
  }
}

// ======================== CORPS DISPATCH HUB (MASTER-DETAIL) ========================
function wireHubEvents() {
  $('hub-btn-build').addEventListener('click', () => {
    app.sound.unlock();
    app.sound.play('ui_confirm');
    openBuildModal();
  });

  $('hub-btn-save').addEventListener('click', () => {
    app.sound.unlock();
    saveToSqlite('hub-save-msg');
  });

  $('hub-btn-logout').addEventListener('click', async () => {
    app.sound.unlock();
    app.sound.play('ui_back');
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
  $('hub-level').textContent = `${save.player_level}`;
  $('hub-kills').textContent = `${save.demons_slain}`;
  $('hub-spotted').textContent = `${save.spotted_count}`;
  $('hub-dist').textContent = `${Math.round(save.distance_walked)}px`;
  $('hub-stage').textContent = `Stage ${save.highest_stage}`;

  renderLevelRoster(save);
  renderLevelDossier(save);
}

function renderLevelRoster(save) {
  const roster = $('level-roster');
  roster.innerHTML = '';

  for (const lvl of LEVELS) {
    const selected = lvl.id === app.selectedStageId;
    const row = document.createElement('button');
    row.type = 'button';
    row.role = 'option';
    row.setAttribute('aria-selected', selected ? 'true' : 'false');
    row.className = `roster-row ${selected ? 'selected' : ''} ${lvl.playable ? '' : 'locked'}`;
    row.innerHTML = `
      <svg class="px-ico-sm roster-cursor" width="12" height="12"><use href="#ico-cursor" /></svg>
      <svg class="px-ico ${lvl.playable ? 'accent-jade' : ''}" width="16" height="16">
        <use href="${lvl.playable ? '#ico-seal' : '#ico-lock'}" />
      </svg>
      <div class="roster-name">
        <span class="roster-stage-num">STAGE ${lvl.id}</span>
        <strong>${lvl.name}</strong>
      </div>
      <span class="roster-mode">${lvl.mode}</span>
    `;

    row.addEventListener('click', () => {
      app.sound.unlock();
      if (app.selectedStageId !== lvl.id) {
        app.selectedStageId = lvl.id;
        app.sound.play('ui_focus');
        renderLevelRoster(save);
        renderLevelDossier(save);
      }
    });

    row.addEventListener('dblclick', () => {
      if (lvl.playable) {
        app.sound.play('ui_confirm');
        startStage(lvl.id, true);
      }
    });

    roster.appendChild(row);
  }
}

function renderLevelDossier(save) {
  const lvl = LEVELS.find((l) => l.id === app.selectedStageId) || LEVELS[0];
  const dossier = $('level-dossier');

  const hazardsHtml =
    lvl.hazards.length > 0
      ? `<div class="hazard-table">${lvl.hazards
          .map(
            (h) => `
          <div class="hazard-row">
            <span class="hz-code">${h.code}</span>
            <strong class="hz-name">${h.label}</strong>
            <span class="hz-note">${h.note}</span>
          </div>`
          )
          .join('')}</div>`
      : '';

  dossier.innerHTML = `
    <div class="dossier-title-block">
      <h2>STAGE ${lvl.id}: ${lvl.name.toUpperCase()}</h2>
      <div class="dossier-sub">${lvl.subtitle}</div>
    </div>

    <div class="dossier-meta-grid">
      <div class="dm-cell"><span>REGION</span><strong>${lvl.region}</strong></div>
      <div class="dm-cell"><span>OBJECTIVE</span><strong>${lvl.mode}</strong></div>
      <div class="dm-cell"><span>DISPATCH STATUS</span><strong class="${lvl.playable ? 'accent-jade' : ''}">${lvl.requirement}</strong></div>
    </div>

    <p class="dossier-desc">${lvl.description}</p>
    ${hazardsHtml}
    <div class="dossier-actions" id="dossier-actions"></div>
  `;

  const act = $('dossier-actions');
  if (lvl.playable) {
    const btnDeploy = document.createElement('button');
    btnDeploy.type = 'button';
    btnDeploy.className = 'px-btn px-btn-jade';
    btnDeploy.innerHTML = `
      <svg class="px-ico-sm" width="12" height="12"><use href="#ico-cursor" /></svg>
      <span>${save.distance_walked > 5 ? 'Deploy from Saved Coordinates' : 'Deploy to Moonlit Forest'}</span>
    `;
    btnDeploy.addEventListener('click', () => {
      app.sound.play('ui_confirm');
      startStage(lvl.id, true);
    });

    const btnShrine = document.createElement('button');
    btnShrine.type = 'button';
    btnShrine.className = 'px-btn';
    btnShrine.textContent = 'Deploy at Shrine Center';
    btnShrine.addEventListener('click', () => {
      app.sound.play('ui_confirm');
      startStage(lvl.id, false);
    });

    act.appendChild(btnDeploy);
    act.appendChild(btnShrine);
  } else {
    const btnLocked = document.createElement('button');
    btnLocked.type = 'button';
    btnLocked.className = 'px-btn';
    btnLocked.disabled = true;
    btnLocked.innerHTML = `
      <svg class="px-ico" width="16" height="16"><use href="#ico-lock" /></svg>
      <span>Dispatch Sealed (${lvl.requirement})</span>
    `;
    act.appendChild(btnLocked);
  }
}

function startStage(stageId, keepSavedPos) {
  app.sound.unlock();
  closeAllModals(true);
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

// ======================== INPUT HANDLING (GAMEPLAY + FULL KEYBOARD MENU NAV) ========================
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
    if (app.engine) app.engine.set_attack_state(true, true);
  });
  window.addEventListener('mouseup', (e) => {
    if (e.button === 0) app.attackHeld = false;
  });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  window.addEventListener('keydown', (e) => {
    if (app.view === 'login') return;
    app.sound.unlock();

    // Global Build Modal toggle (C / Tab)
    if (e.code === 'KeyC' || e.code === 'Tab') {
      e.preventDefault();
      if (app.pauseModalOpen || app.resultShown) return;
      if (app.buildModalOpen) closeBuildModal();
      else openBuildModal();
      return;
    }

    // Global Escape handler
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

    // Build Modal keyboard traversal (1/2/3 tabs + directional nav + Enter confirm)
    if (app.buildModalOpen) {
      handleBuildModalKeys(e);
      return;
    }

    // Hub Dispatch Roster keyboard traversal (Up/Down/W/S + Enter deploy)
    if (app.view === 'hub') {
      handleHubKeys(e);
      return;
    }

    // Gameplay Vector Debug toggle (V)
    if (e.code === 'KeyV' && app.view === 'game') {
      e.preventDefault();
      toggleVectorDebug();
      return;
    }

    if (app.view !== 'game' || app.pauseModalOpen || app.resultShown) return;

    if (KEY_BITS[e.code]) {
      e.preventDefault();
      app.inputMask |= KEY_BITS[e.code];
    } else if (e.code === 'KeyJ') {
      e.preventDefault();
      app.attackHeld = true;
      if (!e.repeat && app.engine) app.engine.set_attack_state(true, true);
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

function handleHubKeys(e) {
  if (!app.engine) return;
  const save = JSON.parse(app.engine.get_save_payload_json());
  if (e.code === 'ArrowDown' || e.code === 'KeyS') {
    e.preventDefault();
    app.selectedStageId = app.selectedStageId >= LEVELS.length ? 1 : app.selectedStageId + 1;
    app.sound.play('ui_focus');
    renderLevelRoster(save);
    renderLevelDossier(save);
  } else if (e.code === 'ArrowUp' || e.code === 'KeyW') {
    e.preventDefault();
    app.selectedStageId = app.selectedStageId <= 1 ? LEVELS.length : app.selectedStageId - 1;
    app.sound.play('ui_focus');
    renderLevelRoster(save);
    renderLevelDossier(save);
  } else if (e.code === 'Enter') {
    const lvl = LEVELS.find((l) => l.id === app.selectedStageId);
    if (lvl && lvl.playable) {
      e.preventDefault();
      app.sound.play('ui_confirm');
      startStage(lvl.id, true);
    }
  }
}

function handleBuildModalKeys(e) {
  if (e.code === 'Digit1') {
    e.preventDefault();
    switchBuildTab('stats');
    return;
  }
  if (e.code === 'Digit2') {
    e.preventDefault();
    switchBuildTab('skills');
    return;
  }
  if (e.code === 'Digit3') {
    e.preventDefault();
    switchBuildTab('support');
    return;
  }

  if (app.activeBuildTab === 'stats') {
    if (e.code === 'ArrowDown' || e.code === 'KeyS') {
      e.preventDefault();
      app.focusedStatIdx = (app.focusedStatIdx + 1) % STATS_META.length;
      app.sound.play('ui_focus');
      refreshBuildModal();
    } else if (e.code === 'ArrowUp' || e.code === 'KeyW') {
      e.preventDefault();
      app.focusedStatIdx = (app.focusedStatIdx + STATS_META.length - 1) % STATS_META.length;
      app.sound.play('ui_focus');
      refreshBuildModal();
    } else if (e.code === 'Enter' || e.code === 'Space') {
      e.preventDefault();
      if (app.engine.allocate_stat(app.focusedStatIdx)) {
        app.sound.play('ui_upgrade');
        refreshBuildModal();
      }
    }
  } else if (app.activeBuildTab === 'skills') {
    const nav = SKILL_NAV[app.selectedSkillId] || {};
    let nextId = null;
    if (e.code === 'ArrowUp' || e.code === 'KeyW') nextId = nav.up;
    else if (e.code === 'ArrowDown' || e.code === 'KeyS') nextId = nav.down;
    else if (e.code === 'ArrowLeft' || e.code === 'KeyA') nextId = nav.left;
    else if (e.code === 'ArrowRight' || e.code === 'KeyD') nextId = nav.right;

    if (nextId) {
      e.preventDefault();
      app.selectedSkillId = nextId;
      app.sound.play('ui_focus');
      refreshBuildModal();
    } else if (e.code === 'Enter') {
      e.preventDefault();
      const state = JSON.parse(app.engine.get_render_state_json());
      const unlocked = new Set(state.skills.unlocked || [1]);
      if (!unlocked.has(app.selectedSkillId)) {
        if (app.engine.unlock_skill(app.selectedSkillId)) {
          app.sound.play('level_up');
          refreshBuildModal();
          pulseEquipFlash($('skill-detail-box'));
        }
      } else {
        const meta = getSkillById(app.selectedSkillId);
        const slot = meta.type === 'ultimate' ? 2 : state.skills.equip_q === meta.id ? 1 : 0;
        if (app.engine.equip_skill(meta.id, slot)) {
          app.sound.play('ui_equip');
          refreshBuildModal();
          pulseEquipFlash($('skill-detail-box'));
        }
      }
    }
  }
}

// ======================== IN-GAME HUD & TELEMETRY ========================
function toggleVectorDebug() {
  app.sound.play('ui_focus');
  app.renderer.showVectors = !app.renderer.showVectors;
  $('math-hud').classList.toggle('hidden', !app.renderer.showVectors);
  $('hud-btn-vec').classList.toggle('active', app.renderer.showVectors);
}

function updateGameHud(s) {
  const hpPct = Math.max(0, Math.min(100, (s.hp / s.max_hp) * 100));
  const spPct = Math.max(0, Math.min(100, (s.sp / s.max_sp) * 100));
  const ultPct = Math.max(0, Math.min(100, s.ult));
  const expPct = Math.max(0, Math.min(100, (s.player_exp / Math.max(1, s.exp_to_next)) * 100));

  $('hud-hp-txt').textContent = `${Math.ceil(s.hp)} / ${Math.round(s.max_hp)}`;
  $('hud-hp-fill').style.width = `${Math.round(hpPct)}%`;
  $('hud-sp-txt').textContent = `${Math.floor(s.sp)} / ${Math.round(s.max_sp)}`;
  $('hud-sp-fill').style.width = `${Math.round(spPct)}%`;
  $('hud-ult-txt').textContent = `${Math.floor(ultPct)}%`;
  $('hud-ult-fill').style.width = `${Math.round(ultPct)}%`;
  $('hud-ult-fill').classList.toggle('ready', ultPct >= 100);
  $('hud-exp-fill').style.width = `${Math.round(expPct)}%`;
  $('hud-lvl').textContent = `${s.player_level}`;

  const unspent = s.stat_points + s.skill_points;
  const ptsEl = $('hud-pts-alert');
  ptsEl.classList.toggle('hidden', unspent === 0);
  if (unspent > 0) {
    ptsEl.textContent = `[C] +${s.stat_points}S +${s.skill_points}K`;
  }

  // Dawn Countdown & Stepped Pixel Horizon Marker (56x12 grid)
  const totalSec = Math.ceil(s.time_remaining);
  const mm = String(Math.floor(totalSec / 60)).padStart(2, '0');
  const ss = String(totalSec % 60).padStart(2, '0');
  $('hud-timer').textContent = `${mm}:${ss}`;
  $('hud-wave').textContent = `${s.wave}/4`;
  $('hud-kills').textContent = `${s.run_kills}`;

  const p = s.dawn_progress;
  const orb = $('dawn-orb');
  const u = 1 - p;
  const ox = Math.round(u * u * 3 + 2 * u * p * 26 + p * p * 49);
  const oy = Math.round(u * u * 7 + 2 * u * p * -1 + p * p * 7);
  orb.setAttribute('x', `${ox}`);
  orb.setAttribute('y', `${Math.max(1, Math.min(8, oy))}`);
  orb.setAttribute('fill', p > 0.72 ? '#e8c374' : p > 0.45 ? '#c49cb8' : '#9bc5d9');

  const phaseEl = $('hud-phase-label');
  if (p < 0.35) {
    phaseEl.textContent = 'MIDNIGHT';
    phaseEl.style.color = '#9bc5d9';
  } else if (p < 0.7) {
    phaseEl.textContent = 'DEEP NIGHT';
    phaseEl.style.color = '#c49cb8';
  } else if (p < 0.92) {
    phaseEl.textContent = 'PRE-DAWN';
    phaseEl.style.color = '#e09348';
  } else {
    phaseEl.textContent = 'SUNRISE';
    phaseEl.style.color = '#e8c374';
  }

  $('hud-spotted-badge').classList.toggle('hidden', !s.is_spotted);
  $('level-up-toast').classList.toggle('hidden', s.level_up_banner <= 0);

  // Bottom Combat Bar
  $('slot-lmb').classList.toggle('rhythm-glow', s.rhythm_ready);
  $('pip-1').classList.toggle('on', s.combo_step >= 1);
  $('pip-2').classList.toggle('on', s.combo_step >= 2);
  $('pip-3').classList.toggle('on', s.combo_step >= 3);

  updateSlotCooldown('cd-dash', s.cd_dash);
  updateSkillSlotUI('q', s.skills.equip_q, s.cd_q, s.sp, false, s.ult);
  updateSkillSlotUI('e', s.skills.equip_e, s.cd_e, s.sp, false, s.ult);
  updateSkillSlotUI('r', s.skills.equip_r, 0, s.sp, true, s.ult);

  // Live Linear Algebra Telemetry Slate [V]
  if (app.renderer.showVectors && s.telemetry) {
    const t = s.telemetry;
    $('mh-pos').textContent = `(${s.player_x.toFixed(1)}, ${s.player_y.toFixed(1)})`;
    $('mh-vel').textContent = `(${t.player_vel[0].toFixed(0)}, ${t.player_vel[1].toFixed(0)}) | ${t.player_speed.toFixed(1)}`;
    $('mh-aim').textContent = `(${t.aim_dir[0].toFixed(2)}, ${t.aim_dir[1].toFixed(2)})`;

    const tileName = TILE_NAMES[t.current_tile] || 'Ground';
    const windStr =
      Math.hypot(t.wind_vec[0], t.wind_vec[1]) > 0.1
        ? ` w(${t.wind_vec[0].toFixed(0)},${t.wind_vec[1].toFixed(0)})`
        : '';
    $('mh-tile').textContent = tileName + windStr;

    if (t.nearest_demon_dist >= 0) {
      $('mh-dist').textContent = `${t.nearest_demon_dist.toFixed(1)}px`;
      const dotEl = $('mh-dot');
      dotEl.textContent = `${t.nearest_demon_dot.toFixed(2)} ${t.nearest_demon_in_los ? '>=' : '<'} ${t.nearest_demon_cos_threshold.toFixed(2)} ${t.nearest_demon_in_los ? 'LOS' : ''}`;
      dotEl.className = `mh-val ${t.nearest_demon_in_los ? 'hot' : ''}`;
    } else {
      $('mh-dist').textContent = 'NONE';
      $('mh-dot').textContent = '-';
    }

    if (t.wall_contact_active) {
      $('mh-proj').textContent = `n(${t.last_wall_normal[0].toFixed(0)},${t.last_wall_normal[1].toFixed(0)}) p(${t.last_wall_proj[0].toFixed(1)},${t.last_wall_proj[1].toFixed(1)})`;
      $('mh-slide').textContent = `(${t.last_wall_slide[0].toFixed(1)}, ${t.last_wall_slide[1].toFixed(1)})`;
    } else {
      $('mh-proj').textContent = 'CLEAR';
      $('mh-slide').textContent = '-';
    }

    $('mh-meta').textContent = `${t.spotted_count} LOS  ${t.active_opening_threads} THR  ${Math.round(t.distance_walked)}px`;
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
    labelEl.textContent = isUlt ? 'NONE' : 'EMPTY';
    if (!isUlt && costEl) costEl.textContent = '';
    slotEl.classList.remove('ult-ready');
    cdEl.classList.add('hidden');
    return;
  }

  iconEl.style.visibility = 'visible';
  const url = app.assets.getSkillIconUrl(meta.id);
  if (iconEl.src !== url) iconEl.src = url;
  labelEl.textContent = meta.short.toUpperCase();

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
    costEl.style.color = sp >= meta.sp ? '#43a9c9' : '#eb5e67';
    updateSlotCooldown(`cd-${key}`, cd);
  }
}

// ======================== MODALS (CORPS LEDGER, PAUSE, RESULT) ========================
function wireHudAndModalEvents() {
  $('hud-btn-build').addEventListener('click', () => openBuildModal());
  $('hud-btn-vec').addEventListener('click', () => toggleVectorDebug());
  $('hud-btn-audio').addEventListener('click', () => {
    app.sound.unlock();
    app.sound.setMuted(!app.sound.muted);
    const useEl = $('hud-sfx-ico').querySelector('use');
    useEl.setAttribute('href', app.sound.muted ? '#ico-sfx-off' : '#ico-sfx-on');
    $('hud-sfx-txt').textContent = app.sound.muted ? 'OFF' : 'ON';
    if (!app.sound.muted) app.sound.play('ui_focus');
  });
  $('hud-btn-save').addEventListener('click', () => saveToSqlite('hud-toast'));
  $('hud-btn-menu').addEventListener('click', () => openPauseModal());

  $('slot-dash').addEventListener('click', () => app.engine && app.engine.trigger_dash());
  $('slot-q').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(0));
  $('slot-e').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(1));
  $('slot-r').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(2));

  $('btn-close-build').addEventListener('click', () => closeBuildModal());
  document.querySelectorAll('.folder-tab').forEach((btn) => {
    btn.addEventListener('click', () => switchBuildTab(btn.dataset.tab));
  });

  $('btn-resume').addEventListener('click', () => closePauseModal());
  $('btn-pause-build').addEventListener('click', () => {
    $('pause-modal').classList.add('hidden');
    app.pauseModalOpen = false;
    openBuildModal();
  });
  $('btn-pause-save').addEventListener('click', () => saveToSqlite('pause-msg'));
  $('btn-pause-hub').addEventListener('click', () => {
    app.sound.play('ui_back');
    closeAllModals(true);
    stopLoop();
    refreshHubUI();
    showView('hub');
  });

  $('btn-res-retry').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    $('result-modal').classList.add('hidden');
    startStage(1, false);
  });
  $('btn-res-save-hub').addEventListener('click', async () => {
    await saveToSqlite('res-msg');
    closeAllModals(true);
    stopLoop();
    refreshHubUI();
    showView('hub');
  });
}

function switchBuildTab(tab) {
  if (app.activeBuildTab !== tab) {
    app.sound.play('ui_focus');
  }
  app.activeBuildTab = tab;
  document.querySelectorAll('.folder-tab').forEach((b) => {
    b.classList.toggle('active', b.dataset.tab === tab);
  });
  $('tab-stats').classList.toggle('hidden', tab !== 'stats');
  $('tab-skills').classList.toggle('hidden', tab !== 'skills');
  $('tab-support').classList.toggle('hidden', tab !== 'support');
  refreshBuildModal();
}

function openBuildModal() {
  if (!app.engine) return;
  app.buildModalOpen = true;
  app.inputMask = 0;
  app.attackHeld = false;
  if (app.view === 'game') app.engine.set_paused(true);
  $('build-modal').classList.remove('hidden');
  app.sound.play('ui_focus');
  refreshBuildModal();
}

function closeBuildModal() {
  app.buildModalOpen = false;
  $('build-modal').classList.add('hidden');
  app.sound.play('ui_back');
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
  app.sound.play('ui_focus');
}

function closePauseModal() {
  app.pauseModalOpen = false;
  $('pause-modal').classList.add('hidden');
  app.sound.play('ui_back');
  if (app.engine && app.view === 'game' && !app.buildModalOpen) {
    app.engine.set_paused(false);
  }
}

function closeAllModals(silent = false) {
  app.buildModalOpen = false;
  app.pauseModalOpen = false;
  $('build-modal').classList.add('hidden');
  $('pause-modal').classList.add('hidden');
  $('result-modal').classList.add('hidden');
  if (app.engine) app.engine.set_paused(false);
  if (!silent) app.sound.play('ui_back');
}

function refreshBuildModal() {
  if (!app.engine) return;
  const state = JSON.parse(app.engine.get_render_state_json());
  app.lastState = state;
  $('modal-stat-pts').textContent = `${state.stat_points}`;
  $('modal-skill-pts').textContent = `${state.skill_points}`;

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
    const focused = meta.idx === app.focusedStatIdx;
    const metricsHtml = meta
      .metrics(val)
      .map(([k, v]) => `<span class="sm-pair">${k}<strong>${v}</strong></span>`)
      .join('');

    const row = document.createElement('div');
    row.className = `stat-line ${focused ? 'focused' : ''}`;
    row.innerHTML = `
      <svg class="px-ico-sm stat-cursor" width="12" height="12"><use href="#ico-cursor" /></svg>
      <div>
        <div class="stat-head">
          <span class="stat-name" style="color:${meta.accent};">${meta.name.toUpperCase()}</span>
          <span class="stat-jp">${meta.jp}</span>
        </div>
        <div class="stat-metrics">${metricsHtml}</div>
        <div class="stat-desc">${meta.desc}</div>
      </div>
      <div class="stat-right">
        <span class="stat-rank" style="color:${meta.accent};">${val}</span>
        <button type="button" class="px-btn px-btn-jade" ${state.stat_points <= 0 ? 'disabled' : ''}>+1</button>
      </div>
    `;

    row.addEventListener('mouseenter', () => {
      if (app.focusedStatIdx !== meta.idx) {
        app.focusedStatIdx = meta.idx;
        app.sound.play('ui_focus');
        container.querySelectorAll('.stat-line').forEach((el, i) => el.classList.toggle('focused', i === meta.idx));
      }
    });

    row.querySelector('button').addEventListener('click', (ev) => {
      ev.stopPropagation();
      app.focusedStatIdx = meta.idx;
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
    let stamp = '';
    if (state.skills.equip_q === id) stamp = '<span class="bind-stamp">Q</span>';
    else if (state.skills.equip_e === id) stamp = '<span class="bind-stamp">E</span>';
    else if (state.skills.equip_r === id) stamp = '<span class="bind-stamp ult">R</span>';

    const classes = [
      'skill-cell',
      isUnlocked ? 'unlocked' : prereqOk ? '' : 'locked',
      id === 8 ? 'is-fire' : '',
      app.selectedSkillId === id ? 'selected' : '',
    ].join(' ');

    return `
      <button type="button" class="${classes}" data-skill-id="${id}">
        <img src="${app.assets.getSkillIconUrl(id)}" alt="${m.name}" />
        <div class="sc-meta">
          <div class="sc-form">${m.form}</div>
          <div class="sc-name">${m.short}</div>
        </div>
        ${stamp}
      </button>
    `;
  };

  const stem = (id, fire = false) =>
    `<div class="conduit-stem ${unlocked.has(id) ? (fire ? 'lit-fire' : 'lit') : ''}"></div>`;

  treeEl.innerHTML = `
    <div class="tree-root-label">WATER BREATHING FOUNDATION</div>
    ${makeNode(1)}
    <div class="branch-split">
      <div class="branch-lane">
        <div class="lane-title accent-water">FLOW AND MOBILITY</div>
        ${stem(1)}
        ${makeNode(2)}
        ${stem(2)}
        ${makeNode(3)}
        ${stem(3)}
        ${makeNode(7)}
      </div>
      <div class="branch-lane">
        <div class="lane-title accent-fire">TIDE AND BURST</div>
        ${stem(1)}
        ${makeNode(4)}
        ${stem(4)}
        ${makeNode(5)}
        ${stem(5)}
        ${makeNode(6)}
        ${stem(6, true)}
        ${makeNode(8)}
      </div>
    </div>
  `;

  treeEl.querySelectorAll('.skill-cell').forEach((node) => {
    node.addEventListener('click', () => {
      const id = Number(node.dataset.skillId);
      if (app.selectedSkillId !== id) {
        app.selectedSkillId = id;
        app.sound.play('ui_focus');
        renderSkillTreeTab(state);
      }
    });
  });

  // Right Static Technique Scroll Dossier (always visible, never hover-only)
  const sel = getSkillById(app.selectedSkillId) || SKILLS_META[0];
  const isUnlocked = unlocked.has(sel.id);
  const prereqMeta = sel.prereq ? getSkillById(sel.prereq) : null;
  const prereqMet = !prereqMeta || unlocked.has(prereqMeta.id);

  const detail = $('skill-detail-box');
  detail.innerHTML = `
    <div class="sd-header">
      <img src="${app.assets.getSkillIconUrl(sel.id)}" alt="${sel.name}" />
      <div>
        <div class="sd-form" style="color:${sel.color};">${sel.form.toUpperCase()}</div>
        <div class="sd-name">${sel.name}</div>
      </div>
    </div>

    <p class="sd-desc">${sel.desc}</p>

    <div class="sd-specs">
      <div>SLOT TYPE <strong>${sel.type === 'ultimate' ? 'ULTIMATE [R] 100% GAUGE' : 'ACTIVE FORM [Q / E]'}</strong></div>
      ${sel.type === 'active' ? `<div>COST <strong>${sel.sp} SP</strong>  COOLDOWN <strong>${sel.cd}s</strong></div>` : ''}
      ${prereqMeta ? `<div>REQUIRES <strong style="color:${prereqMet ? '#52b88d' : '#eb5e67'};">${prereqMeta.form}: ${prereqMeta.short}</strong></div>` : '<div>REQUIRES <strong style="color:#52b88d;">Starter Form</strong></div>'}
    </div>

    <div id="skill-detail-actions" class="sd-actions"></div>
  `;

  const act = $('skill-detail-actions');
  if (!isUnlocked) {
    const btnUnlock = document.createElement('button');
    btnUnlock.type = 'button';
    btnUnlock.className = 'px-btn px-btn-jade';
    btnUnlock.disabled = !prereqMet || state.skill_points <= 0;
    btnUnlock.textContent = !prereqMet
      ? `Unlock ${prereqMeta.short} First`
      : state.skill_points <= 0
        ? 'Requires 1 Skill Pt'
        : 'Unlock Form (1 Skill Pt)';
    btnUnlock.addEventListener('click', () => {
      if (app.engine.unlock_skill(sel.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
      }
    });
    act.appendChild(btnUnlock);
  } else if (sel.type === 'ultimate') {
    const btnR = document.createElement('button');
    btnR.type = 'button';
    btnR.className = 'px-btn px-btn-brass';
    btnR.disabled = state.skills.equip_r === sel.id;
    btnR.textContent = state.skills.equip_r === sel.id ? 'Bound to Slot [R]' : 'Bind to Ultimate [R]';
    btnR.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 2)) {
        app.sound.play('ui_equip');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
        pulseEquipFlash($('slot-r'));
      }
    });
    act.appendChild(btnR);
  } else {
    const btnQ = document.createElement('button');
    btnQ.type = 'button';
    btnQ.className = 'px-btn px-btn-water';
    btnQ.disabled = state.skills.equip_q === sel.id;
    btnQ.textContent = state.skills.equip_q === sel.id ? 'Bound to [Q]' : 'Bind to [Q]';
    btnQ.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 0)) {
        app.sound.play('ui_equip');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
        pulseEquipFlash($('slot-q'));
      }
    });

    const btnE = document.createElement('button');
    btnE.type = 'button';
    btnE.className = 'px-btn px-btn-water';
    btnE.disabled = state.skills.equip_e === sel.id;
    btnE.textContent = state.skills.equip_e === sel.id ? 'Bound to [E]' : 'Bind to [E]';
    btnE.addEventListener('click', () => {
      if (app.engine.equip_skill(sel.id, 1)) {
        app.sound.play('ui_equip');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
        pulseEquipFlash($('slot-e'));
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
    const col = document.createElement('div');
    col.className = 'support-col';
    col.innerHTML = `
      <div class="sup-head">
        <span class="sup-name" style="color:${sup.accent};">${sup.name}</span>
        <svg class="px-ico" width="16" height="16"><use href="#ico-lock" /></svg>
      </div>
      <div class="sup-art">${sup.art}</div>
      <p class="sup-desc">${sup.desc}</p>
      <div class="sup-hooks">
        <span>STATUS <strong>${sup.status}</strong></span>
        <span>TRIGGER <strong>${sup.energy}</strong></span>
        <span>COOLDOWN <strong>${sup.cooldown}</strong></span>
        <span>PROGRESS <strong>${sup.rank}</strong></span>
      </div>
    `;
    grid.appendChild(col);
  }
}

async function showResultModal(state) {
  const victory = state.stage_status === 1;
  $('result-title').textContent = victory ? 'DAWN HAS ARRIVED' : 'FALLEN IN THE NIGHT';
  $('result-title').style.color = victory ? '#e8c374' : '#eb5e67';
  $('result-desc').textContent = victory
    ? 'Morning sunlight swept Moonlit Forest and reduced every remaining demon to ash. Stage 2 flag recorded in Corps ledger.'
    : 'HP reached 0 before sunrise. Save earned slayer rank and stats to SQLite or deploy a fresh run.';
  $('res-kills').textContent = `${state.run_kills}`;
  $('res-lvl').textContent = `${state.player_level}`;
  $('res-spotted').textContent = `${state.telemetry.spotted_count}`;
  $('res-dist').textContent = `${Math.round(state.telemetry.distance_walked)} px`;
  $('res-msg').textContent = '';
  $('result-modal').classList.remove('hidden');

  if (victory) {
    await saveToSqlite('res-msg');
  }
}

bootstrap();
