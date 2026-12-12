// Main Application Controller for Demon Slayer Counterfeit 2.5 (Update 3)
// Direct Login -> Mount Fujikasane Forest, Window-Wide Cursor Tracking, Clean HUD,
// Circular Skill Tree with (i) Tooltips, Pause/Settings Sub-Panel & Clean Cinematic Dialogue

import {
  STAT_CAP,
  STATS_META,
  SKILLS_META,
  SUPPORT_CORPS_PLACEHOLDERS,
  getSkillById,
  getSkillLevel,
  getSkillSpCost,
  getSkillCd,
  getUltDuration,
} from './config.js';
import { KEYBIND_ACTIONS, KeybindManager, formatKeyCode, mouseButtonToCode } from './keybinds.js';
import { AssetManager } from './assets.js';
import { SoundEngine } from './audio.js';
import { DialogueEngine } from './dialogue.js';
import { GameRenderer, VIEW_W, VIEW_H } from './renderer.js';
import { FocusedSenseController } from './focused_sense.js';
import { VECTOR_CATALOG, drawVectorPreview } from './vector_preview.js';

const $ = (id) => document.getElementById(id);
const SETTINGS_STORAGE_KEY = 'dsc_settings_v3';

const DEATH_TIPS = [
  'Watch for the red or amber glint in a demon’s eyes — deflect at the last instant to shatter their posture.',
  'When the Opening Thread appears across a staggered demon’s neck, strike immediately to execute them.',
  'Follow the thin Red Stealth Thread closely from behind; straying off the scent line snaps the thread.',
  'Holding Guard drains posture quickly — crisp timed parries restore rhythm and protect your stance.',
  'Orange eye glints signal heavy attacks that carry devastating posture impact if not deflected cleanly.',
  'Save your progress across the 20 Corps slots before 05:00 — Teoni does not forgive hesitation.',
  'Water Breathing keeps your stamina flowing cleanly; Hinokami Kagura burns fiercely at the cost of poise.',
  'Demons wrapped in violet miasma far outmatch your current strength — rely on parries and executions.',
  'Avoid lingering inside timber shelters for too long; the forest hunts those who hide.',
  'Invest Stat Points in Willpower, Defense, and Agility to survive prolonged duels until sunrise.',
];

// Zero Wind Zone (Tile 3 removed completely)
const TILE_NAMES = {
  0: 'Forest Grass',
  1: 'Solid Obstacle',
  2: 'Frozen Lake (Ice)',
  4: 'Dirt Trail',
  5: 'Timber Interior',
  6: 'Forest River',
  7: 'Wooden Bridge',
  8: 'Rain Puddle',
};

// Deterministic keyboard traversal map for the Circular 2-Branch Breathing Skill Tree (IDs 1..8 only)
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
  keybinds: new KeybindManager(),
  dialogue: null,
  renderer: null,
  focusedSense: null,
  mapInit: null,
  lastState: null,

  view: 'login', // 'login' | 'game'
  buildModalOpen: false,
  pauseModalOpen: false,
  quitConfirmOpen: false,
  bridgeModalOpen: false,
  pauseSubView: 'main', // 'main' | 'slots' | 'guide' | 'settings' | 'dev'
  slotOverwriteConfirmId: null,
  saveSlotsCache: [],
  parryTutorialOpen: false,
  pendingStartupTutorial: false,
  rebinding: null, // { actionId, slot } | null
  rebindCooldownUntil: 0,
  resultShown: false,
  deathOverlayShown: false,
  slotsOpenedFromDeath: false,
  openingDialoguePlayed: false,
  teoniDialoguePlayed: false,
  teoniPhase2DialoguePlayed: false,
  victoryDialoguePlayed: false,
  prevInMap2: false,
  sceneTransitioning: false,
  activeBuildTab: 'stats',
  focusedStatIdx: 0,
  selectedSkillId: 1,
  lastPortraitKey: '',

  // Persisted audio/display settings
  settings: {
    masterVol: 75,
    sfxVol: 65,
    ambienceVol: 70,
    bgmVol: 70,
    muted: false,
    screenShake: true,
    developerMode: false, // [SPRINT 2 - BAB 4]: Default OFF (normal gameplay); ON enables Bab 4 Vector Bridge Puzzle
  },

  // Audio cue transition trackers (zero-allocation state diffs)
  prevWillPower: 0,
  prevRunKills: 0,
  prevGlintIds: new Set(),
  lastAudioCueMs: { blood: 0, glint: 0 },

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
  toastTimers: new Map(),
  silentSaveInFlight: false,
  silentSavePending: false,
  lastSilentSaveMs: 0,
  reducedMotion: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
};

function clearHeldInputs() {
  app.heldCodes.clear();
  app.inputMask = 0;
  app.attackHeld = false;
  app.heavyHeld = false;
  app.guardHeld = false;
}

function loadSettings() {
  try {
    const raw = localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      app.settings = { ...app.settings, ...parsed };
    }
  } catch {
    // Keep defaults cleanly
  }
  applySettings();
}

function saveSettings() {
  try {
    localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(app.settings));
  } catch {
    // Ignore storage quota errors
  }
}

function applySettings() {
  app.sound.setMasterVolume(app.settings.masterVol / 100);
  app.sound.setSfxVolume(app.settings.sfxVol / 100);
  app.sound.setAmbienceVolume((app.settings.ambienceVol ?? 70) / 100);
  app.sound.setBgmVolume((app.settings.bgmVol ?? 70) / 100);
  app.sound.setMuted(app.settings.muted);
  if (app.renderer) {
    app.renderer.screenShakeEnabled = Boolean(app.settings.screenShake);
  }
  syncSettingsControls();
}

function syncSettingsControls() {
  const mSlider = $('opt-master-vol');
  const sSlider = $('opt-sfx-vol');
  const aSlider = $('opt-ambience-vol');
  const bSlider = $('opt-bgm-vol');
  if (mSlider) {
    mSlider.value = String(app.settings.masterVol);
    $('opt-master-val').textContent = `${app.settings.masterVol}%`;
  }
  if (sSlider) {
    sSlider.value = String(app.settings.sfxVol);
    $('opt-sfx-val').textContent = `${app.settings.sfxVol}%`;
  }
  if (aSlider) {
    const amb = Math.max(0, Math.min(100, Number(app.settings.ambienceVol ?? 70)));
    aSlider.value = String(amb);
    $('opt-ambience-val').textContent = `${amb}%`;
  }
  if (bSlider) {
    const bgm = Math.max(0, Math.min(100, Number(app.settings.bgmVol ?? 70)));
    bSlider.value = String(bgm);
    $('opt-bgm-val').textContent = `${bgm}%`;
  }
  const muteBtn = $('opt-mute');
  if (muteBtn) {
    muteBtn.classList.toggle('active', app.settings.muted);
    muteBtn.textContent = app.settings.muted ? 'ON' : 'OFF';
  }
  const shakeBtn = $('btn-opt-shake');
  if (shakeBtn) {
    shakeBtn.classList.toggle('active', app.settings.screenShake);
    shakeBtn.textContent = app.settings.screenShake ? 'ON' : 'OFF';
  }
  const fsBtn = $('btn-opt-fullscreen');
  if (fsBtn) {
    const isFs = Boolean(document.fullscreenElement);
    fsBtn.classList.toggle('active', isFs);
    fsBtn.textContent = isFs ? 'ON' : 'OFF';
  }
  const devModeBtn = $('btn-dev-mode');
  if (devModeBtn) {
    const on = Boolean(app.settings.developerMode);
    devModeBtn.classList.toggle('active', on);
    devModeBtn.textContent = on ? 'ON' : 'OFF';
  }
  const devVecBtn = $('btn-dev-vectors');
  if (devVecBtn) {
    const on = Boolean(app.renderer && app.renderer.showVectors);
    devVecBtn.classList.toggle('active', on);
    devVecBtn.textContent = on ? 'ON' : 'OFF';
  }
}

// ======================== FLOATING (i) HOVER TOOLTIPS (SECTION 4.4) ========================
function hideInfoTooltip() {
  const tip = $('info-tooltip');
  if (tip) tip.classList.add('hidden');
}

function showInfoTooltip(anchorEl, text, subText = '') {
  const tip = $('info-tooltip');
  if (!tip || !anchorEl) return;
  tip.innerHTML = '';
  const main = document.createElement('div');
  main.textContent = text;
  tip.appendChild(main);
  if (subText) {
    const sub = document.createElement('div');
    sub.className = 'tt-sub';
    sub.textContent = subText;
    tip.appendChild(sub);
  }
  tip.classList.remove('hidden');

  const rect = anchorEl.getBoundingClientRect();
  const tw = tip.offsetWidth || 260;
  const th = tip.offsetHeight || 72;
  let left = rect.right + 10;
  if (left + tw > window.innerWidth - 12) {
    left = Math.max(12, rect.left - tw - 10);
  }
  let top = rect.top - 6;
  if (top + th > window.innerHeight - 12) {
    top = Math.max(12, window.innerHeight - th - 12);
  }
  tip.style.left = `${Math.round(left)}px`;
  tip.style.top = `${Math.round(top)}px`;
}

function bindInfoTooltip(badgeEl, text, subText = '') {
  if (!badgeEl) return;
  badgeEl.addEventListener('mouseenter', () => showInfoTooltip(badgeEl, text, subText));
  badgeEl.addEventListener('mouseleave', () => hideInfoTooltip());
  badgeEl.addEventListener('focus', () => showInfoTooltip(badgeEl, text, subText));
  badgeEl.addEventListener('blur', () => hideInfoTooltip());
}

// ======================== INITIALIZATION ========================
async function bootstrap() {
  app.keybinds.load();
  await app.assets.init();
  await app.sound.initManifest();
  app.renderer = new GameRenderer($('game-canvas'), $('overlay-canvas'), app.assets, app.sound);
  await app.renderer.init();
  app.focusedSense = new FocusedSenseController(app.sound);
  loadSettings();

  // Initialize Tanjiro HUD portrait immediately with his Serious expression
  const hudPort = $('hud-portrait');
  if (hudPort) {
    hudPort.src = app.assets.getPortraitUrl('tanjiro', 'serious');
  }

  app.dialogue = new DialogueEngine(app.assets, app.sound, {
    onStart: () => {
      clearHeldInputs();
      // Section 4.5: Smoothly hide ALL background HUD elements whenever dialogue is active!
      const hud = $('hud-layer');
      if (hud) hud.classList.add('hud-hidden-dialogue');
      if (app.engine) app.engine.set_paused(true);
    },
    onComplete: () => {
      // Phase C.4: Keep HUD hidden & engine paused when handing off from Opening Monologue to Startup Parry Tutorial!
      if (app.pendingStartupTutorial) {
        return;
      }
      const hud = $('hud-layer');
      if (hud) hud.classList.remove('hud-hidden-dialogue');
      if (
        app.engine &&
        !app.pauseModalOpen &&
        !app.buildModalOpen &&
        !app.parryTutorialOpen &&
        !app.bridgeModalOpen &&
        !app.resultShown
      ) {
        app.engine.set_paused(false);
      }
    },
  });
  app.dialogue.mount({
    backdrop: $('dialogue-overlay'),
    box: $('dlg-box'),
    portrait: $('dlg-portrait'),
    speaker: $('dlg-speaker'),
    mood: $('dlg-mood'),
    text: $('dlg-text'),
    nextHint: $('dlg-next-hint'),
    skipBar: $('dlg-skip-bar'),
    skipFill: $('dlg-skip-fill'),
  });
  await app.dialogue.initManifest();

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
  const prev = app.toastTimers.get(elId);
  if (prev) clearTimeout(prev);
  const tid = setTimeout(() => {
    if (el.textContent === msg) el.textContent = '';
    app.toastTimers.delete(elId);
  }, 3000);
  app.toastTimers.set(elId, tid);
}

function syncHudKeybindBadges() {
  const charBadge = $('hud-key-char');
  if (charBadge) charBadge.textContent = app.keybinds.getPrimaryLabel('characterMenu');
  const kq = $('key-q');
  if (kq) kq.textContent = app.keybinds.getPrimaryLabel('skill1');
  const ke = $('key-e');
  if (ke) ke.textContent = app.keybinds.getPrimaryLabel('skill2');
  const kr = $('key-r');
  if (kr) kr.textContent = app.keybinds.getPrimaryLabel('ultimate');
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

    ctx.fillStyle = '#181515';
    for (let x = 0; x < W; x += 4) {
      const mh = Math.floor(20 + Math.sin(x * 0.045) * 10 + Math.cos(x * 0.09) * 6);
      ctx.fillRect(x, 96 - mh, 4, mh + 40);
    }

    ctx.fillStyle = '#12100f';
    for (let x = 0; x < W; x += 12) {
      const th = 22 + ((x * 13) % 16);
      const base = 104;
      ctx.fillRect(x + 4, base - th, 4, th);
      ctx.fillRect(x + 2, base - th + 6, 8, th - 6);
      ctx.fillRect(x, base - th + 12, 12, th - 12);
    }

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
    ctx.fillStyle = '#8b6be6';
    for (const vx of [gx - 1, gx + 12, gx + 28, gx + 39]) {
      ctx.fillRect(vx, gy + 4, 2, 11);
    }

    const flick = Math.floor(tSec * 5) % 2;
    for (const lx of [gx - 4, gx + 42]) {
      ctx.fillStyle = '#2d2724';
      ctx.fillRect(lx, 90, 6, 16);
      ctx.fillRect(lx - 1, 88, 8, 2);
      ctx.fillStyle = flick ? '#e8c374' : '#de7535';
      ctx.fillRect(lx + 1, 91, 4, 4);
    }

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

      const syncedKbJson = app.keybinds.load(data.keybinds_json);
      app.engine.set_keybinds_json(syncedKbJson);
      syncHudKeybindBadges();

      app.mapInit = JSON.parse(app.engine.get_map_init_json());
      app.renderer.setMapData(app.mapInit);
      app.sound.setWorldData(app.mapInit);

      app.user = data;
      $('upass').value = '';
      app.sound.play('ui_confirm');

      await runSceneFadeTransition(() => enterMountFujikasane(true));
    } catch (err) {
      errEl.textContent = `Server unreachable: ${err.message}. Start backend via cd server && cargo run.`;
      console.error(err);
    } finally {
      btn.disabled = false;
    }
  });
}

