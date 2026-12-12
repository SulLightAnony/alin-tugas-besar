// Demon Slayer Counterfeit — Hybrid Manifest + Procedural Web Audio Engine
// Supports Sound Master v2.0 manifest (multi-variation, trim, pitch detune, speed, fades, jitter),
// seamless procedural Web Audio synthesis fallback, and 60 FPS Dynamic 2D Stereo Spatial Ambience.

function clamp(v, lo, hi) {
  const n = Number(v);
  if (!Number.isFinite(n)) return lo;
  return Math.max(lo, Math.min(hi, n));
}

function finiteOr(v, fallback) {
  const n = Number(v);
  return Number.isFinite(n) ? n : fallback;
}

function describeMediaError(err) {
  if (!err) return 'Unknown media error';
  const map = {
    1: 'Playback aborted',
    2: 'Network error while streaming audio',
    3: 'Audio codec/decode failure',
    4: 'Audio source not supported or missing (HTTP 404/415)',
  };
  return map[err.code] || `MediaError(${err.code})`;
}

export function computeSpatialAttenuation(distance, innerRadius, maxRadius) {
  const inner = Math.max(1, Number(innerRadius) || 68);
  const maxR = Math.max(inner + 1, Number(maxRadius) || 270);
  if (distance <= inner) return 1.0;
  if (distance >= maxR) return 0.0;
  const u = (distance - inner) / (maxR - inner);
  const smooth = 1.0 - (3 * u * u - 2 * u * u * u);
  return clamp(Math.pow(smooth, 1.35), 0, 1);
}

export function computeStereoPan(dx, stereoSpread) {
  const spread = Math.max(20, Number(stereoSpread) || 180);
  return clamp(dx / spread, -1.0, 1.0);
}

// Maps legacy WASM/JS event keys to canonical Sound Master v2.0 manifest event IDs
const LEGACY_TO_CANONICAL = {
  slash1: 'sword_slash_light',
  slash2: 'sword_slash_light',
  slash3: 'sword_slash_light',
  heavy_slash: 'sword_slash_heavy',
  dash_attack: 'sword_dash_attack',
  hit: 'sword_slash_hit',
  player_hit: 'sword_slash_hit',
  block_thud: 'sword_clang_block',
  parry_clang: 'sword_clang_parry',
  dodge: 'dash_whoosh',
  exec_sleb: 'execution_stab',
  exec_srekk: 'execution_slash',
  decapitate: 'execution_slash',
  struggle_clash: 'neck_struggle_hit',
  teoni_roar: 'teoni_roar',
  teoni_slam: 'teoni_heavy_slam',
  sense_ding: 'sense_pulse_ding',
  sense_hold_start: 'sense_pulse_hold',
  sense_miss: 'sense_miss_penalty',
  sense_complete: 'sense_complete',
  herb_heal: 'herb_heal',
  level_up: 'level_up',
  thunder: 'weather_thunder_strike',
  ui_focus: 'ui_click',
  ui_confirm: 'ui_click',
  ui_back: 'ui_click',
  ui_upgrade: 'ui_click',
  ui_equip: 'ui_click',
  water_skill: 'water_skill_cast',
  hinokami_roar: 'flame_skill_cast',
  stealth_snap: 'stealth_thread_snap',
  posture_break: 'posture_break_enemy',
};

const AMBIENCE_CHANNEL_IDS = [
  'ambience_forest_night',
  'ambience_forest_day',
  'ambience_river',
  'ambience_fire_torch',
  'ambience_rain_heavy',
  'ambience_wind_gust',
];

const DEFAULT_SPATIAL = {
  ambience_forest_night: { positional: false, innerRadius: 120, maxRadius: 480, stereoSpread: 260, indoorMuffleHz: 1000, indoorGain: 0.42 },
  ambience_forest_day: { positional: false, innerRadius: 120, maxRadius: 480, stereoSpread: 260, indoorMuffleHz: 1050, indoorGain: 0.45 },
  ambience_river: { positional: true, innerRadius: 68, maxRadius: 270, stereoSpread: 180, indoorMuffleHz: 950, indoorGain: 0.35 },
  ambience_fire_torch: { positional: true, innerRadius: 44, maxRadius: 195, stereoSpread: 145, indoorMuffleHz: 1150, indoorGain: 0.60 },
  ambience_rain_heavy: { positional: false, innerRadius: 120, maxRadius: 480, stereoSpread: 260, indoorMuffleHz: 920, indoorGain: 0.38 },
  ambience_wind_gust: { positional: true, innerRadius: 90, maxRadius: 340, stereoSpread: 220, indoorMuffleHz: 900, indoorGain: 0.30 },
};

const BGM_SLOT_IDS = ['bgm_daytime', 'bgm_boss_fight'];

export class SoundEngine {
  constructor() {
    this.ctx = null;
    this.master = null;
    this.compressor = null;
    this.sfxBus = null;
    this.ambienceBus = null;
    this.bgmBus = null;
    this.voBus = null;
    this.activeDialogueVo = null;
    this.voPlaySeq = 0;
    this.dialogueVoPaths = new Set();

    this.muted = false;
    this.masterVolume = 0.75;
    this.sfxVolume = 0.65;
    this.ambienceVolume = 0.70;
    this.bgmVolume = 0.70;
    this.ambienceDuck = 1.0;
    this.bgmDuck = 1.0;

    this.noiseBuffer = null;
    this.audioManifest = null;
    this.manifestEvents = new Map();
    this.legacyMeta = new Map();
    this.bufferCache = new Map(); // filePath -> AudioBuffer
    this.pendingLoads = new Map();
    this.eventCursors = new Map();
    this.manifestLoaded = false;

    // Pre-indexed flat world emitter arrays (O(1)/sub-5us per-frame spatial queries)
    this.riverPoints = new Float32Array(0);
    this.lanternPoints = new Float32Array(0);
    this.mapWidth = 0;
    this.mapHeight = 0;
    this.tileSize = 16;
    this.mapTiles = null;
    this.woodRects = [];
    this.stoneRects = [];
    this.stoneMask = new Uint8Array(0);
    this.shoreMask = new Uint8Array(0);

    // Stride-synchronized surface footstep state
    this.prevFootX = null;
    this.prevFootY = null;
    this.stepDistAccum = 0;
    this.stepCooldown = 0;
    this.lastSurface = 'footstep_grass';

    this.ambienceChannels = new Map();
    this.ambienceInitialized = false;
    this.ambienceTime = 0;
    this.rainWeightSmooth = 0;
    this.fogWeightSmooth = 0;
    this.dayWeightSmooth = 0;
    this.indoorSmooth = 0;

    // Daytime & Boss Fight BGM crossfader state
    this.bgmSlots = new Map();
    this.bgmInitialized = false;
    this.activeBgmId = null;

    this.lastSpatialDebug = {
      riverDist: 9999,
      riverPan: 0,
      fireDist: 9999,
      firePan: 0,
      indoor: 0,
    };
  }

  // Loads public/assets/audio/manifest.json (v2.0 Sound Master schema + legacy v1 fallback)
  async initManifest(manifestPath = 'assets/audio/manifest.json') {
    if (this.manifestLoaded) return;
    this.manifestLoaded = true;
    await this.reloadManifest(manifestPath);
  }

  async reloadManifest(manifestPath = 'assets/audio/manifest.json') {
    try {
      const resp = await fetch(manifestPath, { cache: 'no-cache' });
      if (!resp.ok) return;
      const json = await resp.json();
      this.audioManifest = json;
      this.manifestEvents.clear();
      this.legacyMeta.clear();

      if (json && json.events && typeof json.events === 'object') {
        for (const [id, ev] of Object.entries(json.events)) {
          this.manifestEvents.set(id, ev);
        }
      }
      if (json && json.sfx && typeof json.sfx === 'object') {
        for (const [key, meta] of Object.entries(json.sfx)) {
          this.legacyMeta.set(key, meta);
        }
      }

      if (this.ctx) {
        this.preloadManifestBuffers();
      }
    } catch {
      // Procedural Web Audio synthesis remains active seamlessly
    }
  }

  async preloadManifestBuffers() {
    if (!this.ctx) return;
    const priorityPaths = new Map(); // filePath -> allowStream (true only for ambience_*)

    for (const [id, ev] of this.manifestEvents.entries()) {
      const vars = Array.isArray(ev?.variations) ? ev.variations : [];
      const isAmbience = id.startsWith('ambience_');
      for (const v of vars) {
        if (!v || v.enabled === false || !v.file) continue;
        // Register BGM tracks immediately as stream descriptors (never decode 3-min or 1-hr BGM in memory!)
        if (id.startsWith('bgm_')) {
          this.bufferCache.set(v.file, { streamed: true, url: v.file, duration: 0 });
        } else {
          // One-shot SFX (e.g. execution_slash.wav 17MB, footstep_grass.wav 31MB) must decode as AudioBuffer for instant trimmed playback!
          const prev = priorityPaths.get(v.file);
          priorityPaths.set(v.file, prev === false ? false : isAmbience);
        }
      }
    }
    if (this.bgmInitialized) {
      this.refreshCustomBgmBuffers();
    }
    for (const path of this.dialogueVoPaths) {
      if (!priorityPaths.has(path)) {
        priorityPaths.set(path, false);
      }
    }
    for (const meta of this.legacyMeta.values()) {
      if (meta && meta.path) priorityPaths.set(meta.path, false);
    }

    await Promise.all(
      [...priorityPaths.entries()].map(async ([filePath, allowStream]) => {
        const buf = await this.loadAudioBuffer(filePath, { allowStream });
        if (buf && this.ambienceInitialized) {
          this.refreshCustomAmbienceBuffers();
        }
      })
    );
  }

  async loadAudioBuffer(filePath, opts = {}) {
    if (!this.ctx || !filePath) return null;
    if (this.bufferCache.has(filePath)) return this.bufferCache.get(filePath);
    if (this.pendingLoads.has(filePath)) return this.pendingLoads.get(filePath);

    const p = (async () => {
      try {
        const forceStream = Boolean(opts && opts.forceStream);
        const allowStream = Boolean(opts && opts.allowStream);
        // Never decode large BGM/ambience tracks (>8 MB) into huge PCM buffers; one-shot SFX always decode for sample-accurate trim playback
        const head = await fetch(filePath, { method: 'HEAD', cache: 'no-cache' }).catch(() => null);
        if (head && !head.ok) {
          console.error(`[SoundEngine] Failed HEAD check for ${filePath}: HTTP ${head.status}`);
          return null;
        }
        const len = head && head.ok && head.headers ? Number(head.headers.get('content-length') || 0) : 0;
        if (forceStream || (allowStream && len > 8 * 1024 * 1024)) {
          const streamDesc = { streamed: true, url: filePath, duration: 0 };
          this.bufferCache.set(filePath, streamDesc);
          return streamDesc;
        }
        const resp = await fetch(filePath, { cache: 'no-cache' });
        if (!resp.ok) {
          console.error(`[SoundEngine] Failed loading ${filePath}: HTTP ${resp.status}`);
          return null;
        }
        const arr = await resp.arrayBuffer();
        if (allowStream && arr.byteLength > 8 * 1024 * 1024) {
          const streamDesc = { streamed: true, url: filePath, duration: 0 };
          this.bufferCache.set(filePath, streamDesc);
          return streamDesc;
        }
        const buf = await this.ctx.decodeAudioData(arr);
        this.bufferCache.set(filePath, buf);
        return buf;
      } catch (err) {
        console.error(`[SoundEngine] Audio decode/load error for ${filePath}:`, err);
        return null;
      } finally {
        this.pendingLoads.delete(filePath);
      }
    })();

    this.pendingLoads.set(filePath, p);
    return p;
  }

