// Main Application Controller for Demon Slayer Counterfeit 2.0
// Direct Login -> Mount Fujikasane Forest Entry, Customizable Main+Alt Keybinds, Clean 60 FPS Loop

import {
  STATS_META,
  SKILLS_META,
  BREATH_ENDURANCE_META,
  SUPPORT_CORPS_PLACEHOLDERS,
  getSkillById,
  getSkillLevel,
  getSkillSpCost,
  getSkillCd,
} from './config.js';
import { KEYBIND_ACTIONS, KeybindManager, formatKeyCode, mouseButtonToCode } from './keybinds.js';
import { AssetManager } from './assets.js';
import { SoundEngine } from './audio.js';
import { DialogueEngine } from './dialogue.js';
import { GameRenderer, VIEW_W, VIEW_H } from './renderer.js';

const $ = (id) => document.getElementById(id);

// Zero Wind Zone (Tile 3 removed completely)
const TILE_NAMES = {
  0: 'Forest Grass',
  1: 'Solid Obstacle',
  2: 'Frozen Lake (Ice)',
  4: 'Dirt Trail',
  5: 'Timber Interior',
};

// Deterministic keyboard traversal map for the 2-Branch Breathing Skill Tree + Breath Endurance (ID 9)
const SKILL_NAV = {
  9: { down: 1 },
  1: { up: 9, down: 2, left: 2, right: 4 },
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
  keybinds: new KeybindManager(),
  dialogue: null,
  renderer: null,
  mapInit: null,
  lastState: null,

  view: 'login', // 'login' | 'game' (No Main Menu / Level Select Hub)
  buildModalOpen: false,
  pauseModalOpen: false,
  activePauseTab: 'menu', // 'menu' | 'keybinds'
  rebinding: null, // { actionId, slot } | null
  rebindCooldownUntil: 0,
  resultShown: false,
  openingDialoguePlayed: false,
  teoniDialoguePlayed: false,
  victoryDialoguePlayed: false,
  activeBuildTab: 'stats',
  focusedStatIdx: 0,
  selectedSkillId: 1,

  // Input state
  heldCodes: new Set(),
  inputMask: 0,
  attackHeld: false,
  heavyHeld: false,
  guardHeld: false,
  mouseScreen: { x: VIEW_W * 0.6, y: VIEW_H * 0.5 },
  lastFrameTime: 0,
  rafId: null,
  titleRafId: null,
  toastTimer: null,
  reducedMotion: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
};

function clearHeldInputs() {
  app.heldCodes.clear();
  app.inputMask = 0;
  app.attackHeld = false;
  app.heavyHeld = false;
  app.guardHeld = false;
}

// ======================== INITIALIZATION ========================
async function bootstrap() {
  app.keybinds.load();
  await app.assets.init();
  app.renderer = new GameRenderer($('game-canvas'), $('overlay-canvas'), app.assets);
  await app.renderer.init();

  app.dialogue = new DialogueEngine(app.assets, app.sound, {
    onStart: () => {
      clearHeldInputs();
      if (app.engine) app.engine.set_paused(true);
    },
    onComplete: () => {
      if (app.engine && !app.pauseModalOpen && !app.buildModalOpen && !app.resultShown) {
        app.engine.set_paused(false);
      }
    },
  });
  app.dialogue.mount({
    backdrop: $('dialogue-overlay'),
    box: $('dlg-box'),
    portrait: $('dlg-portrait'),
    speaker: $('dlg-speaker'),
    emotionTag: $('dlg-emotion'),
    text: $('dlg-text'),
    counter: $('dlg-counter'),
    nextHint: $('dlg-next-hint'),
    btnAuto: $('dlg-btn-auto'),
    holdWrap: $('dlg-hold-wrap'),
    holdRing: $('dlg-hold-ring'),
  });

  wireLoginEvents();
  wireHudAndModalEvents();
  wireGameplayInputs();
  renderSupportTab();
  syncHudKeybindBadges();
  startTitleBackdrop();
}

function showView(name) {
  app.view = name;
  $('login-screen').classList.toggle('hidden', name !== 'login');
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
  }, 3000);
}

function pulseEquipFlash(el) {
  if (!el || app.reducedMotion) return;
  el.classList.remove('equip-flash');
  void el.offsetWidth;
  el.classList.add('equip-flash');
}