function waitMs(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function nextFrame() {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

// Global Smooth Fade-to-Black Transition Curtain (0 -> 1 -> execute -> 1 -> 0)
async function runSceneFadeTransition(actionFn) {
  if (app.sceneTransitioning) {
    if (typeof actionFn === 'function') await actionFn();
    return;
  }
  const curtain = $('scene-fade-curtain');
  if (!curtain) {
    if (typeof actionFn === 'function') await actionFn();
    return;
  }
  app.sceneTransitioning = true;
  clearHeldInputs();
  curtain.style.transition = 'opacity 320ms ease';
  curtain.classList.add('active');
  await waitMs(340);
  try {
    if (typeof actionFn === 'function') {
      await actionFn();
    }
  } finally {
    await nextFrame();
    await waitMs(65);
    curtain.style.transition = 'opacity 380ms ease';
    curtain.classList.remove('active');
    await waitMs(390);
    app.sceneTransitioning = false;
  }
}

// Instant-black veil reveal used when crossing the Exit Bridge into Map 2
function pulseFadeRevealFromBlack() {
  const curtain = $('scene-fade-curtain');
  if (!curtain || app.sceneTransitioning) return;
  curtain.style.transition = 'none';
  curtain.classList.add('active');
  void curtain.offsetHeight;
  setTimeout(() => {
    curtain.style.transition = 'opacity 420ms ease';
    curtain.classList.remove('active');
  }, 140);
}

function hideDeathOverlay() {
  app.deathOverlayShown = false;
  app.slotsOpenedFromDeath = false;
  const ov = $('death-overlay');
  if (ov) {
    ov.classList.add('hidden');
    ov.classList.remove('revealed');
  }
  const stage = $('game-stage');
  if (stage) stage.classList.remove('death-shake');
}

function showDeathOverlay(state) {
  clearHeldInputs();
  app.deathOverlayShown = true;
  const ov = $('death-overlay');
  if (!ov) return;

  const bossBtn = $('btn-death-boss');
  if (bossBtn) {
    bossBtn.classList.toggle('hidden', !Boolean(state && state.died_during_boss));
  }
  const tipEl = $('death-tip');
  if (tipEl) {
    tipEl.textContent = DEATH_TIPS[Math.floor(Math.random() * DEATH_TIPS.length)];
  }

  ov.classList.remove('hidden', 'revealed');
  void ov.offsetWidth;
  ov.classList.add('revealed');

  // Crisp synchronized impact screen shake + dramatic title reveal SFX
  const stage = $('game-stage');
  if (stage && app.settings.screenShake && !app.reducedMotion) {
    stage.classList.remove('death-shake');
    void stage.offsetWidth;
    stage.classList.add('death-shake');
  }
  app.sound.play('death_title_reveal', 1.0);
}

function reseedEngineRng() {
  if (!app.engine || typeof app.engine.set_rng_seed !== 'function') return;
  const lo = ((Date.now() ^ Math.floor(Math.random() * 0xffffffff)) >>> 0);
  const hi = (Math.floor(Math.random() * 0xffffffff) >>> 0);
  app.engine.set_rng_seed(lo, hi);
}

function enterMountFujikasane(keepSavedPos) {
  app.sound.unlock();
  if (app.dialogue) {
    if (app.dialogue.active) app.dialogue.finish();
    app.dialogue.initManifest();
  }
  closeAllModals(true);
  hideDeathOverlay();
  app.resultShown = false;
  app.openingDialoguePlayed = false;
  app.teoniDialoguePlayed = false;
  app.teoniPhase2DialoguePlayed = false;
  app.victoryDialoguePlayed = false;
  app.prevInMap2 = false;
  clearHeldInputs();

  app.renderer.clearBloodDecals();
  app.renderer.resetLightning();
  if (app.focusedSense) {
    app.focusedSense.cancel();
    app.focusedSense.target = null;
  }
  reseedEngineRng();
  app.engine.start_world(keepSavedPos);
  app.lastState = JSON.parse(app.engine.get_render_state_json());
  app.prevWillPower = Number(app.lastState.will_power || 0);
  app.prevRunKills = Number(app.lastState.run_kills || 0);
  app.prevGlintIds.clear();
  app.sound.resetFootsteps();
  showView('game');
  showToast('hud-toast', 'Mount Fujikasane Forest — 00:00');
  startLoop();

  app.openingDialoguePlayed = true;
  // Phase C.4: Immediately after opening monologue finishes (and BEFORE gameplay HUD fades in),
  // present the clean Parry / Block / Posture Guide Modal so combat flows uninterrupted!
  app.pendingStartupTutorial = true;
  app.dialogue.start('opening', () => {
    app.pendingStartupTutorial = false;
    openParryTutorialModal(true);
  });
}

function restartBeforeBossCheckpoint() {
  if (!app.engine) return;
  app.sound.unlock();
  if (app.dialogue && app.dialogue.active) {
    app.dialogue.finish();
  }
  closeAllModals(true);
  hideDeathOverlay();
  app.resultShown = false;
  app.openingDialoguePlayed = true;
  app.teoniDialoguePlayed = false;
  app.teoniPhase2DialoguePlayed = false;
  app.victoryDialoguePlayed = false;
  app.prevInMap2 = false;
  clearHeldInputs();

  app.renderer.clearBloodDecals();
  app.renderer.resetLightning();
  reseedEngineRng();
  app.engine.restart_before_boss();
  app.lastState = JSON.parse(app.engine.get_render_state_json());
  app.sound.resetFootsteps();
  showView('game');
  showToast('hud-toast', 'Boss Checkpoint — 04:30 (Teoni arrives at 05:00)');
  startLoop();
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
    showToast(toastElId, 'Progress saved.');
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
  app.sound.stopAmbience();
  app.sound.stopBgm();
  app.sound.resetFootsteps();
  if (app.renderer) {
    app.renderer.clearBloodDecals();
    app.renderer.resetLightning();
  }
  if (app.focusedSense) {
    app.focusedSense.cancel();
    app.focusedSense.target = null;
  }
  app.engine = null;
  app.user = null;
  app.lastState = null;
  app.silentSaveInFlight = false;
  app.silentSavePending = false;
  clearHeldInputs();
  closeAllModals(true);
  hideDeathOverlay();
  app.prevInMap2 = false;
  showView('login');
  if (message) $('login-error').textContent = message;
}

// ======================== GAME LOOP (60 FPS) ========================
function startLoop() {
  stopLoop();
  app.lastFrameTime = performance.now();

  const tick = (now) => {
    // Always schedule next frame safely unless explicitly stopped so transient errors never freeze the canvas!
    app.rafId = requestAnimationFrame(tick);

    const dt = Math.min(0.05, Math.max(0.001, (now - app.lastFrameTime) / 1000));
    app.lastFrameTime = now;

    if (app.engine && app.view === 'game') {
      try {
        if (app.lastState) {
          // Unproject screen cursor through active camera zoom (1.15x..1.36x) so aim matches visual cursor accurately!
          const zoom = Math.max(1.0, app.lastState.cam_zoom || 1.0);
          const wx = app.lastState.cam_x + (app.mouseScreen.x - VIEW_W * 0.5) / zoom + VIEW_W * 0.5;
          const wy = app.lastState.cam_y + (app.mouseScreen.y - VIEW_H * 0.5) / zoom + VIEW_H * 0.5;
          app.engine.set_mouse_world(wx, wy);
        }

        app.engine.set_input(app.inputMask);
        app.engine.set_attack_state(app.attackHeld, false);
        app.engine.set_heavy_attack_state(app.heavyHeld, false);
        app.engine.set_guard_state(app.guardHeld, false);
        app.engine.step(dt);

        const state = JSON.parse(app.engine.get_render_state_json());
        app.lastState = state;

        // Immediate SQLite sync whenever a Vector Talisman is collected (records into player_vectors!)
        if (state.talismans_dirty) {
          app.engine.ack_talismans_dirty();
          app.sound.play('talisman_pickup');
          if (app.focusedSense && Array.isArray(state.collected_vectors)) {
            for (const cid of state.collected_vectors) {
              app.focusedSense.clearGuideIfTarget(cid);
            }
          }
          saveToSqlite('hud-toast');
        }

        // [SPRINT 3 - BAB 5]: Coalesced background SQLite sync for weather, enemy battle_logs, catches & Will Power
        if (state.weather_dirty || state.battle_logs_dirty || state.catches_dirty || state.will_power_dirty) {
          app.engine.ack_phase_c_dirty();
          saveToSqliteSilent();
        }

        // Taking damage immediately interrupts Focused Sense and restores normal camera & time!
        if (state.focused_sense_interrupted) {
          app.engine.ack_focused_sense_interrupted();
          if (app.focusedSense) {
            app.focusedSense.cancel();
          }
          showToast('hud-toast', 'Focused Sense disrupted!');
        }

        // Reusable Focused Sense (T) tick using live uncollected world targets (Phase 1.3 one-by-one reveal!)
        let fsData = null;
        if (app.focusedSense) {
          const uncollectedTargets = getUncollectedSenseTargets(state);
          const fsRes = app.focusedSense.update(dt, uncollectedTargets);
          if (fsRes.finishedChannel) {
            app.engine.set_focused_sense_active(false);
            const revealedRaw = app.engine.reveal_next_talisman();
            try {
              const revealed = JSON.parse(revealedRaw || '{}');
              if (revealed && revealed.id) {
                app.focusedSense.setNavigatorTarget({
                  id: revealed.id,
                  x: revealed.x,
                  y: revealed.y,
                  label: `Talisman ${revealed.id}`,
                });
              }
            } catch {
              // Keep existing target fallback cleanly
            }
          }
          fsData = app.focusedSense.getRenderData(app.keybinds);
        }

        const isDead = state.stage_status === 2;
        const modalBlocking = Boolean(
          app.pauseModalOpen ||
          app.buildModalOpen ||
          app.parryTutorialOpen ||
          app.bridgeModalOpen ||
          app.quitConfirmOpen ||
          (app.resultShown && !isDead)
        );
        const dialogueActive = Boolean(app.dialogue && app.dialogue.active);
        const allowLightning = !(modalBlocking || dialogueActive);
        app.sound.playList(state.sfx);

        // Additional Sound Master registry cues derived cleanly from live frame state
        if (Array.isArray(state.blood_events) && state.blood_events.length > 0 && now - app.lastAudioCueMs.blood > 90) {
          app.lastAudioCueMs.blood = now;
          app.sound.play('blood_splatter', 0.85);
        }
        const curWp = Number(state.will_power || 0);
        if (curWp > app.prevWillPower) {
          app.sound.play('will_power_gain', 0.9);
        }
        app.prevWillPower = curWp;
        const curKills = Number(state.run_kills || 0);
        if (curKills > app.prevRunKills) {
          app.sound.play('demon_death_dissolve', 0.85);
        }
        app.prevRunKills = curKills;
        if (Array.isArray(state.demons)) {
          const activeGlints = new Set();
          let newlyGlinted = false;
          for (let i = 0; i < state.demons.length; i++) {
            const dm = state.demons[i];
            if (dm && dm.telegraph_glint > 0) {
              activeGlints.add(dm.id);
              if (!app.prevGlintIds.has(dm.id)) newlyGlinted = true;
            }
          }
          app.prevGlintIds = activeGlints;
          if (newlyGlinted && now - app.lastAudioCueMs.glint > 180) {
            app.lastAudioCueMs.glint = now;
            app.sound.play('demon_eye_glint', 0.78);
          }
        }

        const focusedSenseActive = Boolean(
          state.focused_sense_active || (app.focusedSense && app.focusedSense.isChanneling())
        );

        // Dynamic 2D Stereo Spatial Ambience — keeps running naturally during cinematic death!
        app.sound.updateAmbience(state, dt, {
          paused: modalBlocking,
          focusedSense: focusedSenseActive,
          dialogueActive,
        });

        // Daytime & Boss Fight BGM — smoothly fades out to 0 during death (selectBgmTrackForState returns null)
        app.sound.updateBgm(state, dt, {
          paused: modalBlocking,
          focusedSense: focusedSenseActive,
          dialogueActive,
        });

        // Surface-aware stride-synchronized footsteps + Stealth Thread creep modulation
        app.sound.updateFootsteps(state, dt, {
          paused: modalBlocking || isDead,
          focusedSense: focusedSenseActive,
          dialogueActive,
        });

        // Detect crossing Exit Bridge into Map 2 -> smooth black curtain reveal
        if (!app.prevInMap2 && state.in_map_2) {
          pulseFadeRevealFromBlack();
        }
        app.prevInMap2 = Boolean(state.in_map_2);

        app.renderer.render(state, app.mouseScreen, dt, fsData, allowLightning);
        updateGameHud(state);

        // 30-second Anti-Camping Warning Dialogue (first time camp timer reaches 30s)
        if (
          state.camp_warning_trigger &&
          !app.parryTutorialOpen &&
          app.dialogue &&
          !app.dialogue.active
        ) {
          app.engine.ack_camp_warning();
          app.dialogue.start('camp_warning');
        }

        if (state.boss && !app.teoniDialoguePlayed && app.dialogue && !app.dialogue.active) {
          app.teoniDialoguePlayed = true;
          app.dialogue.start('teoni');
        }

        // Boss Teoni Phase 2 Cinematic Dialogue -> Violent Tremble + Purple Shockwave Transformation!
        if (
          state.teoni_phase2_dialogue_pending &&
          !app.teoniPhase2DialoguePlayed &&
          app.dialogue &&
          !app.dialogue.active
        ) {
          app.teoniPhase2DialoguePlayed = true;
          app.dialogue.start('teoni_phase2', () => {
            if (app.engine && typeof app.engine.start_teoni_phase2_transform === 'function') {
              app.engine.start_teoni_phase2_transform();
            }
          });
        }

        // Victory Dialogue: Trigger when entering 06:00 after defeating Teoni
        if (
          state.stage_status === 0 &&
          state.teoni_defeated &&
          state.clock_hour === 6 &&
          !app.victoryDialoguePlayed &&
          app.dialogue &&
          !app.dialogue.active
        ) {
          app.victoryDialoguePlayed = true;
          app.dialogue.start('victory');
        }

        // Cinematic Death Flow (stage_status === 2): wait 4.0s real-time then slam in "You have been killed."
        if (isDead) {
          if (!app.resultShown) {
            app.resultShown = true;
            clearHeldInputs();
            if (app.dialogue && app.dialogue.active) {
              app.dialogue.finish();
            }
          }
          if (!app.deathOverlayShown && (state.death_timer || 0) >= 3.0) {
            showDeathOverlay(state);
          }
        } else if (state.stage_status === 1 && !app.resultShown) {
          app.resultShown = true;
          if (!app.victoryDialoguePlayed && app.dialogue) {
            app.victoryDialoguePlayed = true;
            app.dialogue.start('victory', () => showResultModal(state));
          } else {
            showResultModal(state);
          }
        }
      } catch (err) {
        console.error('[GameLoop Error]', err);
      }
    }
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

function getUncollectedSenseTargets(state) {
  if (!state || !state.talisman_quest_active || !Array.isArray(state.talismans)) return [];
  return state.talismans
    .filter((t) => !t.collected)
    .map((t) => ({ id: t.id, x: t.x, y: t.y, label: `Talisman ${t.id}` }));
}

function handleExitBridgeInteract(state) {
  if (!app.engine || !state || !state.near_exit_bridge || state.bridge_open || state.in_map_2) {
    return false;
  }
  const count = Array.isArray(state.collected_vectors) ? state.collected_vectors.length : 0;
  if (count < 4) {
    app.sound.play('ui_back');
    showToast('hud-toast', `Collect all 4 Vector Talismans first (${count}/4).`);
    return true;
  }
  if (!app.settings.developerMode) {
    // Developer Mode OFF: immediately dispel mystical fog and persist bridge_open = 1 to SQLite!
    if (app.engine.open_exit_bridge_normal()) {
      showToast('hud-toast', 'The mystical fog parts — cross the Exit Bridge!');
      saveToSqlite('hud-toast');
    }
    return true;
  }
  // Developer Mode ON ([SPRINT 2 - BAB 4]): launch interactive Vector Bridge Seal Modal!
  openVectorBridgeModal();
  return true;
}

function triggerBoundAction(code, isRepeat = false) {
  if (
    !app.engine ||
    app.view !== 'game' ||
    app.buildModalOpen ||
    app.pauseModalOpen ||
    app.parryTutorialOpen ||
    app.bridgeModalOpen ||
    app.resultShown ||
    (app.dialogue && app.dialogue.active)
  ) {
    return;
  }

  const st = app.lastState;
  if (st && st.in_map_2) return;

  // Focused Sense (T) toggle & rhythm lane keys
  if (!isRepeat && app.keybinds.matches('focusedSense', code)) {
    if (!app.focusedSense) return;
    if (app.focusedSense.isChanneling()) {
      app.focusedSense.cancel();
      app.engine.set_focused_sense_active(false);
      app.sound.play('ui_back');
      return;
    }
    if (!st || !st.talisman_quest_active) {
      showToast('hud-toast', 'Focused Sense unlocks at 07:00 during the Talisman Quest.');
      return;
    }
    // Phase 1.3: Strict One-by-One Rule — lock T while a revealed talisman navigator is still active!
    if (st.active_sensed_talisman_id || app.focusedSense.isGuiding()) {
      app.sound.play('ui_back');
      showToast('hud-toast', 'Retrieve the sensed Talisman first before focusing again.');
      return;
    }
    const targets = getUncollectedSenseTargets(st);
    const res = app.focusedSense.toggle(targets);
    if (res.started) {
      clearHeldInputs();
      app.engine.set_focused_sense_active(true);
      app.sound.play('sense_activate');
    } else if (res.reason === 'no_targets') {
      showToast('hud-toast', 'All 4 Talismans collected — follow the arrow to the Exit Bridge!');
    }
    return;
  }

  // While channeling Focused Sense rhythm minigame, route lane keydown cleanly (Tap + Hold Red Pulses!)
  if (app.focusedSense && app.focusedSense.isChanneling()) {
    if (!isRepeat) {
      if (app.keybinds.matches('senseLeft', code)) {
        app.focusedSense.handleLaneDown(0);
        return;
      }
      if (app.keybinds.matches('senseCenter', code)) {
        app.focusedSense.handleLaneDown(1);
        return;
      }
      if (app.keybinds.matches('senseRight', code)) {
        app.focusedSense.handleLaneDown(2);
        return;
      }
    }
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
  if (matchesInteract && !isRepeat && st && st.near_exit_bridge && !st.bridge_open) {
    if (handleExitBridgeInteract(st)) return;
  }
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

  // Section 4.1 #3 & #4: Track cursor across ENTIRE window (hovering HUD corners NEVER freezes aim arrow!)
  // Zero deadzone around Tanjiro's center so cursor moves freely across the player!
  const updateMousePos = (clientX, clientY) => {
    if (app.view !== 'game') return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const nx = (clientX - rect.left) / rect.width;
    const ny = (clientY - rect.top) / rect.height;
    app.mouseScreen.x = Math.max(0, Math.min(VIEW_W, nx * VIEW_W));
    app.mouseScreen.y = Math.max(0, Math.min(VIEW_H, ny * VIEW_H));
  };

  window.addEventListener('mousemove', (e) => updateMousePos(e.clientX, e.clientY), { passive: true });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  window.addEventListener('contextmenu', (e) => {
    if (app.view === 'game' || app.rebinding || performance.now() < app.rebindCooldownUntil) {
      e.preventDefault();
    }
  });

  window.addEventListener('mousedown', (e) => {
    if (app.rebinding) {
      if (e.target && e.target.id === 'btn-kb-reset') return;
      e.preventDefault();
      e.stopPropagation();
      applyRebindCode(mouseButtonToCode(e.button));
      return;
    }
    if (app.parryTutorialOpen) {
      if (e.target && e.target.closest && e.target.closest('#btn-tut-continue')) return;
      const mCode = mouseButtonToCode(e.button);
      if (app.keybinds.matches('blockParry', mCode)) {
        e.preventDefault();
        e.stopPropagation();
        closeParryTutorialModal(true);
      }
      return;
    }
    if (
      app.view !== 'game' ||
      app.buildModalOpen ||
      app.pauseModalOpen ||
      app.quitConfirmOpen ||
      app.bridgeModalOpen ||
      app.resultShown ||
      (app.dialogue && app.dialogue.active)
    ) return;
    // Ignore clicks on actual interactive HUD buttons/controls so attacks never hijack button clicks
    if (e.target && e.target.closest && e.target.closest('button, input, a')) return;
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

    if (app.parryTutorialOpen) {
      if (
        app.keybinds.matches('blockParry', e.code) ||
        e.code === 'Space' ||
        e.code === 'Enter' ||
        e.code === 'Escape'
      ) {
        e.preventDefault();
        e.stopPropagation();
        const triggerImmediateParry = app.keybinds.matches('blockParry', e.code);
        closeParryTutorialModal(triggerImmediateParry);
      }
      return;
    }

    if (e.code === 'Escape' || app.keybinds.matches('pauseMenu', e.code)) {
      e.preventDefault();
      if (app.quitConfirmOpen) {
        closeQuitConfirmModal();
      } else if (app.bridgeModalOpen) {
        closeVectorBridgeModal();
      } else if (app.buildModalOpen) {
        closeBuildModal();
      } else if (app.pauseModalOpen && app.slotsOpenedFromDeath) {
        closePauseModal();
      } else if (!app.resultShown) {
        if (app.pauseModalOpen) {
          if (app.pauseSubView !== 'main') {
            setPauseSubView('main');
          } else {
            closePauseModal();
          }
        } else {
          openPauseModal('main');
        }
      }
      return;
    }

    if (app.keybinds.matches('characterMenu', e.code)) {
      e.preventDefault();
      if (app.pauseModalOpen || app.resultShown) return;
      if (app.buildModalOpen) closeBuildModal();
      else openBuildModal();
      return;
    }

    if (app.buildModalOpen) {
      handleBuildModalKeys(e);
      return;
    }

    if (app.keybinds.matches('vectorDebug', e.code)) {
      e.preventDefault();
      if (!e.repeat) toggleVectorDebug();
      return;
    }

    if (app.pauseModalOpen || app.bridgeModalOpen || app.resultShown) return;

    if (
      e.code === 'Space' ||
      e.code === 'Tab' ||
      e.code === 'F3' ||
      e.code.startsWith('Arrow')
    ) {
      e.preventDefault();
    }

    // While Focused Sense rhythm minigame is active, route lane/cancel keys directly without holding WASD movement!
    if (app.focusedSense && app.focusedSense.isChanneling()) {
      triggerBoundAction(e.code, e.repeat);
      return;
    }

    app.heldCodes.add(e.code);
    recomputeMovementMask();
    triggerBoundAction(e.code, e.repeat);
  });

  window.addEventListener('keyup', (e) => {
    // Phase 1.4: Release tracking for Focused Sense Hold Red Pulses!
    if (app.focusedSense && app.focusedSense.isChanneling()) {
      if (app.keybinds.matches('senseLeft', e.code)) {
        app.focusedSense.handleLaneUp(0);
        return;
      }
      if (app.keybinds.matches('senseCenter', e.code)) {
        app.focusedSense.handleLaneUp(1);
        return;
      }
      if (app.keybinds.matches('senseRight', e.code)) {
        app.focusedSense.handleLaneUp(2);
        return;
      }
    }
    app.heldCodes.delete(e.code);
    recomputeMovementMask();
    if (app.keybinds.matches('lightAttack', e.code)) {
      app.attackHeld = false;
    }
  });

  window.addEventListener('blur', () => {
    clearHeldInputs();
    hideInfoTooltip();
  });

  document.addEventListener('fullscreenchange', () => syncSettingsControls());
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
        }
      } else {
        const meta = getSkillById(app.selectedSkillId);
        if (!meta) return;
        const slot = meta.type === 'ultimate' ? 2 : state.skills.equip_q === meta.id ? 1 : 0;
        if (app.engine.equip_skill(meta.id, slot)) {
          app.sound.play('ui_equip');
          refreshBuildModal();
        }
      }
    }
  }
}

// ======================== CLEAN IN-GAME HUD & TELEMETRY (SECTION 4.2) ========================
// [SPRINT 1 - BAB 3]: Toggle Vector Debug Overlay (moved inside Developer Hub + V/F3 shortcut)
function toggleVectorDebug() {
  app.sound.play('ui_focus');
  app.renderer.showVectors = !app.renderer.showVectors;
  $('math-hud').classList.toggle('hidden', !app.renderer.showVectors);
  syncSettingsControls();
}

function updateGameHud(s) {
  // 1. Top-Left: Tanjiro Dynamic Portrait + Sleek Unbroken Straight Bars (ZERO numbers/percentages!)
  const hpRatio = Math.max(0, Math.min(1, s.hp / Math.max(1, s.max_hp)));
  const spRatio = Math.max(0, Math.min(1, s.sp / Math.max(1, s.max_sp)));
  const ultPct = Math.max(0, Math.min(100, s.ult));
  const expPct = Math.max(0, Math.min(100, (s.player_exp / Math.max(1, s.exp_to_next)) * 100));

  const pEmotion = hpRatio < 0.30
    ? 'panic_heavy'
    : (s.hinokami_timer > 0 || s.constant_flux_timer > 0)
      ? 'determined_smile'
      : 'serious';
  if (app.lastPortraitKey !== pEmotion) {
    app.lastPortraitKey = pEmotion;
    const pEl = $('hud-portrait');
    if (pEl) pEl.src = app.assets.getPortraitUrl('tanjiro', pEmotion);
  }

  $('hud-hp-fill').style.width = `${(hpRatio * 100).toFixed(1)}%`;
  $('hud-sp-fill').style.width = `${(spRatio * 100).toFixed(1)}%`;

  const ultFill = $('hud-ult-fill');
  if (s.hinokami_timer > 0) {
    const hMax = Math.max(1, s.hinokami_max_duration || 8.0);
    ultFill.style.width = `${Math.max(0, Math.min(100, (s.hinokami_timer / hMax) * 100)).toFixed(1)}%`;
    ultFill.className = 'sleek-fill fill-ult sun-active';
  } else if (s.constant_flux_timer > 0) {
    const cMax = Math.max(1, s.constant_flux_max_duration || 5.0);
    ultFill.style.width = `${Math.max(0, Math.min(100, (s.constant_flux_timer / cMax) * 100)).toFixed(1)}%`;
    ultFill.className = 'sleek-fill fill-ult flux-active';
  } else {
    ultFill.style.width = `${ultPct.toFixed(1)}%`;
    ultFill.className = `sleek-fill fill-ult ${ultPct >= 100 ? 'ready' : ''}`;
  }

  // Unspent Stat / Skill points compact indicator on left Skills button
  const unspent = s.stat_points + s.skill_points;
  const ptsEl = $('hud-pts-alert');
  ptsEl.classList.toggle('hidden', unspent === 0);
  if (unspent > 0) {
    ptsEl.textContent = `+${unspent}`;
  }

  // 2. Minimap (WASD movement triangle) + Clean HH:MM Clock on Right + Concise Objective Underneath
  app.renderer.renderMinimap($('minimap-canvas'), s);
  const hh = String(s.clock_hour).padStart(2, '0');
  const mm = String(s.clock_min).padStart(2, '0');
  $('hud-clock').textContent = `${hh}:${mm}`;

  const objEl = $('hud-objective');
  if (objEl.textContent !== s.objective) {
    objEl.textContent = s.objective;
  }

  // Phase 1.3: Slow-blinking yellow hint beneath 07:00 Talisman objective whenever T is ready to use!
  const senseHintEl = $('hud-sense-hint');
  if (senseHintEl) {
    const collectedCount = Array.isArray(s.collected_vectors) ? s.collected_vectors.length : 0;
    const channeling = Boolean(app.focusedSense && app.focusedSense.isChanneling());
    const guiding = Boolean(s.active_sensed_talisman_id || (app.focusedSense && app.focusedSense.isGuiding()));
    const showHint = Boolean(s.talisman_quest_active && !s.in_map_2 && collectedCount < 4 && !channeling && !guiding);
    senseHintEl.classList.toggle('hidden', !showHint);
    if (showHint) {
      const k = app.keybinds.getPrimaryLabel('focusedSense') || 'T';
      const txt = `Press (${k}) to Focus your Sense.`;
      if (senseHintEl.textContent !== txt) senseHintEl.textContent = txt;
    }
  }

  // 3. Full-Width Bottom XP Edge Bar + Integrated LVL Badge
  $('hud-exp-fill').style.width = `${expPct.toFixed(1)}%`;
  $('hud-lvl').textContent = `${s.player_level}`;

  // 4. Alerts, Level-Up Banner, Boss Bar, Post-Teoni Save Recommendation & Map 2 Controls
  const hudLayer = $('hud-layer');
  if (hudLayer) {
    hudLayer.classList.toggle('hud-hidden-map2', !!s.in_map_2);
    hudLayer.classList.toggle('hidden', s.stage_status === 2);
  }
  const map2Wrap = $('map2-return-wrap');
  if (map2Wrap) map2Wrap.classList.toggle('hidden', !s.in_map_2);
  const saveBanner = $('teoni-save-banner');
  if (saveBanner) saveBanner.classList.toggle('hidden', !(s.teoni_save_prompt_timer > 0) || !!s.in_map_2);

  $('hud-spotted-badge').classList.toggle('hidden', !s.is_spotted);
  $('level-up-toast').classList.toggle('hidden', s.level_up_banner <= 0);
  $('boss-banner').classList.toggle('hidden', !(s.boss_banner > 0));

  const bossHud = $('boss-hud');
  if (s.boss) {
    bossHud.classList.remove('hidden');
    $('boss-name').textContent = s.boss.name || 'Teoni';
    const bhp = Math.max(0, Math.min(100, (s.boss.hp / Math.max(1, s.boss.max_hp)) * 100));
    const bpos = Math.max(0, Math.min(100, (s.boss.posture / Math.max(1, s.boss.max_posture)) * 100));
    const hpFill = $('boss-hp-fill');
    hpFill.style.width = `${bhp.toFixed(1)}%`;
    hpFill.classList.toggle('phase2', (s.boss.phase || 1) >= 2);
    const posFill = $('boss-posture-fill');
    if (posFill) {
      posFill.style.width = `${bpos.toFixed(1)}%`;
      posFill.classList.toggle('broken', Boolean(s.boss.stunned));
    }
  } else {
    bossHud.classList.add('hidden');
  }

  const strHud = $('struggle-hud');
  if (s.struggle && s.struggle.active) {
    strHud.classList.remove('hidden');
    const pct = Math.max(0, Math.min(100, s.struggle.progress * 100));
    $('struggle-fill').style.width = `${pct.toFixed(1)}%`;
  } else {
    strHud.classList.add('hidden');
  }

  // 5. Bottom-Right Skill Action Slots (1, 2, R ONLY — Dash icon removed!)
  const fluxActive = s.constant_flux_timer > 0;
  const sunActive = s.hinokami_timer > 0;
  updateSkillSlotUI('q', s.skills.equip_q, s.cd_q, s.sp, false, s.ult, sunActive, fluxActive, s.skills);
  updateSkillSlotUI('e', s.skills.equip_e, s.cd_e, s.sp, false, s.ult, sunActive, fluxActive, s.skills);
  updateSkillSlotUI('r', s.skills.equip_r, s.cd_r || 0, s.sp, true, s.ult, sunActive, fluxActive, s.skills);

  // 6. Toggleable Chapter 3 Vector Telemetry Slate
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
  if (!el) return;
  if (cd > 0.05) {
    el.classList.remove('hidden');
    el.textContent = cd.toFixed(1);
  } else {
    el.classList.add('hidden');
  }
}

function updateSkillSlotUI(key, skillId, cd, sp, isUlt, ultVal, hinokamiActive, fluxActive, skillsState) {
  const iconEl = $(`icon-${key}`);
  const labelEl = $(`label-${key}`);
  const costEl = $(`cost-${key}`);
  const slotEl = $(`slot-${key}`);
  const cdEl = $(`cd-${key}`);

  slotEl.classList.toggle('hinokami-active', isUlt && hinokamiActive);
  slotEl.classList.toggle('flux-active', isUlt && fluxActive);
  slotEl.classList.toggle('sun-morphed', Boolean(hinokamiActive && !isUlt && skillId));

  const meta = skillId ? getSkillById(skillId) : null;
  if (!meta) {
    iconEl.style.visibility = 'hidden';
    labelEl.textContent = isUlt ? 'NONE' : 'EMPTY';
    if (!isUlt && costEl) costEl.textContent = '';
    slotEl.classList.remove('ult-ready', 'sun-morphed', 'flux-active', 'hinokami-active');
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
    const ready = ultVal >= 100 && cd <= 0.05 && !hinokamiActive && !fluxActive;
    slotEl.classList.toggle('ult-ready', ready);
    if (hinokamiActive) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = 'SUN';
    } else if (fluxActive) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = 'FLUX';
    } else if (cd > 0.05) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = cd.toFixed(1);
    } else if (ultVal < 100) {
      cdEl.classList.remove('hidden');
      cdEl.textContent = `${Math.floor(ultVal)}%`;
    } else {
      cdEl.classList.add('hidden');
    }
  } else {
    const lv = getSkillLevel(skillsState, meta.id) || 1;
    const spCost = getSkillSpCost(meta, lv);
    if (costEl) {
      costEl.textContent = `${spCost}`;
      costEl.style.color = sp >= spCost ? (isMorphed ? '#ff9e3b' : '#3eb8de') : '#eb5e67';
    }
    updateSlotCooldown(`cd-${key}`, cd);
  }
}