  effectiveMasterGain() {
    return this.muted ? 0 : clamp(this.masterVolume, 0, 1);
  }

  effectiveSfxGain() {
    return clamp(this.sfxVolume, 0, 1);
  }

  effectiveAmbienceGain() {
    return clamp(this.ambienceVolume * this.ambienceDuck, 0, 1);
  }

  effectiveBgmGain() {
    return clamp(this.bgmVolume * this.bgmDuck, 0, 1);
  }

  unlock() {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      this.ctx = new AudioCtx();

      this.master = this.ctx.createGain();
      this.master.gain.value = this.effectiveMasterGain();
      this.master.connect(this.ctx.destination);

      // Completely independent per-bus safety compressors so loud SFX (e.g. Teoni roar/groan)
      // NEVER pump, duck, or interrupt BGM or spatial ambience!
      const makeBusLimiter = (threshold, knee, ratio, attack, release) => {
        if (!this.ctx.createDynamicsCompressor) return null;
        const c = this.ctx.createDynamicsCompressor();
        c.threshold.value = threshold;
        c.knee.value = knee;
        c.ratio.value = ratio;
        c.attack.value = attack;
        c.release.value = release;
        c.connect(this.master);
        return c;
      };

      this.sfxCompressor = makeBusLimiter(-8, 18, 6, 0.003, 0.16);
      this.ambienceCompressor = makeBusLimiter(-10, 16, 3, 0.01, 0.22);
      this.bgmCompressor = makeBusLimiter(-6, 14, 2.5, 0.01, 0.25);
      // Keep alias `this.compressor` pointing to sfxCompressor for diagnostics/unit tests
      this.compressor = this.sfxCompressor;

      this.sfxBus = this.ctx.createGain();
      this.sfxBus.gain.value = this.effectiveSfxGain();
      this.sfxBus.connect(this.sfxCompressor || this.master);

      this.ambienceBus = this.ctx.createGain();
      this.ambienceBus.gain.value = 0.0001;
      this.ambienceBus.connect(this.ambienceCompressor || this.master);

      this.bgmBus = this.ctx.createGain();
      this.bgmBus.gain.value = 0.0001;
      this.bgmBus.connect(this.bgmCompressor || this.master);

      this.voBus = this.ctx.createGain();
      this.voBus.gain.value = 1.0;
      this.voBus.connect(this.master);

      this.noiseBuffer = this.createNoiseBuffer(2.0);
      this.preloadManifestBuffers();
    }
    if (this.ctx && this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
  }