function syncHudKeybindBadges() {
  $('hud-key-char').textContent = app.keybinds.getPrimaryLabel('characterMenu');
  $('hud-key-vec').textContent = app.keybinds.getPrimaryLabel('vectorDebug');
  $('key-dash').textContent = app.keybinds.getPrimaryLabel('dash');
  $('key-q').textContent = app.keybinds.getPrimaryLabel('skill1');
  $('key-e').textContent = app.keybinds.getPrimaryLabel('skill2');
  $('key-r').textContent = app.keybinds.getPrimaryLabel('ultimate');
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
    const bands = ['#111012', '#171518', '#1d1a1c', '#24201f', '#2b2522'];
    const bandH = Math.ceil(92 / bands.length);
    for (let i = 0; i < bands.length; i++) {
      ctx.fillStyle = bands[i];
      ctx.fillRect(0, i * bandH, W, bandH);
      if (i > 0) {
        ctx.fillStyle = bands[i - 1];
        for (let x = 0; x < W; x += 2) {
          ctx.fillRect(x, i * bandH, 1, 1);
        }
      }
    }

    for (const s of stars) {
      const blink = Math.floor(tSec * 2 + s.phase) % 5 !== 0;
      ctx.fillStyle = blink ? '#d9cfb8' : '#7a7060';
      ctx.fillRect(s.x, s.y, 1, 1);
    }

    // Harvest Pixel Moon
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

    // Mount Fujikasane Ridge
    ctx.fillStyle = '#181515';
    for (let x = 0; x < W; x += 4) {
      const mh = Math.floor(20 + Math.sin(x * 0.045) * 10 + Math.cos(x * 0.09) * 6);
      ctx.fillRect(x, 96 - mh, 4, mh + 40);
    }

    // Pine Canopy Silhouette
    ctx.fillStyle = '#12100f';
    for (let x = 0; x < W; x += 12) {
      const th = 22 + ((x * 13) % 16);
      const base = 104;
      ctx.fillRect(x + 4, base - th, 4, th);
      ctx.fillRect(x + 2, base - th + 6, 8, th - 6);
      ctx.fillRect(x, base - th + 12, 12, th - 12);
    }

    // Mount Fujikasane Wisteria Torii Silhouette
    const gx = 32;
    const gy = 54;
    ctx.fillStyle = '#5e2124';
    ctx.fillRect(gx - 6, gy, 54, 4);
    ctx.fillRect(gx - 8, gy - 2, 58, 2);
    ctx.fillRect(gx, gy + 9, 42, 3);
    ctx.fillStyle = '#1c1514';
    ctx.fillRect(gx + 5, gy + 4, 5, 52);
    ctx.fillRect(gx + 32, gy + 4, 5, 52);
    ctx.fillStyle = '#c79a4b';
    ctx.fillRect(gx + 19, gy + 4, 4, 5);
    // Hanging wisteria vines
    ctx.fillStyle = '#8b6be6';
    for (const vx of [gx - 1, gx + 12, gx + 28, gx + 39]) {
      ctx.fillRect(vx, gy + 4, 2, 11);
    }

    // Stone Lanterns
    const flick = Math.floor(tSec * 5) % 2;
    for (const lx of [gx - 4, gx + 42]) {
      ctx.fillStyle = '#2d2724';
      ctx.fillRect(lx, 90, 6, 16);
      ctx.fillRect(lx - 1, 88, 8, 2);
      ctx.fillStyle = flick ? '#e8c374' : '#de7535';
      ctx.fillRect(lx + 1, 91, 4, 4);
    }

    // Ground & Mist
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

// ======================== AUTHENTICATION -> DIRECT FOREST ENTRY ========================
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
        errEl.textContent = data.error || 'Authentication failed. Check username and password.';
        return;
      }

      let wasmMod;
      try {
        wasmMod = await import('../pkg/game_wasm.js');
      } catch (impErr) {
        errEl.textContent =
          'WASM module missing in public/pkg. Run: cd game_wasm && wasm-pack build --target web --out-dir ../public/pkg';
        console.error(impErr);
        return;
      }

      await wasmMod.default();
      app.engine = new wasmMod.GameEngine(data.pos_x, data.pos_y);
      app.engine.load_profile_json(JSON.stringify(data));

      // Load and sync customizable keybinds (localStorage + SQLite keybinds_json)
      const syncedKbJson = app.keybinds.load(data.keybinds_json);
      app.engine.set_keybinds_json(syncedKbJson);
      syncHudKeybindBadges();

      app.mapInit = JSON.parse(app.engine.get_map_init_json());
      app.renderer.setMapData(app.mapInit);

      app.user = data;
      $('upass').value = '';
      app.sound.play('ui_confirm');

      // Direct-to-Gameplay: Immediately drop into Mount Fujikasane Forest (00:00)
      enterMountFujikasane(true);
    } catch (err) {
      errEl.textContent = `Server unreachable: ${err.message}. Start backend via cd server && cargo run.`;
      console.error(err);
    } finally {
      btn.disabled = false;
    }
  });
}

function enterMountFujikasane(keepSavedPos) {
  app.sound.unlock();
  if (app.dialogue && app.dialogue.active) {
    app.dialogue.finish();
  }
  closeAllModals(true);
  app.resultShown = false;
  app.openingDialoguePlayed = false;
  app.teoniDialoguePlayed = false;
  app.victoryDialoguePlayed = false;
  clearHeldInputs();

  app.renderer.clearBloodDecals();
  app.engine.start_world(keepSavedPos);
  app.lastState = JSON.parse(app.engine.get_render_state_json());
  showView('game');
  showToast('hud-toast', 'Mount Fujikasane Forest — 00:00');
  startLoop();

  // Trigger Opening Forest Story Cutscene immediately at 00:00 (clock frozen while reading!)
  app.openingDialoguePlayed = true;
  app.dialogue.start('opening');
}