// ======================== MODALS (CHARACTER/SKILLS, PAUSE & SETTINGS, RESULT) ========================
function wireHudAndModalEvents() {
  $('hud-btn-build').addEventListener('click', () => openBuildModal());
  // Phase 3.3: Top-Right Save button acts strictly as a direct shortcut opening the Save modal
  $('hud-btn-save').addEventListener('click', () => {
    if (
      !app.engine ||
      app.buildModalOpen ||
      app.quitConfirmOpen ||
      app.bridgeModalOpen ||
      app.parryTutorialOpen ||
      app.resultShown ||
      (app.dialogue && app.dialogue.active)
    ) return;
    openPauseModal('slots');
  });
  $('hud-btn-menu').addEventListener('click', () => openPauseModal('main'));

  $('slot-q').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(0));
  $('slot-e').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(1));
  $('slot-r').addEventListener('click', () => app.engine && app.engine.trigger_skill_slot(2));

  // Support Tab Will Power concise `(i)` tooltip (Phase 3.3)
  bindInfoTooltip($('wp-info-badge'), 'Execute demons to gain Will Power.');

  // Character & Circular Skill Tree modal
  $('btn-close-build').addEventListener('click', () => closeBuildModal());
  document.querySelectorAll('#build-modal .folder-tab').forEach((btn) => {
    btn.addEventListener('click', () => switchBuildTab(btn.dataset.tab));
  });

  // Pause Menu (Order: Resume, Save / Load, Guide Book, Settings, Developer, Quit)
  $('btn-resume').addEventListener('click', () => closePauseModal());
  $('btn-pause-slots').addEventListener('click', () => setPauseSubView('slots'));
  $('btn-slots-back').addEventListener('click', () => {
    if (app.slotsOpenedFromDeath) {
      closePauseModal();
    } else {
      setPauseSubView('main');
    }
  });
  $('btn-pause-guide').addEventListener('click', () => setPauseSubView('guide'));
  $('btn-guide-back').addEventListener('click', () => setPauseSubView('main'));
  $('btn-pause-settings').addEventListener('click', () => setPauseSubView('settings'));
  $('btn-settings-back').addEventListener('click', () => setPauseSubView('main'));
  $('btn-pause-dev').addEventListener('click', () => setPauseSubView('dev'));
  $('btn-dev-back').addEventListener('click', () => setPauseSubView('main'));
  $('btn-pause-logout').addEventListener('click', () => openQuitConfirmModal());

  // Quit Confirmation Modal (Phase 3.3)
  $('btn-quit-cancel').addEventListener('click', () => closeQuitConfirmModal());
  $('btn-quit-confirm').addEventListener('click', async () => {
    closeQuitConfirmModal(true);
    await runSceneFadeTransition(() => signOutToLogin(''));
  });

  // Footer Reset Confirmation (Save Modal Footer)
  $('btn-reset-arm').addEventListener('click', () => {
    app.sound.play('ui_focus');
    $('btn-reset-arm').classList.add('hidden');
    $('reset-confirm-box').classList.remove('hidden');
  });
  $('btn-reset-cancel').addEventListener('click', () => {
    app.sound.play('ui_back');
    $('reset-confirm-box').classList.add('hidden');
    $('btn-reset-arm').classList.remove('hidden');
  });
  $('btn-reset-confirm').addEventListener('click', async () => {
    await performActiveRunReset();
  });

  // Developer Hub Events ([SPRINT 1/2/3] Academic & Debug Controls)
  wireDeveloperHubEvents();

  // First-Time Interactive Parry Tutorial Modal
  const tutBtn = $('btn-tut-continue');
  if (tutBtn) {
    tutBtn.addEventListener('click', () => closeParryTutorialModal(false));
  }

  // Settings Sub-Panel Controls (Audio Sliders, Mute, Fullscreen, Screen Shake, Keybinds)
  $('opt-master-vol').addEventListener('input', (e) => {
    app.sound.unlock();
    app.settings.masterVol = Number(e.target.value);
    applySettings();
    saveSettings();
  });
  $('opt-sfx-vol').addEventListener('input', (e) => {
    app.sound.unlock();
    app.settings.sfxVol = Number(e.target.value);
    applySettings();
    saveSettings();
  });
  const ambSlider = $('opt-ambience-vol');
  if (ambSlider) {
    ambSlider.addEventListener('input', (e) => {
      app.sound.unlock();
      app.settings.ambienceVol = Number(e.target.value);
      applySettings();
      saveSettings();
    });
  }
  const bgmSlider = $('opt-bgm-vol');
  if (bgmSlider) {
    bgmSlider.addEventListener('input', (e) => {
      app.sound.unlock();
      app.settings.bgmVol = Number(e.target.value);
      applySettings();
      saveSettings();
    });
  }
  const openStudio = () => {
    app.sound.play('ui_confirm');
    window.open('/studio/', '_blank', 'noopener');
  };
  const btnSettingsStudio = $('btn-settings-open-studio');
  if (btnSettingsStudio) btnSettingsStudio.addEventListener('click', openStudio);
  const btnDevStudio = $('btn-dev-open-studio');
  if (btnDevStudio) btnDevStudio.addEventListener('click', openStudio);

  // Hot-reload Sound Master manifest cleanly whenever returning from /studio/ tab
  window.addEventListener('focus', () => {
    app.sound.reloadManifest();
  });
  $('opt-mute').addEventListener('click', () => {
    app.sound.unlock();
    app.settings.muted = !app.settings.muted;
    applySettings();
    saveSettings();
    if (!app.settings.muted) app.sound.play('ui_focus');
  });
  $('btn-opt-fullscreen').addEventListener('click', async () => {
    app.sound.play('ui_focus');
    try {
      if (!document.fullscreenElement) {
        await document.documentElement.requestFullscreen();
      } else {
        await document.exitFullscreen();
      }
    } catch {
      // Ignore fullscreen permission rejections
    }
    syncSettingsControls();
  });
  $('btn-opt-shake').addEventListener('click', () => {
    app.sound.play('ui_focus');
    app.settings.screenShake = !app.settings.screenShake;
    applySettings();
    saveSettings();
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

  // Victory Summary modal
  $('btn-res-boss-checkpoint').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    runSceneFadeTransition(() => restartBeforeBossCheckpoint());
  });
  $('btn-res-retry').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    runSceneFadeTransition(() => enterMountFujikasane(false));
  });
  $('btn-res-save-logout').addEventListener('click', async () => {
    await saveToSqlite('res-msg');
    await runSceneFadeTransition(() => signOutToLogin(''));
  });

  // Cinematic In-World Death Overlay plain-text options
  document.querySelectorAll('.death-text-btn').forEach((btn) => {
    btn.addEventListener('mouseenter', () => app.sound.play('ui_focus'));
  });
  $('btn-death-restart').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    runSceneFadeTransition(() => enterMountFujikasane(false));
  });
  $('btn-death-boss').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    runSceneFadeTransition(() => restartBeforeBossCheckpoint());
  });
  $('btn-death-load').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    app.slotsOpenedFromDeath = true;
    openPauseModal('slots');
  });
  $('btn-death-quit').addEventListener('click', () => {
    app.sound.play('ui_confirm');
    runSceneFadeTransition(() => signOutToLogin(''));
  });
}