  setMuted(muted) {
    this.muted = Boolean(muted);
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.effectiveMasterGain(), this.ctx.currentTime, 0.02);
    }
  }

  setMasterVolume(v) {
    this.masterVolume = clamp(Number(v) || 0, 0, 1);
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.effectiveMasterGain(), this.ctx.currentTime, 0.02);
    }
  }

  setSfxVolume(v) {
    this.sfxVolume = clamp(Number(v) || 0, 0, 1);
    if (this.sfxBus && this.ctx) {
      this.sfxBus.gain.setTargetAtTime(this.effectiveSfxGain(), this.ctx.currentTime, 0.02);
    }
  }

  setAmbienceVolume(v) {
    this.ambienceVolume = clamp(Number(v) || 0, 0, 1);
    if (this.ambienceBus && this.ctx) {
      this.ambienceBus.gain.setTargetAtTime(this.effectiveAmbienceGain(), this.ctx.currentTime, 0.04);
    }
  }

  setBgmVolume(v) {
    this.bgmVolume = clamp(Number(v) || 0, 0, 1);
    if (this.bgmBus && this.ctx) {
      this.bgmBus.gain.setTargetAtTime(this.effectiveBgmGain(), this.ctx.currentTime, 0.05);
    }
  }

  setVolume(v) {
    this.setMasterVolume(v);
  }

  createNoiseBuffer(seconds = 2.0) {
    const length = Math.floor(this.ctx.sampleRate * seconds);
    const buffer = this.ctx.createBuffer(1, length, this.ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = Math.random() * 2 - 1;
    }
    return buffer;
  }

  // ===========================================================================
  // WORLD INDEXING FOR ZERO-OVERHEAD 60 FPS SPATIAL AMBIENCE
  // ===========================================================================

  setWorldData(mapInit) {
    if (!mapInit) {
      this.riverPoints = new Float32Array(0);
      this.lanternPoints = new Float32Array(0);
      return;
    }

    const w = Number(mapInit.width) || 0;
    const h = Number(mapInit.height) || 0;
    const tileSize = Number(mapInit.tile_size) || 16;
    const tiles = mapInit.tiles || [];

    // Downsample Tile 6 (river) into 3x3 tile cluster centroids so per-frame nearest query takes <4 microseconds
    const riverCoords = [];
    const block = 3;
    for (let by = 0; by < h; by += block) {
      for (let bx = 0; bx < w; bx += block) {
        let sx = 0;
        let sy = 0;
        let count = 0;
        const yEnd = Math.min(h, by + block);
        const xEnd = Math.min(w, bx + block);
        for (let ty = by; ty < yEnd; ty++) {
          const rowOff = ty * w;
          for (let tx = bx; tx < xEnd; tx++) {
            if (tiles[rowOff + tx] === 6) {
              sx += (tx + 0.5) * tileSize;
              sy += (ty + 0.5) * tileSize;
              count++;
            }
          }
        }
        if (count > 0) {
          riverCoords.push(sx / count, sy / count);
        }
      }
    }

    // Also include wooden bridges & exit bridge centers as gentle rushing water crossing points
    const bridges = Array.isArray(mapInit.bridges) ? [...mapInit.bridges] : [];
    if (mapInit.exit_bridge) bridges.push(mapInit.exit_bridge);
    for (let i = 0; i < bridges.length; i++) {
      const b = bridges[i];
      if (b && typeof b.x === 'number') {
        riverCoords.push(b.x + (b.w || 0) * 0.5, b.y + (b.h || 0) * 0.5);
      }
    }
    this.riverPoints = new Float32Array(riverCoords);

    // Pack lanterns into flat Float32Array
    const lanterns = Array.isArray(mapInit.lanterns) ? mapInit.lanterns : [];
    const lanternCoords = new Float32Array(lanterns.length * 2);
    for (let i = 0; i < lanterns.length; i++) {
      lanternCoords[i * 2] = Number(lanterns[i].x) || 0;
      lanternCoords[i * 2 + 1] = Number(lanterns[i].y) || 0;
    }
    this.lanternPoints = lanternCoords;

    // Precompute O(1) surface lookup structures for zero-overhead 60 FPS footstep surface detection
    this.mapWidth = w;
    this.mapHeight = h;
    this.tileSize = tileSize;
    this.mapTiles = tiles;
    this.woodRects = [];
    this.stoneRects = [];

    for (let i = 0; i < bridges.length; i++) {
      const b = bridges[i];
      if (b && typeof b.x === 'number') {
        this.woodRects.push({ x: b.x, y: b.y, w: b.w || 0, h: b.h || 0 });
      }
    }

    const buildings = Array.isArray(mapInit.buildings) ? mapInit.buildings : [];
    for (let i = 0; i < buildings.length; i++) {
      const b = buildings[i];
      if (!b) continue;
      const doorX = Number(b.door_x ?? b.roof_x + b.roof_w * 0.5 - 16);
      const doorW = Number(b.door_w || 32);
      const wallBotY = Number(b.roof_y) + Number(b.roof_h);
      const isShrineStone = Number(b.style) === 1;
      const targetList = isShrineStone ? this.stoneRects : this.woodRects;
      // Interior floor & doorway opening
      targetList.push({
        x: Number(b.interior_x) - 2,
        y: Number(b.interior_y) - 2,
        w: Number(b.interior_w) + 4,
        h: Number(b.interior_h) + 18,
      });
      // Front porch / shrine stone steps directly outside doorway
      targetList.push({
        x: doorX - 5,
        y: wallBotY - 4,
        w: doorW + 10,
        h: isShrineStone ? 14 : 10,
      });
    }

    // Central Wisteria Torii Gate stone courtyard apron
    if (Array.isArray(mapInit.torii) && mapInit.torii.length >= 2) {
      const tx = Number(mapInit.torii[0]) || 0;
      const ty = Number(mapInit.torii[1]) || 0;
      this.stoneRects.push({ x: tx - 46, y: ty - 18, w: 92, h: 42 });
    }

    const totalTiles = w * h;
    const stoneMask = new Uint8Array(totalTiles);
    const shoreMask = new Uint8Array(totalTiles);

    const markTileRadius = (mask, wx, wy, radTiles) => {
      const cx = Math.floor(wx / tileSize);
      const cy = Math.floor(wy / tileSize);
      for (let oy = -radTiles; oy <= radTiles; oy++) {
        const ty = cy + oy;
        if (ty < 0 || ty >= h) continue;
        for (let ox = -radTiles; ox <= radTiles; ox++) {
          const tx = cx + ox;
          if (tx < 0 || tx >= w) continue;
          mask[ty * w + tx] = 1;
        }
      }
    };

    // Mark stone lantern bases as stone footings
    for (let i = 0; i < lanterns.length; i++) {
      const l = lanterns[i];
      if (l && Number(l.kind) === 0) {
        markTileRadius(stoneMask, Number(l.x) || 0, Number(l.y) || 0, 1);
      }
    }

    // Mark rocky ground around pebbles (kind 10) and boulders (kind 8)
    const props = Array.isArray(mapInit.props) ? mapInit.props : [];
    for (let i = 0; i < props.length; i++) {
      const p = props[i];
      if (!p) continue;
      if (p.kind === 10 || p.kind === 8) {
        markTileRadius(stoneMask, Number(p.x) || 0, Number(p.y) || 0, 1);
      }
    }

    // Scan static tiles once for Frozen Lake rock/ice rim + riverbank shoreline bordering Tile 6
    for (let ty = 0; ty < h; ty++) {
      const rowOff = ty * w;
      for (let tx = 0; tx < w; tx++) {
        const idx = rowOff + tx;
        const t = tiles[idx];
        if (t === 2 || t === 9) {
          stoneMask[idx] = 1;
        }
        if (t === 0 || t === 4 || t === 8) {
          let touchesWater = false;
          let touchesIce = false;
          for (let oy = -1; oy <= 1; oy++) {
            const ny = ty + oy;
            if (ny < 0 || ny >= h) continue;
            const nRow = ny * w;
            for (let ox = -1; ox <= 1; ox++) {
              if (ox === 0 && oy === 0) continue;
              const nx = tx + ox;
              if (nx < 0 || nx >= w) continue;
              const nt = tiles[nRow + nx];
              if (nt === 6) touchesWater = true;
              else if (nt === 2) touchesIce = true;
            }
          }
          if (touchesWater) shoreMask[idx] = 1;
          if (touchesIce && t === 0) stoneMask[idx] = 1;
        }
      }
    }

    this.stoneMask = stoneMask;
    this.shoreMask = shoreMask;
    this.resetFootsteps();
  }

  resetFootsteps() {
    this.prevFootX = null;
    this.prevFootY = null;
    this.stepDistAccum = 0;
    this.stepCooldown = 0;
  }

  pointInRectList(list, x, y) {
    for (let i = 0; i < list.length; i++) {
      const r = list[i];
      if (x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h) {
        return true;
      }
    }
    return false;
  }

  // O(1) priority-ordered surface classification at Tanjiro's foot baseline (footX, footY):
  // 1. footstep_wood (bridges & wooden interiors/porches)
  // 2. footstep_stone (shrine stone floors/steps, Torii apron, stone/rocky ground, Frozen Lake)
  // 3. footstep_wet_dirt (puddles, dirt trails during Rain, damp riverbank shoreline)
  // 4. footstep_dirt (dry dirt trails during Clear or Foggy weather)
  // 5. footstep_grass (default forest grass)
  detectSurfaceAt(footX, footY, currentWeather = 0) {
    if (!this.mapTiles || this.mapWidth <= 0 || this.mapHeight <= 0) {
      return 'footstep_grass';
    }
    const tx = clamp(Math.floor(footX / this.tileSize), 0, this.mapWidth - 1);
    const ty = clamp(Math.floor(footY / this.tileSize), 0, this.mapHeight - 1);
    const idx = ty * this.mapWidth + tx;
    const tile = this.mapTiles[idx];

    // Priority 1: Wooden bridges & wooden building floors/porches
    if (tile === 7 || this.pointInRectList(this.woodRects, footX, footY)) {
      return 'footstep_wood';
    }

    // Priority 2: Shrine/temple stone floors, steps, Torii plaza, stone/rocky tiles
    const inStoneRect = this.pointInRectList(this.stoneRects, footX, footY);
    if (inStoneRect || (tile === 5 && !this.pointInRectList(this.woodRects, footX, footY))) {
      return 'footstep_stone';
    }
    if (tile === 2 || tile === 9 || (this.stoneMask.length === this.mapTiles.length && this.stoneMask[idx] === 1)) {
      return 'footstep_stone';
    }

    // Priority 3: Rain puddles, dirt trails in Rain, or damp riverbank shoreline
    if (tile === 8) {
      return 'footstep_wet_dirt';
    }
    const isRain = Number(currentWeather) === 2;
    if (tile === 4 && isRain) {
      return 'footstep_wet_dirt';
    }
    if (
      this.shoreMask.length === this.mapTiles.length &&
      this.shoreMask[idx] === 1 &&
      (tile === 0 || tile === 4)
    ) {
      return 'footstep_wet_dirt';
    }

    // Priority 4: Dry dirt trail in Clear or Foggy weather
    if (tile === 4) {
      return 'footstep_dirt';
    }

    // Priority 5: Forest grass default
    return 'footstep_grass';
  }

  // Stride-synchronized & stealth-modulated surface footstep controller (called each animation frame)
  updateFootsteps(state, dt = 0.016, opts = {}) {
    if (!state) return;
    const stepDt = clamp(Number(dt) || 0.016, 0.001, 0.05);
    this.stepCooldown = Math.max(0, this.stepCooldown - stepDt);

    const footX = Number(state.player_x) || 0;
    const footY = (Number(state.player_y) || 0) + 3;

    const silenced = Boolean(
      this.muted ||
      !this.ctx ||
      this.ctx.state !== 'running' ||
      state.paused ||
      opts.paused ||
      opts.dialogueActive ||
      state.focused_sense_active ||
      opts.focusedSense ||
      (Number(state.dash_timer) || 0) > 0 ||
      (Number(state.exec_stage) || 0) > 0 ||
      state.water_wheel_active ||
      (Number(state.constant_flux_timer) || 0) > 0 ||
      (Number(state.player_stun_timer) || 0) > 0 ||
      (Number(state.stage_status) || 0) !== 0
    );

    if (silenced) {
      this.prevFootX = footX;
      this.prevFootY = footY;
      this.stepDistAccum = 0;
      return;
    }

    if (this.prevFootX === null || this.prevFootY === null) {
      this.prevFootX = footX;
      this.prevFootY = footY;
      this.stepDistAccum = 16; // Prime first step cleanly right after start
      return;
    }

    const moved = Math.hypot(footX - this.prevFootX, footY - this.prevFootY);
    this.prevFootX = footX;
    this.prevFootY = footY;

    // Teleport/load jump guard
    if (moved > 48) {
      this.stepDistAccum = 0;
      return;
    }

    // Idle guard — never emit steps while standing still
    if (!state.player_moving || moved < 0.22) {
      this.stepDistAccum = Math.min(this.stepDistAccum, 16);
      return;
    }

    const stealthCreep = Boolean(state.stealth_thread && state.stealth_thread.active);
    const strideDist = stealthCreep ? 36 : 25;
    const minInterval = stealthCreep ? 0.34 : 0.16;

    this.stepDistAccum += moved;
    if (this.stepDistAccum >= strideDist && this.stepCooldown <= 0) {
      this.stepDistAccum = Math.min(this.stepDistAccum - strideDist, strideDist * 0.45);
      this.stepCooldown = minInterval;

      const surface = state.in_map_2
        ? 'footstep_stone'
        : this.detectSurfaceAt(footX, footY, state.current_weather || 0);
      this.lastSurface = surface;

      const gainScale = stealthCreep ? 0.55 : 1.0;
      const playOpts = stealthCreep ? { lowpassHz: 1550 } : null;
      this.play(surface, gainScale, playOpts);
    }
  }

  // ===========================================================================
  // DYNAMIC 2D STEREO SPATIAL AMBIENCE ENGINE
  // ===========================================================================

  ensureAmbienceChannels() {
    if (this.ambienceInitialized || !this.ctx || !this.ambienceBus) return;
    this.ambienceInitialized = true;

    for (const id of AMBIENCE_CHANNEL_IDS) {
      const filter = this.ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = 20000;
      filter.Q.value = 0.7;

      const panner = this.ctx.createStereoPanner
        ? this.ctx.createStereoPanner()
        : null;

      const gain = this.ctx.createGain();
      gain.gain.value = 0.0001;

      if (panner) {
        filter.connect(panner);
        panner.connect(gain);
      } else {
        filter.connect(gain);
      }
      gain.connect(this.ambienceBus);

      const channel = {
        id,
        filter,
        panner,
        gain,
        sources: [],
        sourceGainScale: 1.0,
        usingCustomFile: null,
      };
      this.ambienceChannels.set(id, channel);
      this.startAmbienceChannelSource(channel);
    }
  }

  getActiveAmbienceVariation(eventId) {
    const ev = this.manifestEvents.get(eventId);
    if (!ev || !Array.isArray(ev.variations)) return null;
    const enabled = ev.variations.filter((v) => v && v.enabled !== false && v.file && this.bufferCache.has(v.file));
    if (!enabled.length) return null;
    if (enabled.length === 1) return enabled[0];
    const idx = Math.floor(Math.random() * enabled.length);
    return enabled[idx];
  }

  stopAmbienceChannelSources(channel) {
    if (!channel) return;
    if (channel.mediaEl) {
      try {
        channel.mediaEl.onerror = null;
        channel.mediaEl.ontimeupdate = null;
        channel.mediaEl.pause();
        channel.mediaEl.src = '';
      } catch {
        // ignore
      }
      channel.mediaEl = null;
    }
    if (channel.sources.length) {
      for (const node of channel.sources) {
        try {
          if (typeof node.stop === 'function') node.stop();
        } catch {
          // ignore
        }
        try {
          node.disconnect();
        } catch {
          // ignore
        }
      }
      channel.sources = [];
    }
  }

  startAmbienceChannelSource(channel) {
    if (!this.ctx || !channel) return;
    this.stopAmbienceChannelSources(channel);

    const v = this.getActiveAmbienceVariation(channel.id);
    if (v) {
      const buffer = this.bufferCache.get(v.file);
      const speed = clamp(finiteOr(v.speed, 1.0), 0.25, 4.0);
      const detuneCents = clamp(
        finiteOr(v.pitchSemitones, 0) * 100 + finiteOr(v.pitchCents, 0),
        -2400,
        2400
      );
      const gainScale = clamp(finiteOr(v.gain, 1.0), 0, 3.0);

      if (buffer && buffer.streamed && typeof Audio !== 'undefined' && typeof this.ctx.createMediaElementSource === 'function') {
        const rawRate = speed * Math.pow(2, detuneCents / 1200);
        const streamRate = Number.isFinite(rawRate) ? clamp(rawRate, 0.25, 4.0) : 1.0;
        const el = new Audio();
        el.preload = 'auto';
        el.loop = true;
        el.playbackRate = streamRate;
        const keepPitch = Math.abs(detuneCents) < 1;
        if ('preservesPitch' in el) el.preservesPitch = keepPitch;
        else if ('mozPreservesPitch' in el) el.mozPreservesPitch = keepPitch;
        else if ('webkitPreservesPitch' in el) el.webkitPreservesPitch = keepPitch;

        el.onerror = () => {
          console.error(`[SoundEngine] Ambience stream error (${v.file}):`, describeMediaError(el.error));
          if (channel.mediaEl === el) {
            this.stopAmbienceChannelSources(channel);
            const proc = this.createProceduralAmbienceLoop(channel.id, channel.filter);
            channel.sources = proc.sources;
            channel.sourceGainScale = proc.gain;
            channel.usingCustomFile = null;
          }
        };
        const mediaSrc = this.ctx.createMediaElementSource(el);
        mediaSrc.connect(channel.filter);
        channel.mediaEl = el;
        channel.sources = [mediaSrc];
        channel.sourceGainScale = gainScale;
        channel.usingCustomFile = v.file;
        el.src = v.file;
        el.play().catch((err) => {
          console.error(`[SoundEngine] Could not start ambience stream (${v.file}):`, err);
        });
        return;
      }

      if (buffer && !buffer.streamed) {
        const dur = Math.max(0.05, finiteOr(buffer.duration, 1.0));
        const trimStart = clamp(finiteOr(v.trimStart, 0), 0, Math.max(0, dur - 0.02));
        const rawEnd = finiteOr(v.trimEnd, 0);
        const trimEnd = rawEnd > trimStart ? Math.min(rawEnd, dur) : dur;
        const src = this.ctx.createBufferSource();
        src.buffer = buffer;
        src.loop = true;
        src.loopStart = trimStart;
        src.loopEnd = trimEnd;
        src.playbackRate.value = speed;
        if (src.detune) {
          src.detune.value = detuneCents;
        }
        src.connect(channel.filter);
        src.start(this.ctx.currentTime, trimStart);
        channel.sources = [src];
        channel.sourceGainScale = gainScale;
        channel.usingCustomFile = v.file;
        return;
      }
    }

    // Procedural Web Audio ambient synthesizer loop fallback
    const proc = this.createProceduralAmbienceLoop(channel.id, channel.filter);
    channel.sources = proc.sources;
    channel.sourceGainScale = proc.gain;
    channel.usingCustomFile = null;
  }

  refreshCustomAmbienceBuffers() {
    if (!this.ambienceInitialized) return;
    for (const channel of this.ambienceChannels.values()) {
      const ev = this.manifestEvents.get(channel.id);
      const enabled = (ev?.variations || []).filter(
        (v) => v && v.enabled !== false && v.file && this.bufferCache.has(v.file)
      );
      const stillValid =
        channel.usingCustomFile &&
        enabled.some((v) => v.file === channel.usingCustomFile);
      if (!stillValid && (enabled.length > 0 || channel.usingCustomFile !== null)) {
        this.startAmbienceChannelSource(channel);
      }
    }
  }

  createProceduralAmbienceLoop(eventId, destNode) {
    const ctx = this.ctx;
    const src = ctx.createBufferSource();
    src.buffer = this.noiseBuffer;
    src.loop = true;

    const shape = ctx.createBiquadFilter();
    const sources = [src];
    let gain = 0.14;

    if (eventId === 'ambience_river') {
      shape.type = 'lowpass';
      shape.frequency.value = 380;
      shape.Q.value = 0.65;
      gain = 0.11;
    } else if (eventId === 'ambience_fire_torch') {
      shape.type = 'bandpass';
      shape.frequency.value = 240;
      shape.Q.value = 1.15;
      const lfo = ctx.createOscillator();
      const lfoGain = ctx.createGain();
      lfo.frequency.value = 6.8;
      lfoGain.gain.value = 95;
      lfo.connect(lfoGain);
      lfoGain.connect(shape.frequency);
      lfo.start();
      sources.push(lfo);
      gain = 0.12;
    } else if (eventId === 'ambience_rain_heavy') {
      shape.type = 'lowpass';
      shape.frequency.value = 900;
      shape.Q.value = 0.5;
      gain = 0.09;
    } else if (eventId === 'ambience_wind_gust') {
      shape.type = 'bandpass';
      shape.frequency.value = 280;
      shape.Q.value = 3.2;
      const lfo = ctx.createOscillator();
      const lfoGain = ctx.createGain();
      lfo.frequency.value = 0.22;
      lfoGain.gain.value = 120;
      lfo.connect(lfoGain);
      lfoGain.connect(shape.frequency);
      lfo.start();
      sources.push(lfo);
      gain = 0.08;
    } else if (eventId === 'ambience_forest_day') {
      // Gentle soft low-passed air breeze (zero harsh white-noise hiss when unassigned!)
      shape.type = 'lowpass';
      shape.frequency.value = 260;
      shape.Q.value = 0.5;
      gain = 0.022;
    } else {
      // ambience_forest_night
      shape.type = 'lowpass';
      shape.frequency.value = 280;
      shape.Q.value = 0.7;
      gain = 0.028;
    }

    src.connect(shape);
    shape.connect(destNode);
    src.start();
    return { sources, gain };
  }

  getSpatialConfig(eventId) {
    const ev = this.manifestEvents.get(eventId);
    const sp = ev && ev.spatial;
    const def = DEFAULT_SPATIAL[eventId] || DEFAULT_SPATIAL.ambience_forest_night;
    return sp ? { ...def, ...sp } : def;
  }

  stopAmbience() {
    if (!this.ctx || !this.ambienceBus) return;
    this.ambienceDuck = 0;
    this.ambienceBus.gain.setTargetAtTime(0.0001, this.ctx.currentTime, 0.05);
  }

  // ===========================================================================
  // DAYTIME & BOSS FIGHT BGM CHANNEL WITH SMOOTH CROSSFADE & PRIORITY
  // ===========================================================================

  ensureBgmSlots() {
    if (this.bgmInitialized || !this.ctx || !this.bgmBus) return;
    this.bgmInitialized = true;

    for (const id of BGM_SLOT_IDS) {
      const filter = this.ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = 20000;
      filter.Q.value = 0.7;

      const gainNode = this.ctx.createGain();
      gainNode.gain.value = 0.0001;

      filter.connect(gainNode);
      gainNode.connect(this.bgmBus);

      this.bgmSlots.set(id, {
        id,
        filter,
        gainNode,
        sources: [],
        sourceGainScale: 1.0,
        gainSmooth: 0.0,
        usingCustomFile: null,
      });
    }
  }

  pickRandomBgmVariation(eventId) {
    const ev = this.manifestEvents.get(eventId);
    if (!ev || !Array.isArray(ev.variations)) return null;
    const enabled = ev.variations.filter((v) => v && v.enabled !== false && v.file);
    if (!enabled.length) return null;
    if (enabled.length === 1) {
      this.eventCursors.set(eventId, 0);
      return enabled[0];
    }
    const lastIdx = this.eventCursors.get(eventId);
    let idx;
    if (typeof lastIdx === 'number' && lastIdx >= 0 && lastIdx < enabled.length) {
      const pick = Math.floor(Math.random() * (enabled.length - 1));
      idx = pick >= lastIdx ? pick + 1 : pick;
    } else {
      idx = Math.floor(Math.random() * enabled.length);
    }
    this.eventCursors.set(eventId, idx);
    return enabled[idx];
  }

  stopBgmSlotSources(slot) {
    if (!slot) return;
    if (slot.mediaEl) {
      try {
        slot.mediaEl.onerror = null;
        slot.mediaEl.ontimeupdate = null;
        slot.mediaEl.onended = null;
        slot.mediaEl.pause();
        slot.mediaEl.src = '';
      } catch {
        // ignore
      }
      slot.mediaEl = null;
    }
    if (slot.sources.length) {
      for (const node of slot.sources) {
        try {
          if (typeof node.stop === 'function') node.stop();
        } catch {
          // ignore
        }
        try {
          node.disconnect();
        } catch {
          // ignore
        }
      }
      slot.sources = [];
    }
    slot.usingCustomFile = null;
  }

  startBgmSlotSource(slot) {
    if (!this.ctx || !slot) return;
    this.stopBgmSlotSources(slot);

    const v = this.pickRandomBgmVariation(slot.id);
    if (v) {
      const speed = clamp(finiteOr(v.speed, 1.0), 0.25, 4.0);
      const detuneCents = clamp(
        finiteOr(v.pitchSemitones, 0) * 100 + finiteOr(v.pitchCents, 0),
        -2400,
        2400
      );
      const rawRate = speed * Math.pow(2, detuneCents / 1200);
      const streamRate = Number.isFinite(rawRate) ? clamp(rawRate, 0.25, 4.0) : 1.0;
      const gainScale = clamp(finiteOr(v.gain, 1.0), 0, 3.0);

      // Always stream BGM tracks via HTMLAudioElement + MediaElementAudioSourceNode (never decode 3-min or 1-hr BGM!)
      if (typeof Audio !== 'undefined' && typeof this.ctx.createMediaElementSource === 'function') {
        const el = new Audio();
        el.preload = 'auto';
        el.loop = true;
        el.playbackRate = streamRate;
        const keepPitch = Math.abs(detuneCents) < 1;
        if ('preservesPitch' in el) el.preservesPitch = keepPitch;
        else if ('mozPreservesPitch' in el) el.mozPreservesPitch = keepPitch;
        else if ('webkitPreservesPitch' in el) el.webkitPreservesPitch = keepPitch;

        const trimStart = Math.max(0, finiteOr(v.trimStart, 0));
        const trimEnd = Math.max(0, finiteOr(v.trimEnd, 0));

        el.onerror = () => {
          const msg = `${describeMediaError(el.error)} (${v.file})`;
          console.error(`[SoundEngine] BGM stream failed for ${slot.id}:`, msg);
          if (slot.mediaEl === el) {
            this.stopBgmSlotSources(slot);
            const proc = this.createProceduralBgmLoop(slot.id, slot.filter);
            slot.sources = proc.sources;
            slot.sourceGainScale = proc.gain;
          }
        };

        el.addEventListener(
          'loadedmetadata',
          () => {
            if (slot.mediaEl !== el) return;
            const dur = finiteOr(el.duration, 0);
            if (trimStart > 0 && dur > 0) {
              el.currentTime = clamp(trimStart, 0, Math.max(0, dur - 0.05));
            }
          },
          { once: true }
        );

        if (trimEnd > trimStart) {
          el.ontimeupdate = () => {
            if (slot.mediaEl === el && el.currentTime >= trimEnd) {
              el.currentTime = trimStart;
            }
          };
        }

        const mediaSrc = this.ctx.createMediaElementSource(el);
        mediaSrc.connect(slot.filter);
        slot.mediaEl = el;
        slot.sources = [mediaSrc];
        slot.sourceGainScale = gainScale;
        slot.usingCustomFile = v.file;
        el.src = v.file;
        el.play().catch((err) => {
          if (slot.mediaEl !== el) return;
          console.error(`[SoundEngine] Could not start BGM stream (${v.file}):`, err);
        });
        return;
      }

      // Mock/non-DOM fallback for headless Node unit tests
      const buffer = this.bufferCache.get(v.file);
      if (buffer && !buffer.streamed) {
        const dur = Math.max(0.05, finiteOr(buffer.duration, 1.0));
        const trimStart = clamp(finiteOr(v.trimStart, 0), 0, Math.max(0, dur - 0.05));
        const rawEnd = finiteOr(v.trimEnd, 0);
        const trimEnd = rawEnd > trimStart ? Math.min(rawEnd, dur) : dur;
        const src = this.ctx.createBufferSource();
        src.buffer = buffer;
        src.loop = true;
        src.loopStart = trimStart;
        src.loopEnd = trimEnd;
        src.playbackRate.value = speed;
        if (src.detune) src.detune.value = detuneCents;
        src.connect(slot.filter);
        src.start(this.ctx.currentTime, trimStart);
        slot.sources = [src];
        slot.sourceGainScale = gainScale;
        slot.usingCustomFile = v.file;
        return;
      }
    }

    const proc = this.createProceduralBgmLoop(slot.id, slot.filter);
    slot.sources = proc.sources;
    slot.sourceGainScale = proc.gain;
    slot.usingCustomFile = null;
  }

  refreshCustomBgmBuffers() {
    if (!this.bgmInitialized) return;
    for (const slot of this.bgmSlots.values()) {
      if (!slot.sources.length) continue;
      const ev = this.manifestEvents.get(slot.id);
      const enabled = (ev?.variations || []).filter((v) => v && v.enabled !== false && v.file);
      const stillValid = slot.usingCustomFile && enabled.some((v) => v.file === slot.usingCustomFile);
      if (!stillValid && (enabled.length > 0 || slot.usingCustomFile !== null)) {
        this.startBgmSlotSource(slot);
      }
    }
  }

  createProceduralBgmLoop(slotId, destNode) {
    const ctx = this.ctx;
    const sources = [];
    const voiceFilter = ctx.createBiquadFilter();
    voiceFilter.type = 'lowpass';
    voiceFilter.Q.value = 0.7;
    voiceFilter.connect(destNode);

    if (slotId === 'bgm_boss_fight') {
      // Smooth warm minor bass/fifth synth pad (pure sine/triangle, ZERO harsh sawtooth static!)
      voiceFilter.frequency.value = 340;
      const pulseLfo = ctx.createOscillator();
      const pulseGain = ctx.createGain();
      pulseLfo.frequency.value = 1.4;
      pulseGain.gain.value = 95;
      pulseLfo.connect(pulseGain);
      pulseGain.connect(voiceFilter.frequency);
      pulseLfo.start();
      sources.push(pulseLfo);

      for (const [freq, type] of [[73.42, 'sine'], [110.0, 'triangle'], [174.61, 'sine']]) {
        const osc = ctx.createOscillator();
        osc.type = type;
        osc.frequency.value = freq;
        osc.connect(voiceFilter);
        osc.start();
        sources.push(osc);
      }
      return { sources, gain: 0.055 };
    }

    // Gentle meditative Taisho dawn harmonic pad (D4 / F#4 / A4)
    voiceFilter.frequency.value = 820;
    const swayLfo = ctx.createOscillator();
    const swayGain = ctx.createGain();
    swayLfo.frequency.value = 0.14;
    swayGain.gain.value = 180;
    swayLfo.connect(swayGain);
    swayGain.connect(voiceFilter.frequency);
    swayLfo.start();
    sources.push(swayLfo);

    for (const [freq, type] of [[293.66, 'sine'], [369.99, 'sine'], [440.0, 'triangle']]) {
      const osc = ctx.createOscillator();
      osc.type = type;
      osc.frequency.value = freq;
      osc.connect(voiceFilter);
      osc.start();
      sources.push(osc);
    }
    return { sources, gain: 0.05 };
  }

  selectBgmTrackForState(state) {
    if (!state || Number(state.stage_status || 0) !== 0 || state.in_map_2) {
      return null;
    }
    // Priority 1: Active Boss Fight (Teoni) always overrides daytime BGM
    if (state.boss) {
      return 'bgm_boss_fight';
    }
    // Priority 2: Daytime Exploration (06:00 sunrise up to 18:00 nightfall)
    const mins = Number(state.game_minutes);
    const hour = Number(state.clock_hour || 0);
    const isDaytime = Number.isFinite(mins) ? (mins >= 360 && mins < 1080) : (hour >= 6 && hour < 18);
    if (isDaytime) {
      return 'bgm_daytime';
    }
    return null;
  }

  stopBgm() {
    this.activeBgmId = null;
    this.bgmDuck = 0;
    if (this.bgmBus && this.ctx) {
      this.bgmBus.gain.setTargetAtTime(0.0001, this.ctx.currentTime, 0.06);
    }
    for (const slot of this.bgmSlots.values()) {
      slot.gainSmooth = 0;
      this.stopBgmSlotSources(slot);
      if (slot.gainNode && this.ctx) {
        slot.gainNode.gain.setTargetAtTime(0.0001, this.ctx.currentTime, 0.05);
      }
    }
  }

  // Called once per frame: handles Boss vs Daytime priority, ~1.4s smooth crossfading, and Pause/Dialogue/Sense ducking
  updateBgm(state, dt = 0.016, opts = {}) {
    if (!this.ctx || this.ctx.state !== 'running' || !state) return;
    this.ensureBgmSlots();

    const stepDt = clamp(Number(dt) || 0.016, 0.001, 0.05);
    const hardPause = Boolean(state.paused || opts.paused);
    const senseActive = Boolean(state.focused_sense_active || opts.focusedSense);
    const dialogueActive = Boolean(opts.dialogueActive);

    let targetDuck = 1.0;
    if (hardPause) targetDuck = 0.0;
    else if (senseActive) targetDuck = 0.16;
    else if (dialogueActive) targetDuck = 0.28;

    const duckAlpha = 1 - Math.exp(-stepDt * 8.5);
    this.bgmDuck += (targetDuck - this.bgmDuck) * duckAlpha;

    const now = this.ctx.currentTime;
    this.bgmBus.gain.setTargetAtTime(
      Math.max(0.0001, this.effectiveBgmGain()),
      now,
      0.045
    );

    const targetTrack = this.selectBgmTrackForState(state);
    this.activeBgmId = targetTrack;

    // Smooth crossfade constant (~1.35s 95% transition between silence, daytime, and boss BGM)
    const fadeAlpha = 1 - Math.exp(-stepDt * 2.25);
    const muffleCutoff = senseActive ? 1400 : dialogueActive ? 2600 : 20000;

    for (const slot of this.bgmSlots.values()) {
      const targetWeight = targetTrack === slot.id ? 1.0 : 0.0;
      if (targetWeight > 0.0 && slot.sources.length === 0) {
        this.startBgmSlotSource(slot);
      } else if (
        targetWeight > 0.0 &&
        !hardPause &&
        slot.mediaEl &&
        slot.mediaEl.paused &&
        slot.mediaEl.readyState >= 2
      ) {
        slot.mediaEl.play().catch(() => {});
      }

      slot.gainSmooth += (targetWeight - slot.gainSmooth) * fadeAlpha;
      if (targetWeight === 0.0 && slot.gainSmooth < 0.002 && slot.sources.length > 0) {
        slot.gainSmooth = 0;
        this.stopBgmSlotSources(slot);
      }

      const outGain = clamp(slot.gainSmooth * slot.sourceGainScale, 0, 3.0);
      slot.gainNode.gain.setTargetAtTime(Math.max(0.0001, outGain), now, 0.04);
      slot.filter.frequency.setTargetAtTime(muffleCutoff, now, 0.06);
    }
  }

  // Called once per animation frame (60 FPS) with live Tanjiro world state
  updateAmbience(state, dt = 0.016, opts = {}) {
    if (!this.ctx || this.ctx.state !== 'running' || !state) return;
    this.ensureAmbienceChannels();

    const stepDt = clamp(Number(dt) || 0.016, 0.001, 0.05);
    this.ambienceTime += stepDt;

    // 1. Duck / pause ambience smoothly during ESC Pause, Map 2, Modals, Dialogue, or Focused Sense (T)
    const hardSilence = Boolean(state.paused || state.in_map_2 || opts.paused);
    const senseActive = Boolean(state.focused_sense_active || opts.focusedSense);
    const dialogueActive = Boolean(opts.dialogueActive);

    let targetDuck = 1.0;
    if (hardSilence) targetDuck = 0.0;
    else if (senseActive) targetDuck = 0.14;
    else if (dialogueActive) targetDuck = 0.38;

    const duckAlpha = 1 - Math.exp(-stepDt * 10.0);
    this.ambienceDuck += (targetDuck - this.ambienceDuck) * duckAlpha;

    const now = this.ctx.currentTime;
    this.ambienceBus.gain.setTargetAtTime(
      Math.max(0.0001, this.effectiveAmbienceGain()),
      now,
      0.045
    );

    if (this.muted || this.ambienceDuck < 0.005) return;

    // 2. Indoor building muffle ratio from building_alphas (1.0 outdoors -> 0.10 indoors)
    let minRoofAlpha = 1.0;
    const alphas = state.building_alphas;
    if (Array.isArray(alphas)) {
      for (let i = 0; i < alphas.length; i++) {
        if (alphas[i] < minRoofAlpha) minRoofAlpha = alphas[i];
      }
    }
    const targetIndoor = clamp((1.0 - minRoofAlpha) / 0.88, 0, 1);
    const smoothRate = 1 - Math.exp(-stepDt * 6.5);
    this.indoorSmooth += (targetIndoor - this.indoorSmooth) * smoothRate;

    // 3. Time-of-day & Markov weather weights (0=Clear, 1=Foggy, 2=Rain)
    const weather = Number(state.current_weather) || 0;
    const isNightfall = (Number(state.clock_hour) || 0) >= 18;
    const targetDay = isNightfall ? 0.0 : clamp(Number(state.dawn_progress) || 0, 0, 1);
    const targetRain = weather === 2 ? 1.0 : 0.0;
    const targetFog = weather === 1 ? 1.0 : 0.0;

    const envRate = 1 - Math.exp(-stepDt * 2.2);
    this.dayWeightSmooth += (targetDay - this.dayWeightSmooth) * envRate;
    this.rainWeightSmooth += (targetRain - this.rainWeightSmooth) * envRate;
    this.fogWeightSmooth += (targetFog - this.fogWeightSmooth) * envRate;

    const px = Number(state.player_x) || 0;
    const py = Number(state.player_y) || 0;

    // 4. Nearest River / Bridge point (flat Float32Array scan)
    let riverBestD2 = Infinity;
    let riverDx = 0;
    const rp = this.riverPoints;
    for (let i = 0; i < rp.length; i += 2) {
      const dx = rp[i] - px;
      const dy = rp[i + 1] - py;
      const d2 = dx * dx + dy * dy;
      if (d2 < riverBestD2) {
        riverBestD2 = d2;
        riverDx = dx;
      }
    }
    const riverDist = riverBestD2 < Infinity ? Math.sqrt(riverBestD2) : 9999;

    // 5. Nearest Fire / Lantern / Hinokami Flame / Sunlight-Burning Demon
    let fireBestD2 = Infinity;
    let fireDx = 0;
    if ((Number(state.hinokami_timer) || 0) > 0) {
      // Tanjiro himself is engulfed in Hinokami solar fire!
      fireBestD2 = 0;
      fireDx = 0;
    } else {
      const lp = this.lanternPoints;
      for (let i = 0; i < lp.length; i += 2) {
        const dx = lp[i] - px;
        const dy = lp[i + 1] - py;
        const d2 = dx * dx + dy * dy;
        if (d2 < fireBestD2) {
          fireBestD2 = d2;
          fireDx = dx;
        }
      }
      // Sunlight-burning demons after 06:00 also emit localized fire crackle
      const demons = state.demons;
      if (Array.isArray(demons)) {
        for (let i = 0; i < demons.length; i++) {
          const d = demons[i];
          if (d && d.sun_burning) {
            const dx = d.x - px;
            const dy = d.y - py;
            const d2 = dx * dx + dy * dy;
            if (d2 < fireBestD2) {
              fireBestD2 = d2;
              fireDx = dx;
            }
          }
        }
      }
    }
    const fireDist = fireBestD2 < Infinity ? Math.sqrt(fireBestD2) : 9999;

    // 6. Apply Stereo Pan, Distance Attenuation, Crossfades & Indoor Low-Pass Muffle to all 6 channels
    const rainBedAtten = 1.0 - this.rainWeightSmooth * 0.42;
    this.applyAmbienceChannel(
      'ambience_forest_night',
      (1.0 - this.dayWeightSmooth) * rainBedAtten,
      0,
      0,
      this.indoorSmooth,
      now
    );

    this.applyAmbienceChannel(
      'ambience_forest_day',
      this.dayWeightSmooth * rainBedAtten,
      0,
      0,
      this.indoorSmooth,
      now
    );

    const riverSp = this.getSpatialConfig('ambience_river');
    const riverAtten = riverSp.positional !== false
      ? computeSpatialAttenuation(riverDist, riverSp.innerRadius, riverSp.maxRadius)
      : 1.0;
    const riverPan = riverSp.positional !== false
      ? computeStereoPan(riverDx, riverSp.stereoSpread)
      : 0;
    this.applyAmbienceChannel('ambience_river', riverAtten, riverPan, riverDist, this.indoorSmooth, now);

    const fireSp = this.getSpatialConfig('ambience_fire_torch');
    const fireAtten = fireSp.positional !== false
      ? computeSpatialAttenuation(fireDist, fireSp.innerRadius, fireSp.maxRadius)
      : 1.0;
    const firePan = fireSp.positional !== false
      ? computeStereoPan(fireDx, fireSp.stereoSpread)
      : 0;
    // Hinokami aura or interior flames shouldn't be over-muffled
    const fireIndoor = (Number(state.hinokami_timer) || 0) > 0 ? 0 : this.indoorSmooth * 0.65;
    this.applyAmbienceChannel('ambience_fire_torch', fireAtten, firePan, fireDist, fireIndoor, now);

    this.applyAmbienceChannel(
      'ambience_rain_heavy',
      this.rainWeightSmooth,
      0,
      0,
      this.indoorSmooth,
      now
    );

    // Directional stereo wind gusts sweeping across ears during Rain (and subtly during Foggy)
    const gustLfo = 0.55 + 0.45 * Math.sin(this.ambienceTime * 0.48 + Math.sin(this.ambienceTime * 0.19));
    const windWeight = this.rainWeightSmooth * gustLfo + this.fogWeightSmooth * 0.24 * gustLfo;
    const windPan = Math.sin(this.ambienceTime * 0.34) * 0.78;
    this.applyAmbienceChannel('ambience_wind_gust', windWeight, windPan, 0, this.indoorSmooth, now);

    this.lastSpatialDebug.riverDist = riverDist;
    this.lastSpatialDebug.riverPan = riverPan;
    this.lastSpatialDebug.fireDist = fireDist;
    this.lastSpatialDebug.firePan = firePan;
    this.lastSpatialDebug.indoor = this.indoorSmooth;
  }

  applyAmbienceChannel(eventId, weight, pan, _dist, indoorRatio, now) {
    const ch = this.ambienceChannels.get(eventId);
    if (!ch) return;
    const sp = this.getSpatialConfig(eventId);
    const inGain = clamp(Number(sp.indoorGain) || 0.4, 0.05, 1.0);
    const muffleHz = clamp(Number(sp.indoorMuffleHz) || 1000, 350, 18000);

    const shelterGain = 1.0 - indoorRatio * (1.0 - inGain);
    const finalGain = clamp(weight * ch.sourceGainScale * shelterGain, 0, 1.8);

    // Exponentially interpolate cutoff frequency between open air (18000 Hz) and sheltered interior (~900-1150 Hz)
    const targetHz = 18000 * Math.pow(muffleHz / 18000, clamp(indoorRatio, 0, 1));

    ch.gain.gain.setTargetAtTime(Math.max(0.0001, finalGain), now, 0.055);
    ch.filter.frequency.setTargetAtTime(targetHz, now, 0.06);
    if (ch.panner) {
      ch.panner.pan.setTargetAtTime(clamp(pan, -1, 1), now, 0.045);
    }
  }

  // ===========================================================================
  // MULTI-VARIATION MANIFEST SFX PLAYBACK + PROCEDURAL SYNTH FALLBACK
  // ===========================================================================

  playList(events) {
    if (!events || events.length === 0 || this.muted || !this.ctx || this.ctx.state !== 'running') {
      return;
    }
    const seen = new Set();
    for (const ev of events) {
      if (seen.has(ev)) continue;
      seen.add(ev);
      this.play(ev);
    }
  }

  pickVariationFromEvent(canonicalId, eventDef, _requestedKey = '') {
    const enabled = (eventDef?.variations || []).filter(
      (v) => v && v.enabled !== false && v.file && this.bufferCache.has(v.file)
    );
    if (!enabled.length) return null;
    if (enabled.length === 1) {
      this.eventCursors.set(canonicalId, 0);
      return enabled[0];
    }

    // Always enforce true random selection with strict no-immediate-repeat exclusion
    const lastIdx = this.eventCursors.get(canonicalId);
    let idx;
    if (typeof lastIdx === 'number' && lastIdx >= 0 && lastIdx < enabled.length) {
      const pick = Math.floor(Math.random() * (enabled.length - 1));
      idx = pick >= lastIdx ? pick + 1 : pick;
    } else {
      idx = Math.floor(Math.random() * enabled.length);
    }
    this.eventCursors.set(canonicalId, idx);
    return enabled[idx];
  }

  playCustomVariation(canonicalId, eventDef, variation, gainScale = 1.0, playOpts = null) {
    const buffer = this.bufferCache.get(variation.file);
    if (!buffer || buffer.streamed || !this.ctx || !this.sfxBus) return false;

    const dur = Math.max(0.05, finiteOr(buffer.duration, 1.0));
    const trimStart = clamp(finiteOr(variation.trimStart, 0), 0, Math.max(0, dur - 0.005));
    const rawEnd = finiteOr(variation.trimEnd, 0);
    const trimEnd = rawEnd > trimStart ? Math.min(rawEnd, dur) : dur;
    const sliceDur = Math.max(0.01, trimEnd - trimStart);

    const speed = clamp(finiteOr(variation.speed, 1.0), 0.25, 4.0);
    const pitchJitter = eventDef?.pitchJitterCents
      ? (Math.random() * 2 - 1) * finiteOr(eventDef.pitchJitterCents, 0)
      : 0;
    const detuneCents = clamp(
      finiteOr(variation.pitchSemitones, 0) * 100 +
      finiteOr(variation.pitchCents, 0) +
      pitchJitter,
      -2400,
      2400
    );

    const rawEffectiveRate = speed * Math.pow(2, detuneCents / 1200);
    const effectiveRate = Number.isFinite(rawEffectiveRate) ? clamp(rawEffectiveRate, 0.25, 4.0) : 1.0;
    const realDur = sliceDur / Math.max(0.05, effectiveRate);

    const volJitter = eventDef?.volumeJitterPct
      ? 1 + ((Math.random() * 2 - 1) * finiteOr(eventDef.volumeJitterPct, 0)) / 100
      : 1.0;
    const baseGain = clamp(finiteOr(variation.gain, 1.0), 0, 3.0);
    const gainVal = clamp(baseGain * volJitter * finiteOr(gainScale, 1.0), 0, 3.3);

    const fadeInSec = clamp(finiteOr(variation.fadeInMs, 0) / 1000, 0, realDur * 0.49);
    const fadeOutSec = clamp(finiteOr(variation.fadeOutMs, 0) / 1000, 0, realDur * 0.49);

    const src = this.ctx.createBufferSource();
    src.buffer = buffer;
    src.playbackRate.value = speed;
    if (src.detune) {
      src.detune.value = detuneCents;
    }

    const g = this.ctx.createGain();
    const now = this.ctx.currentTime;

    if (fadeInSec > 0.002) {
      g.gain.setValueAtTime(0.0001, now);
      g.gain.linearRampToValueAtTime(Math.max(0.0001, gainVal), now + fadeInSec);
    } else {
      g.gain.setValueAtTime(gainVal, now);
    }

    if (fadeOutSec > 0.002) {
      const fadeOutStart = now + Math.max(fadeInSec, realDur - fadeOutSec);
      g.gain.setValueAtTime(Math.max(0.0001, gainVal), fadeOutStart);
      g.gain.linearRampToValueAtTime(0.0001, now + realDur);
    }

    src.connect(g);
    if (playOpts && Number(playOpts.lowpassHz) > 0) {
      const lp = this.ctx.createBiquadFilter();
      lp.type = 'lowpass';
      lp.frequency.setValueAtTime(Number(playOpts.lowpassHz), now);
      g.connect(lp);
      lp.connect(this.sfxBus);
    } else {
      g.connect(this.sfxBus);
    }
    src.start(now, trimStart, sliceDur);
    return true;
  }

  // ===========================================================================
  // DIALOGUE VOICE-OVER (VO) CHANNEL WITH SMOOTH ~150ms SKIP / ADVANCE FADE-OUT
  // ===========================================================================

  registerDialogueVoFiles(dialogueDoc) {
    if (!dialogueDoc || !Array.isArray(dialogueDoc.lines)) return;
    for (const line of dialogueDoc.lines) {
      const f = line?.vo?.file;
      if (f && typeof f === 'string') {
        this.dialogueVoPaths.add(f);
        if (this.ctx && !this.bufferCache.has(f)) {
          this.loadAudioBuffer(f, { allowStream: false }).catch(() => {});
        }
      }
    }
  }

  stopDialogueVo(fadeMs = 150) {
    this.voPlaySeq += 1;
    const active = this.activeDialogueVo;
    if (!active) return;
    this.activeDialogueVo = null;

    if (active.endTimer) {
      clearTimeout(active.endTimer);
    }

    const { src, gainNode } = active;
    if (!this.ctx || !gainNode) {
      try {
        src?.stop();
        src?.disconnect();
      } catch {
        // Ignore already stopped source
      }
      return;
    }

    const fadeSec = clamp((Number(fadeMs) || 150) / 1000, 0.02, 0.50);
    const now = this.ctx.currentTime;
    try {
      const curGain = Math.max(0.0001, gainNode.gain.value);
      gainNode.gain.cancelScheduledValues(now);
      gainNode.gain.setValueAtTime(curGain, now);
      gainNode.gain.linearRampToValueAtTime(0.0001, now + fadeSec);
    } catch {
      // Ignore gain ramp edge errors
    }

    setTimeout(() => {
      try {
        src.onended = null;
        src.stop();
        src.disconnect();
      } catch {
        // Ignore already stopped source
      }
      try {
        gainNode.disconnect();
      } catch {
        // Ignore disconnect error
      }
    }, Math.round(fadeSec * 1000) + 35);
  }

  async playDialogueVo(voConfig) {
    const file = voConfig?.file;
    if (!file || this.muted || !this.ctx || !this.voBus) return false;
    if (this.ctx.state === 'suspended') {
      await this.ctx.resume().catch(() => {});
    }

    // Smoothly fade out any previous line VO over 150ms before starting the next line
    this.stopDialogueVo(150);
    const token = ++this.voPlaySeq;

    const buffer = await this.loadAudioBuffer(file, { allowStream: false });
    if (!buffer || buffer.streamed || token !== this.voPlaySeq || this.muted) {
      return false;
    }

    const dur = Math.max(0.05, finiteOr(buffer.duration, 1.0));
    const trimStart = clamp(finiteOr(voConfig.trimStart, 0), 0, Math.max(0, dur - 0.01));
    const rawEnd = finiteOr(voConfig.trimEnd, 0);
    const trimEnd = rawEnd > trimStart ? Math.min(rawEnd, dur) : dur;
    const sliceDur = Math.max(0.01, trimEnd - trimStart);
    const playbackRate = clamp(finiteOr(voConfig.playbackRate, 1.0), 0.25, 2.5);
    const gainVal = clamp(finiteOr(voConfig.gain, 1.0), 0, 3.0);

    const src = this.ctx.createBufferSource();
    src.buffer = buffer;
    src.playbackRate.value = playbackRate;

    const gainNode = this.ctx.createGain();
    const now = this.ctx.currentTime;
    gainNode.gain.setValueAtTime(0.0001, now);
    gainNode.gain.linearRampToValueAtTime(Math.max(0.0001, gainVal), now + 0.008);

    src.connect(gainNode);
    gainNode.connect(this.voBus);

    const realDurMs = Math.ceil((sliceDur / playbackRate) * 1000) + 60;
    const entry = { token, src, gainNode, endTimer: null };
    this.activeDialogueVo = entry;

    src.onended = () => {
      if (this.activeDialogueVo && this.activeDialogueVo.token === token) {
        this.activeDialogueVo = null;
      }
      try {
        gainNode.disconnect();
      } catch {
        // Ignore
      }
    };
    entry.endTimer = setTimeout(() => {
      if (this.activeDialogueVo && this.activeDialogueVo.token === token) {
        this.activeDialogueVo = null;
      }
    }, realDurMs);

    src.start(now, trimStart, sliceDur);
    return true;
  }

  play(name, gainScale = 1.0, playOpts = null) {
    if (this.muted || !this.ctx || this.ctx.state !== 'running') return;

    // 1. Check Sound Master v2.0 manifest (canonical ID or mapped legacy alias)
    const canonicalId = this.manifestEvents.has(name)
      ? name
      : LEGACY_TO_CANONICAL[name] || name;
    const eventDef = this.manifestEvents.get(canonicalId);
    if (eventDef) {
      const chosen = this.pickVariationFromEvent(canonicalId, eventDef, name);
      if (chosen && this.playCustomVariation(canonicalId, eventDef, chosen, gainScale, playOpts)) {
        return;
      }
    }

    // 2. Check legacy v1 manifest.sfx shape for backward compatibility
    const legMeta = this.legacyMeta.get(name);
    if (legMeta && legMeta.path && this.bufferCache.has(legMeta.path)) {
      const buf = this.bufferCache.get(legMeta.path);
      const src = this.ctx.createBufferSource();
      src.buffer = buf;
      const g = this.ctx.createGain();
      g.gain.value = (legMeta.gain !== undefined ? legMeta.gain : 0.9) * gainScale;
      src.connect(g);
      g.connect(this.sfxBus);
      src.start(this.ctx.currentTime);
      return;
    }

    // Execution & Will Power SFX must strictly use Studio audio files (never synthwave fallback)
    if (
      canonicalId === 'execution_stab' ||
      canonicalId === 'execution_slash' ||
      canonicalId === 'will_power_gain' ||
      name === 'exec_sleb' ||
      name === 'exec_srekk' ||
      name === 'decapitate'
    ) {
      return;
    }

    // 3. Seamless procedural Web Audio synthesis fallback
    this.playProcedural(name, gainScale, playOpts);
  }

  playThunder(intensity = 0.75) {
    if (this.muted || !this.ctx || this.ctx.state !== 'running') return;
    const str = clamp(Number(intensity) || 0.75, 0.35, 1.0);
    const scale = 0.65 + 0.45 * str;

    const eventDef = this.manifestEvents.get('weather_thunder_strike');
    if (eventDef) {
      const chosen = this.pickVariationFromEvent('weather_thunder_strike', eventDef, 'thunder');
      if (chosen && this.playCustomVariation('weather_thunder_strike', eventDef, chosen, scale)) {
        return;
      }
    }

    const legMeta = this.legacyMeta.get('thunder');
    if (legMeta && legMeta.path && this.bufferCache.has(legMeta.path)) {
      const buf = this.bufferCache.get(legMeta.path);
      const src = this.ctx.createBufferSource();
      src.buffer = buf;
      const g = this.ctx.createGain();
      g.gain.value = (legMeta.gain !== undefined ? legMeta.gain : 0.95) * scale;
      src.connect(g);
      g.connect(this.sfxBus);
      src.start(this.ctx.currentTime);
      return;
    }

    const t = this.ctx.currentTime;
    const dur = 1.25 + str * 0.75;

    if (str > 0.52) {
      this.noiseSweep(t, 0.26, 950 + str * 450, 140, 1.3, 0.18 + str * 0.22);
    }

    if (this.noiseBuffer) {
      const src = this.ctx.createBufferSource();
      src.buffer = this.noiseBuffer;
      src.loop = true;

      const filt = this.ctx.createBiquadFilter();
      filt.type = 'lowpass';
      filt.frequency.setValueAtTime(240 + str * 280, t);
      filt.frequency.exponentialRampToValueAtTime(75, t + dur);
      filt.Q.setValueAtTime(0.85, t);

      const g = this.ctx.createGain();
      const peak = 0.28 + str * 0.30;
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(peak, t + 0.045);
      g.gain.exponentialRampToValueAtTime(peak * 0.48, t + dur * 0.28);
      g.gain.linearRampToValueAtTime(peak * 0.56, t + dur * 0.40);
      g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

      src.connect(filt);
      filt.connect(g);
      g.connect(this.sfxBus);
      src.start(t);
      src.stop(t + dur + 0.04);
    }

    this.tone(t + 0.01, 'triangle', 68 + str * 14, 34, dur * 0.72, 0.14 + str * 0.14);
  }

  playProcedural(name, gainScale = 1.0, playOpts = null) {
    const t = this.ctx.currentTime;
    let outBus = this.sfxBus;

    if ((playOpts && Number(playOpts.lowpassHz) > 0) || Math.abs(gainScale - 1.0) > 0.01) {
      const g = this.ctx.createGain();
      g.gain.setValueAtTime(clamp(gainScale, 0, 2.5), t);
      if (playOpts && Number(playOpts.lowpassHz) > 0) {
        const lp = this.ctx.createBiquadFilter();
        lp.type = 'lowpass';
        lp.frequency.setValueAtTime(Number(playOpts.lowpassHz), t);
        g.connect(lp);
        lp.connect(this.sfxBus);
      } else {
        g.connect(this.sfxBus);
      }
      outBus = g;
    }

    switch (name) {
      case 'footstep_grass': {
        const j = 1 + (Math.random() * 2 - 1) * 0.05;
        this.noiseSweep(t, 0.072, 2100 * j, 940 * j, 1.4, 0.14, outBus);
        this.noiseSweep(t + 0.012, 0.055, 3150 * j, 1600 * j, 1.8, 0.08, outBus);
        this.tone(t, 'sine', 90 * j, 48, 0.05, 0.09, outBus);
        break;
      }
      case 'footstep_dirt': {
        const j = 1 + (Math.random() * 2 - 1) * 0.05;
        this.tone(t, 'triangle', 128 * j, 50, 0.062, 0.18, outBus);
        this.noiseSweep(t, 0.064, 860 * j, 340 * j, 1.2, 0.16, outBus);
        break;
      }
      case 'footstep_wet_dirt': {
        const j = 1 + (Math.random() * 2 - 1) * 0.05;
        this.tone(t, 'triangle', 112 * j, 46, 0.072, 0.17, outBus);
        this.noiseSweep(t, 0.092, 920 * j, 310 * j, 3.4, 0.19, outBus);
        this.noiseSweep(t + 0.016, 0.052, 2200 * j, 1050 * j, 2.2, 0.10, outBus);
        break;
      }
      case 'footstep_wood': {
        const j = 1 + (Math.random() * 2 - 1) * 0.04;
        this.tone(t, 'triangle', 208 * j, 122 * j, 0.072, 0.24, outBus);
        this.tone(t + 0.004, 'sine', 415 * j, 285 * j, 0.048, 0.14, outBus);
        this.noise(t, 0.022, 980 * j, 1.6, 0.09, outBus);
        break;
      }
      case 'footstep_stone': {
        const j = 1 + (Math.random() * 2 - 1) * 0.04;
        this.noise(t, 0.020, 2650 * j, 2.3, 0.19, outBus);
        this.tone(t, 'triangle', 680 * j, 310 * j, 0.034, 0.17, outBus);
        this.tone(t, 'sine', 165 * j, 74, 0.040, 0.13, outBus);
        break;
      }
      case 'slash1':
      case 'sword_slash_light':
        this.playSlash(t, 1100, 320, 0.11, 0.28);
        break;
      case 'slash2':
        this.playSlash(t, 1450, 390, 0.12, 0.30);
        break;
      case 'slash3':
        this.playSlash(t, 1750, 210, 0.19, 0.42);
        this.tone(t, 'triangle', 420, 140, 0.16, 0.16);
        break;
      case 'heavy_slash':
      case 'sword_slash_heavy':
        this.playSlash(t, 820, 150, 0.24, 0.48);
        this.tone(t, 'sawtooth', 190, 62, 0.20, 0.24);
        break;
      case 'sword_dash_attack':
        this.noiseSweep(t, 0.19, 2200, 420, 2.0, 0.38);
        this.tone(t, 'triangle', 620, 190, 0.14, 0.18);
        break;
      case 'parry_clang':
      case 'sword_clang_parry':
        this.noise(t, 0.055, 4200, 4.5, 0.36);
        this.tone(t, 'triangle', 1568, 1480, 0.32, 0.30);
        this.tone(t, 'sine', 2349, 2217, 0.38, 0.26);
        this.tone(t + 0.01, 'square', 3136, 2960, 0.16, 0.14);
        break;
      case 'block_thud':
      case 'sword_clang_block':
        this.tone(t, 'triangle', 165, 58, 0.14, 0.36);
        this.noise(t, 0.075, 780, 1.4, 0.28);
        break;
      case 'posture_break':
      case 'posture_break_enemy':
        this.noise(t, 0.15, 2200, 1.5, 0.30, outBus);
        this.tone(t, 'triangle', 380, 92, 0.28, 0.28, outBus);
        this.tone(t + 0.03, 'sine', 920, 460, 0.24, 0.16, outBus);
        break;
      case 'posture_break_player':
        this.noise(t, 0.20, 950, 1.1, 0.34, outBus);
        this.tone(t, 'triangle', 210, 52, 0.36, 0.34, outBus);
        this.tone(t + 0.02, 'sine', 135, 44, 0.34, 0.24, outBus);
        break;
      case 'dialogue_type': {
        const j = 1 + (Math.random() * 2 - 1) * 0.06;
        this.tone(t, 'sine', 540 * j, 410 * j, 0.026, 0.075, outBus);
        break;
      }
      case 'death_title_reveal':
        this.tone(t, 'sine', 96, 36, 0.85, 0.36, outBus);
        this.tone(t, 'triangle', 146.8, 55, 0.68, 0.24, outBus);
        this.noiseSweep(t, 0.55, 1100, 140, 1.0, 0.28, outBus);
        break;
      case 'exec_sleb':
      case 'execution_stab':
        this.noiseSweep(t, 0.24, 1450, 260, 1.8, 0.44);
        this.tone(t, 'sawtooth', 148, 48, 0.34, 0.38);
        this.tone(t + 0.02, 'triangle', 620, 220, 0.22, 0.22);
        break;
      case 'exec_srekk':
      case 'execution_slash':
        this.noiseSweep(t, 0.22, 4600, 680, 2.8, 0.48);
        this.tone(t, 'sine', 2640, 820, 0.20, 0.26);
        this.tone(t + 0.015, 'square', 1760, 440, 0.14, 0.18);
        this.tone(t + 0.03, 'sawtooth', 110, 34, 0.36, 0.34);
        break;
      case 'decapitate':
        this.noiseSweep(t, 0.28, 3600, 480, 2.2, 0.44);
        this.tone(t, 'sine', 2200, 660, 0.26, 0.24);
        this.tone(t + 0.03, 'sawtooth', 120, 36, 0.42, 0.40);
        break;
      case 'struggle_clash':
      case 'neck_struggle_hit':
        this.noise(t, 0.04, 3400, 3.8, 0.24);
        this.tone(t, 'square', 980, 1420, 0.06, 0.14);
        break;
      case 'will_power_gain':
        [659.25, 987.77, 1318.5].forEach((f, i) => {
          this.tone(t + i * 0.045, 'sine', f, f * 1.02, 0.22, 0.15);
        });
        break;
      case 'blood_splatter':
        this.noiseSweep(t, 0.14, 1100, 260, 1.3, 0.22);
        this.tone(t, 'sine', 200, 75, 0.09, 0.15);
        break;
      case 'demon_groan':
        this.tone(t, 'sawtooth', 122, 74, 0.46, 0.22);
        this.noiseSweep(t, 0.42, 320, 160, 2.2, 0.18);
        break;
      case 'demon_claw_attack':
        this.noiseSweep(t, 0.15, 2400, 480, 1.9, 0.30);
        this.tone(t, 'sawtooth', 260, 95, 0.12, 0.18);
        break;
      case 'demon_eye_glint':
        this.tone(t, 'sine', 1760, 2637, 0.13, 0.18);
        this.tone(t + 0.02, 'triangle', 880, 1318, 0.11, 0.12);
        break;
      case 'demon_death_dissolve':
        this.noiseSweep(t, 0.52, 1900, 220, 1.4, 0.22);
        this.tone(t, 'sine', 340, 95, 0.42, 0.15);
        break;
      case 'stealth_snap':
      case 'stealth_thread_snap':
        this.tone(t, 'triangle', 1420, 320, 0.14, 0.24, outBus);
        this.noise(t, 0.065, 2600, 2.8, 0.22, outBus);
        break;
      case 'herb_heal':
        [523.25, 659.25, 783.99, 1046.5].forEach((freq, i) => {
          this.tone(t + i * 0.055, 'sine', freq, freq * 1.01, 0.22, 0.18);
        });
        break;
      case 'talisman_pickup':
        [784.0, 1174.7, 1568.0].forEach((freq, i) => {
          this.tone(t + i * 0.05, 'triangle', freq, freq * 1.01, 0.22, 0.18);
        });
        break;
      case 'teoni_roar':
        this.noiseSweep(t, 0.72, 160, 480, 1.1, 0.44);
        this.tone(t, 'sawtooth', 98, 46, 0.70, 0.32);
        this.tone(t + 0.04, 'square', 73, 38, 0.65, 0.22);
        break;
      case 'teoni_slam':
      case 'teoni_heavy_slam':
        this.tone(t, 'sawtooth', 135, 34, 0.35, 0.42);
        this.noise(t, 0.22, 320, 0.9, 0.38);
        break;
      case 'lock_on':
        this.tone(t, 'triangle', 740, 1110, 0.055, 0.14);
        break;
      case 'rhythm_bonus':
        this.tone(t, 'sine', 1320, 1760, 0.12, 0.14);
        break;
      case 'hit':
      case 'sword_slash_hit':
        this.tone(t, 'triangle', 170, 52, 0.11, 0.34);
        this.noise(t, 0.06, 1600, 1.2, 0.22);
        break;
      case 'opening_thread_crit':
        this.tone(t, 'sine', 1975, 2637, 0.36, 0.28);
        this.tone(t + 0.02, 'triangle', 987, 1318, 0.40, 0.20);
        this.tone(t, 'sawtooth', 140, 42, 0.24, 0.35);
        this.noise(t, 0.14, 2400, 2.0, 0.26);
        break;
      case 'water_slash_1':
        this.noiseSweep(t, 0.16, 1650, 420, 2.4, 0.28, outBus);
        this.tone(t, 'sine', 580, 260, 0.14, 0.11, outBus);
        break;
      case 'water_slash_2':
        this.noiseSweep(t, 0.17, 1950, 480, 2.5, 0.30, outBus);
        this.tone(t, 'sine', 690, 310, 0.15, 0.11, outBus);
        break;
      case 'water_slash_3':
        this.noiseSweep(t, 0.24, 2250, 320, 2.8, 0.36, outBus);
        this.tone(t, 'sine', 780, 220, 0.20, 0.14, outBus);
        this.tone(t + 0.04, 'triangle', 1046, 523, 0.14, 0.08, outBus);
        break;
      case 'water_skill':
      case 'water_skill_cast':
        this.noiseSweep(t, 0.42, 420, 2100, 2.6, 0.32, outBus);
        this.tone(t, 'sine', 523, 784, 0.22, 0.13, outBus);
        this.tone(t + 0.07, 'sine', 659, 1046, 0.24, 0.11, outBus);
        break;
      case 'water_ult_strike':
        this.noiseSweep(t, 0.18, 2600, 380, 2.8, 0.34, outBus);
        this.tone(t, 'sine', 880, 320, 0.14, 0.14, outBus);
        this.tone(t + 0.02, 'triangle', 1318, 659, 0.10, 0.08, outBus);
        break;
      case 'water_ult_finish':
        this.noiseSweep(t, 0.48, 2400, 240, 2.2, 0.38, outBus);
        this.tone(t, 'sine', 659, 261, 0.36, 0.16, outBus);
        this.tone(t + 0.05, 'triangle', 1046, 392, 0.30, 0.12, outBus);
        break;
      case 'flame_slash_1':
        this.noiseSweep(t, 0.19, 980, 280, 1.5, 0.30, outBus);
        this.tone(t, 'triangle', 320, 130, 0.16, 0.14, outBus);
        break;
      case 'flame_slash_2':
        this.noiseSweep(t, 0.21, 1180, 310, 1.6, 0.32, outBus);
        this.tone(t, 'triangle', 390, 155, 0.18, 0.14, outBus);
        break;
      case 'flame_slash_3':
        this.noiseSweep(t, 0.28, 1320, 210, 1.4, 0.38, outBus);
        this.tone(t, 'triangle', 260, 96, 0.24, 0.18, outBus);
        this.tone(t + 0.03, 'sine', 520, 220, 0.18, 0.10, outBus);
        break;
      case 'hinokami_roar':
      case 'flame_skill_cast':
        this.noiseSweep(t, 0.55, 220, 960, 1.3, 0.36, outBus);
        this.tone(t, 'triangle', 146.8, 220, 0.42, 0.20, outBus);
        this.tone(t + 0.05, 'sine', 293.6, 440, 0.45, 0.16, outBus);
        this.tone(t + 0.10, 'sine', 587.3, 784, 0.36, 0.10, outBus);
        break;
      case 'flame_ult_ignite':
        this.noiseSweep(t, 0.65, 190, 1180, 1.2, 0.38, outBus);
        this.tone(t, 'triangle', 110, 220, 0.52, 0.22, outBus);
        this.tone(t + 0.04, 'sine', 220, 440, 0.50, 0.18, outBus);
        this.tone(t + 0.10, 'sine', 440, 880, 0.42, 0.12, outBus);
        break;
      case 'flame_ember_burst':
        this.noiseSweep(t, 0.44, 1400, 190, 1.1, 0.40, outBus);
        this.tone(t, 'triangle', 180, 56, 0.32, 0.24, outBus);
        this.noise(t + 0.06, 0.04, 3400, 3.2, 0.14, outBus);
        this.noise(t + 0.14, 0.035, 3900, 3.5, 0.11, outBus);
        break;
      case 'heavy_slash_windup':
        this.noiseSweep(t, 0.22, 340, 780, 1.8, 0.18, outBus);
        this.tone(t, 'sine', 120, 195, 0.20, 0.11, outBus);
        break;
      case 'heavy_slash_impact':
        this.tone(t, 'triangle', 145, 42, 0.19, 0.34, outBus);
        this.noiseSweep(t, 0.16, 1250, 180, 1.3, 0.30, outBus);
        this.tone(t + 0.01, 'sine', 620, 240, 0.11, 0.12, outBus);
        break;
      case 'dash_attack_slash':
        this.noiseSweep(t, 0.18, 2350, 420, 2.2, 0.34, outBus);
        this.tone(t, 'triangle', 640, 210, 0.13, 0.15, outBus);
        break;
      case 'pixel_spark_hit':
        this.noise(t, 0.032, 4200, 4.2, 0.22, outBus);
        this.tone(t, 'sine', 2280, 1480, 0.075, 0.15, outBus);
        this.tone(t + 0.01, 'triangle', 3120, 2040, 0.055, 0.09, outBus);
        break;
      case 'dodge':
      case 'dash_whoosh':
        this.noiseSweep(t, 0.14, 1800, 550, 1.6, 0.24);
        break;
      case 'alert':
        this.tone(t, 'square', 880, 1174, 0.07, 0.14);
        this.tone(t + 0.06, 'square', 1318, 1318, 0.09, 0.14);
        break;
      case 'exp_pickup':
        this.tone(t, 'sine', 784, 1174, 0.08, 0.12);
        break;
      case 'level_up':
        [587.3, 698.5, 784.0, 880.0, 1174.7].forEach((freq, i) => {
          this.tone(t + i * 0.075, 'triangle', freq, freq * 1.01, 0.24, 0.22);
        });
        break;
      case 'player_hit':
        this.tone(t, 'sawtooth', 165, 68, 0.22, 0.34);
        this.noise(t, 0.12, 650, 1.0, 0.26);
        break;
      case 'ui_upgrade':
        this.tone(t, 'triangle', 520, 780, 0.09, 0.16);
        break;
      case 'ui_focus':
      case 'ui_click':
        this.tone(t, 'triangle', 340, 190, 0.032, 0.14);
        this.noise(t, 0.018, 1250, 3.0, 0.08);
        break;
      case 'ui_equip':
        this.noise(t, 0.04, 2800, 3.5, 0.22);
        this.tone(t, 'square', 660, 990, 0.055, 0.12);
        this.tone(t + 0.035, 'triangle', 1320, 1760, 0.12, 0.16);
        break;
      case 'ui_confirm':
        this.tone(t, 'triangle', 220, 110, 0.06, 0.20);
        this.tone(t + 0.03, 'triangle', 520, 698, 0.09, 0.15);
        break;
      case 'ui_back':
        this.tone(t, 'triangle', 260, 145, 0.055, 0.14);
        break;
      case 'sense_activate':
        this.tone(t, 'sine', 440, 880, 0.30, 0.18);
        this.noiseSweep(t, 0.26, 300, 1600, 2.4, 0.14);
        break;
      case 'sense_ding':
      case 'sense_pulse_ding':
        this.tone(t, 'sine', 1567.98, 1567.98, 0.28, 0.24);
        this.tone(t + 0.005, 'triangle', 3135.96, 3120.0, 0.18, 0.12);
        break;
      case 'sense_hold_start':
      case 'sense_pulse_hold':
        this.tone(t, 'sine', 987.77, 1174.66, 0.16, 0.18);
        break;
      case 'sense_miss':
      case 'sense_miss_penalty':
        this.tone(t, 'triangle', 210, 130, 0.11, 0.14);
        break;
      case 'sense_complete':
        [1046.5, 1318.5, 1567.98, 2093.0].forEach((freq, i) => {
          this.tone(t + i * 0.05, 'sine', freq, freq * 1.005, 0.42, 0.20);
        });
        break;
      case 'dawn_victory':
        [523.25, 659.25, 783.99, 1046.5, 1318.5].forEach((freq, i) => {
          this.tone(t + i * 0.11, 'triangle', freq, freq, 0.65, 0.22);
        });
        break;
      case 'game_over':
        [392.0, 349.2, 293.7, 220.0].forEach((freq, i) => {
          this.tone(t + i * 0.18, 'triangle', freq, freq * 0.96, 0.36, 0.24);
        });
        break;
      case 'thunder':
      case 'weather_thunder_strike':
        this.playThunder(0.75);
        break;
    }
  }

  playSlash(t, startFreq, endFreq, dur, gainVal) {
    this.noiseSweep(t, dur, startFreq, endFreq, 2.2, gainVal);
    this.tone(t, 'sine', startFreq * 0.65, endFreq * 0.65, dur * 0.75, gainVal * 0.32);
  }

  tone(t, type, f0, f1, dur, peak, dest = this.sfxBus) {
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(f0, t);
    osc.frequency.exponentialRampToValueAtTime(Math.max(20, f1), t + dur);

    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(peak, t + 0.01);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    osc.connect(g);
    g.connect(dest || this.sfxBus);
    osc.start(t);
    osc.stop(t + dur + 0.02);
  }

  noise(t, dur, freq, q, peak, dest = this.sfxBus) {
    if (!this.noiseBuffer) return;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;
    const filt = this.ctx.createBiquadFilter();
    filt.type = 'bandpass';
    filt.frequency.setValueAtTime(freq, t);
    filt.Q.setValueAtTime(q, t);

    const g = this.ctx.createGain();
    g.gain.setValueAtTime(peak, t);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    src.connect(filt);
    filt.connect(g);
    g.connect(dest || this.sfxBus);
    src.start(t);
    src.stop(t + dur + 0.02);
  }

  noiseSweep(t, dur, f0, f1, q, peak, dest = this.sfxBus) {
    if (!this.noiseBuffer) return;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;
    const filt = this.ctx.createBiquadFilter();
    filt.type = 'bandpass';
    filt.frequency.setValueAtTime(f0, t);
    filt.frequency.exponentialRampToValueAtTime(Math.max(40, f1), t + dur);
    filt.Q.setValueAtTime(q, t);

    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(peak, t + 0.015);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    src.connect(filt);
    filt.connect(g);
    g.connect(dest || this.sfxBus);
    src.start(t);
    src.stop(t + dur + 0.02);
  }
}

export { SoundEngine as AudioManager };