async function saveToSqlite(toastElId) {
  if (!app.engine) return false;
  try {
    app.engine.set_keybinds_json(app.keybinds.exportJson());
    const payload = JSON.parse(app.engine.get_save_payload_json());
    const resp = await fetch('/api/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });

    if (resp.status === 401) {
      await signOutToLogin('Session expired. Please sign in again.');
      return false;
    }

    if (!resp.ok) {
      const err = await resp.json().catch(() => ({}));
      showToast(toastElId, err.error || 'Failed to save progress to SQLite.', true);
      return false;
    }

    app.sound.play('ui_confirm');
    showToast(toastElId, 'Progress saved to SQLite.');
    return true;
  } catch (err) {
    showToast(toastElId, `Network error: ${err.message}`, true);
    return false;
  }
}

async function signOutToLogin(message = '') {
  await fetch('/api/logout', { method: 'POST' }).catch(() => {});
  if (app.dialogue && app.dialogue.active) {
    app.dialogue.finish();
  }
  stopLoop();
  app.engine = null;
  app.user = null;
  clearHeldInputs();
  closeAllModals(true);
  showView('login');
  if (message) $('login-error').textContent = message;
}

// ======================== GAME LOOP (60 FPS) ========================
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
      app.engine.set_heavy_attack_state(app.heavyHeld, false);
      app.engine.set_guard_state(app.guardHeld, false);
      app.engine.step(dt);

      const state = JSON.parse(app.engine.get_render_state_json());
      app.lastState = state;

      app.sound.playList(state.sfx);
      app.renderer.render(state, app.mouseScreen, dt);
      updateGameHud(state);

      // 05:00 Teoni Boss Story Dialogue Cutscene
      if (state.boss && !app.teoniDialoguePlayed && app.dialogue && !app.dialogue.active) {
        app.teoniDialoguePlayed = true;
        app.dialogue.start('teoni');
      }

      // 06:00 Dawn Victory Cutscene -> Summary Modal, or Defeat Summary Modal
      if (state.stage_status !== 0 && !app.resultShown) {
        app.resultShown = true;
        if (state.stage_status === 1 && !app.victoryDialoguePlayed && app.dialogue) {
          app.victoryDialoguePlayed = true;
          app.dialogue.start('victory', () => showResultModal(state));
        } else {
          showResultModal(state);
        }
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

// ======================== CUSTOMIZABLE INPUT HANDLING ========================
function recomputeMovementMask() {
  let mask = 0;
  let light = false;
  let heavy = false;
  let guard = false;
  for (const code of app.heldCodes) {
    if (app.keybinds.matches('moveUp', code)) mask |= 1;
    if (app.keybinds.matches('moveDown', code)) mask |= 2;
    if (app.keybinds.matches('moveLeft', code)) mask |= 4;
    if (app.keybinds.matches('moveRight', code)) mask |= 8;
    if (app.keybinds.matches('lightAttack', code)) light = true;
    if (app.keybinds.matches('heavyAttack', code)) heavy = true;
    if (app.keybinds.matches('blockParry', code)) guard = true;
  }
  app.inputMask = mask;
  app.attackHeld = light;
  app.heavyHeld = heavy;
  app.guardHeld = guard;
}

function triggerBoundAction(code, isRepeat = false) {
  if (
    !app.engine ||
    app.view !== 'game' ||
    app.buildModalOpen ||
    app.pauseModalOpen ||
    app.resultShown ||
    (app.dialogue && app.dialogue.active)
  ) {
    return;
  }

  if (app.keybinds.matches('lightAttack', code)) {
    app.attackHeld = true;
    if (!isRepeat) app.engine.set_attack_state(true, true);
  }
  if (app.keybinds.matches('heavyAttack', code)) {
    app.heavyHeld = true;
    if (!isRepeat) app.engine.set_heavy_attack_state(true, true);
  }

  const matchesGuard = app.keybinds.matches('blockParry', code);
  const matchesInteract = app.keybinds.matches('interact', code);
  if (matchesGuard && matchesInteract) {
    app.guardHeld = true;
    if (!isRepeat) app.engine.trigger_context_f(true, true);
  } else if (matchesGuard) {
    app.guardHeld = true;
    if (!isRepeat) app.engine.set_guard_state(true, true);
  } else if (matchesInteract) {
    if (!isRepeat) app.engine.trigger_interact();
  }

  if (!isRepeat) {
    if (app.keybinds.matches('lockOn', code)) {
      app.engine.toggle_lock_on();
    } else if (app.keybinds.matches('dash', code)) {
      app.engine.trigger_dash();
    } else if (app.keybinds.matches('skill1', code)) {
      app.engine.trigger_skill_slot(0);
    } else if (app.keybinds.matches('skill2', code)) {
      app.engine.trigger_skill_slot(1);
    } else if (app.keybinds.matches('ultimate', code)) {
      app.engine.trigger_skill_slot(2);
    }
  }
}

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
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  window.addEventListener('contextmenu', (e) => {
    if (app.rebinding || performance.now() < app.rebindCooldownUntil) {
      e.preventDefault();
    }
  });

  // Mouse button capture for both gameplay bindings AND keybind rebinding!
  window.addEventListener('mousedown', (e) => {
    if (app.rebinding) {
      // Ignore clicks on the reset button itself
      if (e.target && e.target.id === 'btn-kb-reset') return;
      e.preventDefault();
      e.stopPropagation();
      applyRebindCode(mouseButtonToCode(e.button));
      return;
    }
    if (
      app.view !== 'game' ||
      app.buildModalOpen ||
      app.pauseModalOpen ||
      app.resultShown ||
      (app.dialogue && app.dialogue.active)
    ) return;
    if (e.target !== canvas) return;
    e.preventDefault();
    app.sound.unlock();
    updateMousePos(e.clientX, e.clientY);
    const code = mouseButtonToCode(e.button);
    app.heldCodes.add(code);
    recomputeMovementMask();
    triggerBoundAction(code, false);
  });

  window.addEventListener('mouseup', (e) => {
    const code = mouseButtonToCode(e.button);
    app.heldCodes.delete(code);
    recomputeMovementMask();
    if (app.keybinds.matches('lightAttack', code)) {
      app.attackHeld = false;
    }
  });

  window.addEventListener('keydown', (e) => {
    if (app.view === 'login') return;
    if (app.dialogue && app.dialogue.active) return;
    app.sound.unlock();

    // Active keybind capture intercepts next key cleanly
    if (app.rebinding) {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === 'Escape' && app.rebinding.actionId !== 'pauseMenu') {
        cancelRebind();
        return;
      }
      if ((e.code === 'Delete' || e.code === 'Backspace') && app.rebinding.slot === 'alt') {
        applyRebindCode('');
        return;
      }
      applyRebindCode(e.code);
      return;
    }

    // Pause / Settings toggle (Escape or bound pauseMenu key)
    if (e.code === 'Escape' || app.keybinds.matches('pauseMenu', e.code)) {
      e.preventDefault();
      if (app.buildModalOpen) {
        closeBuildModal();
      } else if (!app.resultShown) {
        if (app.pauseModalOpen) closePauseModal();
        else openPauseModal('menu');
      }
      return;
    }

    // Character & Skill Tree toggle (I / U or custom bind)
    if (app.keybinds.matches('characterMenu', e.code)) {
      e.preventDefault();
      if (app.pauseModalOpen || app.resultShown) return;
      if (app.buildModalOpen) closeBuildModal();
      else openBuildModal();
      return;
    }

    // Character modal keyboard navigation
    if (app.buildModalOpen) {
      handleBuildModalKeys(e);
      return;
    }

    // Vector Debug Telemetry toggle (V / F3 or custom bind)
    if (app.keybinds.matches('vectorDebug', e.code) && !app.pauseModalOpen) {
      e.preventDefault();
      if (!e.repeat) toggleVectorDebug();
      return;
    }

    if (app.pauseModalOpen || app.resultShown) return;

    // Prevent browser default on bound keys (Space, Tab, Arrow keys, F3)
    if (
      e.code === 'Space' ||
      e.code === 'Tab' ||
      e.code === 'F3' ||
      e.code.startsWith('Arrow')
    ) {
      e.preventDefault();
    }

    app.heldCodes.add(e.code);
    recomputeMovementMask();
    triggerBoundAction(e.code, e.repeat);
  });

  window.addEventListener('keyup', (e) => {
    app.heldCodes.delete(e.code);
    recomputeMovementMask();
    if (app.keybinds.matches('lightAttack', e.code)) {
      app.attackHeld = false;
    }
  });

  window.addEventListener('blur', () => {
    app.heldCodes.clear();
    app.inputMask = 0;
    app.attackHeld = false;
    app.heavyHeld = false;
    app.guardHeld = false;
  });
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
      if (app.selectedSkillId === BREATH_ENDURANCE_META.id) {
        if (app.engine.upgrade_skill(BREATH_ENDURANCE_META.id)) {
          app.sound.play('level_up');
          refreshBuildModal();
          pulseEquipFlash($('skill-detail-box'));
        }
        return;
      }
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
  // Top-Left: Real-Time Minimap & 1-line Objective
  app.renderer.renderMinimap($('minimap-canvas'), s);
  const objEl = $('hud-objective');
  if (objEl.textContent !== s.objective) {
    objEl.textContent = s.objective;
  }

  // Top-Center: Dynamic Clock (HH:MM) + Moon/Sun Phase Icon
  const hh = String(s.clock_hour).padStart(2, '0');
  const mm = String(s.clock_min).padStart(2, '0');
  $('hud-clock').textContent = `${hh}:${mm}`;
  $('hud-kills').textContent = `${s.run_kills}`;

  const p = s.dawn_progress;
  const phaseEl = $('hud-phase-label');
  const icoEl = $('hud-phase-ico');
  const useEl = icoEl.querySelector('use');
  if (p < 0.05) {
    phaseEl.textContent = 'NIGHT';
    phaseEl.style.color = '#9bc5d9';
    useEl.setAttribute('href', '#ico-moon');
    icoEl.style.color = '#9bc5d9';
  } else if (p < 0.45) {
    phaseEl.textContent = 'PRE-DAWN';
    phaseEl.style.color = '#c49cb8';
    useEl.setAttribute('href', '#ico-moon');
    icoEl.style.color = '#c49cb8';
  } else if (p < 0.92) {
    phaseEl.textContent = 'DAWN';
    phaseEl.style.color = '#e09348';
    useEl.setAttribute('href', '#ico-sun');
    icoEl.style.color = '#e09348';
  } else {
    phaseEl.textContent = 'SUNRISE';
    phaseEl.style.color = '#e8c374';
    useEl.setAttribute('href', '#ico-sun');
    icoEl.style.color = '#e8c374';
  }

  // Bottom-Left: Tanjiro Status Cluster (HP, SP, Posture, ULT, LV/EXP)
  const hpPct = Math.max(0, Math.min(100, (s.hp / Math.max(1, s.max_hp)) * 100));
  const spPct = Math.max(0, Math.min(100, (s.sp / Math.max(1, s.max_sp)) * 100));
  const posPct = Math.max(0, Math.min(100, (s.posture / Math.max(1, s.max_posture)) * 100));
  const ultPct = Math.max(0, Math.min(100, s.ult));
  const expPct = Math.max(0, Math.min(100, (s.player_exp / Math.max(1, s.exp_to_next)) * 100));

  $('hud-hp-txt').textContent = `${Math.ceil(s.hp)} / ${Math.round(s.max_hp)}`;
  $('hud-hp-fill').style.width = `${Math.round(hpPct)}%`;
  $('hud-sp-txt').textContent = `${Math.floor(s.sp)} / ${Math.round(s.max_sp)}`;
  $('hud-sp-fill').style.width = `${Math.round(spPct)}%`;
  $('hud-posture-txt').textContent = s.player_stun_timer > 0
    ? `STUN ${s.player_stun_timer.toFixed(1)}s`
    : `${s.posture.toFixed(1)} / ${s.max_posture.toFixed(0)}`;
  $('hud-posture-fill').style.width = `${Math.round(posPct)}%`;
  $('hud-posture-fill').classList.toggle('broken', s.player_stun_timer > 0);
  if (s.hinokami_timer > 0) {
    const hMax = Math.max(1, s.hinokami_max_duration || 8.0);
    const hPct = Math.max(0, Math.min(100, (s.hinokami_timer / hMax) * 100));
    $('hud-ult-txt').textContent = `SUN ${s.hinokami_timer.toFixed(1)}s`;
    $('hud-ult-fill').style.width = `${Math.round(hPct)}%`;
    $('hud-ult-fill').classList.add('ready');
  } else {
    $('hud-ult-txt').textContent = `${Math.floor(ultPct)}%`;
    $('hud-ult-fill').style.width = `${Math.round(ultPct)}%`;
    $('hud-ult-fill').classList.toggle('ready', ultPct >= 100);
  }
  $('hud-exp-fill').style.width = `${Math.round(expPct)}%`;
  $('hud-lvl').textContent = `${s.player_level}`;

  const unspent = s.stat_points + s.skill_points;
  const ptsEl = $('hud-pts-alert');
  ptsEl.classList.toggle('hidden', unspent === 0);
  if (unspent > 0) {
    const k = app.keybinds.getPrimaryLabel('characterMenu');
    ptsEl.textContent = `[${k}] +${s.stat_points}S +${s.skill_points}K`;
  }

  $('hud-spotted-badge').classList.toggle('hidden', !s.is_spotted);
  $('level-up-toast').classList.toggle('hidden', s.level_up_banner <= 0);
  $('boss-banner').classList.toggle('hidden', !(s.boss_banner > 0));

  // Teoni Boss Bar
  const bossHud = $('boss-hud');
  if (s.boss) {
    bossHud.classList.remove('hidden');
    $('boss-name').textContent = s.boss.name;
    const bhp = Math.max(0, Math.min(100, (s.boss.hp / Math.max(1, s.boss.max_hp)) * 100));
    const bpos = Math.max(0, Math.min(100, (s.boss.posture / Math.max(1, s.boss.max_posture)) * 100));
    $('boss-hp-fill').style.width = `${Math.round(bhp)}%`;
    $('boss-posture-fill').style.width = `${Math.round(bpos)}%`;
    $('boss-posture-fill').classList.toggle('broken', s.boss.stunned);
    $('boss-stun-tag').classList.toggle('hidden', !s.boss.stunned);
  } else {
    bossHud.classList.add('hidden');
  }

  // Neck-Cutting Struggle Clash Bar
  const strHud = $('struggle-hud');
  if (s.struggle && s.struggle.active) {
    strHud.classList.remove('hidden');
    const pct = Math.max(0, Math.min(100, s.struggle.progress * 100));
    $('struggle-fill').style.width = `${pct.toFixed(1)}%`;
    $('struggle-key').textContent = app.keybinds.getPrimaryLabel('lightAttack');
  } else {
    strHud.classList.add('hidden');
  }

  // Bottom-Center: Compact Combat Action Bar (Dash, Skill 1, Skill 2, Ultimate R)
  updateSlotCooldown('cd-dash', s.cd_dash);
  updateSkillSlotUI('q', s.skills.equip_q, s.cd_q, s.sp, false, s.ult, s.hinokami_timer > 0, s.skills);
  updateSkillSlotUI('e', s.skills.equip_e, s.cd_e, s.sp, false, s.ult, s.hinokami_timer > 0, s.skills);
  updateSkillSlotUI('r', s.skills.equip_r, 0, s.sp, true, s.ult, s.hinokami_timer > 0, s.skills);

  // Toggleable Chapter 3 Vector Telemetry Slate (V / F3 — Zero Wind Zone references)
  if (app.renderer.showVectors && s.telemetry) {
    const t = s.telemetry;
    $('mh-pos').textContent = `(${s.player_x.toFixed(1)}, ${s.player_y.toFixed(1)})`;
    $('mh-vel').textContent = `(${t.player_vel[0].toFixed(0)}, ${t.player_vel[1].toFixed(0)}) | ${t.player_speed.toFixed(1)}`;
    $('mh-aim').textContent = `(${t.aim_dir[0].toFixed(2)}, ${t.aim_dir[1].toFixed(2)})`;
    $('mh-tile').textContent = TILE_NAMES[t.current_tile] || 'Forest Grass';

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

    $('mh-buf').textContent = `${t.active_demons} ACT / ${t.sleeping_demons} SLP`;
    $('mh-meta').textContent = `${t.spotted_count} LOS  ${Math.round(t.distance_walked)}px`;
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

function updateSkillSlotUI(key, skillId, cd, sp, isUlt, ultVal, hinokamiActive, skillsState) {
  const iconEl = $(`icon-${key}`);
  const labelEl = $(`label-${key}`);
  const costEl = $(`cost-${key}`);
  const slotEl = $(`slot-${key}`);
  const cdEl = $(`cd-${key}`);

  slotEl.classList.toggle('hinokami-active', hinokamiActive);
  slotEl.classList.toggle('sun-morphed', Boolean(hinokamiActive && !isUlt && skillId));

  const meta = skillId ? getSkillById(skillId) : null;
  if (!meta) {
    iconEl.style.visibility = 'hidden';
    labelEl.textContent = isUlt ? 'NONE' : 'EMPTY';
    if (!isUlt && costEl) costEl.textContent = '';
    slotEl.classList.remove('ult-ready');
    slotEl.classList.remove('sun-morphed');
    cdEl.classList.add('hidden');
    return;
  }

  iconEl.style.visibility = 'visible';
  const url = app.assets.getSkillIconUrl(hinokamiActive && !isUlt ? 8 : meta.id);
  if (iconEl.src !== url) iconEl.src = url;

  const isMorphed = Boolean(hinokamiActive && !isUlt && meta.sunShort);
  labelEl.textContent = (isMorphed ? meta.sunShort : meta.short).toUpperCase();
  slotEl.title = isMorphed ? `${meta.sunName} (Hinokami Morph)` : meta.name;

  if (isUlt) {
    const ready = ultVal >= 100;
    slotEl.classList.toggle('ult-ready', ready);
    if (!ready) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = hinokamiActive ? 'SUN' : `${Math.floor(ultVal)}%`;
    } else {
      cdEl.classList.add('hidden');
    }
  } else {
    const lv = getSkillLevel(skillsState, meta.id) || 1;
    const spCost = getSkillSpCost(meta, lv);
    costEl.textContent = `${spCost}`;
    costEl.style.color = sp >= spCost ? (isMorphed ? '#ff9e3b' : '#43a9c9') : '#eb5e67';
    updateSlotCooldown(`cd-${key}`, cd);
  }
}

// ======================== MODALS (CHARACTER/SKILLS, PAUSE & KEYBINDS, RESULT) ========================
function wireHudAndModalEvents() {
  $('hud-btn-build').addEventListener('click', () => openBuildModal());
  $('hud-btn-vec').addEventListener('click', () => toggleVectorDebug());
  $('hud-btn-audio').addEventListener('click', () => {
    app.sound.unlock();
    app.sound.setMuted(!app.sound.muted);
    const useEl = $('hud-sfx-ico').querySelector('use');
    useEl.setAttribute('href', app.sound.muted ? '#ico-sfx-off' : '#ico-sfx-on');
    if (!app.sound.muted) app.sound.play('ui_focus');
  });
  $('hud-btn-save').addEventListener('click', () => saveToSqlite('hud-toast'));
  $('hud-btn-menu').addEventListener('click', () => openPauseModal('menu'));

  $('slot-dash').addEventListener('click', () => app.engine && app.engine.trigger_dash());
  $('slot-q').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(0));
  $('slot-e').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(1));
  $('slot-r').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(2));

  // Character & Skill Tree modal
  $('btn-close-build').addEventListener('click', () => closeBuildModal());
  document.querySelectorAll('#build-modal .folder-tab').forEach((btn) => {
    btn.addEventListener('click', () => switchBuildTab(btn.dataset.tab));
  });

  // Pause & Keybinds modal
  $('btn-close-pause').addEventListener('click', () => closePauseModal());
  $('btn-resume').addEventListener('click', () => closePauseModal());
  $('btn-pause-build').addEventListener('click', () => {
    cancelRebind();
    $('pause-modal').classList.add('hidden');
    app.pauseModalOpen = false;
    openBuildModal();
  });
  $('btn-pause-keys').addEventListener('click', () => switchPauseTab('keybinds'));
  $('btn-pause-save').addEventListener('click', () => saveToSqlite('pause-msg'));
  $('btn-pause-restart').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    enterMountFujikasane(false);
  });
  $('btn-pause-logout').addEventListener('click', async () => {
    await saveToSqlite('pause-msg');
    await signOutToLogin('');
  });

  document.querySelectorAll('.pause-tab').forEach((btn) => {
    btn.addEventListener('click', () => switchPauseTab(btn.dataset.ptab));
  });

  $('btn-kb-reset').addEventListener('click', () => {
    cancelRebind();
    const json = app.keybinds.resetDefaults();
    if (app.engine) app.engine.set_keybinds_json(json);
    syncHudKeybindBadges();
    renderKeybindsList();
    app.sound.play('ui_confirm');
    $('kb-hint').textContent = 'Default Main & Alternative keybinds restored.';
  });

  // Fallen summary modal
  $('btn-res-retry').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    enterMountFujikasane(false);
  });
  $('btn-res-save-logout').addEventListener('click', async () => {
    await saveToSqlite('res-msg');
    await signOutToLogin('');
  });
}