function setPauseSubView(subView) {
  cancelRebind();
  if (app.pauseSubView !== subView) {
    app.sound.play('ui_focus');
  }
  app.pauseSubView = subView;
  app.slotOverwriteConfirmId = null;
  $('pause-view-main').classList.toggle('hidden', subView !== 'main');
  $('pause-view-slots').classList.toggle('hidden', subView !== 'slots');
  $('pause-view-guide').classList.toggle('hidden', subView !== 'guide');
  $('pause-view-settings').classList.toggle('hidden', subView !== 'settings');
  $('pause-view-dev').classList.toggle('hidden', subView !== 'dev');
  if (subView === 'settings') {
    syncSettingsControls();
    renderKeybindsList();
  } else if (subView === 'guide') {
    renderGuideBook();
  } else if (subView === 'slots') {
    $('reset-confirm-box').classList.add('hidden');
    $('btn-reset-arm').classList.remove('hidden');
    $('slots-status-msg').textContent = '';
    fetchAndRenderSaveSlots();
  } else if (subView === 'dev') {
    syncSettingsControls();
    refreshDeveloperHub();
  }
}

// ======================== 20-SLOT SAVE / LOAD & FOOTER RESET (PHASE 3.3) ========================

function formatRealTimestamp(date = new Date()) {
  const pad = (n) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

async function fetchAndRenderSaveSlots() {
  const list = $('save-slots-list');
  if (!list) return;
  try {
    const resp = await fetch('/api/slots');
    if (resp.status === 401) {
      await signOutToLogin('Session expired. Please sign in again.');
      return;
    }
    if (!resp.ok) {
      showToast('slots-status-msg', 'Failed to load save slots.', true);
      return;
    }
    app.saveSlotsCache = await resp.json();
    renderSaveSlotsList();
  } catch (err) {
    showToast('slots-status-msg', `Network error: ${err.message}`, true);
  }
}

function renderSaveSlotsList() {
  const list = $('save-slots-list');
  if (!list) return;
  list.innerHTML = '';

  for (const slot of app.saveSlotsCache) {
    const slotStr = String(slot.slot_id).padStart(2, '0');
    const card = document.createElement('div');
    card.className = `slot-card ${slot.occupied ? 'occupied' : 'empty'}`;
    const confirmingOverwrite = app.slotOverwriteConfirmId === slot.slot_id;

    const metaHtml = slot.occupied
      ? `
        <div class="slot-title-row">
          <span class="slot-loc">${slot.location_name || 'Mount Fujikasane Forest'}</span>
          <span class="slot-clock">${slot.ingame_time || '00:00'}</span>
        </div>
        <div class="slot-obj">${slot.objective || 'Survive until dawn'}</div>
        <div class="slot-time">Saved: ${slot.saved_at || '-'}</div>
      `
      : `
        <div class="slot-title-row">
          <span class="slot-loc">Empty Slot</span>
        </div>
        <div class="slot-obj">Available for saving your current Mount Fujikasane run.</div>
      `;

    const saveLabel = slot.occupied ? (confirmingOverwrite ? 'Confirm Overwrite' : 'Overwrite') : 'Save';
    const saveClass = confirmingOverwrite ? 'px-btn px-btn-crimson' : 'px-btn px-btn-jade';

    card.innerHTML = `
      <div class="slot-num">#${slotStr}</div>
      <div class="slot-meta">${metaHtml}</div>
      <div class="slot-actions">
        <button type="button" class="${saveClass}" data-action="save">${saveLabel}</button>
        <button type="button" class="px-btn px-btn-water" data-action="load" ${slot.occupied ? '' : 'disabled'}>Load</button>
        <button type="button" class="px-btn" data-action="delete" ${slot.occupied ? '' : 'disabled'}>Delete</button>
      </div>
    `;

    card.querySelector('[data-action="save"]').addEventListener('click', async () => {
      if (slot.occupied && app.slotOverwriteConfirmId !== slot.slot_id) {
        app.slotOverwriteConfirmId = slot.slot_id;
        app.sound.play('ui_focus');
        renderSaveSlotsList();
        return;
      }
      app.slotOverwriteConfirmId = null;
      await handleSaveSlot(slot.slot_id);
    });
    card.querySelector('[data-action="load"]').addEventListener('click', async () => {
      if (!slot.occupied) return;
      await handleLoadSlot(slot.slot_id);
    });
    card.querySelector('[data-action="delete"]').addEventListener('click', async () => {
      if (!slot.occupied) return;
      await handleDeleteSlot(slot.slot_id);
    });

    list.appendChild(card);
  }
}

async function handleSaveSlot(slotId) {
  if (!app.engine) return;
  try {
    app.engine.set_keybinds_json(app.keybinds.exportJson());
    const state = JSON.parse(app.engine.get_render_state_json());
    const snapshotJson = app.engine.get_slot_snapshot_json();
    const hh = String(state.clock_hour).padStart(2, '0');
    const mm = String(state.clock_min).padStart(2, '0');
    const resp = await fetch('/api/slots/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        slot_id: slotId,
        location_name: state.location_name || 'Mount Fujikasane Forest',
        ingame_time: `${hh}:${mm}`,
        objective: state.objective || 'Survive until dawn',
        saved_at: formatRealTimestamp(),
        snapshot_json: snapshotJson,
      }),
    });
    if (resp.status === 401) {
      await signOutToLogin('Session expired. Please sign in again.');
      return;
    }
    if (!resp.ok) {
      const err = await resp.json().catch(() => ({}));
      showToast('slots-status-msg', err.error || `Failed to save Slot #${slotId}.`, true);
      return;
    }
    app.sound.play('ui_confirm');
    showToast('slots-status-msg', `Saved to Slot #${String(slotId).padStart(2, '0')}.`);
    await fetchAndRenderSaveSlots();
  } catch (err) {
    showToast('slots-status-msg', `Network error: ${err.message}`, true);
  }
}

async function handleLoadSlot(slotId) {
  if (!app.engine) return;
  try {
    const resp = await fetch('/api/slots/load', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ slot_id: slotId }),
    });
    if (resp.status === 401) {
      await signOutToLogin('Session expired. Please sign in again.');
      return;
    }
    if (!resp.ok) {
      const err = await resp.json().catch(() => ({}));
      showToast('slots-status-msg', err.error || `Failed to load Slot #${slotId}.`, true);
      return;
    }
    const loaded = await resp.json();
    await runSceneFadeTransition(() => {
      const ok = app.engine.load_slot_snapshot_json(loaded.snapshot_json);
      if (!ok) {
        showToast('slots-status-msg', `Slot #${slotId} snapshot could not be restored.`, true);
        return;
      }
      app.renderer.clearBloodDecals();
      app.renderer.resetLightning();
      if (app.focusedSense) {
        app.focusedSense.cancel();
        app.focusedSense.target = null;
      }
      hideDeathOverlay();
      app.resultShown = false;
      app.teoniDialoguePlayed = false;
      app.teoniPhase2DialoguePlayed = false;
      app.victoryDialoguePlayed = false;
      app.sound.resetFootsteps();
      app.lastState = JSON.parse(app.engine.get_render_state_json());
      app.prevInMap2 = Boolean(app.lastState.in_map_2);
      updateGameHud(app.lastState);
      app.sound.play('ui_confirm');
      closePauseModal();
      showToast('hud-toast', `Loaded Slot #${String(slotId).padStart(2, '0')} (${loaded.location_name} · ${loaded.ingame_time})`);
    });
  } catch (err) {
    showToast('slots-status-msg', `Network error: ${err.message}`, true);
  }
}

async function handleDeleteSlot(slotId) {
  try {
    const resp = await fetch(`/api/slots/${slotId}`, { method: 'DELETE' });
    if (resp.status === 401) {
      await signOutToLogin('Session expired. Please sign in again.');
      return;
    }
    if (!resp.ok) {
      showToast('slots-status-msg', `Failed to delete Slot #${slotId}.`, true);
      return;
    }
    app.sound.play('ui_back');
    showToast('slots-status-msg', `Cleared Slot #${String(slotId).padStart(2, '0')}.`);
    await fetchAndRenderSaveSlots();
  } catch (err) {
    showToast('slots-status-msg', `Network error: ${err.message}`, true);
  }
}