function switchPauseTab(tab) {
  cancelRebind();
  if (app.activePauseTab !== tab) {
    app.sound.play('ui_focus');
  }
  app.activePauseTab = tab;
  document.querySelectorAll('.pause-tab').forEach((b) => {
    b.classList.toggle('active', b.dataset.ptab === tab);
  });
  $('ptab-menu').classList.toggle('hidden', tab !== 'menu');
  $('ptab-keybinds').classList.toggle('hidden', tab !== 'keybinds');
  if (tab === 'keybinds') {
    renderKeybindsList();
  }
}

function renderKeybindsList() {
  const list = $('kb-list');
  list.innerHTML = '';

  for (const action of KEYBIND_ACTIONS) {
    const b = app.keybinds.get(action.id);
    const listeningMain = app.rebinding && app.rebinding.actionId === action.id && app.rebinding.slot === 'main';
    const listeningAlt = app.rebinding && app.rebinding.actionId === action.id && app.rebinding.slot === 'alt';

    const row = document.createElement('div');
    row.className = 'kb-row';
    row.innerHTML = `
      <div class="kb-action-info">
        <span class="kb-action-name">${action.label}</span>
        <span class="kb-action-note">${action.note}</span>
      </div>
      <button type="button" class="kb-slot-btn ${listeningMain ? 'listening' : ''}" data-action="${action.id}" data-slot="main">
        ${listeningMain ? 'PRESS...' : formatKeyCode(b.main)}
      </button>
      <button type="button" class="kb-slot-btn ${listeningAlt ? 'listening' : ''}" data-action="${action.id}" data-slot="alt">
        ${listeningAlt ? 'PRESS...' : formatKeyCode(b.alt)}
      </button>
    `;

    row.querySelectorAll('.kb-slot-btn').forEach((btn) => {
      btn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        if (performance.now() < app.rebindCooldownUntil) return;
        app.sound.play('ui_focus');
        app.rebinding = { actionId: btn.dataset.action, slot: btn.dataset.slot };
        $('kb-hint').textContent = `Listening for ${action.label} (${btn.dataset.slot.toUpperCase()}) — press any key or mouse button...`;
        renderKeybindsList();
      });
    });

    list.appendChild(row);
  }
}