async function performActiveRunReset() {
  if (!app.engine) return;
  await runSceneFadeTransition(async () => {
    $('reset-confirm-box').classList.add('hidden');
    $('btn-reset-arm').classList.remove('hidden');
    reseedEngineRng();
    app.engine.reset_new_run();
    app.renderer.clearBloodDecals();
    app.renderer.resetLightning();
    if (app.focusedSense) {
      app.focusedSense.cancel();
      app.focusedSense.target = null;
    }
    hideDeathOverlay();
    app.resultShown = false;
    app.teoniDialoguePlayed = false;
    app.teoniPhase2DialoguePlayed = false;
    app.victoryDialoguePlayed = false;
    app.prevInMap2 = false;
    app.sound.resetFootsteps();
    // Sync reset active state to player_saves (20 save slots remain completely untouched!)
    try {
      const payload = JSON.parse(app.engine.get_save_payload_json());
      payload.replace_collections = true;
      await fetch('/api/save', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
    } catch {
      // Active reset still proceeds cleanly even if offline
    }
    app.lastState = JSON.parse(app.engine.get_render_state_json());
    updateGameHud(app.lastState);
    app.sound.play('ui_confirm');
    closePauseModal();
    showToast('hud-toast', 'Active playthrough reset to 00:00 (Save slots preserved).');
  });
}

// ======================== DEVELOPER HUB ([SPRINT 1 / 2 / 3] DIAGNOSTICS) ========================
const WEATHER_NAMES = ['Clear', 'Foggy', 'Rain'];

function wireDeveloperHubEvents() {
  $('btn-dev-mode').addEventListener('click', () => {
    app.sound.play('ui_focus');
    app.settings.developerMode = !app.settings.developerMode;
    saveSettings();
    syncSettingsControls();
    showToast('dev-status-msg', `Developer Mode ${app.settings.developerMode ? 'ON (Bab 4 Vector Bridge Puzzle enabled)' : 'OFF (Normal gameplay)'}.`);
  });

  $('btn-dev-vectors').addEventListener('click', () => toggleVectorDebug());

  // [SPRINT 2 - BAB 4]: Quest & Bridge Shortcuts
  $('btn-dev-collect-talismans').addEventListener('click', async () => {
    if (!app.engine) return;
    app.engine.dev_collect_all_talismans();
    app.sound.play('ui_upgrade');
    refreshDeveloperHub();
    await saveToSqlite('dev-status-msg');
  });
  $('btn-dev-skip-0700').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_skip_to_0700();
    app.lastState = JSON.parse(app.engine.get_render_state_json());
    updateGameHud(app.lastState);
    refreshDeveloperHub();
    showToast('dev-status-msg', 'Clock jumped to 07:00 — 4 Talismans spawned across the forest.');
  });
  const btnSkip1800 = $('btn-dev-skip-1800');
  if (btnSkip1800) {
    btnSkip1800.addEventListener('click', () => {
      if (!app.engine) return;
      app.engine.dev_skip_to_1800();
      app.lastState = JSON.parse(app.engine.get_render_state_json());
      updateGameHud(app.lastState);
      refreshDeveloperHub();
      showToast('dev-status-msg', 'Clock jumped to 18:00 — Nightfall Swarm active!');
    });
  }
  const btnMap2Return = $('btn-map2-return');
  if (btnMap2Return) {
    btnMap2Return.addEventListener('click', () => {
      if (!app.engine) return;
      runSceneFadeTransition(() => {
        app.engine.exit_map_2_to_forest();
        app.prevInMap2 = false;
        app.sound.play('ui_back');
      });
    });
  }

  // [SPRINT 2 - BAB 4]: Vector Bridge Seal Modal events (Developer Mode ON)
  wireVectorBridgeModalEvents();
  $('btn-dev-tp-bridge').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_teleport_exit_bridge();
    app.lastState = JSON.parse(app.engine.get_render_state_json());
    refreshDeveloperHub();
    showToast('dev-status-msg', 'Teleported to Exit Bridgehead.');
  });
  $('btn-dev-reset-bridge').addEventListener('click', async () => {
    if (!app.engine) return;
    app.engine.dev_reset_bridge_seal();
    app.sound.play('ui_back');
    refreshDeveloperHub();
    const payload = JSON.parse(app.engine.get_save_payload_json());
    payload.replace_collections = true;
    await fetch('/api/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    }).catch(() => {});
    showToast('dev-status-msg', 'Bridge seal and talisman inventory reset.');
  });

  // [SPRINT 3 - BAB 5]: Weather Markov Controls
  $('btn-dev-adv-weather').addEventListener('click', async () => {
    if (!app.engine) return;
    const w = app.engine.dev_advance_weather();
    app.sound.play('ui_focus');
    refreshDeveloperHub();
    await saveToSqlite('dev-status-msg');
    showToast('dev-status-msg', `Markov Weather Step -> ${WEATHER_NAMES[w] || 'Clear'} (${w}).`);
  });
  $('btn-dev-w-clear').addEventListener('click', async () => {
    if (!app.engine) return;
    app.engine.dev_set_weather(0);
    refreshDeveloperHub();
    await saveToSqlite('dev-status-msg');
  });
  $('btn-dev-w-foggy').addEventListener('click', async () => {
    if (!app.engine) return;
    app.engine.dev_set_weather(1);
    refreshDeveloperHub();
    await saveToSqlite('dev-status-msg');
  });
  $('btn-dev-w-rain').addEventListener('click', async () => {
    if (!app.engine) return;
    app.engine.dev_set_weather(2);
    refreshDeveloperHub();
    await saveToSqlite('dev-status-msg');
  });

  // [SPRINT 3 - BAB 5]: Enemy Markov, Stationary, Battle Logs & Hybrid Capture Verifiers
  $('btn-dev-step-enemy').addEventListener('click', () => {
    if (!app.engine) return;
    const step = JSON.parse(app.engine.dev_step_enemy_markov());
    app.sound.play('ui_focus');
    refreshDeveloperHub();
    $('dev-markov-log-out').textContent =
      `Turn #${step.turn_no}: sampled=${step.enemy_action.toUpperCase()} (P_atk=${(step.prob_attack * 100).toFixed(1)}%, P_def=${(step.prob_defend * 100).toFixed(1)}%)`;
  });
  $('btn-dev-stationary').addEventListener('click', () => {
    if (!app.engine) return;
    const res = JSON.parse(app.engine.dev_compute_stationary_json());
    app.sound.play('ui_confirm');
    $('dev-stationary-out').textContent =
      `π = [${res.pi[0].toFixed(4)}, ${res.pi[1].toFixed(4)}] · Pπ = [${res.p_pi[0].toFixed(4)}, ${res.p_pi[1].toFixed(4)}] · |Pπ - π| = ${res.max_diff.toExponential(2)}`;
  });
  $('btn-dev-log-turn').addEventListener('click', async () => {
    if (!app.engine) return;
    const diag = JSON.parse(app.engine.dev_get_diagnostics_json());
    const turnNo = Math.max(1, diag.dev_battle_turn || 1);
    const body = JSON.stringify({
      battle_id: 'dev_markov_duel',
      turn_no: turnNo,
      enemy_action: diag.enemy_last_action || 'attack',
      prob_attack: diag.enemy_probs[0],
      prob_defend: diag.enemy_probs[1],
    });
    try {
      const r1 = await fetch('/api/battle_logs', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body });
      const d1 = await r1.json();
      // Send identical (battle_id, turn_no) a second time to verify UNIQUE constraint idempotency!
      const r2 = await fetch('/api/battle_logs', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body });
      const d2 = await r2.json();
      app.sound.play('ui_confirm');
      $('dev-markov-log-out').textContent =
        `SQLite battle_logs (battle="dev_markov_duel", turn=${turnNo}): 1st insert=${d1.inserted}, duplicate retry insert=${d2.inserted} (total rows=${d2.total_logs}).`;
    } catch (err) {
      showToast('dev-status-msg', `Battle log check failed: ${err.message}`, true);
    }
  });
  $('btn-dev-test-capture').addEventListener('click', async () => {
    if (!app.engine) return;
    const highHpOk = app.engine.dev_test_capture_check(1, 60.0, 100.0); // > 50% -> must be FALSE
    const lowHpOk = app.engine.dev_test_capture_check(1, 45.0, 100.0);  // <= 50% -> must be TRUE
    let dbMsg = '';
    if (lowHpOk) {
      try {
        const r = await fetch('/api/catches', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ catch_id: 1 }),
        });
        const d = await r.json();
        dbMsg = ` · SQLite player_catches=[${(d.catches || []).join(', ')}]`;
      } catch {
        dbMsg = ' · (offline)';
      }
    }
    refreshDeveloperHub();
    $('dev-markov-log-out').textContent =
      `Capture Rule Check: HP 60/100 (>50%) -> ${highHpOk ? 'ACCEPTED' : 'REJECTED'} | HP 45/100 (<=50%) -> ${lowHpOk ? 'CAPTURED (id=1)' : 'REJECTED'}${dbMsg}`;
  });

  // Progression, Boss Teoni, Will Power & Supports Debug
  $('btn-dev-jump-teoni').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_jump_to_teoni();
    app.lastState = JSON.parse(app.engine.get_render_state_json());
    updateGameHud(app.lastState);
    refreshDeveloperHub();
    showToast('dev-status-msg', 'Jumped to 05:00 — Boss Teoni spawned.');
  });
  $('btn-dev-kill-teoni').addEventListener('click', () => {
    if (!app.engine) return;
    const killed = app.engine.dev_kill_active_teoni();
    app.lastState = JSON.parse(app.engine.get_render_state_json());
    updateGameHud(app.lastState);
    refreshDeveloperHub();
    showToast('dev-status-msg', killed ? 'Active Teoni defeated (+50 Will Power).' : 'No active Teoni found.');
  });
  $('btn-dev-wp-plus').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_add_will_power(100);
    refreshDeveloperHub();
  });
  $('btn-dev-wp-1000').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_set_will_power(1000);
    refreshDeveloperHub();
  });
  $('btn-dev-wp-0').addEventListener('click', () => {
    if (!app.engine) return;
    app.engine.dev_set_will_power(0);
    refreshDeveloperHub();
  });
  $('btn-dev-toggle-story-sup').addEventListener('click', () => {
    if (!app.engine) return;
    const unlocked = app.engine.dev_toggle_story_supports();
    refreshDeveloperHub();
    showToast('dev-status-msg', `Support Story Lock: ${unlocked ? 'LIFTED' : 'LOCKED'}.`);
  });
  for (const [btnId, supId] of [
    ['btn-dev-unlock-nezuko', 'nezuko'],
    ['btn-dev-unlock-zenitsu', 'zenitsu'],
    ['btn-dev-unlock-inosuke', 'inosuke'],
  ]) {
    $(btnId).addEventListener('click', async () => {
      if (!app.engine) return;
      app.engine.dev_unlock_support(supId);
      app.sound.play('level_up');
      refreshDeveloperHub();
      renderSupportTab();
      await saveToSqlite('dev-status-msg');
    });
  }
}

function refreshDeveloperHub() {
  if (!app.engine) return;
  const d = JSON.parse(app.engine.dev_get_diagnostics_json());

  // Bab 4 readout + quick live verification of [A B] vs [C D]
  const tal = d.collected_vectors || [];
  $('dev-bab4-status').textContent =
    `Talismans: ${tal.length}/4 [${tal.join(', ')}] · Bridge Seal: ${d.bridge_open ? 'OPEN' : 'SEALED'}`;
  const ab = JSON.parse(app.engine.solve_basis_coordinates_json('A', 'B'));
  const cd = JSON.parse(app.engine.solve_basis_coordinates_json('C', 'D'));
  $('dev-bab4-basis-test').textContent =
    `basis.rs check -> [A,B]: det=${ab.det}, spans=${ab.spans_plane} | [C,D] for t=(4,2): det=${cd.det}, c=(${cd.c1}, ${cd.c2})`;

  // Bab 5 Weather 3x3 matrix & probabilities
  const wm = d.weather_matrix;
  $('dev-weather-matrix').textContent =
    `        From: Clear  Foggy  Rain\n` +
    `To Clear  [ ${wm[0][0].toFixed(2)}   ${wm[0][1].toFixed(2)}   ${wm[0][2].toFixed(2)} ]\n` +
    `To Foggy  [ ${wm[1][0].toFixed(2)}   ${wm[1][1].toFixed(2)}   ${wm[1][2].toFixed(2)} ]\n` +
    `To Rain   [ ${wm[2][0].toFixed(2)}   ${wm[2][1].toFixed(2)}   ${wm[2][2].toFixed(2)} ]`;
  const wp = d.weather_next_probs;
  $('dev-weather-status').textContent =
    `Current: ${WEATHER_NAMES[d.current_weather] || 'Clear'} (${d.current_weather}) · Next: Clear ${(wp[0] * 100).toFixed(1)}% / Foggy ${(wp[1] * 100).toFixed(1)}% / Rain ${(wp[2] * 100).toFixed(1)}%`;

  // Bab 5 Enemy 2x2 matrix & trajectory x(0) -> x(1) -> x(2)
  const em = d.enemy_matrix;
  $('dev-enemy-matrix').textContent =
    `         From: Attack  Defend\n` +
    `To Attack  [  ${em[0][0].toFixed(2)}    ${em[0][1].toFixed(2)}  ]\n` +
    `To Defend  [  ${em[1][0].toFixed(2)}    ${em[1][1].toFixed(2)}  ]`;
  const histStr = (d.enemy_history || [])
    .map((v, i) => `x(${i})=[${v[0].toFixed(3)}, ${v[1].toFixed(3)}]`)
    .join(' -> ');
  $('dev-enemy-trajectory').textContent =
    `${histStr} · Last: ${(d.enemy_last_action || 'attack').toUpperCase()}`;

  // Progression & Supports
  const sups = d.unlocked_supports || [];
  const catches = d.catches || [];
  $('dev-prog-status').textContent =
    `Will Power: ${d.will_power} / 1000 · Story Supports: ${d.story_supports_unlocked ? 'LIFTED' : 'LOCKED'} · Unlocked: [${sups.join(', ')}] · Catches: [${catches.join(', ')}]`;
}

async function saveToSqliteSilent() {
  if (!app.engine || app.view !== 'game') return;
  const now = performance.now();
  if (app.silentSaveInFlight || now - app.lastSilentSaveMs < 1500) {
    app.silentSavePending = true;
    return;
  }
  app.silentSaveInFlight = true;
  app.silentSavePending = false;
  app.lastSilentSaveMs = now;
  try {
    const payload = app.engine.get_save_payload_json();
    await fetch('/api/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: payload,
    });
  } catch {
    // Non-blocking background sync
  } finally {
    app.silentSaveInFlight = false;
    if (app.silentSavePending && app.engine && app.view === 'game') {
      setTimeout(() => saveToSqliteSilent(), 1500);
    }
  }
}

function openParryTutorialModal(keepHudHidden = false) {
  if (!app.engine) return;
  hideInfoTooltip();
  app.parryTutorialOpen = true;
  clearHeldInputs();
  app.engine.set_paused(true);
  if (keepHudHidden) {
    const hud = $('hud-layer');
    if (hud) hud.classList.add('hud-hidden-dialogue');
  }

  const parryKey = app.keybinds.getPrimaryLabel('blockParry');
  const k1 = $('tut-parry-key-1');
  const k2 = $('tut-parry-key-2');
  const k3 = $('tut-parry-key-3');
  if (k1) k1.textContent = parryKey;
  if (k2) k2.textContent = parryKey;
  if (k3) k3.textContent = parryKey;

  $('parry-tutorial-modal').classList.remove('hidden');
  app.sound.play('ui_focus');
}

function closeParryTutorialModal(triggerImmediateParry = false) {
  if (!app.parryTutorialOpen) return;
  app.parryTutorialOpen = false;
  $('parry-tutorial-modal').classList.add('hidden');
  // Fade in gameplay HUD smoothly now that Opening Monologue + Parry Guide are complete!
  const hud = $('hud-layer');
  if (hud && !(app.dialogue && app.dialogue.active)) {
    hud.classList.remove('hud-hidden-dialogue');
  }
  app.sound.play('ui_confirm');
  if (app.engine && !app.pauseModalOpen && !app.buildModalOpen && !app.bridgeModalOpen && !app.resultShown) {
    app.engine.set_paused(false);
    if (triggerImmediateParry) {
      app.engine.set_guard_state(false, true);
    }
  }
}