function applyRebindCode(code) {
  if (!app.rebinding) return;
  const { actionId, slot } = app.rebinding;
  app.rebinding = null;
  app.rebindCooldownUntil = performance.now() + 260;
  const json = app.keybinds.setBinding(actionId, slot, code);
  if (app.engine) app.engine.set_keybinds_json(json);
  app.heldCodes.clear();
  app.inputMask = 0;
  syncHudKeybindBadges();
  renderKeybindsList();
  app.sound.play('ui_equip');
  $('kb-hint').textContent = code
    ? `Bound to ${formatKeyCode(code)}. Saved locally and queued for SQLite Save.`
    : 'Alternative binding cleared.';
}

function cancelRebind() {
  if (!app.rebinding) return;
  app.rebinding = null;
  $('kb-hint').textContent = 'Rebinding cancelled. Click any Main or Alt slot to change controls.';
  if (app.activePauseTab === 'keybinds') {
    renderKeybindsList();
  }
}

function switchBuildTab(tab) {
  if (app.activeBuildTab !== tab) {
    app.sound.play('ui_focus');
  }
  app.activeBuildTab = tab;
  document.querySelectorAll('#build-modal .folder-tab').forEach((b) => {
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
  app.heldCodes.clear();
  app.inputMask = 0;
  app.attackHeld = false;
  app.heavyHeld = false;
  app.guardHeld = false;
  app.engine.set_paused(true);
  $('build-modal').classList.remove('hidden');
  app.sound.play('ui_focus');
  refreshBuildModal();
}

function closeBuildModal() {
  app.buildModalOpen = false;
  $('build-modal').classList.add('hidden');
  app.sound.play('ui_back');
  if (app.engine && !app.pauseModalOpen) {
    app.engine.set_paused(false);
  }
}

function openPauseModal(tab = 'menu') {
  if (!app.engine) return;
  app.pauseModalOpen = true;
  app.heldCodes.clear();
  app.inputMask = 0;
  app.attackHeld = false;
  app.heavyHeld = false;
  app.guardHeld = false;
  app.engine.set_paused(true);
  $('pause-msg').textContent = '';
  $('pause-modal').classList.remove('hidden');
  switchPauseTab(tab);
  app.sound.play('ui_focus');
}

function closePauseModal() {
  cancelRebind();
  app.pauseModalOpen = false;
  $('pause-modal').classList.add('hidden');
  app.sound.play('ui_back');
  if (app.engine && !app.buildModalOpen) {
    app.engine.set_paused(false);
  }
}

function closeAllModals(silent = false) {
  cancelRebind();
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
          <span class="stat-jp">${meta.sub}</span>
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
  const k1 = app.keybinds.getPrimaryLabel('skill1');
  const k2 = app.keybinds.getPrimaryLabel('skill2');
  const kr = app.keybinds.getPrimaryLabel('ultimate');
  const endLv = getSkillLevel(state.skills, BREATH_ENDURANCE_META.id);

  const makeNode = (id) => {
    const m = getSkillById(id);
    const isUnlocked = unlocked.has(id);
    const prereqOk = m.prereq === null || unlocked.has(m.prereq);
    const lv = isUnlocked ? getSkillLevel(state.skills, id) : 0;
    const lvBadge = isUnlocked
      ? `<span class="skill-lv-tag ${lv >= 5 ? 'max' : ''}">LV${lv}</span>`
      : '';
    let stamp = '';
    if (state.skills.equip_q === id) stamp = `<span class="bind-stamp">${k1}</span>`;
    else if (state.skills.equip_e === id) stamp = `<span class="bind-stamp">${k2}</span>`;
    else if (state.skills.equip_r === id) stamp = `<span class="bind-stamp ult">${kr}</span>`;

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
        ${lvBadge}
        ${stamp}
      </button>
    `;
  };

  const endNodeClasses = [
    'skill-cell',
    'endurance-node',
    endLv > 0 ? 'unlocked is-fire' : '',
    app.selectedSkillId === BREATH_ENDURANCE_META.id ? 'selected' : '',
  ].join(' ');

  const stem = (id, fire = false) =>
    `<div class="conduit-stem ${unlocked.has(id) ? (fire ? 'lit-fire' : 'lit') : ''}"></div>`;

  treeEl.innerHTML = `
    <div class="tree-root-label">TOTAL CONCENTRATION PASSIVE MASTERY</div>
    <button type="button" class="${endNodeClasses}" data-skill-id="${BREATH_ENDURANCE_META.id}">
      <svg class="px-ico accent-brass" width="22" height="22"><use href="#ico-flame" /></svg>
      <div class="sc-meta">
        <div class="sc-form">PASSIVE — ULT DURATION</div>
        <div class="sc-name">${BREATH_ENDURANCE_META.name}</div>
      </div>
      <span class="skill-lv-tag ${endLv >= 5 ? 'max' : ''}">LV ${endLv}/5</span>
    </button>
    <div class="tree-root-label">WATER BREATHING FOUNDATION (UPGRADE LV.1 - LV.5)</div>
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
        <div class="lane-title accent-fire">TIDE AND SOLAR FIRE</div>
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

  const detail = $('skill-detail-box');

  // Breath Endurance Passive Node (ID 9) Dossier
  if (app.selectedSkillId === BREATH_ENDURANCE_META.id) {
    const hDur = (state.hinokami_max_duration || 8.0).toFixed(1);
    detail.innerHTML = `
      <div class="sd-header">
        <svg class="px-ico accent-brass" width="44" height="44"><use href="#ico-flame" /></svg>
        <div>
          <div class="sd-form" style="color:${BREATH_ENDURANCE_META.color};">${BREATH_ENDURANCE_META.form.toUpperCase()}</div>
          <div class="sd-name">${BREATH_ENDURANCE_META.name} (LV ${endLv} / 5)</div>
        </div>
      </div>

      <p class="sd-desc">${BREATH_ENDURANCE_META.desc}</p>

      <div class="sd-specs">
        <div>CURRENT RANK <strong>LV ${endLv} / 5</strong></div>
        <div>HINOKAMI DURATION <strong>${hDur}s TOTAL</strong> (+${(endLv * 1.8).toFixed(1)}s from Mastery)</div>
        <div>ULT GAUGE GAIN <strong>+${endLv * 8}%</strong>  CONSTANT FLUX <strong>+${(endLv * 1.4).toFixed(1)}s</strong></div>
      </div>

      <div id="skill-detail-actions" class="sd-actions"></div>
    `;

    const act = $('skill-detail-actions');
    const btnUp = document.createElement('button');
    btnUp.type = 'button';
    btnUp.className = 'px-btn px-btn-brass';
    btnUp.disabled = endLv >= 5 || state.skill_points <= 0;
    btnUp.textContent = endLv >= 5
      ? 'Max Mastery Reached (Lv. 5)'
      : state.skill_points <= 0
        ? 'Requires 1 Skill Pt'
        : `Upgrade to Lv. ${endLv + 1} (1 Skill Pt)`;
    btnUp.addEventListener('click', () => {
      if (app.engine.upgrade_skill(BREATH_ENDURANCE_META.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
      }
    });
    act.appendChild(btnUp);
    return;
  }

  const sel = getSkillById(app.selectedSkillId) || SKILLS_META[0];
  const isUnlocked = unlocked.has(sel.id);
  const lv = isUnlocked ? getSkillLevel(state.skills, sel.id) : 1;
  const prereqMeta = sel.prereq ? getSkillById(sel.prereq) : null;
  const prereqMet = !prereqMeta || unlocked.has(prereqMeta.id);
  const spCost = getSkillSpCost(sel, lv);
  const cdSec = getSkillCd(sel, lv);
  const atkBonusPct = (lv - 1) * 16;

  const sunBlock = sel.sunName
    ? `
      <div class="sd-sun-box">
        <div class="sd-sun-tag">HINOKAMI KAGURA MORPH (+40% ATK_SKILL)</div>
        <div class="sd-sun-name">${sel.sunName}</div>
        <p class="sd-sun-desc">${sel.sunDesc}</p>
      </div>
    `
    : '';

  detail.innerHTML = `
    <div class="sd-header">
      <img src="${app.assets.getSkillIconUrl(sel.id)}" alt="${sel.name}" />
      <div>
        <div class="sd-form" style="color:${sel.color};">${sel.form.toUpperCase()}${isUnlocked ? ` — LV ${lv} / 5` : ''}</div>
        <div class="sd-name">${sel.name}</div>
      </div>
    </div>

    <p class="sd-desc">${sel.desc}</p>
    ${sunBlock}

    <div class="sd-specs">
      <div>SLOT TYPE <strong>${sel.type === 'ultimate' ? `ULTIMATE [${kr}] 100% GAUGE` : `ACTIVE FORM [${k1} / ${k2}]`}</strong></div>
      ${sel.type === 'active'
        ? `<div>COST <strong>${spCost} SP</strong>  COOLDOWN <strong>${cdSec.toFixed(1)}s</strong>  POWER <strong>+${atkBonusPct}%</strong></div>`
        : `<div>RANK POWER <strong>+${atkBonusPct}%</strong>  ${sel.id === 8 ? `HINOKAMI DURATION <strong>${(state.hinokami_max_duration || 8.0).toFixed(1)}s</strong>` : `DURATION SCALES WITH CONCENTRATION + ENDURANCE`}</div>`}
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
  } else {
    // Upgrade Lv 1 -> Lv 5 Button
    const btnUp = document.createElement('button');
    btnUp.type = 'button';
    btnUp.className = 'px-btn px-btn-jade';
    btnUp.disabled = lv >= 5 || state.skill_points <= 0;
    btnUp.textContent = lv >= 5
      ? 'Max Rank (Lv. 5)'
      : state.skill_points <= 0
        ? 'Upgrade Needs 1 Skill Pt'
        : `Upgrade to Lv. ${lv + 1} (1 Skill Pt)`;
    btnUp.addEventListener('click', () => {
      if (app.engine.upgrade_skill(sel.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
        pulseEquipFlash($('skill-detail-box'));
      }
    });
    act.appendChild(btnUp);

    if (sel.type === 'ultimate') {
      const btnR = document.createElement('button');
      btnR.type = 'button';
      btnR.className = 'px-btn px-btn-brass';
      btnR.disabled = state.skills.equip_r === sel.id;
      btnR.textContent = state.skills.equip_r === sel.id ? `Bound to [${kr}]` : `Bind to Ultimate [${kr}]`;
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
      const btn1 = document.createElement('button');
      btn1.type = 'button';
      btn1.className = 'px-btn px-btn-water';
      btn1.disabled = state.skills.equip_q === sel.id;
      btn1.textContent = state.skills.equip_q === sel.id ? `Bound to [${k1}]` : `Bind to [${k1}]`;
      btn1.addEventListener('click', () => {
        if (app.engine.equip_skill(sel.id, 0)) {
          app.sound.play('ui_equip');
          refreshBuildModal();
          pulseEquipFlash($('skill-detail-box'));
          pulseEquipFlash($('slot-q'));
        }
      });

      const btn2 = document.createElement('button');
      btn2.type = 'button';
      btn2.className = 'px-btn px-btn-water';
      btn2.disabled = state.skills.equip_e === sel.id;
      btn2.textContent = state.skills.equip_e === sel.id ? `Bound to [${k2}]` : `Bind to [${k2}]`;
      btn2.addEventListener('click', () => {
        if (app.engine.equip_skill(sel.id, 1)) {
          app.sound.play('ui_equip');
          refreshBuildModal();
          pulseEquipFlash($('skill-detail-box'));
          pulseEquipFlash($('slot-e'));
        }
      });

      act.appendChild(btn1);
      act.appendChild(btn2);
    }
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
  $('result-title').textContent = victory ? 'DAWN HAS ARRIVED' : 'FALLEN IN MOUNT FUJIKASANE';
  $('result-title').style.color = victory ? '#e8c374' : '#eb5e67';
  $('result-desc').textContent = victory
    ? 'Teoni has been vanquished and sunrise has broken over Mount Fujikasane. Final Selection cleared!'
    : 'HP reached 0 during Final Selection. Save earned progression to SQLite or re-enter the forest at 00:00.';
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