function renderGuideBook() {
  const container = $('guide-book-content');
  if (!container) return;
  const kLight = app.keybinds.getPrimaryLabel('lightAttack');
  const kHeavy = app.keybinds.getPrimaryLabel('heavyAttack');
  const kDash = app.keybinds.getPrimaryLabel('dash');
  const kParry = app.keybinds.getPrimaryLabel('blockParry');
  const kLock = app.keybinds.getPrimaryLabel('lockOn');
  const kS1 = app.keybinds.getPrimaryLabel('skill1');
  const kS2 = app.keybinds.getPrimaryLabel('skill2');
  const kUlt = app.keybinds.getPrimaryLabel('ultimate');
  const kInt = app.keybinds.getPrimaryLabel('interact');
  const kChar = app.keybinds.getPrimaryLabel('characterMenu');

  container.innerHTML = `
    <div class="guide-section">
      <div class="guide-section-head">1. CONTROLS &amp; COMBAT</div>
      <div class="guide-controls-grid">
        <div class="guide-ctrl-row"><span>Light 3-Hit Combo</span><span class="guide-key-pill">${kLight}</span></div>
        <div class="guide-ctrl-row"><span>Heavy 3-Hit Combo (2.5x)</span><span class="guide-key-pill">${kHeavy}</span></div>
        <div class="guide-ctrl-row"><span>Dash / Dash-Light / Dash-Heavy</span><span class="guide-key-pill">${kDash} + ${kLight}/${kHeavy}</span></div>
        <div class="guide-ctrl-row"><span>Parry (Tap) / Block (Hold)</span><span class="guide-key-pill">${kParry}</span></div>
        <div class="guide-ctrl-row"><span>Lock-On Target Toggle</span><span class="guide-key-pill">${kLock}</span></div>
        <div class="guide-ctrl-row"><span>Active Breathing Skills</span><span class="guide-key-pill">${kS1} / ${kS2}</span></div>
        <div class="guide-ctrl-row"><span>Ultimate Art (100% Gauge)</span><span class="guide-key-pill">${kUlt}</span></div>
        <div class="guide-ctrl-row"><span>Interact / Medicinal Herbs</span><span class="guide-key-pill">${kInt}</span></div>
        <div class="guide-ctrl-row"><span>Stats &amp; Breathing Skill Tree</span><span class="guide-key-pill">${kChar}</span></div>
      </div>
    </div>

    <div class="guide-section">
      <div class="guide-section-head">2. POSTURE, PARRY VS BLOCK &amp; EXECUTION</div>
      <ul class="guide-bullets">
        <li><strong>360° Parry (Tap ${kParry}):</strong> Tap within <strong>0.3s</strong> before any strike lands (including from behind) to take zero damage, restore Posture, and shatter enemy Posture.</li>
        <li><strong>Block (Hold ${kParry}):</strong> Absorbs HP damage at the cost of Posture. Reaching 0 Posture stuns you for <strong>3 seconds</strong>.</li>
        <li><strong>Posture Recovery:</strong> Posture begins regenerating slowly after <strong>5 seconds</strong> without attacking, dashing, blocking, or taking hits.</li>
        <li><strong>Neck-Cutting Execution &amp; Struggle:</strong> Breaking a demon's Posture exposes a crimson Opening Thread for 3s. Press <strong>${kLight}</strong> or <strong>${kHeavy}</strong> to execute—weaker demons are decapitated cleanly; tougher elites &amp; Teoni trigger a blade-clash <strong>Struggle</strong> where rapid clicks win a devastating cleave.</li>
      </ul>
    </div>

    <div class="guide-section">
      <div class="guide-section-head">3. STEALTH RED/GOLD THREAD &amp; ENEMY TYPES</div>
      <ul class="guide-bullets">
        <li><strong>Stealth Red-to-Gold Thread:</strong> Approaching unaware demons outside their sight cone reveals a curved Red Thread. Walk cleanly inside the corridor until it turns <strong>Gold</strong>, then strike (<strong>${kLight}/${kHeavy}</strong>) within 1.0s for an instant Stealth Kill. Stepping off-path or casting Skills snaps stealth and alerts the demon.</li>
        <li><strong>Demon Archetypes &amp; Aggression:</strong> <strong>Swift</strong> demons flank and chain rapid strikes; <strong>Normal</strong> demons balance pressure and spacing; <strong>Brute</strong> demons hit heavy with thick defense. Watch for pinpoint <strong>Red</strong> (normal) and <strong>Orange</strong> (heavy) eye glints in the dark.</li>
        <li><strong>Purple Strength Aura:</strong> Demons far stronger than Tanjiro radiate an animated dark-purple aura—parry carefully or level up before engaging recklessly.</li>
      </ul>
    </div>

    <div class="guide-section">
      <div class="guide-section-head">4. FOREST SURVIVAL &amp; FINAL SELECTION</div>
      <ul class="guide-bullets">
        <li><strong>00:00–06:00 Dawn Cycle:</strong> Every real second advances 1 in-game minute. At <strong>05:00</strong>, <strong>Teoni, the Hand Demon</strong> emerges for a pure 1v1 two-phase duel. Defeat him to unleash sunrise (06:00–07:00).</li>
        <li><strong>Stay Active (40s Demon Surge):</strong> Avoiding combat for 40 seconds draws a silent ambush pack—Tanjiro will warn you at 30 seconds if you linger idle too long.</li>
        <li><strong>Herbal Healing:</strong> Gather glowing green Medicinal Herbs scattered through the forest with <strong>${kInt}</strong> to restore 45% Max HP.</li>
        <li><strong>Sunlight Burns Demons:</strong> Once sunrise breaks at <strong>06:00</strong>, surviving lesser demons ignite in sunlight and cannot attack.</li>
      </ul>
    </div>
  `;
}

function renderKeybindsList() {
  const list = $('kb-list');
  if (!list) return;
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
  const hint = $('kb-hint');
  if (hint) hint.textContent = 'Rebinding cancelled. Click any Main or Alt slot to change controls.';
  if (app.pauseSubView === 'settings') {
    renderKeybindsList();
  }
}

function switchBuildTab(tab) {
  hideInfoTooltip();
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
  hideInfoTooltip();
  app.buildModalOpen = true;
  clearHeldInputs();
  app.engine.set_paused(true);
  $('build-modal').classList.remove('hidden');
  app.sound.play('ui_focus');
  refreshBuildModal();
}

function closeBuildModal() {
  hideInfoTooltip();
  app.buildModalOpen = false;
  $('build-modal').classList.add('hidden');
  app.sound.play('ui_back');
  if (app.engine && !app.pauseModalOpen) {
    app.engine.set_paused(false);
  }
}

function openPauseModal(subView = 'main') {
  if (!app.engine) return;
  hideInfoTooltip();
  app.pauseModalOpen = true;
  clearHeldInputs();
  app.engine.set_paused(true);
  $('pause-msg').textContent = '';
  $('pause-modal').classList.remove('hidden');
  setPauseSubView(subView);
  app.sound.play('ui_focus');
}

function openQuitConfirmModal() {
  app.quitConfirmOpen = true;
  $('quit-confirm-modal').classList.remove('hidden');
  app.sound.play('ui_focus');
}

function closeQuitConfirmModal(silent = false) {
  if (!app.quitConfirmOpen) return;
  app.quitConfirmOpen = false;
  $('quit-confirm-modal').classList.add('hidden');
  if (!silent) app.sound.play('ui_back');
}

function closePauseModal() {
  cancelRebind();
  hideInfoTooltip();
  closeQuitConfirmModal(true);
  app.pauseModalOpen = false;
  app.slotsOpenedFromDeath = false;
  $('pause-modal').classList.add('hidden');
  app.sound.play('ui_back');
  if (app.engine && !app.buildModalOpen) {
    app.engine.set_paused(false);
  }
}

function openVectorBridgeModal() {
  if (!app.engine || app.bridgeModalOpen) return;
  clearHeldInputs();
  if (app.focusedSense && app.focusedSense.isChanneling()) {
    app.focusedSense.cancel();
    app.engine.set_focused_sense_active(false);
  }
  app.bridgeModalOpen = true;
  app.engine.set_paused(true);

  const st = app.lastState || JSON.parse(app.engine.get_render_state_json());
  const collected = Array.isArray(st.collected_vectors) ? st.collected_vectors : [];
  const col1 = $('vb-col1');
  const col2 = $('vb-col2');
  const optionsHtml = collected
    .filter((id) => VECTOR_CATALOG[id])
    .map((id) => `<option value="${id}">${VECTOR_CATALOG[id].label}</option>`)
    .join('');
  col1.innerHTML = optionsHtml;
  col2.innerHTML = optionsHtml;
  if (collected.includes('C') && collected.includes('D')) {
    col1.value = 'C';
    col2.value = 'D';
  } else if (collected.length >= 2) {
    col1.value = collected[0];
    col2.value = collected[1];
  }
  $('vb-c1').value = '';
  $('vb-c2').value = '';
  $('vb-status').textContent = '';

  updateVectorBridgePreview();
  $('vector-bridge-modal').classList.remove('hidden');
  app.sound.play('ui_confirm');
}

function closeVectorBridgeModal(silent = false) {
  if (!app.bridgeModalOpen) return;
  app.bridgeModalOpen = false;
  $('vector-bridge-modal').classList.add('hidden');
  if (app.engine && !app.pauseModalOpen && !app.buildModalOpen && !app.resultShown) {
    app.engine.set_paused(false);
  }
  if (!silent) app.sound.play('ui_back');
}

function updateVectorBridgePreview() {
  if (!app.engine) return;
  const idA = $('vb-col1').value;
  const idB = $('vb-col2').value;
  const a = VECTOR_CATALOG[idA] || null;
  const b = VECTOR_CATALOG[idB] || null;
  const pill = $('vb-basis-pill');
  const c1El = $('vb-c1');
  const c2El = $('vb-c2');
  const applyBtn = $('btn-vb-apply');

  if (!a || !b || idA === idB) {
    pill.textContent = 'Select two distinct talisman vectors as columns [v₁ v₂].';
    pill.className = 'vb-basis-pill invalid';
    c1El.disabled = true;
    c2El.disabled = true;
    applyBtn.disabled = true;
    drawVectorPreview($('vb-preview-svg'), $('vb-preview-caption'), a, b, NaN, NaN, false);
    return;
  }

  const evalRes = JSON.parse(app.engine.solve_basis_coordinates_json(idA, idB));
  const valid = Boolean(evalRes.spans_plane);
  const det = Number(evalRes.det || 0);

  if (!valid) {
    pill.textContent = `det([${idA} ${idB}]) = ${det.toFixed(2)} — Linearly Dependent! Cannot span ℝ².`;
    pill.className = 'vb-basis-pill invalid';
    c1El.disabled = true;
    c2El.disabled = true;
    applyBtn.disabled = true;
    drawVectorPreview($('vb-preview-svg'), $('vb-preview-caption'), a, b, NaN, NaN, true);
    return;
  }

  pill.textContent = `det([${idA} ${idB}]) = ${det.toFixed(2)} ≠ 0 — Valid Basis of ℝ²! Solve for (4, 2).`;
  pill.className = 'vb-basis-pill valid';
  c1El.disabled = false;
  c2El.disabled = false;
  applyBtn.disabled = false;

  const c1 = c1El.value.trim() === '' ? NaN : Number(c1El.value);
  const c2 = c2El.value.trim() === '' ? NaN : Number(c2El.value);
  drawVectorPreview($('vb-preview-svg'), $('vb-preview-caption'), a, b, c1, c2, false);
}

function wireVectorBridgeModalEvents() {
  const modal = $('vector-bridge-modal');
  if (!modal) return;
  $('vb-col1').addEventListener('change', () => {
    $('vb-status').textContent = '';
    updateVectorBridgePreview();
  });
  $('vb-col2').addEventListener('change', () => {
    $('vb-status').textContent = '';
    updateVectorBridgePreview();
  });
  $('vb-c1').addEventListener('input', updateVectorBridgePreview);
  $('vb-c2').addEventListener('input', updateVectorBridgePreview);
  $('btn-vb-cancel').addEventListener('click', () => closeVectorBridgeModal());
  $('btn-vb-apply').addEventListener('click', async () => {
    if (!app.engine) return;
    const idA = $('vb-col1').value;
    const idB = $('vb-col2').value;
    const c1 = Number($('vb-c1').value);
    const c2 = Number($('vb-c2').value);
    if (!Number.isFinite(c1) || !Number.isFinite(c2)) {
      $('vb-status').textContent = 'Enter valid numbers for both c₁ and c₂.';
      app.sound.play('ui_back');
      return;
    }
    const res = JSON.parse(app.engine.try_open_exit_bridge(idA, idB, c1, c2));
    $('vb-status').textContent = res.message || '';
    if (res.ok) {
      closeVectorBridgeModal(true);
      showToast('hud-toast', 'Vector seal solved! The mystical fog parts.');
      await saveToSqlite('hud-toast');
    } else {
      app.sound.play('ui_back');
    }
  });
}

function closeAllModals(silent = false) {
  cancelRebind();
  hideInfoTooltip();
  app.buildModalOpen = false;
  app.pauseModalOpen = false;
  app.quitConfirmOpen = false;
  app.parryTutorialOpen = false;
  app.bridgeModalOpen = false;
  $('build-modal').classList.add('hidden');
  $('pause-modal').classList.add('hidden');
  const quitModal = $('quit-confirm-modal');
  if (quitModal) quitModal.classList.add('hidden');
  const tutModal = $('parry-tutorial-modal');
  if (tutModal) tutModal.classList.add('hidden');
  const vbModal = $('vector-bridge-modal');
  if (vbModal) vbModal.classList.add('hidden');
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
  } else if (app.activeBuildTab === 'support') {
    renderSupportTab();
  }
}

// ======================== TAB 1: UNIFORM WHITE STATS + (i) HOVER TOOLTIPS ========================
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
    const atCap = val >= STAT_CAP;
    row.innerHTML = `
      <svg class="px-ico-sm stat-cursor" width="12" height="12"><use href="#ico-cursor" /></svg>
      <div>
        <div class="stat-head">
          <span class="stat-name">${meta.name.toUpperCase()}</span>
          <button type="button" class="info-badge" aria-label="${meta.name} info">i</button>
        </div>
        <div class="stat-metrics">${metricsHtml}</div>
      </div>
      <div class="stat-right">
        <span class="stat-rank">${val}<small style="opacity:.55;font-size:10px">/${STAT_CAP}</small></span>
        <button type="button" class="px-btn px-btn-jade" ${state.stat_points <= 0 || atCap ? 'disabled' : ''}>${atCap ? 'MAX' : '+1'}</button>
      </div>
    `;

    bindInfoTooltip(row.querySelector('.info-badge'), meta.desc);

    row.addEventListener('mouseenter', () => {
      if (app.focusedStatIdx !== meta.idx) {
        app.focusedStatIdx = meta.idx;
        app.sound.play('ui_focus');
        container.querySelectorAll('.stat-line').forEach((el, i) => el.classList.toggle('focused', i === meta.idx));
      }
    });

    row.querySelector('.stat-right button').addEventListener('click', (ev) => {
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

// ======================== TAB 2: CIRCULAR SKILL TREE + DISTINCT ULTIMATES (SECTION 4.4) ========================
function renderSkillTreeTab(state) {
  const treeEl = $('skill-tree-nodes');
  const unlocked = new Set(state.skills.unlocked || [1]);
  const k1 = app.keybinds.getPrimaryLabel('skill1');
  const k2 = app.keybinds.getPrimaryLabel('skill2');
  const kr = app.keybinds.getPrimaryLabel('ultimate');

  const makeOrbNode = (id) => {
    const m = getSkillById(id);
    const isUnlocked = unlocked.has(id);
    const prereqOk = m.prereq === null || unlocked.has(m.prereq);
    const lv = isUnlocked ? getSkillLevel(state.skills, id) : 0;

    let bindPill = '';
    if (state.skills.equip_q === id) bindPill = `<span class="orb-bind-pill">${k1}</span>`;
    else if (state.skills.equip_e === id) bindPill = `<span class="orb-bind-pill">${k2}</span>`;
    else if (state.skills.equip_r === id) bindPill = `<span class="orb-bind-pill ult">${kr}</span>`;

    const lvPill = isUnlocked ? `<span class="orb-lv-pill">LV${lv}</span>` : '';

    const classes = [
      'skill-orb',
      isUnlocked ? 'unlocked' : prereqOk ? '' : 'locked',
      m.type === 'ultimate' ? 'is-ult' : '',
      id === 8 ? 'is-fire' : '',
      app.selectedSkillId === id ? 'selected' : '',
    ].join(' ');

    // Section 4.4: Circular node with emblem inside, ONLY pure-white skill title directly underneath!
    return `
      <div class="orb-node-wrap">
        <button type="button" class="${classes}" data-skill-id="${id}" aria-label="${m.name}">
          <img src="${app.assets.getSkillIconUrl(id)}" alt="${m.name}" />
          ${bindPill}
          ${lvPill}
        </button>
        <span class="orb-title">${m.short}</span>
      </div>
    `;
  };

  const stem = (id, fire = false) =>
    `<div class="conduit-stem ${unlocked.has(id) ? (fire ? 'lit-fire' : 'lit') : ''}"></div>`;

  treeEl.innerHTML = `
    ${makeOrbNode(1)}
    ${stem(1)}
    <div class="tree-fork-bar ${unlocked.has(1) ? 'lit' : ''}"></div>
    <div class="branch-split">
      <div class="branch-lane">
        <div class="lane-title">WATER FLOW</div>
        ${stem(1)}
        ${makeOrbNode(2)}
        ${stem(2)}
        ${makeOrbNode(3)}
        ${stem(3)}
        ${makeOrbNode(7)}
      </div>
      <div class="branch-lane">
        <div class="lane-title">TIDE &amp; SUN</div>
        ${stem(1)}
        ${makeOrbNode(4)}
        ${stem(4)}
        ${makeOrbNode(5)}
        ${stem(5)}
        ${makeOrbNode(6)}
        ${stem(6, true)}
        ${makeOrbNode(8)}
      </div>
    </div>
  `;

  treeEl.querySelectorAll('.skill-orb').forEach((node) => {
    node.addEventListener('click', () => {
      const id = Number(node.dataset.skillId);
      if (app.selectedSkillId !== id) {
        app.selectedSkillId = id;
        app.sound.play('ui_focus');
        renderSkillTreeTab(state);
      }
    });
  });

  // Compact Right-Hand Dossier (Uniform White + `(i)` Hover Tooltip — ZERO inline descriptions & ZERO yellow click flash!)
  const detail = $('skill-detail-box');
  const sel = getSkillById(app.selectedSkillId) || SKILLS_META[0];
  const isUnlocked = unlocked.has(sel.id);
  const lv = isUnlocked ? getSkillLevel(state.skills, sel.id) : 1;
  const prereqMeta = sel.prereq ? getSkillById(sel.prereq) : null;
  const prereqMet = !prereqMeta || unlocked.has(prereqMeta.id);
  const spCost = getSkillSpCost(sel, lv);
  const cdSec = getSkillCd(sel, lv);
  const atkBonusPct = (lv - 1) * 16;
  const ultDurSec = getUltDuration(sel.id, lv);

  const specsHtml = sel.type === 'active'
    ? `
      <div>SLOT <strong>ACTIVE [${k1} / ${k2}]</strong></div>
      <div>COST <strong>${spCost} SP</strong> &nbsp; COOLDOWN <strong>${cdSec.toFixed(1)}s</strong></div>
      <div>RANK POWER <strong>+${atkBonusPct}%</strong></div>
    `
    : `
      <div>SLOT <strong>ULTIMATE [${kr}] (100% GAUGE)</strong></div>
      <div>DURATION <strong>${ultDurSec.toFixed(1)}s</strong> ${lv < 5 ? `(NEXT LV: ${getUltDuration(sel.id, lv + 1).toFixed(1)}s)` : '(MAX)'}</div>
      <div>RANK POWER <strong>+${atkBonusPct}%</strong> &nbsp; COOLDOWN <strong>10.0s</strong></div>
    `;

  detail.innerHTML = `
    <div class="sd-header">
      <div class="sd-orb-icon ${sel.id === 8 ? 'is-fire' : ''}">
        <img src="${app.assets.getSkillIconUrl(sel.id)}" alt="${sel.name}" />
      </div>
      <div>
        <div class="sd-form">${sel.form.toUpperCase()}${isUnlocked ? ` — LV ${lv} / 5` : ''}</div>
        <div class="sd-title-row">
          <div class="sd-name">${sel.name}</div>
          <button type="button" id="sd-info-badge" class="info-badge" aria-label="${sel.name} description">i</button>
        </div>
      </div>
    </div>

    <div class="sd-specs">
      ${specsHtml}
      <div>REQUIRES <strong>${prereqMeta ? prereqMeta.short : 'Starter Form'}</strong></div>
    </div>

    <div id="skill-detail-actions" class="sd-actions"></div>
  `;

  const sunTip = sel.sunName ? `Hinokami Morph — ${sel.sunName}: ${sel.sunDesc}` : '';
  bindInfoTooltip($('sd-info-badge'), sel.desc, sunTip);

  const act = $('skill-detail-actions');
  if (!isUnlocked) {
    const isUlt = sel.type === 'ultimate';
    const unlockCost = isUlt ? 5 : 3;
    const btnUnlock = document.createElement('button');
    btnUnlock.type = 'button';
    btnUnlock.className = 'px-btn px-btn-jade';
    btnUnlock.disabled = !prereqMet || state.skill_points < unlockCost;
    btnUnlock.textContent = !prereqMet
      ? `Unlock ${prereqMeta.short} First`
      : state.skill_points < unlockCost
        ? `Requires ${unlockCost} Skill Pts`
        : `Unlock Form (${unlockCost} Skill Pts)`;
    btnUnlock.addEventListener('click', () => {
      if (app.engine.unlock_skill(sel.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
      }
    });
    act.appendChild(btnUnlock);
  } else {
    const isUlt = sel.type === 'ultimate';
    const maxLv = isUlt ? 10 : 20;
    const upCost = isUlt ? 2 : 1;
    const btnUp = document.createElement('button');
    btnUp.type = 'button';
    btnUp.className = 'px-btn px-btn-jade';
    btnUp.disabled = lv >= maxLv || state.skill_points < upCost;
    btnUp.textContent = lv >= maxLv
      ? `Max Rank (Lv. ${maxLv})`
      : state.skill_points < upCost
        ? `Needs ${upCost} Skill Pt${upCost > 1 ? 's' : ''}`
        : `Upgrade to Lv. ${lv + 1} (${upCost} Skill Pt${upCost > 1 ? 's' : ''})`;
    btnUp.addEventListener('click', () => {
      if (app.engine.upgrade_skill(sel.id)) {
        app.sound.play('level_up');
        refreshBuildModal();
      }
    });
    act.appendChild(btnUp);

    if (sel.type === 'ultimate') {
      const btnR = document.createElement('button');
      btnR.type = 'button';
      btnR.className = 'px-btn px-btn-brass';
      btnR.disabled = state.skills.equip_r === sel.id;
      btnR.textContent = state.skills.equip_r === sel.id ? `Bound to [${kr}]` : `Bind to [${kr}]`;
      btnR.addEventListener('click', () => {
        if (app.engine.equip_skill(sel.id, 2)) {
          app.sound.play('ui_equip');
          refreshBuildModal();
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
        }
      });

      act.appendChild(btn1);
      act.appendChild(btn2);
    }
  }
}

// ======================== TAB 3: SUPPORT CORPS (WILL POWER METER + STORY-LOCKED / 1000 WP UNLOCK) ========================
function renderSupportTab() {
  const grid = $('support-grid');
  if (!grid) return;
  grid.innerHTML = '';

  const st = app.lastState || {};
  const willPower = Math.max(0, Math.min(1000, Number(st.will_power || 0)));
  const storyLifted = Boolean(st.story_supports_unlocked);
  const wpVal = $('support-willpower-val');
  const wpFill = $('support-willpower-fill');
  if (wpVal) wpVal.textContent = `${willPower} / 1000`;
  if (wpFill) wpFill.style.width = `${(willPower / 10).toFixed(1)}%`;

  const unlockedSet = new Set(Array.isArray(st.unlocked_supports) ? st.unlocked_supports : []);

  for (const sup of SUPPORT_CORPS_PLACEHOLDERS) {
    const isUnlocked = unlockedSet.has(sup.id);
    const col = document.createElement('div');
    col.className = `support-col ${isUnlocked ? 'unlocked' : ''}`;
    const portUrl = app.assets.getSupportPortraitUrl(sup.id);

    let actionHtml = '';
    if (isUnlocked) {
      actionHtml = `<div class="sup-status-tag unlocked">UNLOCKED</div>`;
    } else if (!storyLifted) {
      actionHtml = `<div class="sup-status-tag">STORY LOCKED</div>`;
    } else {
      const canAfford = willPower >= 1000;
      actionHtml = `<button type="button" class="px-btn ${canAfford ? 'px-btn-jade' : ''} sup-unlock-btn" ${canAfford ? '' : 'disabled'}>Unlock (1000 Will Power)</button>`;
    }

    col.innerHTML = `
      <div class="sup-portrait-box">
        <img class="sup-portrait-img ${isUnlocked ? 'unlocked' : ''}" src="${portUrl}" alt="${sup.name}" />
        ${isUnlocked ? '' : `<div class="sup-lock-overlay" aria-label="Locked"><svg viewBox="0 0 16 16"><use href="#ico-lock" /></svg></div>`}
      </div>
      <div class="sup-title-row">
        <span class="sup-name">${sup.name}</span>
        <button type="button" class="info-badge" aria-label="${sup.name} info">i</button>
      </div>
      <div class="sup-art">${sup.art}</div>
      ${actionHtml}
    `;
    bindInfoTooltip(col.querySelector('.info-badge'), sup.desc, `${sup.energy} · Cooldown ${sup.cooldown}`);
    const unlockBtn = col.querySelector('.sup-unlock-btn');
    if (unlockBtn) {
      unlockBtn.addEventListener('click', async () => {
        if (!app.engine) return;
        if (app.engine.unlock_support_with_will_power(sup.id)) {
          app.lastState = JSON.parse(app.engine.get_render_state_json());
          app.sound.play('level_up');
          renderSupportTab();
          refreshDeveloperHub();
          await saveToSqliteSilent();
          showToast('hud-toast', `${sup.name} joined Support Corps! (Will Power reset to 0)`);
        }
      });
    }
    grid.appendChild(col);
  }
}

function showResultModal(state) {
  clearHeldInputs();
  closeAllModals(true);
  if (app.engine) app.engine.set_paused(true);

  const won = state.stage_status === 1;
  $('result-title').textContent = won ? 'DAWN OVER MOUNT FUJIKASANE' : 'FALLEN IN THE FOREST';
  $('result-desc').textContent = won
    ? 'Golden sunrise has broken through the wisteria canopy. You survived Final Selection.'
    : 'You fell to the demons of Mount Fujikasane before sunrise.';

  $('res-kills').textContent = `${state.run_kills}`;
  $('res-lvl').textContent = `${state.player_level}`;
  $('res-spotted').textContent = `${state.telemetry ? state.telemetry.spotted_count : 0}`;
  $('res-dist').textContent = `${Math.round(state.telemetry ? state.telemetry.distance_walked : 0)} px`;
  $('res-msg').textContent = '';

  const showBossCheckpoint = !won && Boolean(state.died_during_boss);
  $('btn-res-boss-checkpoint').classList.toggle('hidden', !showBossCheckpoint);

  $('result-modal').classList.remove('hidden');
}

bootstrap();
