// Multi-Pass WebGL2 Pixel-Art Renderer for Demon Slayer Counterfeit 2.5 (Update 2)
// Architecture:
// - 12x12 Lazy Chunk-Cached Seamless World (192x192 tiles = 3072x3072 world units) sampling Pre-Baked 64x64 Procedural Tiles
// - Anti-Repetition Random 0/90/180/270° Rotation & X/Y Mirroring applied EXCLUSIVELY to Flat Ground Tiles
// - Deltarune-Style 3/4 Overhead Perspective + Strict Y-Sorting across Tanjiro, Demons, Varied Trees, Props, Bridges & 5 Building Styles
// - Masked Inverted Water Reflections & Slow Shimmering Glint on Flowing Rivers (Tile 6) & Rain Puddles (Tile 8)
// - Real-Time Dynamic Entity Shadows (Moonlight, Lanterns, Hinokami Fire & Yellow Parry Flashes)
// - 1024-Slot WebGL2 Instanced Ring Buffer for 10-Minute Blood Decals + 2D Raycasted Shadows + Darker Night Fog/Vignette + Post-06:00 Orange-to-Gold Sunrise

import { TILE_SIZE, ENTITY_SPRITE_SIZE } from './assets.js';

export const VIEW_W = 480;
export const VIEW_H = 270;

const RENDER_SCALE = 2; // 960x540 crisp framebuffer sampling 64x64 pre-baked tiles at 32px/tile!
const FB_W = VIEW_W * RENDER_SCALE;
const FB_H = VIEW_H * RENDER_SCALE;

const CHUNK_PX = 256; // 16 tiles * 16 world units
const CHUNK_DRAW_PX = CHUNK_PX * RENDER_SCALE; // 512x512 px high-detail chunk canvas
const BLOOD_MAX_SLOTS = 1024;
const BLOOD_STRIDE = 8; // [x, y, dirX, dirY, scale, variant, createdAt, active]
const BLOOD_LIFETIME_SEC = 600.0; // 10 full minutes
const BLOOD_FADE_START_SEC = 580.0;
const VIS_MARGIN = 48; // Generous culling margin for tall 3/4 cedar crowns & facades

// Hoisted module-level lookup tables (zero per-frame GC allocations in hot render paths!)
const DIR_NAMES = ['down', 'up', 'left', 'right'];
const NORMAL_ATTACK_ARCS = [
  [1.55, -1.35],  // Light 1: Crisp right-to-left kesa slash
  [-1.45, 1.40],  // Light 2: Snappy reverse rising diagonal
  [1.90, -1.85],  // Light 3: Wide spinning water-finisher cleave
];
const HEAVY_ATTACK_ARCS = [
  [2.05, -1.55],  // Heavy 1: Overhead weighty vertical-diagonal crush
  [-2.00, 1.65],  // Heavy 2: Deep reverse wide torso sweep
  [2.25, -1.95],  // Heavy 3: Full two-handed downward execution cleave
];
const IDLE_BLADE_ANGLES = [Math.PI * 0.28, -Math.PI * 0.28, Math.PI * 0.78, Math.PI * 0.18];
const WIND_THICKNESSES = [1.0, 1.7, 2.5, 3.3];
const BUILDING_PALETTES = [
  { wall: '#4d3726', trim: '#2a1d13', post: '#2e2016', win: '#e8a44a', porch: '#3c2b1e' }, // 0: Woodcutter's Cabin
  { wall: '#8f887b', trim: '#7a2528', post: '#692023', win: '#ffd166', porch: '#585c62' }, // 1: Ruined Mountain Shrine
  { wall: '#3c3746', trim: '#201d29', post: '#242030', win: '#b794f4', porch: '#2f2b38' }, // 2: Wisteria Guardhouse
  { wall: '#5e4b36', trim: '#382b1e', post: '#33261a', win: '#e8b364', porch: '#4c3e2e' }, // 3: Weathered Tea Shed
  { wall: '#3a423e', trim: '#1d2421', post: '#262e2a', win: '#f2c16b', porch: '#383e3c' }, // 4: Mossy Watchtower Cottage
];

const FULLSCREEN_VERT = `#version 300 es
precision highp float;
const vec2 POS[6] = vec2[6](
  vec2(-1.0, -1.0), vec2( 1.0, -1.0), vec2(-1.0,  1.0),
  vec2(-1.0,  1.0), vec2( 1.0, -1.0), vec2( 1.0,  1.0)
);
out vec2 v_uv;
void main() {
  vec2 p = POS[gl_VertexID];
  v_uv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}
`;

// Simple top-down 2D canvas blit shader (flips Y into right-side-up OpenGL FBO)
const BLIT_FRAG = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;
uniform sampler2D u_tex;
void main() {
  vec2 uv = vec2(v_uv.x, 1.0 - v_uv.y);
  outColor = texture(u_tex, uv);
}
`;

export class GameRenderer {
  constructor(displayCanvas, overlayCanvas, assets, sound = null) {
    this.displayCanvas = displayCanvas;
    this.overlayCanvas = overlayCanvas;
    this.assets = assets;
    this.sound = sound;

    this.displayCanvas.width = FB_W;
    this.displayCanvas.height = FB_H;
    this.overlayCanvas.width = VIEW_W * 2;
    this.overlayCanvas.height = VIEW_H * 2;
    this.ovCtx = this.overlayCanvas.getContext('2d');

    // Offscreen crisp 960x540 (2x) buffers drawn in 480x270 logical world coordinates:
    // 1. groundCanvas: Layer 1 (0.85x sky reflection) + visible 1.0x 64x64-sampled ground chunks + water reflections
    this.groundCanvas = document.createElement('canvas');
    this.groundCanvas.width = FB_W;
    this.groundCanvas.height = FB_H;
    this.groundCtx = this.groundCanvas.getContext('2d');
    this.groundCtx.imageSmoothingEnabled = false;

    // 1B. Reusable offscreen water reflection buffer (masked strictly to river & rain puddle tiles!)
    this.reflectCanvas = document.createElement('canvas');
    this.reflectCanvas.width = FB_W;
    this.reflectCanvas.height = FB_H;
    this.reflectCtx = this.reflectCanvas.getContext('2d');
    this.reflectCtx.imageSmoothingEnabled = false;

    // 2. entitiesCanvas: Dynamic shadows + strict Y-sorted 3/4 props/buildings/bridges/demons/Tanjiro + fading roofs + Layer 3 canopies
    this.entitiesCanvas = document.createElement('canvas');
    this.entitiesCanvas.width = FB_W;
    this.entitiesCanvas.height = FB_H;
    this.entitiesCtx = this.entitiesCanvas.getContext('2d');
    this.entitiesCtx.imageSmoothingEnabled = false;

    // 3. emissiveCanvas: Bloom mask (lantern glows, slashes, Opening Threads, fireflies, demon eyes, water shimmer glints)
    this.emissiveCanvas = document.createElement('canvas');
    this.emissiveCanvas.width = FB_W;
    this.emissiveCanvas.height = FB_H;
    this.emissiveCtx = this.emissiveCanvas.getContext('2d');
    this.emissiveCtx.imageSmoothingEnabled = false;

    // Lazy chunked world cache (12x12 chunks of 512x512 px ground + optional waterMask)
    this.chunks = [];
    this.propBuckets = [];
    this.chunksX = 12;
    this.chunksY = 12;
    this.chunkTiles = 16;
    this.worldW = 3072;
    this.worldH = 3072;
    this.mapData = null;

    // Layer 1 (0.85x) pre-rendered tileable sky/water reflection textures (night & dawn)
    this.skyReflectNight = this.buildSkyReflectionCanvas(false);
    this.skyReflectDawn = this.buildSkyReflectionCanvas(true);

    // Pre-rendered static minimap terrain base & O(1) outdoor rain-splash mask
    this.minimapBase = null;
    this.outdoorSplashMask = null;

    // Fixed-capacity 1024-slot Blood Decal Ring Buffer (zero per-frame heap allocations!)
    this.bloodSlots = new Float32Array(BLOOD_MAX_SLOTS * BLOOD_STRIDE);
    this.bloodStaging = new Float32Array(BLOOD_MAX_SLOTS * BLOOD_STRIDE);
    this.bloodCursor = 0;
    this.bloodCount = 0;
    this.bloodActiveVisible = 0;

    // Pre-allocated uniform upload arrays (zero per-frame allocations!)
    this.lightPosRad = new Float32Array(20 * 4);
    this.lightColors = new Float32Array(20 * 3);

    // Pre-allocated Layer 3 (1.22x) foreground ambient fireflies / dawn petals
    this.ambientMotes = [];
    for (let i = 0; i < 48; i++) {
      const h = ((i * 2654435761) ^ 0x5f3759df) >>> 0;
      this.ambientMotes.push({
        x: h % 3072,
        y: (h >>> 11) % 3072,
        phase: (i * 1.37) % (Math.PI * 2),
        speedX: ((i % 7) - 3) * 3.2 + 4.5,
        speedY: ((i % 5) - 2) * 2.4 + 2.8,
      });
    }

    // Reusable Y-sort draw array (avoids per-frame GC spikes)
    this.drawList = [];

    // WebGL2 state & runtime display settings
    this.gl = null;
    this.useWebGL2 = false;
    this.fallbackCtx = null;
    this.showVectors = false;
    this.screenShakeEnabled = true;
    this.postureBarAlpha = 0;
    this.postureHoldTimer = 0;
    this.lastPlayerPosture = 10.0;
    this.time = 0;
    // [SPRINT 3 - BAB 5]: Smoothly interpolated 3-State Weather visual weights (0=Clear, 1=Foggy, 2=Rain)
    this.weatherFogSmooth = 0;
    this.weatherRainSmooth = 0;

    // Occasional Rain Lightning & Delayed Thunder State
    this.lightningTimer = 4.5 + Math.random() * 6.0;
    this.lightningActive = false;
    this.lightningElapsed = 0;
    this.lightningDuration = 0.80;
    this.lightningIntensity = 0;
    this.lightningSecondPeak = false;
    this.lightningAmt = 0;
    this.lightningColor = new Float32Array([0.98, 0.99, 1.0]);
    this.pendingThunderDelay = -1;
    this.pendingThunderIntensity = 0.75;
    this.wasRaining = false;

    // Cached GL handles
    this.fullscreenVao = null;
    this.bloodVao = null;
    this.bloodVbo = null;
    this.blitProg = null;
    this.groundWaterProg = null;
    this.bloodProg = null;
    this.lightProg = null;
    this.postProg = null;

    this.groundTex = null;
    this.entitiesTex = null;
    this.emissiveTex = null;
    this.occluderTex = null;
    this.tileMapTex = null;
    this.sceneTex = null;
    this.sceneFbo = null;
    this.litTex = null;
    this.litFbo = null;

    this.blitUniforms = {};
    this.groundWaterUniforms = {};
    this.bloodUniforms = {};
    this.lightUniforms = {};
    this.postUniforms = {};
  }

  async init() {
    try {
      const gl = this.displayCanvas.getContext('webgl2', {
        alpha: false,
        antialias: false,
        depth: false,
        stencil: false,
        preserveDrawingBuffer: false,
      });
      if (!gl) throw new Error('WebGL2 unavailable');

      const [groundWaterFrag, lightFrag, postFrag, bloodVert, bloodFrag] = await Promise.all([
        fetch('shaders/ground_water.frag.glsl', { cache: 'no-cache' }).then((r) => {
          if (!r.ok) throw new Error('Failed to load ground_water shader');
          return r.text();
        }),
        fetch('shaders/lighting.frag.glsl', { cache: 'no-cache' }).then((r) => {
          if (!r.ok) throw new Error('Failed to load lighting shader');
          return r.text();
        }),
        fetch('shaders/post.frag.glsl', { cache: 'no-cache' }).then((r) => {
          if (!r.ok) throw new Error('Failed to load post shader');
          return r.text();
        }),
        fetch('shaders/blood.vert.glsl', { cache: 'no-cache' }).then((r) => {
          if (!r.ok) throw new Error('Failed to load blood vertex shader');
          return r.text();
        }),
        fetch('shaders/blood.frag.glsl', { cache: 'no-cache' }).then((r) => {
          if (!r.ok) throw new Error('Failed to load blood fragment shader');
          return r.text();
        }),
      ]);

      this.gl = gl;
      this.blitProg = this.createProgram(FULLSCREEN_VERT, BLIT_FRAG);
      this.groundWaterProg = this.createProgram(FULLSCREEN_VERT, groundWaterFrag);
      this.bloodProg = this.createProgram(bloodVert, bloodFrag);
      this.lightProg = this.createProgram(FULLSCREEN_VERT, lightFrag);
      this.postProg = this.createProgram(FULLSCREEN_VERT, postFrag);

      this.fullscreenVao = gl.createVertexArray();

      // Setup Instanced VAO + Fixed-Capacity Dynamic VBO for 1024 blood decals
      this.bloodVao = gl.createVertexArray();
      this.bloodVbo = gl.createBuffer();
      gl.bindVertexArray(this.bloodVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.bloodVbo);
      gl.bufferData(gl.ARRAY_BUFFER, this.bloodStaging.byteLength, gl.DYNAMIC_DRAW);

      const strideBytes = BLOOD_STRIDE * 4;
      // location 0: vec4 a_posDir (x, y, dirX, dirY)
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 4, gl.FLOAT, false, strideBytes, 0);
      gl.vertexAttribDivisor(0, 1);
      // location 1: vec4 a_meta (scale, variant, alpha, unused)
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 4, gl.FLOAT, false, strideBytes, 16);
      gl.vertexAttribDivisor(1, 1);
      gl.bindVertexArray(null);

      // Offscreen WebGL textures & FBOs at crisp 960x540 (RENDER_SCALE = 2)
      this.groundTex = this.createTexture(FB_W, FB_H, gl.NEAREST);
      this.entitiesTex = this.createTexture(FB_W, FB_H, gl.NEAREST);
      this.emissiveTex = this.createTexture(FB_W, FB_H, gl.LINEAR);
      this.sceneTex = this.createTexture(FB_W, FB_H, gl.NEAREST);
      this.litTex = this.createTexture(FB_W, FB_H, gl.NEAREST);

      this.sceneFbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.sceneFbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.sceneTex, 0);

      this.litFbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.litFbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.litTex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);

      this.cacheUniforms();
      this.useWebGL2 = true;
    } catch (err) {
      console.warn('Falling back to 2D Canvas renderer:', err.message);
      this.useWebGL2 = false;
      this.fallbackCtx = this.displayCanvas.getContext('2d');
      if (this.fallbackCtx) this.fallbackCtx.imageSmoothingEnabled = false;
    }
  }

  buildSkyReflectionCanvas(isDawn) {
    const c = document.createElement('canvas');
    c.width = 256;
    c.height = 256;
    const ctx = c.getContext('2d');
    ctx.imageSmoothingEnabled = false;

    // Deep reflective water sky bands visible underneath the semi-translucent Frozen Lake
    const bands = isDawn
      ? ['#2a3d52', '#3d586e', '#5e7682', '#94866b', '#bf9b67', '#7b8085', '#425b70', '#2a3d52']
      : ['#091220', '#0c182c', '#10213b', '#142a4a', '#19355c', '#122644', '#0d1c33', '#091220'];
    const bandH = 32;
    for (let i = 0; i < bands.length; i++) {
      ctx.fillStyle = bands[i];
      ctx.fillRect(0, i * bandH, 256, bandH);
    }

    // Crisp reflected moonlight / sunrise cloud streaks & water ripples
    for (let i = 0; i < 64; i++) {
      const h = ((i * 73856093) ^ 0x9e3779b9) >>> 0;
      const rx = h % 240;
      const ry = (h >>> 9) % 252;
      const rw = 8 + (h % 18);
      ctx.fillStyle = isDawn ? 'rgba(255, 224, 152, 0.28)' : 'rgba(130, 188, 240, 0.22)';
      ctx.fillRect(rx, ry, rw, 2);
    }

    // Reflected stars (night) or golden cloud flecks (dawn)
    for (let i = 0; i < 42; i++) {
      const h = ((i * 19349663) ^ 0x1234567) >>> 0;
      const sx = h % 254;
      const sy = (h >>> 10) % 254;
      ctx.fillStyle = isDawn ? 'rgba(255, 238, 186, 0.45)' : 'rgba(218, 238, 255, 0.65)';
      ctx.fillRect(sx, sy, (i % 4 === 0) ? 2 : 1, (i % 4 === 0) ? 2 : 1);
    }

    // Reflected moon/sun disc shimmer
    ctx.fillStyle = isDawn ? 'rgba(255, 220, 128, 0.35)' : 'rgba(190, 224, 255, 0.24)';
    ctx.fillRect(110, 96, 36, 12);
    ctx.fillRect(118, 90, 20, 24);
    ctx.fillStyle = isDawn ? 'rgba(255, 242, 195, 0.55)' : 'rgba(232, 245, 255, 0.45)';
    ctx.fillRect(122, 96, 12, 12);

    return c;
  }

  clearBloodDecals() {
    this.bloodSlots.fill(0);
    this.bloodCursor = 0;
    this.bloodCount = 0;
    this.bloodActiveVisible = 0;
  }

  resetLightning() {
    this.lightningActive = false;
    this.lightningElapsed = 0;
    this.lightningAmt = 0;
    this.pendingThunderDelay = -1;
    this.lightningTimer = 4.5 + Math.random() * 6.0;
    this.wasRaining = false;
  }

  triggerLightningStrike(intensityOverride = null) {
    const intensity = intensityOverride !== null
      ? Math.max(0.35, Math.min(1.0, intensityOverride))
      : 0.45 + Math.random() * 0.55;
    this.lightningActive = true;
    this.lightningElapsed = 0;
    this.lightningDuration = 0.68 + intensity * 0.28;
    this.lightningIntensity = intensity;
    this.lightningSecondPeak = intensity > 0.62 && Math.random() < 0.65;
    // Schedule delayed thunder 180ms - 550ms AFTER the visual flash begins (closer strong strikes sooner!)
    const strNorm = Math.max(0, Math.min(1, (intensity - 0.45) / 0.55));
    this.pendingThunderDelay = Math.max(0.18, Math.min(0.55, 0.18 + (1.0 - strNorm) * 0.30 + Math.random() * 0.07));
    this.pendingThunderIntensity = intensity;
  }

  updateLightning(dt, state, focusedSenseData, allowTrigger = true) {
    const isRaining = Boolean(state && state.current_weather === 2 && !state.in_map_2);
    const senseActive = Boolean((focusedSenseData && focusedSenseData.darkness > 0.02) || (state && state.focused_sense_active));
    const isPaused = Boolean(!state || state.paused);

    if (isRaining && !this.wasRaining) {
      this.lightningTimer = Math.min(this.lightningTimer, 4.0 + Math.random() * 5.5);
    }
    this.wasRaining = isRaining;

    if (senseActive) {
      this.lightningActive = false;
      this.lightningAmt = 0;
      this.pendingThunderDelay = -1;
      return;
    }

    if (isPaused || !allowTrigger) {
      return;
    }

    if (this.pendingThunderDelay >= 0) {
      this.pendingThunderDelay -= dt;
      if (this.pendingThunderDelay <= 0) {
        this.pendingThunderDelay = -1;
        if (isRaining && this.sound) {
          this.sound.playThunder(this.pendingThunderIntensity);
        }
      }
    }

    if (!isRaining) {
      this.pendingThunderDelay = -1;
    } else if (!this.lightningActive) {
      this.lightningTimer -= dt;
      if (this.lightningTimer <= 0) {
        this.triggerLightningStrike();
        this.lightningTimer = 9.0 + Math.random() * 13.0; // Occasional 9-22s storm cadence
      }
    }

    if (this.lightningActive) {
      this.lightningElapsed += dt;
      const t = this.lightningElapsed;
      const dur = Math.max(0.4, this.lightningDuration);
      if (t >= dur) {
        this.lightningActive = false;
        this.lightningAmt = 0;
        return;
      }

      // Rapid initial flash peak at t = 0..25ms + smooth exponential decay + optional storm flicker beat
      const rise = Math.min(1, (t + 0.022) / 0.042);
      const mainEnv = rise * Math.exp(-Math.max(0, t - 0.02) * 5.5);
      let secEnv = 0;
      if (this.lightningSecondPeak && t > 0.11) {
        const st = t - 0.14;
        const secRise = st >= 0 ? 1.0 : (t - 0.11) / 0.03;
        secEnv = secRise * Math.exp(-Math.max(0, st) * 6.8) * 0.72;
      }
      const env = Math.max(mainEnv, secEnv);
      this.lightningAmt = Math.max(0, Math.min(1.0, env * this.lightningIntensity));

      // Smooth hue progression: Crisp White -> Electric Blue -> Deep Violet
      const p = Math.max(0, Math.min(1, t / dur));
      let r, g, b;
      if (p < 0.18) {
        const u = p / 0.18;
        r = 0.98 + (0.40 - 0.98) * u;
        g = 0.99 + (0.68 - 0.99) * u;
        b = 1.0;
      } else if (p < 0.55) {
        const u = (p - 0.18) / 0.37;
        r = 0.40 + (0.50 - 0.40) * u;
        g = 0.68 + (0.26 - 0.68) * u;
        b = 1.0 + (0.86 - 1.0) * u;
      } else {
        const u = (p - 0.55) / 0.45;
        r = 0.50 + (0.36 - 0.50) * u;
        g = 0.26 + (0.14 - 0.26) * u;
        b = 0.86 + (0.68 - 0.86) * u;
      }
      this.lightningColor[0] = r;
      this.lightningColor[1] = g;
      this.lightningColor[2] = b;
    } else {
      this.lightningAmt = 0;
    }
  }

  pushBloodEvents(events) {
    if (!events || events.length === 0) return;
    for (let i = 0; i < events.length; i++) {
      const e = events[i];
      const base = this.bloodCursor * BLOOD_STRIDE;
      this.bloodSlots[base + 0] = e[0]; // world x
      this.bloodSlots[base + 1] = e[1]; // world y
      this.bloodSlots[base + 2] = e[2]; // dir_x
      this.bloodSlots[base + 3] = e[3]; // dir_y
      this.bloodSlots[base + 4] = e[4]; // scale
      this.bloodSlots[base + 5] = e[5]; // variant (0..3)
      this.bloodSlots[base + 6] = this.time; // creation timestamp (sec)
      this.bloodSlots[base + 7] = 1.0; // active flag
      this.bloodCursor = (this.bloodCursor + 1) % BLOOD_MAX_SLOTS;
      if (this.bloodCount < BLOOD_MAX_SLOTS) this.bloodCount++;
    }
  }

  setMapData(mapInit) {
    this.mapData = mapInit;
    this.chunkTiles = mapInit.chunk_tiles || 16;
    this.chunksX = Math.ceil(mapInit.width / this.chunkTiles);
    this.chunksY = Math.ceil(mapInit.height / this.chunkTiles);
    this.worldW = mapInit.width * TILE_SIZE;
    this.worldH = mapInit.height * TILE_SIZE;
    // Lazy chunk cache: chunks bake on first camera entry (~0.4ms each, cached forever!)
    this.chunks = new Array(this.chunksX * this.chunksY).fill(null);

    // Fast spatial bucketing of all 3/4 WorldProps by chunk (zero full-map prop scan per frame!)
    this.propBuckets = Array.from({ length: this.chunksX * this.chunksY }, () => []);
    const props = mapInit.props || [];
    for (let i = 0; i < props.length; i++) {
      const p = props[i];
      const cx = Math.max(0, Math.min(this.chunksX - 1, Math.floor(p.x / CHUNK_PX)));
      const cy = Math.max(0, Math.min(this.chunksY - 1, Math.floor(p.y / CHUNK_PX)));
      this.propBuckets[cy * this.chunksX + cx].push(p);
    }

    // Pre-build static minimap base canvas (1px per tile)
    this.buildMinimapBase(mapInit);

    // Pre-build O(1) outdoor tile masks (shared by WebGL2 tileMapTex AND 2D ground raindrop splashes!)
    const totalTiles = mapInit.width * mapInit.height;
    const buildings = mapInit.buildings || [];
    this.outdoorSplashMask = new Uint8Array(totalTiles);
    const tmBytes = this.useWebGL2 && this.gl ? new Uint8Array(totalTiles * 4) : null;
    for (let ty = 0; ty < mapInit.height; ty++) {
      const wy = ty * TILE_SIZE + 8;
      const rowOff = ty * mapInit.width;
      for (let tx = 0; tx < mapInit.width; tx++) {
        const wx = tx * TILE_SIZE + 8;
        const idx = rowOff + tx;
        const t = mapInit.tiles[idx];
        let inBldg = false;
        for (let b = 0; b < buildings.length; b++) {
          const bd = buildings[b];
          if (wx >= bd.roof_x - 4 && wx <= bd.roof_x + bd.roof_w + 4 && wy >= bd.roof_y - 10 && wy <= bd.roof_y + bd.roof_h + 2) {
            inBldg = true;
            break;
          }
        }
        this.outdoorSplashMask[idx] = !inBldg && t !== 1 && t !== 5 ? 1 : 0;
        if (tmBytes) {
          const outdoorWalkable = !inBldg && (t === 0 || t === 4 || t === 8);
          tmBytes[idx * 4 + 0] = t;
          tmBytes[idx * 4 + 1] = inBldg ? 255 : 0;
          tmBytes[idx * 4 + 2] = outdoorWalkable ? 255 : 0;
          tmBytes[idx * 4 + 3] = 255;
        }
      }
    }

    // Upload solid wall occluder texture (ONLY Tile 1 blocks light rays — rivers/water let moonlight & lanterns shine over!)
    if (this.useWebGL2 && this.gl) {
      const gl = this.gl;
      if (this.occluderTex) gl.deleteTexture(this.occluderTex);
      const occBytes = new Uint8Array(totalTiles * 4);
      for (let i = 0; i < mapInit.tiles.length; i++) {
        const solid = mapInit.tiles[i] === 1 ? 255 : 0;
        occBytes[i * 4 + 0] = solid;
        occBytes[i * 4 + 1] = solid;
        occBytes[i * 4 + 2] = solid;
        occBytes[i * 4 + 3] = 255;
      }
      this.occluderTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, this.occluderTex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        mapInit.width,
        mapInit.height,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        occBytes
      );

      // Phase 2.3 & 2.5: Upload 192x192 tile/outdoor mask texture ONCE for clear reflective water & outdoor-ground-only rain sheen!
      if (this.tileMapTex) gl.deleteTexture(this.tileMapTex);
      this.tileMapTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, this.tileMapTex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        mapInit.width,
        mapInit.height,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        tmBytes
      );
    }
  }

  // Lazy high-detail chunk baker (512x512 px = 32px/tile sampled from pre-baked 64x64 procedural atlas!)
  // Anti-repetition random 0/90/180/270° rotation + X/Y mirror is applied EXCLUSIVELY to flat ground tiles (0, 2, 4, 6, 8)!
  getOrBakeChunk(cx, cy) {
    const idx = cy * this.chunksX + cx;
    if (this.chunks[idx]) return this.chunks[idx];

    const mapInit = this.mapData;
    const chunkTiles = this.chunkTiles;
    const tilePx = TILE_SIZE * RENDER_SCALE; // 32 px per tile on chunk canvas

    const cCanvas = document.createElement('canvas');
    cCanvas.width = chunkTiles * tilePx;
    cCanvas.height = chunkTiles * tilePx;
    const ctx = cCanvas.getContext('2d');
    ctx.imageSmoothingEnabled = true; // Clean 64x64 -> 32x32 mip-sharp downsampling!

    let waterMaskCanvas = null;
    let wmCtx = null;

    const findBuildingAt = (tx, ty) => {
      const wx = tx * TILE_SIZE + 8;
      const wy = ty * TILE_SIZE + 8;
      for (const b of mapInit.buildings || []) {
        if (wx >= b.roof_x && wx < b.roof_x + b.roof_w && wy >= b.roof_y && wy < b.roof_y + b.roof_h) {
          return b;
        }
      }
      return null;
    };

    const findBridgeAt = (tx, ty) => {
      const wx = tx * TILE_SIZE + 8;
      const wy = ty * TILE_SIZE + 8;
      for (const br of mapInit.bridges || []) {
        if (wx >= br.x && wx < br.x + br.w && wy >= br.y && wy < br.y + br.h) {
          return br;
        }
      }
      return null;
    };

    const ensureWaterMask = () => {
      if (!waterMaskCanvas) {
        waterMaskCanvas = document.createElement('canvas');
        waterMaskCanvas.width = chunkTiles * tilePx;
        waterMaskCanvas.height = chunkTiles * tilePx;
        wmCtx = waterMaskCanvas.getContext('2d');
        wmCtx.imageSmoothingEnabled = false;
      }
    };

    for (let ly = 0; ly < chunkTiles; ly++) {
      const ty = cy * chunkTiles + ly;
      if (ty >= mapInit.height) continue;
      for (let lx = 0; lx < chunkTiles; lx++) {
        const tx = cx * chunkTiles + lx;
        if (tx >= mapInit.width) continue;

        const tile = mapInit.tiles[ty * mapInit.width + tx];
        const px = lx * tilePx;
        const py = ly * tilePx;

        // Deterministic per-tile hash for anti-repetition variant, rotation, and mirroring
        const hash = ((Math.imul(tx, 73856093) ^ Math.imul(ty, 19349663) ^ 0x45d9f3b) >>> 0);
        const rot90 = hash & 3;
        const flipX = ((hash >>> 2) & 1) === 1;
        const flipY = ((hash >>> 3) & 1) === 1;

        if (tile === 0) {
          // Flat Ground: Damp Forest Moss/Grass — random 0/90/180/270° + X/Y mirror!
          this.assets.drawAtlasTile(ctx, (hash >>> 4) % 4, 0, px, py, tilePx, rot90, flipX, flipY);
        } else if (tile === 4) {
          // Flat Ground: Winding Muddy Dirt Trail — random 0/90/180/270° + X/Y mirror!
          this.assets.drawAtlasTile(ctx, 4 + ((hash >>> 4) % 3), 0, px, py, tilePx, rot90, flipX, flipY);
        } else if (tile === 2) {
          // Flat Ground: Frozen Lake Ice (semi-translucent over Layer 1 sky!) — random transform!
          this.assets.drawAtlasTile(ctx, 2 + ((hash >>> 4) % 3), 1, px, py, tilePx, rot90, flipX, flipY);
        } else if (tile === 6) {
          // Flat Ground: Flowing Mountain Riverbed — random transform + full river water mask!
          this.assets.drawAtlasTile(ctx, 5 + ((hash >>> 4) % 2), 1, px, py, tilePx, rot90, flipX, flipY);
          ensureWaterMask();
          wmCtx.fillStyle = '#ffffff';
          wmCtx.fillRect(px, py, tilePx, tilePx);
        } else if (tile === 8) {
          // Flat Ground: Walkable Rain Puddle — random transform + organic elliptical puddle water mask!
          this.assets.drawAtlasTile(ctx, 7, (hash >>> 4) & 1, px, py, tilePx, rot90, flipX, flipY);
          ensureWaterMask();
          wmCtx.fillStyle = '#ffffff';
          wmCtx.beginPath();
          wmCtx.ellipse(px + tilePx * 0.5, py + tilePx * 0.5, tilePx * 0.36, tilePx * 0.33, (rot90 * Math.PI) * 0.25, 0, Math.PI * 2);
          wmCtx.fill();
        } else if (tile === 5) {
          // Interior Timber Floor Planks (orientation-locked horizontal boards — horizontal flip ONLY)
          this.assets.drawAtlasTile(ctx, (hash >>> 4) & 1, 2, px, py, tilePx, 0, flipX, false);
        } else if (tile === 7) {
          // Upright/Directional 3/4 Wooden Bridge Deck (NEVER randomly rotated!)
          const br = findBridgeAt(tx, ty);
          const col = br && !br.horizontal ? 3 : 2;
          this.assets.drawAtlasTile(ctx, col, 2, px, py, tilePx, 0, false, false);
        } else if (tile === 1) {
          // Solid Wall: either Building Perimeter Wall (style-matched, upright!) or Forest Root Floor beneath 3/4 Trees
          const b = findBuildingAt(tx, ty);
          if (b) {
            const wallCol = 4 + (b.style % 4);
            this.assets.drawAtlasTile(ctx, wallCol, 2, px, py, tilePx, 0, false, false);
          } else {
            this.assets.drawAtlasTile(ctx, (hash >>> 4) & 1, 1, px, py, tilePx, rot90, flipX, flipY);
          }
        }

        // Universal Pixel-Art Stepped 4x4 Bayer Dither Border Blending across ALL Ground & Water Boundaries
        const isRootFloor = tile === 1 && !findBuildingAt(tx, ty);
        if (tile === 0 || tile === 4 || tile === 2 || tile === 8 || tile === 6 || isRootFloor) {
          const getN = (nx, ny) =>
            nx >= 0 && ny >= 0 && nx < mapInit.width && ny < mapInit.height
              ? mapInit.tiles[ny * mapInit.width + nx]
              : tile;
          const isNRoot = (nx, ny, nt) => nt === 1 && !findBuildingAt(nx, ny);
          const nTop = getN(tx, ty - 1);
          const nBot = getN(tx, ty + 1);
          const nLeft = getN(tx - 1, ty);
          const nRight = getN(tx + 1, ty);
          const nCoords = [
            [tx, ty - 1, nTop],
            [tx, ty + 1, nBot],
            [tx - 1, ty, nLeft],
            [tx + 1, ty, nRight],
          ];

          const drawDitherEdge = (side, colOuter, colInner, depth = 10) => {
            // 4x4 stepped Bayer threshold table for crisp pixel-art gradient bands
            const bayer = [
              [0, 8, 2, 10],
              [12, 4, 14, 6],
              [3, 11, 1, 9],
              [15, 7, 13, 5],
            ];
            for (let d = 0; d < depth; d += 2) {
              const frac = d / depth; // 0 at border -> 1 toward center
              const thresh = (1.0 - frac) * 16.0;
              ctx.fillStyle = d < depth * 0.42 ? colOuter : colInner;
              for (let along = 0; along < tilePx; along += 2) {
                const bx = (along >> 1) & 3;
                const by = (d >> 1) & 3;
                if (bayer[by][bx] < thresh) {
                  if (side === 0) ctx.fillRect(px + along, py + d, 2, 2); // top
                  else if (side === 1) ctx.fillRect(px + along, py + tilePx - 2 - d, 2, 2); // bottom
                  else if (side === 2) ctx.fillRect(px + d, py + along, 2, 2); // left
                  else ctx.fillRect(px + tilePx - 2 - d, py + along, 2, 2); // right
                }
              }
            }
          };

          for (let s = 0; s < 4; s++) {
            const [nx, ny, nt] = nCoords[s];
            if (nt === tile) continue;

            if (tile === 6) {
              // Riverbed bordering non-water/non-bridge land -> darkened mossy damp-bank inner gradient on all 4 sides
              if (nt !== 6 && nt !== 7) {
                drawDitherEdge(s, 'rgba(13, 22, 21, 0.84)', 'rgba(19, 34, 32, 0.46)', 10);
              }
              continue;
            }

            // Any ground tile bordering flowing river water -> darkened wet damp-bank pixel gradient on all 4 sides!
            if (nt === 6) {
              drawDitherEdge(s, 'rgba(14, 23, 22, 0.82)', 'rgba(22, 34, 31, 0.46)', 12);
              continue;
            }

            if (tile === 4) {
              // Dirt trail blending with grass, ice, mud puddles, and forest root floor
              if (nt === 0) drawDitherEdge(s, 'rgba(30, 48, 34, 0.85)', 'rgba(22, 37, 27, 0.56)');
              else if (nt === 2) drawDitherEdge(s, 'rgba(176, 218, 240, 0.74)', 'rgba(126, 174, 204, 0.44)');
              else if (nt === 8) drawDitherEdge(s, 'rgba(42, 46, 44, 0.72)', 'rgba(34, 38, 36, 0.42)');
              else if (isNRoot(nx, ny, nt)) drawDitherEdge(s, 'rgba(24, 34, 25, 0.76)', 'rgba(18, 26, 20, 0.44)');
            } else if (tile === 0) {
              // Forest grass blending with dirt, ice, puddles, and forest root floor
              if (nt === 4) drawDitherEdge(s, 'rgba(66, 51, 38, 0.68)', 'rgba(52, 40, 30, 0.40)');
              else if (nt === 2) drawDitherEdge(s, 'rgba(166, 212, 236, 0.74)', 'rgba(110, 160, 192, 0.44)');
              else if (nt === 8) drawDitherEdge(s, 'rgba(36, 44, 42, 0.68)', 'rgba(28, 36, 34, 0.38)');
              else if (isNRoot(nx, ny, nt)) drawDitherEdge(s, 'rgba(20, 30, 22, 0.74)', 'rgba(16, 24, 18, 0.40)');
            } else if (tile === 2) {
              // Frozen lake ice blending cleanly into surrounding ground
              if (nt !== 2 && nt !== 6) {
                drawDitherEdge(s, 'rgba(210, 238, 252, 0.78)', 'rgba(138, 192, 224, 0.46)');
              }
            } else if (tile === 8) {
              // Rain puddle mud tile blending softly into grass, dirt, ice, or root floor
              if (nt === 0) drawDitherEdge(s, 'rgba(28, 46, 33, 0.78)', 'rgba(21, 35, 26, 0.46)');
              else if (nt === 4) drawDitherEdge(s, 'rgba(64, 50, 37, 0.74)', 'rgba(48, 38, 29, 0.42)');
              else if (nt === 2) drawDitherEdge(s, 'rgba(168, 214, 238, 0.72)', 'rgba(118, 166, 196, 0.40)');
              else if (isNRoot(nx, ny, nt)) drawDitherEdge(s, 'rgba(22, 31, 23, 0.74)', 'rgba(16, 24, 18, 0.42)');
            } else if (isRootFloor) {
              // Forest root floor beneath trees blending softly with grass, dirt, ice, and puddles
              if (nt === 0) drawDitherEdge(s, 'rgba(30, 48, 34, 0.74)', 'rgba(22, 37, 27, 0.42)');
              else if (nt === 4) drawDitherEdge(s, 'rgba(64, 50, 37, 0.68)', 'rgba(48, 38, 29, 0.36)');
              else if (nt === 2) drawDitherEdge(s, 'rgba(166, 212, 236, 0.68)', 'rgba(110, 160, 192, 0.36)');
              else if (nt === 8) drawDitherEdge(s, 'rgba(38, 46, 44, 0.68)', 'rgba(28, 36, 34, 0.36)');
            }
          }
        }
      }
    }

    const entry = { ground: cCanvas, waterMask: waterMaskCanvas };
    this.chunks[idx] = entry;
    return entry;
  }

  buildMinimapBase(mapInit) {
    const c = document.createElement('canvas');
    c.width = mapInit.width;
    c.height = mapInit.height;
    const ctx = c.getContext('2d');
    ctx.imageSmoothingEnabled = false;

    const img = ctx.createImageData(mapInit.width, mapInit.height);
    const d = img.data;
    for (let i = 0; i < mapInit.tiles.length; i++) {
      const t = mapInit.tiles[i];
      let r = 24;
      let g = 37;
      let b = 29;
      if (t === 1) {
        r = 12; g = 18; b = 15; // Dense forest walls
      } else if (t === 2) {
        r = 68; g = 142; b = 178; // Frozen Lake
      } else if (t === 4) {
        r = 82; g = 66; b = 50; // Winding dirt trails
      } else if (t === 5) {
        r = 142; g = 102; b = 62; // Building timber interior
      } else if (t === 6) {
        r = 24; g = 72; b = 102; // Flowing mountain rivers
      } else if (t === 7) {
        r = 166; g = 120; b = 74; // Wooden bridges
      } else if (t === 8) {
        r = 52; g = 78; b = 96; // Rain puddles
      }
      const off = i * 4;
      d[off + 0] = r;
      d[off + 1] = g;
      d[off + 2] = b;
      d[off + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);

    // Highlight building footprints
    for (const b of mapInit.buildings || []) {
      const bx = Math.floor(b.roof_x / TILE_SIZE);
      const by = Math.floor(b.roof_y / TILE_SIZE);
      const bw = Math.ceil(b.roof_w / TILE_SIZE);
      const bh = Math.ceil(b.roof_h / TILE_SIZE);
      ctx.strokeStyle = '#d4a86a';
      ctx.lineWidth = 1;
      ctx.strokeRect(bx + 0.5, by + 0.5, bw - 1, bh - 1);
    }

    // Highlight Lantern landmarks
    for (const l of mapInit.lanterns || []) {
      ctx.fillStyle = l.kind === 0 ? '#e8c374' : '#b794f4';
      ctx.fillRect(Math.floor(l.x / TILE_SIZE), Math.floor(l.y / TILE_SIZE), 1, 1);
    }

    // Central Wisteria Torii landmark
    if (mapInit.torii) {
      ctx.fillStyle = '#c93842';
      ctx.fillRect(Math.floor(mapInit.torii[0] / TILE_SIZE) - 2, Math.floor(mapInit.torii[1] / TILE_SIZE), 5, 2);
    }

    this.minimapBase = c;
  }

  render(state, mouseScreen, dt, focusedSenseData = null, allowLightning = true) {
    if (!state || !this.mapData) return;
    if (!state.paused) {
      this.time += dt;
    }

    // [SPRINT 3 - BAB 5]: Exponentially smooth weather visual transitions (0=Clear, 1=Foggy, 2=Rain)
    const targetFog = state.current_weather === 1 ? 1.0 : 0.0;
    const targetRain = state.current_weather === 2 ? 1.0 : 0.0;
    const wAlpha = 1.0 - Math.exp(-3.2 * Math.min(0.05, Math.max(0.001, dt)));
    this.weatherFogSmooth += (targetFog - this.weatherFogSmooth) * wAlpha;
    this.weatherRainSmooth += (targetRain - this.weatherRainSmooth) * wAlpha;
    if (targetFog === 0 && this.weatherFogSmooth < 0.004) this.weatherFogSmooth = 0;
    if (targetRain === 0 && this.weatherRainSmooth < 0.004) this.weatherRainSmooth = 0;

    // Occasional Rain Lightning & Delayed Thunder timing
    this.updateLightning(dt, state, focusedSenseData, allowLightning);

    // Map 2 (Underwork Placeholder): clean blank white canvas with subtle centered text!
    if (state.in_map_2) {
      if (this.useWebGL2 && this.gl) {
        const gl = this.gl;
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, FB_W, FB_H);
        gl.clearColor(1.0, 1.0, 1.0, 1.0);
        gl.clear(gl.COLOR_BUFFER_BIT);
      } else if (this.fallbackCtx) {
        this.fallbackCtx.setTransform(1, 0, 0, 1, 0, 0);
        this.fallbackCtx.fillStyle = '#ffffff';
        this.fallbackCtx.fillRect(0, 0, FB_W, FB_H);
      }
      const octx = this.ovCtx;
      octx.setTransform(1, 0, 0, 1, 0, 0);
      octx.fillStyle = '#ffffff';
      octx.fillRect(0, 0, FB_W, FB_H);
      octx.textAlign = 'center';
      octx.textBaseline = 'middle';
      octx.fillStyle = '#2a2a2e';
      octx.font = 'bold 20px "Cinzel", "Georgia", "Times New Roman", serif';
      octx.fillText('Area Under Development — Map 2', FB_W * 0.5, FB_H * 0.5 - 10);
      octx.fillStyle = '#6f727d';
      octx.font = '12px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif';
      octx.fillText('Press ESC to Pause / Save or click Return to Forest below', FB_W * 0.5, FB_H * 0.5 + 20);
      octx.textBaseline = 'alphabetic';
      return;
    }

    // Ingest any new blood splatter decals emitted by WASM this frame
    if (state.blood_events && state.blood_events.length > 0) {
      this.pushBloodEvents(state.blood_events);
    }

    // Smooth diegetic overhead Posture Bar visibility (ONLY visible while posture is changing or not full — Section 4.2)
    const maxP = Math.max(1, state.max_posture || 10);
    const postureNotFull = state.posture < maxP - 0.04 || state.player_stun_timer > 0;
    const postureChanged = Math.abs(state.posture - this.lastPlayerPosture) > 0.015;
    this.lastPlayerPosture = state.posture;
    if (postureNotFull || postureChanged) {
      this.postureHoldTimer = 0.65;
      this.postureBarAlpha = Math.min(1, this.postureBarAlpha + dt * 7.5);
    } else if (this.postureHoldTimer > 0) {
      this.postureHoldTimer = Math.max(0, this.postureHoldTimer - dt);
    } else {
      this.postureBarAlpha = Math.max(0, this.postureBarAlpha - dt * 3.5);
    }

    const sxShake = this.screenShakeEnabled ? state.shake_x : 0;
    const syShake = this.screenShakeEnabled ? state.shake_y : 0;
    const camX = Math.round(state.cam_x + sxShake);
    const camY = Math.round(state.cam_y + syShake);

    const gCtx = this.groundCtx;
    const sCtx = this.entitiesCtx;
    const eCtx = this.emissiveCtx;

    // Reset 2x crisp logical world transform (0..480 x 0..270 -> 960x540 framebuffer)
    gCtx.setTransform(RENDER_SCALE, 0, 0, RENDER_SCALE, 0, 0);
    sCtx.setTransform(RENDER_SCALE, 0, 0, RENDER_SCALE, 0, 0);
    eCtx.setTransform(RENDER_SCALE, 0, 0, RENDER_SCALE, 0, 0);

    gCtx.clearRect(0, 0, VIEW_W, VIEW_H);
    sCtx.clearRect(0, 0, VIEW_W, VIEW_H);
    eCtx.clearRect(0, 0, VIEW_W, VIEW_H);

    // =========================================================================
    // LAYER 1 (0.85x PARALLAX): Reflective Sky/Moonlight Water beneath Frozen Lake
    // =========================================================================
    this.drawLayer1Parallax(gCtx, camX, camY, state.dawn_progress);

    // =========================================================================
    // LAYER 2A (1.0x GROUND): Lazy 12x12 Chunk Blitting (64x64 Pre-Baked Atlas) + Water Reflections & Shimmer
    // =========================================================================
    const minCx = Math.max(0, Math.floor((camX - VIS_MARGIN) / CHUNK_PX));
    const maxCx = Math.min(this.chunksX - 1, Math.floor((camX + VIEW_W + VIS_MARGIN) / CHUNK_PX));
    const minCy = Math.max(0, Math.floor((camY - VIS_MARGIN) / CHUNK_PX));
    const maxCy = Math.min(this.chunksY - 1, Math.floor((camY + VIEW_H + VIS_MARGIN) / CHUNK_PX));

    let anyWaterVisible = false;
    for (let cy = minCy; cy <= maxCy; cy++) {
      for (let cx = minCx; cx <= maxCx; cx++) {
        const chunk = this.getOrBakeChunk(cx, cy);
        if (!chunk) continue;
        if (chunk.waterMask) anyWaterVisible = true;
        const dx = cx * CHUNK_PX - camX;
        const dy = cy * CHUNK_PX - camY;
        gCtx.drawImage(chunk.ground, 0, 0, CHUNK_DRAW_PX, CHUNK_DRAW_PX, dx, dy, CHUNK_PX, CHUNK_PX);
      }
    }

    // Masked Inverted Water Reflections & Slow Shimmering Glint on Flowing Rivers (Tile 6) & Rain Puddles (Tile 8)
    if (anyWaterVisible) {
      this.drawWaterReflectionsAndShimmer(gCtx, eCtx, state, camX, camY, minCx, maxCx, minCy, maxCy);
    }

    // Subtle animated ice glints on visible Tile 2 Frozen Lake + drifting ground mist
    this.drawAnimatedEnvironment(gCtx, eCtx, camX, camY, state.dawn_progress);

    // Phase 2.5: Outdoor Ground-Only Raindrop Splashes (rendered on ground pass BEFORE entities & roofs, masked out of houses!)
    if (this.weatherRainSmooth > 0.04) {
      this.drawOutdoorGroundRainSplashes(gCtx, camX, camY, this.weatherRainSmooth);
    }

    // =========================================================================
    // LAYER 2B (1.0x GAMEPLAY ENTITIES): Hazards, Herbs, Stealth Thread, Demons, Teoni, Tanjiro, Roofs
    // =========================================================================
    // Teoni Subterranean Arm Grab & Crushing Slam Ground Hazard Circles
    this.drawHazards(sCtx, eCtx, state.hazards || [], camX, camY);

    // Stealth Red Thread Curved Corridor (regular unaware demons only!)
    this.drawStealthThread(sCtx, eCtx, state.stealth_thread, camX, camY);

    // Stepped Pixel-Art Ground Shockwave Rings (zero smooth anti-aliased circles!)
    for (let i = 0; i < state.rings.length; i++) {
      const r = state.rings[i];
      const rx = Math.round(r.pos.x - camX);
      const ry = Math.round(r.pos.y - camY);
      const rad = Math.max(2, Math.round(r.radius));
      if (rx + rad < -8 || rx - rad > VIEW_W + 8 || ry + rad < -8 || ry - rad > VIEW_H + 8) continue;
      const alpha = Math.max(0, Math.min(1, r.life / Math.max(0.01, r.max_life)));
      const steps = Math.max(16, Math.min(64, Math.round(rad * 1.45)));
      const stepPhase = Math.floor(this.time * 16);
      const rCol = r.color[0];
      const gCol = r.color[1];
      const bCol = r.color[2];
      const isWarm = rCol > 200 && gCol < 180;
      const inkCol = isWarm ? `rgba(38,14,16,${(alpha * 0.72).toFixed(2)})` : `rgba(10,28,58,${(alpha * 0.68).toFixed(2)})`;
      const mainCol = `rgba(${rCol},${gCol},${bCol},${(alpha * 0.88).toFixed(2)})`;
      const coreCol = isWarm
        ? `rgba(255,244,188,${(alpha * 0.82).toFixed(2)})`
        : `rgba(232,252,255,${(alpha * 0.82).toFixed(2)})`;

      for (let k = 0; k < steps; k++) {
        const ang = (k / steps) * Math.PI * 2;
        const px = Math.round(rx + Math.cos(ang) * rad);
        const py = Math.round(ry + Math.sin(ang) * rad);
        if (alpha < 0.55 && ((px + py + stepPhase) & 1) === 1) continue;
        sCtx.fillStyle = inkCol;
        sCtx.fillRect(px - 1, py - 1, 3, 3);
        sCtx.fillStyle = mainCol;
        sCtx.fillRect(px, py, 2, 2);
        eCtx.fillStyle = (k & 3) === 0 ? coreCol : mainCol;
        eCtx.fillRect(px, py, 2, 2);
      }
    }

    // Dash afterimages
    for (let i = 0; i < state.afterimages.length; i++) {
      const a = state.afterimages[i];
      const sx = Math.round(a.pos.x - camX - ENTITY_SPRITE_SIZE * 0.5);
      const sy = Math.round(a.pos.y - camY - ENTITY_SPRITE_SIZE + 8);
      const col = a.color || [46, 158, 114];
      const rgb = `rgb(${col[0]}, ${col[1]}, ${col[2]})`;
      sCtx.save();
      sCtx.globalAlpha = Math.max(0, a.alpha * 0.55);
      sCtx.fillStyle = rgb;
      sCtx.fillRect(sx + 10, sy + 7, 12, 22);
      sCtx.restore();
      if (col[0] > 200) {
        eCtx.save();
        eCtx.globalAlpha = Math.max(0, a.alpha * 0.45);
        eCtx.fillStyle = rgb;
        eCtx.fillRect(sx + 11, sy + 8, 10, 20);
        eCtx.restore();
      }
    }

    // Medicinal Forest Herbs (glowing emerald + wisteria)
    const herbs = state.herbs || [];
    for (let i = 0; i < herbs.length; i++) {
      const h = herbs[i];
      const hx = Math.round(h.x - camX - 8);
      const hy = Math.round(h.y - camY - 12);
      if (hx < -20 || hx > VIEW_W + 20 || hy < -20 || hy > VIEW_H + 20) continue;
      this.assets.drawFrame(sCtx, 'herb_heal', 0, hx, hy);
      const pulse = 0.42 + 0.35 * Math.sin(this.time * 4.5 + h.id);
      eCtx.fillStyle = `rgba(92, 224, 158, ${pulse.toFixed(2)})`;
      eCtx.fillRect(hx + 4, hy + 4, 8, 6);
      eCtx.fillStyle = `rgba(214, 188, 250, ${(pulse * 0.9).toFixed(2)})`;
      eCtx.fillRect(hx + 6, hy + 2, 4, 4);
    }

    // [SPRINT 2 - BAB 4]: 4 Randomized Vector Talismans (A, B, C, D) during 07:00+ Daytime Quest
    if (state.talisman_quest_active && state.talismans && state.talismans.length > 0) {
      this.drawVectorTalismans(sCtx, eCtx, state.talismans, camX, camY);
    }

    // EXP Orbs
    for (let i = 0; i < state.orbs.length; i++) {
      const orb = state.orbs[i];
      const ox = orb[0] - camX;
      const oy = orb[1] - camY + Math.sin(this.time * 6 + orb[2] * 4) * 1.5;
      if (ox < -8 || ox > VIEW_W + 8 || oy < -8 || oy > VIEW_H + 8) continue;
      sCtx.fillStyle = '#99f6ff';
      sCtx.fillRect(Math.round(ox - 2), Math.round(oy - 2), 4, 4);
      eCtx.fillStyle = '#38e8ff';
      eCtx.fillRect(Math.round(ox - 2), Math.round(oy - 2), 4, 4);
      eCtx.fillStyle = '#eee4cf';
      eCtx.fillRect(Math.round(ox - 1), Math.round(oy - 1), 2, 2);
    }

    // =========================================================================
    // REAL-TIME DYNAMIC ENTITY SHADOWS (Section 3.4)
    // Rendered on ground plane BEFORE Y-sorted characters so shadows react to moonlight,
    // nearby lanterns, Hinokami fire, and brief yellow Parry Flashes without clipping sprites!
    // =========================================================================
    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      if (d.x < camX - 48 || d.x > camX + VIEW_W + 48 || d.y < camY - 48 || d.y > camY + VIEW_H + 48) continue;
      const isBoss = d.kind === 3;
      this.drawDynamicEntityShadow(
        sCtx,
        d.x + (d.vib_x || 0),
        d.y + (d.vib_y || 0) + 2,
        isBoss ? 15 : 8,
        isBoss ? 6 : 3.5,
        isBoss ? 1.8 : 1.05,
        state,
        camX,
        camY
      );
    }
    this.drawDynamicEntityShadow(
      sCtx,
      state.player_x + (state.player_vib_x || 0),
      state.player_y + (state.player_vib_y || 0) + 2,
      8,
      3.5,
      1.0,
      state,
      camX,
      camY
    );

    // =========================================================================
    // STRICT 3/4 Y-SORTED DRAW LIST (Section 3.1):
    // Includes Tanjiro, Demons, Varied 3/4 Trees & Forest Props, 3/4 Building South Facades,
    // 3/4 Bridge Railings, Torii Gate & Lanterns — all sorted by exact foot/base Y!
    // =========================================================================
    this.drawList.length = 0;

    // 1. Chunk-culled 3/4 Trees & Forest Ground Props (only check visible chunks + 1-chunk margin for tall crowns!)
    const pMinCx = Math.max(0, minCx - 1);
    const pMaxCx = Math.min(this.chunksX - 1, maxCx + 1);
    const pMinCy = Math.max(0, minCy - 1);
    const pMaxCy = Math.min(this.chunksY - 1, maxCy + 1);
    for (let cy = pMinCy; cy <= pMaxCy; cy++) {
      for (let cx = pMinCx; cx <= pMaxCx; cx++) {
        const bucket = this.propBuckets[cy * this.chunksX + cx];
        if (!bucket || bucket.length === 0) continue;
        for (let i = 0; i < bucket.length; i++) {
          const p = bucket[i];
          if (p.x < camX - 72 || p.x > camX + VIEW_W + 72 || p.y < camY - 28 || p.y > camY + VIEW_H + 152) {
            continue;
          }
          // Ground pebbles sort low so entities walk cleanly over them; all upright props sort by exact foot Y!
          const sortY = p.kind === 10 ? p.y - 12 : p.y;
          this.drawList.push({ y: sortY, type: 'prop', x: p.x, data: p });
        }
      }
    }

    // 2. 3/4 Building South Front-Wall Facades & Porch Steps (sorted at south exterior wall base!)
    const buildings = this.mapData.buildings || [];
    const alphas = state.building_alphas || [];
    for (let i = 0; i < buildings.length; i++) {
      const b = buildings[i];
      if (
        b.roof_x + b.roof_w < camX - VIS_MARGIN ||
        b.roof_x > camX + VIEW_W + VIS_MARGIN ||
        b.roof_y + b.roof_h < camY - VIS_MARGIN ||
        b.roof_y > camY + VIEW_H + VIS_MARGIN
      ) {
        continue;
      }
      const bAlpha = alphas[i] !== undefined ? alphas[i] : 1.0;
      this.drawList.push({ y: b.roof_y + b.roof_h - 1, type: 'buildingFacade', x: b.roof_x, data: { b, alpha: bAlpha } });
    }

    // 3. 3/4 Wooden Bridge Railings (north rail sorts behind walkers, south rail sorts in front!)
    const bridges = this.mapData.bridges || [];
    for (let i = 0; i < bridges.length; i++) {
      const br = bridges[i];
      if (
        br.x + br.w < camX - 32 ||
        br.x > camX + VIEW_W + 32 ||
        br.y + br.h < camY - 32 ||
        br.y > camY + VIEW_H + 32
      ) {
        continue;
      }
      if (br.horizontal) {
        this.drawList.push({ y: br.y + 2, type: 'bridgeRail', x: br.x, data: { br, side: 'top' } });
        this.drawList.push({ y: br.y + br.h - 1, type: 'bridgeRail', x: br.x, data: { br, side: 'bottom' } });
      } else {
        this.drawList.push({ y: br.y + br.h - 2, type: 'bridgeRail', x: br.x, data: { br, side: 'vert' } });
      }
    }

    // 4. Central Wisteria Torii Gate
    if (this.mapData.torii) {
      const tx = this.mapData.torii[0];
      const ty = this.mapData.torii[1];
      if (tx >= camX - 64 && tx <= camX + VIEW_W + 64 && ty >= camY - 64 && ty <= camY + VIEW_H + 64) {
        this.drawList.push({ y: ty + 6, type: 'torii', x: tx, data: null });
      }
    }

    // 5. Frustum-Culled Stone & Wisteria Lanterns
    const lanterns = this.mapData.lanterns || [];
    for (let i = 0; i < lanterns.length; i++) {
      const l = lanterns[i];
      if (l.x < camX - VIS_MARGIN || l.x > camX + VIEW_W + VIS_MARGIN || l.y < camY - VIS_MARGIN || l.y > camY + VIEW_H + VIS_MARGIN) {
        continue;
      }
      this.drawList.push({ y: l.y, type: 'lantern', x: l.x, data: l });
    }

    // 6. Active Demons & Tanjiro
    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      this.drawList.push({ y: d.y, type: 'demon', x: d.x, data: d });
    }
    this.drawList.push({ y: state.player_y, type: 'player', x: state.player_x, data: null });
    this.drawList.sort((a, b) => a.y - b.y);

    const lanternFrame = Math.floor(this.time * 7) % 3;
    for (let i = 0; i < this.drawList.length; i++) {
      const item = this.drawList[i];
      if (item.type === 'prop') {
        const p = item.data;
        const sx = p.x - camX;
        const sy = p.y - camY;
        // Grounded 3/4 base contact shadow for upright trees, bushes & boulders
        if (p.kind <= 5 || p.kind === 8) {
          const shRx = p.kind === 3 ? 17 : p.kind === 2 || p.kind === 4 ? 14 : p.kind === 1 ? 11 : 8;
          const shRy = shRx * 0.38;
          sCtx.fillStyle = 'rgba(5, 8, 12, 0.42)';
          sCtx.beginPath();
          sCtx.ellipse(sx + 2, sy + 1, shRx, shRy, 0, 0, Math.PI * 2);
          sCtx.fill();
        }
        this.assets.drawPropSprite(sCtx, p.kind, p.variant, sx, sy, p.flip_x);
        // Subtle luminous wisteria petal shimmer on Wisteria Trees!
        if (p.kind === 4) {
          const wPulse = 0.22 + 0.14 * Math.sin(this.time * 2.4 + p.x * 0.05);
          eCtx.fillStyle = `rgba(182, 148, 248, ${wPulse.toFixed(2)})`;
          eCtx.fillRect(Math.round(sx - 12), Math.round(sy - 32), 2, 5);
          eCtx.fillRect(Math.round(sx + 8), Math.round(sy - 28), 2, 6);
        }
      } else if (item.type === 'buildingFacade') {
        this.drawBuildingFacade(sCtx, eCtx, item.data.b, item.data.alpha, state.dawn_progress, camX, camY);
      } else if (item.type === 'bridgeRail') {
        this.drawBridgeRailing(sCtx, item.data.br, item.data.side, camX, camY);
      } else if (item.type === 'torii') {
        const tx = Math.round(item.x - camX - 48);
        const ty = Math.round(item.y - camY - 48);
        this.assets.drawFrame(sCtx, 'torii_gate', 0, tx, ty);
      } else if (item.type === 'lantern') {
        const lx = Math.round(item.x - camX - 8);
        const ly = Math.round(item.y - camY - 18);
        const isWisteria = item.data.kind === 1;
        sCtx.fillStyle = 'rgba(5, 8, 12, 0.45)';
        sCtx.beginPath();
        sCtx.ellipse(item.x - camX, item.y - camY + 3, 6, 2.5, 0, 0, Math.PI * 2);
        sCtx.fill();
        this.assets.drawFrame(sCtx, isWisteria ? 'wisteria_lantern' : 'stone_lantern', lanternFrame, lx, ly);
        // Phase 2.6: Crisp localized emissive flame core strictly inside lantern housing (no overblown disc!)
        eCtx.fillStyle = isWisteria ? 'rgba(159, 122, 234, 0.85)' : 'rgba(255, 160, 62, 0.88)';
        eCtx.fillRect(lx + 6, ly + 6, 4, 4);
        eCtx.fillStyle = isWisteria ? '#e9d8fd' : '#fff2be';
        eCtx.fillRect(lx + 7, ly + 7, 2, 2);
      } else if (item.type === 'demon') {
        // Phase 2.6 Light Glow Occlusion Fix: mask background lantern glows behind demon's sprite BEFORE drawing demon!
        const dd = item.data;
        const isBoss = dd.kind === 3;
        const dx0 = Math.round(dd.x - camX - (isBoss ? 14 : 7));
        const dy0 = Math.round(dd.y - camY - (isBoss ? 34 : 20));
        eCtx.save();
        eCtx.globalCompositeOperation = 'destination-out';
        eCtx.fillStyle = '#000000';
        eCtx.fillRect(dx0, dy0, isBoss ? 28 : 14, isBoss ? 34 : 22);
        eCtx.restore();
        this.drawDemon(sCtx, eCtx, dd, camX, camY, state.lock_on_id === dd.id);
      } else {
        // Phase 2.6 Light Glow Occlusion Fix: mask background lantern glows behind Tanjiro's sprite BEFORE drawing Tanjiro!
        const px0 = Math.round(state.player_x - camX - 7);
        const py0 = Math.round(state.player_y - camY - 21);
        eCtx.save();
        eCtx.globalCompositeOperation = 'destination-out';
        eCtx.fillStyle = '#000000';
        eCtx.fillRect(px0, py0, 14, 23);
        eCtx.restore();
        this.drawPlayer(sCtx, eCtx, state, camX, camY);
      }
    }

    // Tenth Form: Constant Flux — Stepped Pixel-Art Swirling Water Dragon Torrent & Lock Reticle
    if (state.constant_flux_timer > 0) {
      const px = Math.round(state.player_x - camX);
      const py = Math.round(state.player_y - camY - 6);
      const fluxFrame = Math.floor(this.time * 18);
      // Twin counter-swirling stepped pixel-art Water Dragon ribbons
      for (let arm = 0; arm < 2; arm++) {
        const armOff = arm * Math.PI;
        for (let seg = 0; seg < 18; seg++) {
          const ang = state.constant_flux_angle + armOff - seg * 0.25;
          const rad = 16 + Math.sin(this.time * 14 + seg * 0.5 + armOff) * 6 + seg * 0.9;
          const sx = Math.round(px + Math.cos(ang) * rad);
          const sy = Math.round(py + Math.sin(ang) * rad);
          const sz = Math.max(2, Math.round(5.5 - seg * 0.22));
          const ox = Math.round(sx - sz * 0.5);
          const oy = Math.round(sy - sz * 0.5);
          // Dark indigo ink rim for crisp pixel-art readability
          sCtx.fillStyle = '#0c2654';
          sCtx.fillRect(ox - 1, oy - 1, sz + 2, sz + 2);
          // Azure/cyan water body + crisp white foam crests
          const bodyCol = seg < 3 ? '#f0fdff' : seg < 8 ? '#58e4ff' : '#1684e6';
          sCtx.fillStyle = bodyCol;
          sCtx.fillRect(ox, oy, sz, sz);
          eCtx.fillStyle = seg < 4 ? '#f2fdff' : '#3ad6ff';
          eCtx.fillRect(ox, oy, Math.max(1, sz - 1), Math.max(1, sz - 1));
          // Foaming spray pixels breaking off outer torrent curl
          if ((seg + fluxFrame) % 3 === 0 && seg < 14) {
            const fx = Math.round(sx + Math.cos(ang + 0.35) * (sz + 2));
            const fy = Math.round(sy + Math.sin(ang + 0.35) * (sz + 2));
            eCtx.fillStyle = '#e8fcff';
            eCtx.fillRect(fx, fy, 1, 1);
          }
        }
      }
      // Crisp stepped pixel-art Water Dragon lock-tether + corner brackets on locked target
      if (state.constant_flux_target_id) {
        const locked = (state.demons || []).find((d) => d.id === state.constant_flux_target_id);
        if (locked) {
          const tx = Math.round(locked.x - camX);
          const ty = Math.round(locked.y - camY - (locked.kind === 3 ? 16 : 8));
          const dx = tx - px;
          const dy = ty - py;
          const dist = Math.hypot(dx, dy);
          const steps = Math.max(4, Math.min(36, Math.round(dist / 5)));
          for (let i = 1; i < steps; i++) {
            const u = i / steps;
            const wave = Math.sin(u * Math.PI * 3 - this.time * 22) * 2.5;
            const nx = dist > 1 ? -dy / dist : 0;
            const ny = dist > 1 ? dx / dist : 0;
            const lx = Math.round(px + dx * u + nx * wave);
            const ly = Math.round(py + dy * u + ny * wave);
            sCtx.fillStyle = '#0c2654';
            sCtx.fillRect(lx - 1, ly - 1, 3, 3);
            eCtx.fillStyle = (i + fluxFrame) % 3 === 0 ? '#f0fdff' : '#4ce0ff';
            eCtx.fillRect(lx, ly, 2, 2);
          }
          // Stepped 4-corner pixel lock-on reticle
          const rr = Math.round((locked.kind === 3 ? 18 : 11) + Math.sin(this.time * 20) * 1.5);
          const br = 4;
          eCtx.fillStyle = '#f0fdff';
          // Top-left, top-right, bottom-left, bottom-right pixel brackets
          eCtx.fillRect(tx - rr, ty - rr, br, 1);
          eCtx.fillRect(tx - rr, ty - rr, 1, br);
          eCtx.fillRect(tx + rr - br + 1, ty - rr, br, 1);
          eCtx.fillRect(tx + rr, ty - rr, 1, br);
          eCtx.fillRect(tx - rr, ty + rr, br, 1);
          eCtx.fillRect(tx - rr, ty + rr - br + 1, 1, br);
          eCtx.fillRect(tx + rr - br + 1, ty + rr, br, 1);
          eCtx.fillRect(tx + rr, ty + rr - br + 1, 1, br);
        }
      }
    }

    // Thin Silk Wind-Animated Red Opening Thread (Posture-Broken / Opening Window — NO circle around enemy!)
    const pBladeX = state.player_x - camX + state.aim_x * 10;
    const pBladeY = state.player_y - camY - 8 + state.aim_y * 10;
    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      if (d.ai_state === 7 || d.opening_thread_timer > 0) {
        const isBroken = d.ai_state === 7;
        const dx = d.x - camX;
        const dy = d.y - camY - (d.kind === 3 ? 22 : 10);
        const dist = Math.hypot(d.x - state.player_x, d.y - state.player_y);
        const inRange = dist <= 72 + (d.kind === 3 ? 16 : 8);
        const pulse = 0.80 + 0.20 * Math.sin(this.time * 9.5 + d.id * 0.7);
        const vx = dx - pBladeX;
        const vy = dy - pBladeY;
        const segLen = Math.max(1, Math.hypot(vx, vy));
        const nx = -vy / segLen;
        const ny = vx / segLen;
        const steps = 16;

        const traceSilkThread = (ctx) => {
          ctx.beginPath();
          for (let s = 0; s <= steps; s++) {
            const u = s / steps;
            const env = Math.sin(u * Math.PI); // Smoothly anchored at blade & neck
            const sway =
              (Math.sin(u * Math.PI * 2.2 - this.time * 6.4 + d.id) * 2.1 +
                Math.sin(u * Math.PI * 4.5 + this.time * 9.2 + d.id * 1.7) * 0.75) *
              env;
            const tx = pBladeX + vx * u + nx * sway;
            const ty = pBladeY + vy * u + ny * sway;
            if (s === 0) ctx.moveTo(tx, ty);
            else ctx.lineTo(tx, ty);
          }
          ctx.stroke();
        };

        eCtx.save();
        eCtx.lineCap = 'round';
        eCtx.lineJoin = 'round';
        // Delicate translucent silk halo
        eCtx.strokeStyle = isBroken
          ? `rgba(255, 42, 74, ${(pulse * 0.34).toFixed(2)})`
          : inRange
            ? `rgba(255, 224, 128, ${(pulse * 0.30).toFixed(2)})`
            : `rgba(205, 240, 255, ${(pulse * 0.24).toFixed(2)})`;
        eCtx.lineWidth = 2.0;
        traceSilkThread(eCtx);

        // Razor-thin shimmering silk thread core
        eCtx.strokeStyle = isBroken
          ? `rgba(255, 68, 96, ${pulse.toFixed(2)})`
          : inRange
            ? `rgba(255, 244, 178, ${pulse.toFixed(2)})`
            : `rgba(222, 248, 255, ${(pulse * 0.88).toFixed(2)})`;
        eCtx.lineWidth = isBroken ? 1.05 : 0.85;
        traceSilkThread(eCtx);
        eCtx.restore();
      }
    }

    // Slash Arcs & Pixel-Art Elemental Projectiles
    for (let i = 0; i < state.slashes.length; i++) {
      this.drawSlashArc(sCtx, eCtx, state.slashes[i], camX, camY);
    }
    const projFrame = Math.floor(this.time * 16);
    for (let i = 0; i < state.projectiles.length; i++) {
      const p = state.projectiles[i];
      const px = Math.round(p[0] - camX);
      const py = Math.round(p[1] - camY);
      if (px < -24 || px > VIEW_W + 24 || py < -24 || py > VIEW_H + 24) continue;
      const ang = Math.atan2(p[3], p[2]);
      const isFire = p[4] >= 1.5;
      const inkCol = isFire ? '#260d10' : '#0b2554';
      const midCol = isFire ? '#ff621c' : '#1b8ce8';
      const coreCol = isFire ? '#fff4b8' : '#e8fcff';
      const steps = 11;
      for (let k = 0; k <= steps; k++) {
        const u = k / steps;
        const a = ang + (u - 0.5) * 1.9;
        const taper = Math.sin(u * Math.PI);
        const rad = 11 + (isFire ? ((k + projFrame) & 1) * 1.5 : Math.sin(u * 6 + projFrame) * 0.9);
        const sx = Math.round(px - Math.cos(ang) * 4 + Math.cos(a) * rad);
        const sy = Math.round(py - Math.sin(ang) * 4 + Math.sin(a) * rad);
        const sz = taper > 0.55 ? 3 : 2;
        sCtx.fillStyle = inkCol;
        sCtx.fillRect(sx - 1, sy - 1, sz + 2, sz + 2);
        sCtx.fillStyle = midCol;
        sCtx.fillRect(sx, sy, sz, sz);
        eCtx.fillStyle = taper > 0.65 ? coreCol : midCol;
        eCtx.fillRect(sx, sy, Math.max(1, sz - 1), Math.max(1, sz - 1));
      }
    }

    // Crisp Grid-Snapped Pixel-Art World Particles (sparks, water droplets, rising embers, mist)
    const partFrame = Math.floor(this.time * 16);
    for (let i = 0; i < state.particles.length; i++) {
      const p = state.particles[i];
      const px = Math.round(p.pos.x - camX);
      const py = Math.round(p.pos.y - camY);
      if (px < -8 || px > VIEW_W + 8 || py < -8 || py > VIEW_H + 8) continue;
      const lifeFrac = Math.max(0, Math.min(1, p.life / Math.max(0.01, p.max_life)));
      const baseAlpha = lifeFrac * (p.color[3] / 255);
      const kind = p.kind || 0;

      if (kind === 1) {
        // Directional Pixel Spark: bright white-hot core + stepped velocity streak
        const vx = p.vel ? p.vel.x : 0;
        const vy = p.vel ? p.vel.y : 0;
        const sp = Math.hypot(vx, vy);
        const nx = sp > 4 ? vx / sp : 1;
        const ny = sp > 4 ? vy / sp : 0;
        const streakLen = Math.max(1, Math.min(4, Math.round(sp * 0.025 * lifeFrac + 1)));
        const sparkCol = `rgba(${p.color[0]},${p.color[1]},${p.color[2]},${baseAlpha.toFixed(2)})`;
        const coreCol = `rgba(255,253,235,${Math.min(1, baseAlpha * 1.15).toFixed(2)})`;
        for (let t = 0; t <= streakLen; t++) {
          const sx = Math.round(px - nx * t);
          const sy = Math.round(py - ny * t);
          const col = t === 0 ? coreCol : sparkCol;
          sCtx.fillStyle = col;
          sCtx.fillRect(sx, sy, 1, 1);
          eCtx.fillStyle = col;
          eCtx.fillRect(sx, sy, 1, 1);
        }
      } else if (kind === 2) {
        // Pixel Water Droplet / Foam Spray: indigo rim + azure body + 1px white foam glint
        const sz = lifeFrac > 0.35 ? 2 : 1;
        const alphaS = Math.min(1, baseAlpha);
        sCtx.fillStyle = `rgba(11,38,84,${(alphaS * 0.72).toFixed(2)})`;
        sCtx.fillRect(px - 1, py - 1, sz + 2, sz + 2);
        sCtx.fillStyle = `rgba(${p.color[0]},${p.color[1]},${p.color[2]},${alphaS.toFixed(2)})`;
        sCtx.fillRect(px, py, sz, sz);
        eCtx.fillStyle = `rgba(232,253,255,${(alphaS * 0.85).toFixed(2)})`;
        eCtx.fillRect(px, py, 1, 1);
      } else if (kind === 3) {
        // Rising Flame Ember / Cinder: molten gold -> orange -> crimson -> dark charcoal shift!
        const jitterX = ((i + partFrame) & 1) === 0 ? 0 : (((i >> 1) & 1) === 0 ? 1 : -1);
        const ex = px + jitterX;
        const sz = lifeFrac > 0.55 ? 2 : 1;
        if (lifeFrac > 0.65) {
          sCtx.fillStyle = `rgba(38,14,16,${(baseAlpha * 0.65).toFixed(2)})`;
          sCtx.fillRect(ex - 1, py - 1, sz + 2, sz + 2);
          sCtx.fillStyle = `rgba(255,232,128,${baseAlpha.toFixed(2)})`;
          sCtx.fillRect(ex, py, sz, sz);
          eCtx.fillStyle = `rgba(255,210,88,${(baseAlpha * 0.85).toFixed(2)})`;
          eCtx.fillRect(ex, py, sz, sz);
        } else if (lifeFrac > 0.32) {
          sCtx.fillStyle = `rgba(255,108,28,${baseAlpha.toFixed(2)})`;
          sCtx.fillRect(ex, py, sz, sz);
          eCtx.fillStyle = `rgba(255,96,24,${(baseAlpha * 0.72).toFixed(2)})`;
          eCtx.fillRect(ex, py, 1, 1);
        } else if (lifeFrac > 0.14) {
          sCtx.fillStyle = `rgba(196,34,26,${baseAlpha.toFixed(2)})`;
          sCtx.fillRect(ex, py, 1, 1);
        } else {
          // Cooling charcoal cinder pixel
          sCtx.fillStyle = `rgba(42,26,28,${Math.min(0.85, baseAlpha * 2.2).toFixed(2)})`;
          sCtx.fillRect(ex, py, 1, 1);
        }
      } else if (kind === 4) {
        // Crisp Dithered Water Mist Cross Puff
        const aM = (baseAlpha * 0.65).toFixed(2);
        const mistCol = `rgba(${p.color[0]},${p.color[1]},${p.color[2]},${aM})`;
        sCtx.fillStyle = mistCol;
        sCtx.fillRect(px, py, 2, 2);
        if (lifeFrac > 0.35) {
          sCtx.fillRect(px - 1, py, 1, 1);
          sCtx.fillRect(px + 2, py + 1, 1, 1);
          if (((px + py + partFrame) & 1) === 0) {
            eCtx.fillStyle = `rgba(210,248,255,${(baseAlpha * 0.48).toFixed(2)})`;
            eCtx.fillRect(px, py, 1, 1);
          }
        }
      } else {
        const col = `rgba(${p.color[0]},${p.color[1]},${p.color[2]},${baseAlpha.toFixed(2)})`;
        const sz = Math.max(1, Math.round(p.size));
        if (p.emissive) {
          eCtx.fillStyle = col;
          eCtx.fillRect(px, py, sz, sz);
        } else {
          sCtx.fillStyle = col;
          sCtx.fillRect(px, py, sz, sz);
        }
      }
    }

    // Dense Mystical Fog Wall blocking the Northern Exit Bridge while bridge_open == false
    if (state.exit_bridge && !state.bridge_open) {
      this.drawExitBridgeFogWall(sCtx, eCtx, state.exit_bridge, camX, camY);
    }

    // Enterable Building Roofs (Smooth Opacity Fade 1.0 -> 0.10 over 0.2s when Tanjiro enters)
    this.drawBuildingRoofs(sCtx, state, camX, camY);

    // =========================================================================
    // LAYER 3 (1.22x OVERHEAD FOREGROUND): Elevated Tree Canopies + Fireflies / Dawn Petals
    // =========================================================================
    this.drawLayer3Parallax(sCtx, eCtx, state, camX, camY);

    // =========================================================================
    // PASS 0..2: WEBGL2 COMPOSITE + 1024-SLOT INSTANCED BLOOD DECALS + 2D SHADOWS + SUNBEAMS
    // =========================================================================
    if (this.useWebGL2 && this.gl && this.occluderTex) {
      this.renderWebGL2(state, camX, camY, focusedSenseData);
    } else {
      this.renderFallback2D(state, camX, camY, focusedSenseData);
    }

    // =========================================================================
    // PASS 3: CRISP HI-RES OVERLAY (Orbiting Aim Arrow, Scent Wisps, Combat Text, V-Key Vectors, Focused Sense)
    // =========================================================================
    this.renderOverlay(state, camX, camY, mouseScreen, focusedSenseData);
  }

  drawLayer1Parallax(gCtx, camX, camY, dawnProgress) {
    // Scroll infinite 256x256 reflective sky/moonlight water at exact 0.85x camera speed
    const sx = Math.floor(camX * 0.85) & 255;
    const sy = Math.floor(camY * 0.85) & 255;

    for (let y = -sy; y < VIEW_H; y += 256) {
      for (let x = -sx; x < VIEW_W; x += 256) {
        gCtx.drawImage(this.skyReflectNight, x, y);
        if (dawnProgress > 0.02) {
          gCtx.save();
          gCtx.globalAlpha = dawnProgress;
          gCtx.drawImage(this.skyReflectDawn, x, y);
          gCtx.restore();
        }
      }
    }
  }

  drawAnimatedEnvironment(gCtx, eCtx, camX, camY, dawnProgress) {
    const startTx = Math.max(0, Math.floor(camX / TILE_SIZE));
    const endTx = Math.min(this.mapData.width - 1, Math.ceil((camX + VIEW_W) / TILE_SIZE));
    const startTy = Math.max(0, Math.floor(camY / TILE_SIZE));
    const endTy = Math.min(this.mapData.height - 1, Math.ceil((camY + VIEW_H) / TILE_SIZE));

    // Frozen Lake crystalline specular shimmer
    for (let ty = startTy; ty <= endTy; ty++) {
      const rowOff = ty * this.mapData.width;
      for (let tx = startTx; tx <= endTx; tx++) {
        if (this.mapData.tiles[rowOff + tx] === 2) {
          const phase = Math.sin(this.time * 3.1 + tx * 1.7 + ty * 2.3);
          if (phase > 0.76) {
            const sx = tx * 16 - camX + ((tx * 5 + ty * 3) % 10) + 3;
            const sy = ty * 16 - camY + ((tx * 3 + ty * 7) % 10) + 3;
            eCtx.fillStyle = dawnProgress > 0.5 ? 'rgba(255, 232, 168, 0.52)' : 'rgba(180, 238, 255, 0.50)';
            eCtx.fillRect(sx, sy, 2, 2);
          }
        }
      }
    }

    // Slow-drifting low ground mist shadows (0.85x parallax feel over forest floor)
    const mistAlpha = Math.max(0.03, (1.0 - dawnProgress * 0.7) * 0.14);
    gCtx.fillStyle = `rgba(110, 145, 178, ${mistAlpha.toFixed(3)})`;
    const drift = this.time * 7.5;
    for (let i = 0; i < 6; i++) {
      const mx = (((i * 173 + drift - camX * 0.85) % (VIEW_W + 140)) + (VIEW_W + 140)) % (VIEW_W + 140) - 90;
      const my = (((i * 97 - camY * 0.85) % (VIEW_H + 60)) + (VIEW_H + 60)) % (VIEW_H + 60) - 30;
      gCtx.fillRect(Math.round(mx), Math.round(my), 72 + (i % 3) * 24, 6);
      gCtx.fillRect(Math.round(mx + 12), Math.round(my + 6), 46 + (i % 2) * 18, 4);
    }
  }

  // ===========================================================================
  // UPDATE 2 (Section 3.3): MASKED WATER REFLECTIONS & SLOW SHIMMERING GLINT
  // Renders inverted reflections of sky/moonlight, nearby trees, lanterns, Tanjiro & demons
  // clipped strictly to Flowing River (Tile 6) and Rain Puddle (Tile 8) masks!
  // ===========================================================================
  drawWaterReflectionsAndShimmer(gCtx, eCtx, state, camX, camY, minCx, maxCx, minCy, maxCy) {
    const rCtx = this.reflectCtx;
    rCtx.setTransform(RENDER_SCALE, 0, 0, RENDER_SCALE, 0, 0);
    rCtx.globalCompositeOperation = 'source-over';
    rCtx.globalAlpha = 1.0;
    rCtx.clearRect(0, 0, VIEW_W, VIEW_H);

    // 1. Subtle sky / moonlight / post-06:00 orange-to-gold sunrise reflection wash
    const dawn = state.dawn_progress || 0;
    const sx = Math.floor(camX * 0.85 + this.time * 4.0) & 255;
    const sy = Math.floor(camY * 0.85 + this.time * 2.5) & 255;
    rCtx.globalAlpha = 0.58;
    for (let y = -sy; y < VIEW_H; y += 256) {
      for (let x = -sx; x < VIEW_W; x += 256) {
        rCtx.drawImage(this.skyReflectNight, x, y);
        if (dawn > 0.02) {
          rCtx.save();
          rCtx.globalAlpha = Math.min(0.65, dawn * 0.72);
          rCtx.drawImage(this.skyReflectDawn, x, y);
          rCtx.restore();
        }
      }
    }
    if (dawn > 0.05 && dawn < 0.78) {
      // Deep burnt-orange -> warm amber sunrise reflection tint on water!
      const orangeAmt = Math.sin(Math.min(1, dawn / 0.78) * Math.PI) * 0.34;
      rCtx.fillStyle = `rgba(218, 98, 42, ${orangeAmt.toFixed(3)})`;
      rCtx.fillRect(0, 0, VIEW_W, VIEW_H);
    }

    // 2. Inverted Reflections of Nearby Visible Trees (kind 0..4)
    rCtx.globalAlpha = 0.42;
    const pMinCx = Math.max(0, minCx - 1);
    const pMaxCx = Math.min(this.chunksX - 1, maxCx + 1);
    const pMinCy = Math.max(0, minCy - 1);
    const pMaxCy = Math.min(this.chunksY - 1, maxCy + 1);
    const sway = Math.sin(this.time * 1.45) * 1.2;
    for (let cy = pMinCy; cy <= pMaxCy; cy++) {
      for (let cx = pMinCx; cx <= pMaxCx; cx++) {
        const bucket = this.propBuckets[cy * this.chunksX + cx];
        if (!bucket) continue;
        for (let i = 0; i < bucket.length; i++) {
          const p = bucket[i];
          if (p.kind > 4) continue; // Only upright trees cast tall water reflections
          const px = p.x - camX;
          const py = p.y - camY;
          if (px < -72 || px > VIEW_W + 72 || py < -136 || py > VIEW_H + 36) continue;
          const sp = this.assets.props.get(`prop_${p.kind}_${p.variant % 3}`);
          if (!sp) continue;
          rCtx.save();
          rCtx.translate(Math.round(px + sway * 0.5), Math.round(py + 2));
          rCtx.scale(p.flip_x ? -1 : 1, -0.66);
          rCtx.drawImage(sp.canvas, 0, 0, sp.canvas.width, sp.canvas.height, -sp.worldW * 0.5, -sp.footWorldY, sp.worldW, sp.worldH);
          rCtx.restore();
        }
      }
    }

    // 3. Inverted Reflections of Tanjiro & Visible Demons
    rCtx.globalAlpha = 0.48;
    const dirKeys = ['tanjiro_walk_down', 'tanjiro_walk_up', 'tanjiro_walk_left', 'tanjiro_walk_right'];
    const pKey = dirKeys[state.player_facing] || 'tanjiro_walk_down';
    const pFrame = state.player_moving ? Math.floor(state.player_anim) % 4 : 0;
    const pSx = state.player_x - camX;
    const pSy = state.player_y - camY;
    rCtx.save();
    rCtx.translate(Math.round(pSx), Math.round(pSy + 6));
    rCtx.scale(1, -0.72);
    this.assets.drawFrame(rCtx, pKey, pFrame, -ENTITY_SPRITE_SIZE * 0.5, -ENTITY_SPRITE_SIZE + 8);
    rCtx.restore();

    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      const dx = d.x - camX;
      const dy = d.y - camY;
      if (dx < -36 || dx > VIEW_W + 36 || dy < -48 || dy > VIEW_H + 36) continue;
      const isBoss = d.kind === 3;
      const sz = isBoss ? 48 : ENTITY_SPRITE_SIZE;
      const dKey = isBoss ? 'boss_teoni' : d.kind === 1 ? 'demon_swift' : d.kind === 2 ? 'demon_brute' : 'demon_normal';
      rCtx.save();
      rCtx.translate(Math.round(dx), Math.round(dy + 6));
      rCtx.scale(!isBoss && d.dir_x > 0.15 ? -1 : 1, -0.72);
      this.assets.drawFrame(rCtx, dKey, Math.floor(d.anim_time) % 4, -sz * 0.5, -sz + 8);
      rCtx.restore();
    }

    // 4. Inverted Lantern Glow Shimmer Streaks in Water
    const lanterns = this.mapData.lanterns || [];
    for (let i = 0; i < lanterns.length; i++) {
      const l = lanterns[i];
      const lx = l.x - camX;
      const ly = l.y - camY;
      if (lx < -32 || lx > VIEW_W + 32 || ly < -48 || ly > VIEW_H + 32) continue;
      const flicker = 0.28 + 0.14 * Math.sin(this.time * 3.1 + i * 1.7);
      rCtx.fillStyle = l.kind === 1 ? `rgba(178, 146, 255, ${flicker.toFixed(2)})` : `rgba(255, 198, 108, ${flicker.toFixed(2)})`;
      for (let b = 0; b < 4; b++) {
        const wob = Math.sin(this.time * 2.1 + b * 1.4 + i) * 2.2;
        rCtx.fillRect(Math.round(lx - 4 + wob), Math.round(ly + 6 + b * 4), 8 - b, 2);
      }
    }

    // 5. Slow, Gentle Oscillating Shimmering Surface Ripples across Water
    const shimmerAlpha = 0.13 + 0.10 * Math.sin(this.time * 1.55);
    rCtx.fillStyle = dawn > 0.45
      ? `rgba(255, 222, 152, ${shimmerAlpha.toFixed(3)})`
      : `rgba(176, 214, 248, ${shimmerAlpha.toFixed(3)})`;
    const flow = this.time * 6.5;
    for (let band = 0; band < 18; band++) {
      const by = (((band * 17 + flow * 0.45 - camY) % (VIEW_H + 24)) + (VIEW_H + 24)) % (VIEW_H + 24) - 12;
      const bx = (((band * 53 - flow * 0.65 - camX) % (VIEW_W + 48)) + (VIEW_W + 48)) % (VIEW_W + 48) - 24;
      const w = 10 + (band % 4) * 6;
      const osc = 0.45 + 0.55 * Math.sin(this.time * 1.85 + band * 0.9);
      rCtx.globalAlpha = shimmerAlpha * osc * 1.6;
      rCtx.fillRect(Math.round(bx), Math.round(by), w, 1.5);
    }

    // 6. Strictly Mask Reflections to River & Rain Puddle Tiles ONLY!
    rCtx.globalCompositeOperation = 'destination-in';
    rCtx.globalAlpha = 1.0;
    for (let cy = minCy; cy <= maxCy; cy++) {
      for (let cx = minCx; cx <= maxCx; cx++) {
        const chunk = this.chunks[cy * this.chunksX + cx];
        if (!chunk || !chunk.waterMask) continue;
        const dx = cx * CHUNK_PX - camX;
        const dy = cy * CHUNK_PX - camY;
        rCtx.drawImage(chunk.waterMask, 0, 0, CHUNK_DRAW_PX, CHUNK_DRAW_PX, dx, dy, CHUNK_PX, CHUNK_PX);
      }
    }
    rCtx.globalCompositeOperation = 'source-over';

    // 7. Composite Masked Water Reflections cleanly onto Ground Canvas!
    gCtx.save();
    gCtx.globalAlpha = 0.72;
    gCtx.drawImage(this.reflectCanvas, 0, 0, FB_W, FB_H, 0, 0, VIEW_W, VIEW_H);
    gCtx.restore();

    // 8. Delicate slow oscillating specular glints in Emissive pass strictly over visible Tile 6/8!
    const startTx = Math.max(0, Math.floor(camX / TILE_SIZE));
    const endTx = Math.min(this.mapData.width - 1, Math.ceil((camX + VIEW_W) / TILE_SIZE));
    const startTy = Math.max(0, Math.floor(camY / TILE_SIZE));
    const endTy = Math.min(this.mapData.height - 1, Math.ceil((camY + VIEW_H) / TILE_SIZE));
    for (let ty = startTy; ty <= endTy; ty++) {
      const rowOff = ty * this.mapData.width;
      for (let tx = startTx; tx <= endTx; tx++) {
        const t = this.mapData.tiles[rowOff + tx];
        if (t === 6 || t === 8) {
          const osc = Math.sin(this.time * 1.75 + tx * 1.3 + ty * 1.9);
          if (osc > 0.62) {
            const a = ((osc - 0.62) / 0.38) * (t === 8 ? 0.34 : 0.40);
            const gx = tx * 16 - camX + ((tx * 7 + ty * 5) % 9) + 3;
            const gy = ty * 16 - camY + ((tx * 3 + ty * 9) % 9) + 3;
            eCtx.fillStyle = dawn > 0.35
              ? `rgba(255, 206, 124, ${a.toFixed(2)})`
              : `rgba(170, 212, 250, ${a.toFixed(2)})`;
            eCtx.fillRect(Math.round(gx), Math.round(gy), t === 6 ? 4 : 3, 1);
          }
        }
      }
    }
  }

  // ===========================================================================
  // UPDATE 2 (Section 3.4): REAL-TIME DYNAMIC ENTITY SHADOWS
  // Casts grounded directional shadows for Tanjiro AND every visible Demon,
  // reacting live to moonlight/sunrise sky vector, nearby lanterns, Hinokami fire,
  // AND brief intense yellow Parry Flashes!
  // ===========================================================================
  drawDynamicEntityShadow(ctx, worldX, worldY, rx, ry, heightScale, state, camX, camY) {
    const sx = worldX - camX;
    const sy = worldY - camY;
    const dawn = state.dawn_progress || 0;

    // 1. Ambient Moonlight / Sunrise directional shadow (matches lighting.frag.glsl skyDir!)
    const skyX = -0.55 + (0.76 - -0.55) * dawn;
    const skyY = -0.83 + (-0.65 - -0.83) * dawn;
    const skyLen = Math.hypot(skyX, skyY) || 1;
    // Shadow projects AWAY from sky light vector (-skyDir)
    const castX = (-skyX / skyLen) * (5.0 * heightScale);
    const castY = (-skyY / skyLen) * (3.2 * heightScale);

    ctx.save();
    // Tight core contact shadow directly beneath feet
    ctx.fillStyle = 'rgba(4, 6, 12, 0.52)';
    ctx.beginPath();
    ctx.ellipse(sx, sy, rx, ry, 0, 0, Math.PI * 2);
    ctx.fill();

    // Soft elongated moonlight / sunrise ground shadow
    const skyShadowAlpha = 0.28 + dawn * 0.14;
    ctx.fillStyle = `rgba(4, 6, 14, ${skyShadowAlpha.toFixed(2)})`;
    ctx.beginPath();
    ctx.ellipse(sx + castX, sy + castY, rx * 1.15, ry * 0.95, Math.atan2(castY, castX), 0, Math.PI * 2);
    ctx.fill();

    // 2. Dynamic shadows cast by up to 2 strongest nearby Point Lights (Lanterns, Hinokami Fire, Yellow Parry Flashes!)
    const lights = state.lights || [];
    let best1 = null;
    let best1Score = 0;
    let best2 = null;
    let best2Score = 0;

    for (let i = 0; i < lights.length; i++) {
      const l = lights[i];
      const dx = worldX - l.x;
      const dy = worldY - l.y;
      const dist = Math.hypot(dx, dy);
      if (dist < 4.0 || dist > l.radius * 1.15) continue;
      const norm = 1.0 - dist / (l.radius * 1.15);
      const score = norm * norm * l.intensity;
      if (score > best1Score) {
        best2 = best1;
        best2Score = best1Score;
        best1 = { dx, dy, dist, score, light: l };
        best1Score = score;
      } else if (score > best2Score) {
        best2 = { dx, dy, dist, score, light: l };
        best2Score = score;
      }
    }

    const drawLightShadow = (hit) => {
      if (!hit || hit.score < 0.06) return;
      const nx = hit.dx / hit.dist;
      const ny = hit.dy / hit.dist;
      const stretch = Math.min(18 * heightScale, (5.5 + (1.0 - hit.dist / (hit.light.radius * 1.15)) * 11.5) * heightScale);
      const alpha = Math.min(0.56, hit.score * (1.0 - dawn * 0.45) * 0.46);
      const ang = Math.atan2(ny, nx);
      ctx.fillStyle = `rgba(3, 5, 10, ${alpha.toFixed(2)})`;
      ctx.beginPath();
      ctx.ellipse(
        sx + nx * stretch * 0.55,
        sy + ny * stretch * 0.42,
        rx * 0.95 + stretch * 0.42,
        ry * 0.85,
        ang,
        0,
        Math.PI * 2
      );
      ctx.fill();
    };

    drawLightShadow(best1);
    drawLightShadow(best2);
    ctx.restore();
  }

  // ===========================================================================
  // UPDATE 2 (Section 3.1 & 3.3): 3/4 OVERHEAD BUILDING SOUTH FACADE & BRIDGE RAILINGS
  // Gives all 5 building styles visible front walls, shoji windows, doorways & porches!
  // ===========================================================================
  drawBuildingFacade(sCtx, eCtx, b, alpha, dawnProgress, camX, camY) {
    const x = Math.round(b.roof_x - camX);
    const wallBottomY = Math.round(b.roof_y + b.roof_h - camY);
    const wallH = 16; // Visible 3/4 vertical front wall height!
    const wallTopY = wallBottomY - wallH;
    const w = Math.round(b.roof_w);
    const doorX = Math.round((b.door_x !== undefined ? b.door_x : b.roof_x + b.roof_w * 0.5 - 16) - camX);
    const doorW = Math.round(b.door_w || 32);

    const pal = BUILDING_PALETTES[b.style % BUILDING_PALETTES.length];

    sCtx.save();
    // Fade south wall slightly ONLY when player is inside (so Tanjiro remains clearly visible inside doorway!)
    sCtx.globalAlpha = Math.max(0.32, Math.min(1.0, alpha + 0.22));

    // 3/4 Front porch step / stone foundation ledge protruding south of doorway
    sCtx.fillStyle = 'rgba(5, 7, 10, 0.55)';
    sCtx.fillRect(x - 2, wallBottomY, w + 4, 4);
    sCtx.fillStyle = pal.porch;
    sCtx.fillRect(doorX - 4, wallBottomY - 1, doorW + 8, 5);
    sCtx.fillStyle = '#1b1714';
    sCtx.fillRect(doorX - 4, wallBottomY + 3, doorW + 8, 1);

    // Left & Right front wall segments flanking the open south doorway
    const leftW = Math.max(0, doorX - x);
    const rightX = doorX + doorW;
    const rightW = Math.max(0, x + w - rightX);

    const drawWallSeg = (sx, sw) => {
      if (sw <= 2) return;
      sCtx.fillStyle = pal.wall;
      sCtx.fillRect(sx, wallTopY, sw, wallH);
      // Dark weathered timber baseboard & upper eave shadow
      sCtx.fillStyle = pal.trim;
      sCtx.fillRect(sx, wallTopY, sw, 3);
      sCtx.fillRect(sx, wallBottomY - 3, sw, 3);
      // Vertical cedar corner pillars
      sCtx.fillStyle = pal.post;
      sCtx.fillRect(sx, wallTopY, 4, wallH);
      sCtx.fillRect(sx + sw - 4, wallTopY, 4, wallH);

      // Shoji lattice window on wide wall segments
      if (sw >= 26) {
        const wx = Math.round(sx + sw * 0.5 - 7);
        const wy = wallTopY + 5;
        sCtx.fillStyle = '#1a1514';
        sCtx.fillRect(wx - 1, wy - 1, 16, 8);
        const glowAmt = 1.0 - dawnProgress * 0.65;
        sCtx.fillStyle = glowAmt > 0.35 ? pal.win : '#4a4f5c';
        sCtx.fillRect(wx, wy, 14, 6);
        // Crisp wooden shoji mullions
        sCtx.fillStyle = '#241c17';
        sCtx.fillRect(wx + 4, wy, 1, 6);
        sCtx.fillRect(wx + 9, wy, 1, 6);
        sCtx.fillRect(wx, wy + 3, 14, 1);
        if (glowAmt > 0.3 && alpha > 0.5) {
          eCtx.fillStyle = b.style === 2
            ? `rgba(176, 142, 248, ${(glowAmt * 0.45).toFixed(2)})`
            : `rgba(255, 186, 88, ${(glowAmt * 0.48).toFixed(2)})`;
          eCtx.fillRect(wx, wy, 14, 6);
        }
      }
    };

    drawWallSeg(x, leftW);
    drawWallSeg(rightX, rightW);

    // Doorway lintel beam & dark interior shadow archway
    sCtx.fillStyle = pal.post;
    sCtx.fillRect(doorX - 2, wallTopY - 1, doorW + 4, 4);
    sCtx.fillStyle = 'rgba(8, 8, 12, 0.52)';
    sCtx.fillRect(doorX, wallTopY + 3, doorW, 3);
    sCtx.restore();
  }

  drawBridgeRailing(sCtx, br, side, camX, camY) {
    const x = Math.round(br.x - camX);
    const y = Math.round(br.y - camY);
    const w = Math.round(br.w);
    const h = Math.round(br.h);

    if (side === 'top' || side === 'bottom') {
      // Horizontal E-W bridge railing posts + 3/4 vertical elevation rail
      const ry = side === 'top' ? y + 1 : y + h - 2;
      sCtx.fillStyle = '#231810';
      sCtx.fillRect(x, ry - 9, w, 3);
      sCtx.fillStyle = '#6e4e34';
      sCtx.fillRect(x, ry - 8, w, 2);
      sCtx.fillStyle = '#47311f';
      sCtx.fillRect(x, ry - 4, w, 2);
      for (let px = 4; px < w - 2; px += 20) {
        sCtx.fillStyle = '#1e140d';
        sCtx.fillRect(x + px - 1, ry - 11, 5, 12);
        sCtx.fillStyle = '#7c593c';
        sCtx.fillRect(x + px, ry - 10, 3, 10);
        sCtx.fillStyle = '#c49b5a'; // Weathered brass post cap
        sCtx.fillRect(x + px, ry - 11, 3, 2);
      }
    } else {
      // Vertical N-S bridge left & right timber railings
      for (const rx of [x + 1, x + w - 4]) {
        sCtx.fillStyle = '#231810';
        sCtx.fillRect(rx - 1, y - 4, 4, h + 4);
        sCtx.fillStyle = '#6e4e34';
        sCtx.fillRect(rx, y - 3, 2, h + 2);
        for (let py = 6; py < h - 2; py += 20) {
          sCtx.fillStyle = '#1e140d';
          sCtx.fillRect(rx - 1, y + py - 9, 5, 11);
          sCtx.fillStyle = '#7c593c';
          sCtx.fillRect(rx, y + py - 8, 3, 9);
          sCtx.fillStyle = '#c49b5a';
          sCtx.fillRect(rx, y + py - 9, 3, 2);
        }
      }
    }
  }

  drawBuildingRoofs(sCtx, state, camX, camY) {
    const buildings = this.mapData.buildings || [];
    const alphas = state.building_alphas || [];
    for (let i = 0; i < buildings.length; i++) {
      const b = buildings[i];
      if (
        b.roof_x + b.roof_w < camX - VIS_MARGIN ||
        b.roof_x > camX + VIEW_W + VIS_MARGIN ||
        b.roof_y + b.roof_h < camY - VIS_MARGIN ||
        b.roof_y > camY + VIEW_H + VIS_MARGIN
      ) {
        continue;
      }

      const alpha = alphas[i] !== undefined ? alphas[i] : 1.0;
      const rx = Math.round(b.roof_x - camX) - 4;
      // Pull roof overhang up cleanly above the visible 3/4 south front wall so the facade shines beneath!
      const ry = Math.round(b.roof_y - camY) - 10;
      const rw = Math.round(b.roof_w) + 8;
      const rh = Math.round(b.roof_h) - 2;
      const style = (b.style || 0) % 5;

      sCtx.save();
      sCtx.globalAlpha = Math.max(0.08, Math.min(1.0, alpha));

      // Ground eaves drop shadow on the south front wall
      sCtx.fillStyle = 'rgba(7, 9, 14, 0.78)';
      sCtx.fillRect(rx - 1, ry + rh, rw + 2, 5);

      // Tile Style-Matched Pre-Baked 64x64 Roof Shingles/Kawara/Thatch (row 3, col = style)
      const cols = Math.ceil(rw / 16);
      const rows = Math.ceil(rh / 16);
      sCtx.beginPath();
      sCtx.rect(rx, ry, rw, rh);
      sCtx.clip();
      for (let ty = 0; ty < rows; ty++) {
        for (let tx = 0; tx < cols; tx++) {
          this.assets.drawAtlasTile(sCtx, style, 3, rx + tx * 16, ry + ty * 16, 16, 0, false, false);
        }
      }

      // 3/4 Pitched Roof Shading (brighter top north slope, deeper shaded lower south slope)
      sCtx.fillStyle = 'rgba(0, 0, 0, 0.24)';
      sCtx.fillRect(rx, Math.round(ry + rh * 0.52), rw, Math.ceil(rh * 0.48));

      // Pitched center ridge beam + style-matched ornamental ridge trim
      const midY = Math.round(ry + rh * 0.48) - 2;
      sCtx.fillStyle = style === 1 ? '#5c1e22' : '#161820';
      sCtx.fillRect(rx, midY - 1, rw, 6);
      sCtx.fillStyle = style === 3 ? '#9a8052' : style === 1 ? '#9e3238' : '#586276';
      sCtx.fillRect(rx + 2, midY, rw - 4, 2);
      // Ornamental ridge endcaps (brass/vermilion/wisteria accents)
      sCtx.fillStyle = style === 2 ? '#a78bfa' : '#c79a4b';
      sCtx.fillRect(rx + 2, midY - 1, 5, 4);
      sCtx.fillRect(rx + rw - 7, midY - 1, 5, 4);

      // Crisp dark overhanging eaves border
      sCtx.strokeStyle = '#0f121a';
      sCtx.lineWidth = 2;
      sCtx.strokeRect(rx + 1, ry + 1, rw - 2, rh - 2);
      sCtx.restore();
    }
  }

  drawOutdoorGroundRainSplashes(gCtx, camX, camY, intensity) {
    // Phase 2.5: Tiny expanding raindrop ground splashes STRICTLY on outdoor walkable ground tiles!
    // Uses precomputed O(1) outdoorSplashMask (zero per-drop building loop!).
    const mapInit = this.mapData;
    const mask = this.outdoorSplashMask;
    if (!mapInit || !mask) return;
    const mapW = mapInit.width;
    const mapH = mapInit.height;
    const t = this.time;
    const count = 44;

    gCtx.save();
    gCtx.lineWidth = 0.85;
    for (let i = 0; i < count; i++) {
      const phase = t * (2.6 + (i % 4) * 0.35) + i * 0.413;
      const cycle = phase % 1.0;
      const cellIdx = Math.floor(phase);
      const h1 = ((Math.imul(i + 17, 73856093) ^ Math.imul(cellIdx, 19349663)) >>> 0);
      const h2 = ((Math.imul(i + 53, 83492791) ^ Math.imul(cellIdx, 2971215073)) >>> 0);
      const sx = (h1 % (VIEW_W - 12)) + 6;
      const sy = (h2 % (VIEW_H - 12)) + 6;
      const tx = Math.floor((camX + sx) / TILE_SIZE);
      const ty = Math.floor((camY + sy) / TILE_SIZE);
      if (tx < 0 || ty < 0 || tx >= mapW || ty >= mapH) continue;
      if (mask[ty * mapW + tx] === 0) continue;

      const rad = 0.8 + cycle * 3.6;
      const alpha = (1.0 - cycle) * 0.42 * intensity;
      gCtx.strokeStyle = `rgba(196, 226, 255, ${alpha.toFixed(3)})`;
      gCtx.beginPath();
      gCtx.ellipse(sx, sy, rad, rad * 0.46, 0, 0, Math.PI * 2);
      gCtx.stroke();
    }
    gCtx.restore();
  }

  drawLayer3Parallax(sCtx, eCtx, state, camX, camY) {
    // Phase 2.2: Top Parallax Layer -> Subtle Atmospheric Translucent Clouds / Cloud Shadows!
    // (Fast-moving leaf canopy textures completely removed.)
    const dawn = state.dawn_progress || 0;
    const rain = this.weatherRainSmooth || 0;
    const driftSpeed = 7.5 + rain * 11.0;

    // Smooth atmospheric cloud tint blending across Night -> Dawn/Day -> Stormy Rain
    const cloudCount = 10;
    const spanW = VIEW_W + 240;
    const spanH = VIEW_H + 140;

    sCtx.save();
    for (let i = 0; i < cloudCount; i++) {
      const seed = i * 173.17;
      const parallax = 1.06 + (i % 3) * 0.04;
      const spd = driftSpeed * (0.75 + (i % 4) * 0.16);
      const cx = ((((seed * 19.3 - camX * parallax - this.time * spd) % spanW) + spanW) % spanW) - 120;
      const cy = ((((seed * 11.7 - camY * parallax + this.time * (spd * 0.12)) % spanH) + spanH) % spanH) - 70;
      const frame = i % 3;
      const scale = 1.05 + (i % 3) * 0.28;
      const dw = Math.round(160 * scale);
      const dh = Math.round(80 * scale);

      // Nighttime indigo-gray cloud shadow -> warm pale daytime cloud -> dense slate-gray rain cloud
      if (rain > 0.05) {
        sCtx.globalAlpha = Math.min(0.88, 0.42 + rain * 0.42);
        this.assets.drawFrame(sCtx, 'cloud_rain', frame, cx, cy, false, dw, dh);
      }
      const dryWeight = 1.0 - rain * 0.85;
      if (dryWeight > 0.05) {
        if (dawn < 0.98) {
          sCtx.globalAlpha = (1.0 - dawn) * 0.56 * dryWeight;
          this.assets.drawFrame(sCtx, 'cloud_night', frame, cx, cy, false, dw, dh);
        }
        if (dawn > 0.04) {
          sCtx.globalAlpha = dawn * 0.46 * dryWeight;
          this.assets.drawFrame(sCtx, 'cloud_day', frame, cx, cy, false, dw, dh);
        }
      }
    }
    sCtx.restore();

    // 2. Foreground ambient fireflies (night) -> drifting golden dust & wisteria petals (dawn, suppressed in rain)
    const camCx = camX + VIEW_W * 0.5;
    const camCy = camY + VIEW_H * 0.5;
    const ww = this.worldW || 3072;
    const wh = this.worldH || 3072;
    if (rain < 0.65) {
      for (let i = 0; i < this.ambientMotes.length; i++) {
        const m = this.ambientMotes[i];
        const wx = (((m.x + this.time * m.speedX) % ww) + ww) % ww;
        const wy = (((m.y + this.time * m.speedY) % wh) + wh) % wh;
        const sx = (wx - camCx) * 1.14 + VIEW_W * 0.5;
        const sy = (wy - camCy) * 1.14 + VIEW_H * 0.5;
        if (sx < -4 || sx > VIEW_W + 4 || sy < -4 || sy > VIEW_H + 4) continue;

        const pulse = (0.45 + 0.55 * Math.sin(this.time * 4.2 + m.phase)) * (1.0 - rain * 1.2);
        const rx = Math.round(sx);
        const ry = Math.round(sy);
        if (dawn < 0.55) {
          const a = Math.max(0, pulse * (1.0 - dawn * 1.4)).toFixed(2);
          eCtx.fillStyle = i % 3 === 0 ? `rgba(196, 181, 253, ${a})` : `rgba(190, 245, 130, ${a})`;
          eCtx.fillRect(rx, ry, 2, 2);
        } else {
          const a = Math.max(0, pulse * 0.85).toFixed(2);
          if (i % 3 === 0) {
            sCtx.fillStyle = `rgba(214, 188, 250, ${a})`;
            sCtx.fillRect(rx, ry, 2, 1);
          } else {
            eCtx.fillStyle = `rgba(255, 224, 138, ${a})`;
            eCtx.fillRect(rx, ry, 2, 2);
          }
        }
      }
    }
  }

  drawPlayer(sCtx, eCtx, state, camX, camY) {
    const vibX = state.player_vib_x || 0;
    const vibY = state.player_vib_y || 0;
    const px = state.player_x - camX + vibX;
    const py = state.player_y - camY + vibY;

    // Cinematic Decapitation & Body-Collapse Death Animation (stage_status === 2)
    if (state.stage_status === 2) {
      const dirName = DIR_NAMES[state.player_facing] || 'down';
      this.drawDeadPlayer(sCtx, eCtx, state, px, py, dirName);
      return;
    }

    // 1. Ground Aim Ring + Directional Arrow rendered BENEATH Tanjiro so his body naturally occludes the back arc! (Section 2.1)
    const aimAng = Math.atan2(state.aim_y, state.aim_x);
    const footY = py + 3;
    const ringR = 12.5;
    const ringCol = state.lock_on_id
      ? 'rgba(255, 209, 102, 0.88)'
      : state.hinokami_timer > 0
        ? 'rgba(255, 140, 56, 0.85)'
        : 'rgba(238, 228, 207, 0.58)';
    const arrowFill = state.lock_on_id
      ? '#ffd166'
      : state.hinokami_timer > 0
        ? '#ff8c38'
        : state.rhythm_ready
          ? '#e8c374'
          : '#eee4cf';

    sCtx.save();
    sCtx.strokeStyle = 'rgba(13, 11, 10, 0.72)';
    sCtx.lineWidth = 2.2;
    sCtx.beginPath();
    sCtx.arc(px, footY, ringR, 0, Math.PI * 2);
    sCtx.stroke();
    sCtx.strokeStyle = ringCol;
    sCtx.lineWidth = 1.0;
    sCtx.beginPath();
    sCtx.arc(px, footY, ringR, 0, Math.PI * 2);
    sCtx.stroke();

    // Directional Aim Arrow mounted cleanly on the ground ring rim
    const ax = px + Math.cos(aimAng) * (ringR + 1.5);
    const ay = footY + Math.sin(aimAng) * (ringR + 1.5);
    sCtx.translate(ax, ay);
    sCtx.rotate(aimAng);
    sCtx.fillStyle = '#0d0b0a';
    sCtx.beginPath();
    sCtx.moveTo(6.5, 0);
    sCtx.lineTo(-2.5, -4.2);
    sCtx.lineTo(-0.8, 0);
    sCtx.lineTo(-2.5, 4.2);
    sCtx.closePath();
    sCtx.fill();
    sCtx.fillStyle = arrowFill;
    sCtx.beginPath();
    sCtx.moveTo(4.8, 0);
    sCtx.lineTo(-1.4, -2.6);
    sCtx.lineTo(0.2, 0);
    sCtx.lineTo(-1.4, 2.6);
    sCtx.closePath();
    sCtx.fill();
    sCtx.restore();

    // 2. Phase 2.1: Detailed 64x64 Tanjiro Sprite + Synchronized Weighted Combat Motion Curves!
    const dirName = DIR_NAMES[state.player_facing] || 'down';
    const isFire = state.hinokami_timer > 0;
    const isWater = state.flowing_dance_timer > 0 || state.constant_flux_timer > 0;

    // Compute exact frame-synced anticipation -> explosive snap -> weighted follow-through motion curve!
    let lungeDist = 0;
    let bodyTilt = 0;
    let bodyScaleX = 1.0;
    let bodyScaleY = 1.0;
    let bladeAngle = null;
    let bladeArcAlpha = 0;
    let bladeArcStart = 0;
    let bladeArcEnd = 0;
    let bladeLen = 13;

    const animActive = Boolean(state.attack_anim_active && state.attack_anim_duration > 0);
    if (animActive) {
      const el = state.attack_anim_elapsed || 0;
      const hitT = Math.max(0.04, state.attack_anim_hit_time || 0.15);
      const dur = Math.max(hitT + 0.08, state.attack_anim_duration || 0.30);
      const isHeavy = Boolean(state.attack_anim_heavy);
      const isDashAtk = Boolean(state.attack_anim_dash);
      const vari = (state.attack_anim_variation || 0) % 3;

      const [startOff, endOff] = isDashAtk
        ? [isHeavy ? -1.85 : -1.35, isHeavy ? 1.70 : 1.25]
        : (isHeavy ? HEAVY_ATTACK_ARCS[vari] : NORMAL_ATTACK_ARCS[vari]);

      const snapWindow = isHeavy ? 0.075 : 0.055;
      const dirSign = endOff >= startOff ? 1 : -1;
      bladeLen = isHeavy ? 15.5 : 12.8;

      if (el < hitT) {
        // Phase A: Crisp Anticipation / Windup (0.0 -> hitT: 0.15s Normal / 0.30s Heavy!)
        // Non-linear ease-out coil pulling blade & shoulders back
        const u = Math.min(1, el / hitT);
        const coil = 1 - Math.pow(1 - u, 3);
        const backPull = isHeavy ? 0.28 : 0.18;
        bladeAngle = aimAng + startOff - dirSign * backPull * coil;
        lungeDist = -(isHeavy ? 4.2 : 2.4) * coil;
        bodyTilt = -dirSign * (isHeavy ? 0.18 : 0.11) * coil;
        bodyScaleX = 1.0 + (isHeavy ? 0.10 : 0.06) * coil;
        bodyScaleY = 1.0 - (isHeavy ? 0.09 : 0.05) * coil;
      } else if (el < hitT + snapWindow) {
        // Phase B: ULTRA-FAST Explosive Swing Snap RIGHT ACROSS THE EXACT HIT FRAME!
        const u = (el - hitT) / snapWindow;
        const snap = 1 - Math.pow(1 - u, 4); // Razor-sharp explosive acceleration
        bladeAngle = aimAng + startOff + (endOff - startOff) * snap;
        lungeDist = (isHeavy ? 7.8 : 4.8) * snap;
        bodyTilt = dirSign * (isHeavy ? 0.22 : 0.14) * snap;
        bodyScaleX = 1.0 - 0.08 * (1 - snap);
        bodyScaleY = 1.0 + 0.09 * (1 - snap);
        bladeArcAlpha = isHeavy ? 0.92 : 0.78;
        bladeArcStart = aimAng + startOff;
        bladeArcEnd = bladeAngle;
      } else {
        // Phase C: Weighted Follow-Through & Deceleration (hitT + snapWindow -> dur!)
        const u = Math.min(1, (el - (hitT + snapWindow)) / Math.max(0.01, dur - (hitT + snapWindow)));
        const settle = 1 - Math.pow(1 - u, 2.6);
        const overshoot = isHeavy ? 0.24 : 0.14;
        bladeAngle = aimAng + endOff + dirSign * overshoot * Math.sin(u * Math.PI * 0.65) * (1 - u * 0.5);
        lungeDist = (isHeavy ? 7.8 : 4.8) * (1 - settle * 0.85);
        bodyTilt = dirSign * (isHeavy ? 0.22 : 0.14) * (1 - settle);
        bodyScaleX = 1.0 + 0.04 * (1 - settle);
        bodyScaleY = 1.0 - 0.04 * (1 - settle);
        bladeArcAlpha = Math.max(0, (1 - u * 1.65) * (isHeavy ? 0.72 : 0.55));
        bladeArcStart = aimAng + startOff * 0.35 + endOff * 0.65;
        bladeArcEnd = bladeAngle;
      }
    } else if (state.exec_stage > 0) {
      // Execution dash/slice forward thrust stance
      lungeDist = state.exec_stage === 3 ? 2.5 : 5.5;
      bodyTilt = (state.aim_x >= 0 ? 1 : -1) * 0.16;
      bladeAngle = aimAng;
      bladeLen = 15;
    } else if (state.hurt_flash > 0) {
      // Crisp hurt recoil backward stagger
      lungeDist = -3.8 * Math.min(1, state.hurt_flash * 4.5);
      bodyTilt = -0.18 * (state.aim_x >= 0 ? 1 : -1);
    }

    // Select exact pose sheet (Idle breathing, Walk 4-dir, Dash, Guard, Parry flash, Hurt recoil)
    let pose = state.player_moving ? 'walk' : 'idle';
    let frame = state.player_moving
      ? Math.floor(state.player_anim) % 4
      : Math.floor(this.time * 3.6) % 4;
    if (state.hurt_flash > 0.05) {
      pose = 'hurt';
      frame = Math.floor(this.time * 18) % 2;
    } else if (state.parry_flash_timer > 0) {
      pose = 'parry';
      frame = 0;
    } else if (state.dash_timer > 0 || state.exec_stage === 2 || state.exec_stage === 4) {
      pose = 'dash';
      frame = Math.floor(this.time * 20) % 2;
    } else if (state.parry_active || state.guarding) {
      pose = 'guard';
      frame = 0;
    }
    const key = `tanjiro_${pose}_${dirName}`;

    const drawX = px + Math.cos(aimAng) * lungeDist;
    const drawY = py + Math.sin(aimAng) * lungeDist;

    // Clean sprite draw — NO damage/spawn/struggle blinking and NO solid red hit-flash overlay!
    sCtx.save();
    sCtx.translate(Math.round(drawX), Math.round(drawY + 4));
    if (Math.abs(bodyTilt) > 0.005) sCtx.rotate(bodyTilt);
    if (Math.abs(bodyScaleX - 1) > 0.005 || Math.abs(bodyScaleY - 1) > 0.005) {
      sCtx.scale(bodyScaleX, bodyScaleY);
    }
    this.assets.drawFrame(sCtx, key, frame, -ENTITY_SPRITE_SIZE * 0.5, -ENTITY_SPRITE_SIZE + 4);
    sCtx.restore();

    // 3. Synchronized Nichirin Blade + Weighted Motion-Blur Arc Afterimage + Guard/Parry Stance!
    const cx = drawX;
    const cy = drawY - 7;

    // Crisp stepped pixel-art Nichirin blade smear afterimage during explosive snap & follow-through!
    if (bladeArcAlpha > 0.04) {
      const arcR = state.attack_anim_heavy ? 18 : 14.5;
      const deltaA = bladeArcEnd - bladeArcStart;
      const smearSteps = Math.max(6, Math.min(18, Math.ceil(Math.abs(deltaA) * 7)));
      const aStr = bladeArcAlpha.toFixed(2);
      const rimCol = isFire
        ? `rgba(36, 12, 14, ${(bladeArcAlpha * 0.75).toFixed(2)})`
        : isWater || state.attack_anim_variation === 2
          ? `rgba(11, 36, 82, ${(bladeArcAlpha * 0.75).toFixed(2)})`
          : `rgba(15, 22, 34, ${(bladeArcAlpha * 0.72).toFixed(2)})`;
      const bodyCol = isFire
        ? `rgba(255, 112, 30, ${aStr})`
        : isWater || state.attack_anim_variation === 2
          ? `rgba(60, 212, 255, ${aStr})`
          : state.attack_anim_heavy
            ? `rgba(235, 198, 138, ${aStr})`
            : `rgba(196, 228, 250, ${aStr})`;
      const leadCol = isFire
        ? `rgba(255, 246, 188, ${aStr})`
        : `rgba(242, 253, 255, ${aStr})`;
      const baseW = state.attack_anim_heavy ? 3 : 2;
      for (let i = 0; i <= smearSteps; i++) {
        const u = i / smearSteps; // 0 = trailing tail, 1 = razor-sharp leading blade tip
        const ang = bladeArcStart + deltaA * u;
        const sx = Math.round(cx + Math.cos(ang) * arcR);
        const sy = Math.round(cy + Math.sin(ang) * arcR);
        // Ordered pixel dither on trailing tail
        if (u < 0.35 && ((sx + sy) & 1) === 1) continue;
        const sz = u > 0.65 ? baseW : Math.max(1, baseW - 1);
        sCtx.fillStyle = rimCol;
        sCtx.fillRect(sx - 1, sy - 1, sz + 2, sz + 2);
        sCtx.fillStyle = u > 0.78 ? leadCol : bodyCol;
        sCtx.fillRect(sx, sy, sz, sz);
        eCtx.fillStyle = u > 0.72 ? leadCol : bodyCol;
        eCtx.fillRect(sx, sy, Math.max(1, sz - 1), Math.max(1, sz - 1));
      }
    }

    if (state.parry_flash_timer > 0) {
      // Explosive Perfect Parry steel-flash raised cross-stance!
      const pf = Math.min(1, state.parry_flash_timer / 0.26);
      sCtx.save();
      sCtx.translate(cx, cy);
      sCtx.rotate(aimAng);
      sCtx.fillStyle = '#e8c374';
      sCtx.fillRect(7, 3, 3, 3);
      sCtx.fillStyle = '#fff5cc';
      sCtx.fillRect(8, -10, 2.5, 16);
      sCtx.restore();
      eCtx.save();
      eCtx.strokeStyle = `rgba(255, 234, 138, ${(pf * 0.9).toFixed(2)})`;
      eCtx.lineWidth = 2.0;
      eCtx.beginPath();
      eCtx.moveTo(cx + Math.cos(aimAng) * 10 - 6, cy + Math.sin(aimAng) * 10);
      eCtx.lineTo(cx + Math.cos(aimAng) * 10 + 6, cy + Math.sin(aimAng) * 10);
      eCtx.moveTo(cx + Math.cos(aimAng) * 10, cy + Math.sin(aimAng) * 10 - 6);
      eCtx.lineTo(cx + Math.cos(aimAng) * 10, cy + Math.sin(aimAng) * 10 + 6);
      eCtx.stroke();
      eCtx.restore();
    } else if (state.parry_active || state.guarding) {
      // Clean Guard Visual: Tanjiro raising his Nichirin blade defensively (NO yellow arc!)
      sCtx.save();
      sCtx.translate(cx, cy);
      sCtx.rotate(aimAng);
      sCtx.fillStyle = '#c4a464';
      sCtx.fillRect(7, 4, 3, 2);
      sCtx.fillStyle = isFire ? '#ff9933' : '#1b2330';
      sCtx.fillRect(8, -8, 2, 14);
      sCtx.fillStyle = isFire ? '#fff0a6' : '#c6dced';
      sCtx.fillRect(9, -7, 1, 12);
      sCtx.restore();
    } else if (bladeAngle !== null || state.attack_active) {
      const angUse = bladeAngle !== null ? bladeAngle : aimAng;
      sCtx.save();
      sCtx.translate(cx, cy);
      sCtx.rotate(angUse);
      sCtx.fillStyle = '#c4a464';
      sCtx.fillRect(4, -1.5, 3, 3);
      sCtx.fillStyle = isFire ? '#ff9933' : '#171e29';
      sCtx.fillRect(7, -1.2, bladeLen, 2.4);
      sCtx.fillStyle = isFire ? '#fff0a6' : '#c4dff4';
      sCtx.fillRect(8, -1.2, bladeLen - 1, 1.0);
      sCtx.restore();
      if (isFire || isWater) {
        eCtx.save();
        eCtx.translate(cx, cy);
        eCtx.rotate(angUse);
        eCtx.fillStyle = isFire ? '#ff7b29' : '#44d4ff';
        eCtx.fillRect(7, -1, bladeLen, 2);
        eCtx.restore();
      }
    } else {
      // Stationary ready katana at Tanjiro's hip (subtle idle breathing sway!)
      const idleAng = (IDLE_BLADE_ANGLES[state.player_facing] ?? 0.65) + Math.sin(this.time * 3.0) * 0.03;
      sCtx.save();
      sCtx.translate(cx + (state.player_facing === 2 ? -3 : 3), cy + 3);
      sCtx.rotate(idleAng);
      sCtx.fillStyle = '#c4a464';
      sCtx.fillRect(-1, -1, 2, 2);
      sCtx.fillStyle = isFire ? '#ff9933' : '#1b2330';
      sCtx.fillRect(1, -1, 10, 2);
      sCtx.fillStyle = isFire ? '#fff0a6' : '#8ea7bd';
      sCtx.fillRect(2, -1, 9, 1);
      sCtx.restore();
      if (isFire) {
        eCtx.save();
        eCtx.translate(cx + (state.player_facing === 2 ? -3 : 3), cy + 3);
        eCtx.rotate(idleAng);
        eCtx.fillStyle = '#ff7b29';
        eCtx.fillRect(1, -1, 10, 2);
        eCtx.restore();
      }
    }

    // Posture Broken Stun stagger halo around Tanjiro
    if (state.player_stun_timer > 0) {
      for (let k = 0; k < 3; k++) {
        const a = this.time * 7 + (k * Math.PI * 2) / 3;
        const sx = Math.round(cx + Math.cos(a) * 9);
        const sy = Math.round(cy - 12 + Math.sin(a) * 3);
        eCtx.fillStyle = '#ffd166';
        eCtx.fillRect(sx, sy, 2, 2);
      }
    }

    // Diegetic Overhead Posture Bar directly above Tanjiro's head (Section 4.2)
    // ONLY appears while changing or not full; fades out cleanly when stable at full!
    if (this.postureBarAlpha > 0.02) {
      const bw = 20;
      const bx = Math.round(drawX - bw * 0.5);
      const by = Math.round(drawY - ENTITY_SPRITE_SIZE + 3);
      const ratio = Math.max(0, Math.min(1, state.posture / Math.max(1, state.max_posture || 10)));
      const broken = state.player_stun_timer > 0;
      sCtx.save();
      sCtx.globalAlpha = this.postureBarAlpha;
      sCtx.fillStyle = '#0d0b0a';
      sCtx.fillRect(bx - 1, by - 1, bw + 2, 5);
      sCtx.fillStyle = '#261e12';
      sCtx.fillRect(bx, by, bw, 3);
      sCtx.fillStyle = broken
        ? (Math.floor(this.time * 12) % 2 === 0 ? '#ff3858' : '#ffffff')
        : ratio < 0.28
          ? '#f59e0b'
          : '#e8c374';
      sCtx.fillRect(bx, by, Math.round(bw * ratio), 3);
      sCtx.restore();
    }
  }

  // Expressive non-stiff cinematic decapitation & body-collapse death animation
  drawDeadPlayer(sCtx, eCtx, state, px, py, dirName) {
    const t = Math.max(0, state.death_timer || 0);
    const key = `tanjiro_hurt_${dirName}`;
    const sheet = this.assets.sheets.get(key) || this.assets.sheets.get('tanjiro_idle_down');
    if (!sheet) return;

    const sw = sheet.frameWidth;
    const sh = sheet.frameHeight;
    const dw = sheet.worldW || ENTITY_SPRITE_SIZE;
    const dh = sheet.worldH || ENTITY_SPRITE_SIZE;
    const neckCutSrcY = Math.round(sh * 0.41); // Exact collar/neck seam in 64x64 Tanjiro sheet
    const neckCutWorldY = Math.round(dh * 0.41);

    // Impact direction drives severed head arc and opposite torso collapse tilt
    let hx = state.death_hit_dir_x || 0;
    let hy = state.death_hit_dir_y || 0;
    const hLen = Math.hypot(hx, hy);
    if (hLen < 0.05) {
      hx = dirName === 'left' ? 0.92 : -0.92;
      hy = 0.25;
    } else {
      hx /= hLen;
      hy /= hLen;
    }
    const fallSign = hx >= 0 ? -1 : 1; // Torso topples opposite the decapitating strike's follow-through

    // 1. Expanding dark crimson blood pools beneath collapsing torso & head landing spot
    const bodyPoolGrow = Math.min(1, t / 1.55);
    const bodyPoolX = px + fallSign * 5.5 * Math.min(1, t / 1.0);
    const bodyPoolY = py + 3.5;
    sCtx.save();
    sCtx.fillStyle = 'rgba(72, 6, 14, 0.84)';
    sCtx.beginPath();
    sCtx.ellipse(bodyPoolX, bodyPoolY, 4 + 10.5 * bodyPoolGrow, 2.2 + 5.2 * bodyPoolGrow, 0.12 * fallSign, 0, Math.PI * 2);
    sCtx.fill();
    sCtx.fillStyle = 'rgba(138, 14, 26, 0.72)';
    sCtx.beginPath();
    sCtx.ellipse(bodyPoolX + fallSign * 2, bodyPoolY - 0.5, 2.5 + 6.5 * bodyPoolGrow, 1.5 + 3.2 * bodyPoolGrow, 0, 0, Math.PI * 2);
    sCtx.fill();
    sCtx.restore();

    // 2. Dropped Nichirin Katana skittering onto the forest floor
    const swT = Math.min(1, t / 0.78);
    const swEase = 1 - Math.pow(1 - swT, 3);
    const katX = px - fallSign * (7 + 9 * swEase);
    const katY = py + 4 + 3 * swEase - Math.sin(Math.min(1, t / 0.42) * Math.PI) * 5.5;
    const katAng = -fallSign * (0.45 + 1.9 * swEase);
    sCtx.save();
    sCtx.translate(katX, katY);
    sCtx.rotate(katAng);
    sCtx.fillStyle = 'rgba(8, 6, 8, 0.48)';
    sCtx.fillRect(-2, 1, 13, 2);
    sCtx.fillStyle = '#c4a464';
    sCtx.fillRect(-1, -1, 2, 2);
    sCtx.fillStyle = '#181f2b';
    sCtx.fillRect(1, -1, 10, 2);
    sCtx.fillStyle = '#8fa8be';
    sCtx.fillRect(2, -1, 9, 1);
    sCtx.restore();

    // 3. Headless Torso: brief involuntary recoil stagger -> heavy gravity-weighted collapse + damped thud
    let torsoTilt = 0;
    let torsoOffX = 0;
    let torsoOffY = 0;
    let torsoScaleY = 1.0;
    if (t < 0.36) {
      const u = t / 0.36;
      const sway = Math.sin(u * Math.PI * 1.4) * 0.14;
      torsoTilt = fallSign * (0.14 * u + sway);
      torsoOffX = fallSign * 1.4 * u;
      torsoOffY = 1.6 * u; // Knees beginning to buckle
      torsoScaleY = 1.0 - 0.08 * u;
    } else if (t < 1.02) {
      const u = (t - 0.36) / 0.66;
      const accel = u * u; // Accelerating gravity fall
      torsoTilt = fallSign * (0.14 + 1.32 * accel);
      torsoOffX = fallSign * (1.4 + 4.8 * accel);
      torsoOffY = 1.6 + 3.2 * accel;
      torsoScaleY = 0.92 + 0.08 * u;
    } else {
      const settle = Math.min(1, (t - 1.02) / 0.26);
      const bounce = Math.sin(settle * Math.PI) * (1 - settle) * 0.11;
      torsoTilt = fallSign * (1.46 - bounce);
      torsoOffX = fallSign * (6.2 + 0.5 * settle);
      torsoOffY = 4.8 - Math.sin(settle * Math.PI) * 1.1;
    }

    sCtx.save();
    sCtx.translate(px + torsoOffX, py + 4 + torsoOffY);
    sCtx.rotate(torsoTilt);
    sCtx.scale(1.0, torsoScaleY);
    sCtx.drawImage(
      sheet.source,
      0,
      neckCutSrcY,
      sw,
      sh - neckCutSrcY,
      -dw * 0.5,
      -dh + 4 + neckCutWorldY,
      dw,
      dh - neckCutWorldY
    );
    // Crisp dark-crimson severed collar detail
    sCtx.fillStyle = '#8e0f1e';
    sCtx.fillRect(-3, -dh + 4 + neckCutWorldY - 1, 6, 2);
    sCtx.fillStyle = '#c81c2e';
    sCtx.fillRect(-2, -dh + 4 + neckCutWorldY - 1, 4, 1);
    sCtx.restore();

    // 4. Severed Head: launches cleanly off the shoulders with parabolic flight, spin, ground bounce, and roll settle
    let headX = px;
    let headY = py - 14;
    let headZ = 14;
    let headRot = 0;

    const flightEnd = 0.56;
    const bounceEnd = 0.88;
    const rollEnd = 1.24;

    if (t < flightEnd) {
      const u = t / flightEnd;
      headX = px + hx * (17.5 * u);
      headY = py + hy * (7.5 * u);
      // Parabolic height arc off shoulders to earth
      headZ = Math.max(0, 14 * (1 - u * u) + Math.sin(u * Math.PI) * 10.5);
      headRot = (hx >= 0 ? 1 : -1) * (u * 5.2);
    } else if (t < bounceEnd) {
      const u = (t - flightEnd) / (bounceEnd - flightEnd);
      headX = px + hx * (17.5 + 6.2 * u);
      headY = py + hy * (7.5 + 2.8 * u);
      headZ = Math.sin(u * Math.PI) * 4.6;
      headRot = (hx >= 0 ? 1 : -1) * (5.2 + u * 2.1);
    } else {
      const u = Math.min(1, (t - bounceEnd) / (rollEnd - bounceEnd));
      const rollEase = 1 - Math.pow(1 - u, 2.4);
      headX = px + hx * (23.7 + 3.1 * rollEase);
      headY = py + hy * (10.3 + 1.4 * rollEase);
      headZ = 0;
      headRot = (hx >= 0 ? 1 : -1) * (7.3 + rollEase * 0.62);
    }

    // Expanding small blood seep where the severed head lands
    if (t >= flightEnd) {
      const headPool = Math.min(1, (t - flightEnd) / 1.15);
      sCtx.save();
      sCtx.fillStyle = 'rgba(84, 8, 16, 0.78)';
      sCtx.beginPath();
      sCtx.ellipse(headX, headY + 3.5, 2.2 + 5.2 * headPool, 1.2 + 2.6 * headPool, 0, 0, Math.PI * 2);
      sCtx.fill();
      sCtx.restore();
    }

    // Soft ground contact shadow beneath bouncing/rolling head
    sCtx.save();
    sCtx.fillStyle = `rgba(6, 5, 8, ${(0.45 * (1 - Math.min(0.65, headZ / 26))).toFixed(2)})`;
    sCtx.beginPath();
    sCtx.ellipse(headX, headY + 3.2, 5.2, 2.2, 0, 0, Math.PI * 2);
    sCtx.fill();
    sCtx.restore();

    // Draw severed head sprite clipped strictly above the neck seam
    sCtx.save();
    sCtx.translate(headX, headY - headZ);
    sCtx.rotate(headRot);
    sCtx.drawImage(
      sheet.source,
      0,
      0,
      sw,
      neckCutSrcY,
      -dw * 0.5,
      -neckCutWorldY * 0.62,
      dw,
      neckCutWorldY
    );
    sCtx.restore();

    // Subtle crimson highlight glint on initial neck arterial burst (fades cleanly by t=0.5s)
    if (t < 0.52) {
      const burstA = (1 - t / 0.52) * 0.75;
      eCtx.save();
      eCtx.fillStyle = `rgba(215, 22, 42, ${burstA.toFixed(2)})`;
      eCtx.beginPath();
      eCtx.arc(px + torsoOffX * 0.4, py - 10, 3.2 * (1 - t * 0.7), 0, Math.PI * 2);
      eCtx.fill();
      eCtx.restore();
    }
  }

  drawHazards(sCtx, eCtx, hazards, camX, camY) {
    for (let i = 0; i < hazards.length; i++) {
      const hz = hazards[i];
      const hx = hz.x - camX;
      const hy = hz.y - camY;
      if (hx < -hz.radius - 16 || hx > VIEW_W + hz.radius + 16 || hy < -hz.radius - 16 || hy > VIEW_H + hz.radius + 16) {
        continue;
      }
      if (!hz.resolved) {
        const prog = 1 - Math.max(0, Math.min(1, hz.timer / Math.max(0.01, hz.max_timer)));
        // Dark tremor ground warning ring
        sCtx.save();
        sCtx.fillStyle = hz.kind === 1 ? 'rgba(130, 18, 28, 0.36)' : 'rgba(26, 48, 34, 0.45)';
        sCtx.beginPath();
        sCtx.arc(hx, hy, hz.radius, 0, Math.PI * 2);
        sCtx.fill();
        sCtx.strokeStyle = hz.kind === 1 ? '#ff3858' : '#7ba386';
        sCtx.lineWidth = 1.4;
        sCtx.stroke();
        // Expanding inner telegraph pulse showing exact eruption timing
        sCtx.fillStyle = hz.kind === 1 ? 'rgba(255, 65, 85, 0.45)' : 'rgba(195, 72, 92, 0.42)';
        sCtx.beginPath();
        sCtx.arc(hx, hy, Math.max(2, hz.radius * prog), 0, Math.PI * 2);
        sCtx.fill();
        sCtx.restore();

        eCtx.strokeStyle = hz.kind === 1 ? 'rgba(255, 72, 95, 0.85)' : 'rgba(255, 110, 128, 0.72)';
        eCtx.lineWidth = 1.2;
        eCtx.beginPath();
        eCtx.arc(hx, hy, hz.radius, 0, Math.PI * 2);
        eCtx.stroke();
      } else {
        // Erupted grasping pale-green demonic arms burst!
        const a = Math.max(0, Math.min(1, hz.erupted_timer / 0.28));
        sCtx.save();
        sCtx.globalAlpha = a;
        sCtx.fillStyle = hz.kind === 1 ? '#d93848' : '#6e9479';
        for (let arm = 0; arm < 5; arm++) {
          const ang = (arm * Math.PI * 2) / 5 + 0.3;
          const ax = Math.round(hx + Math.cos(ang) * hz.radius * 0.45);
          const ay = Math.round(hy + Math.sin(ang) * hz.radius * 0.35);
          sCtx.fillRect(ax - 3, ay - 14, 6, 16);
          sCtx.fillStyle = '#93b59c';
          sCtx.fillRect(ax - 4, ay - 17, 8, 4);
          sCtx.fillStyle = hz.kind === 1 ? '#d93848' : '#6e9479';
        }
        sCtx.restore();
      }
    }
  }

  drawStealthThread(sCtx, eCtx, thread, camX, camY) {
    if (!thread || !thread.active || !thread.points || thread.points.length < 2) return;
    const pts = thread.points;
    const startIdx = Math.max(0, Math.min(pts.length - 2, thread.progress_idx || 0));
    const isGold = Boolean(thread.in_kill_range);

    // Resample remaining path into smooth silk points with subtle continuous mountain-wind wave!
    const samples = [];
    const totalSegs = pts.length - 1 - startIdx;
    for (let i = startIdx; i < pts.length - 1; i++) {
      const x0 = pts[i][0] - camX;
      const y0 = pts[i][1] - camY - 5;
      const x1 = pts[i + 1][0] - camX;
      const y1 = pts[i + 1][1] - camY - 5;
      const segLen = Math.hypot(x1 - x0, y1 - y0);
      const sub = Math.max(2, Math.min(6, Math.ceil(segLen / 10)));
      const nx = segLen > 0.01 ? -(y1 - y0) / segLen : 0;
      const ny = segLen > 0.01 ? (x1 - x0) / segLen : 1;

      for (let k = 0; k < sub; k++) {
        const localT = k / sub;
        const globalU = ((i - startIdx) + localT) / Math.max(1, totalSegs);
        const env = Math.sin(globalU * Math.PI); // Anchored cleanly at Tanjiro & demon neck
        const wave =
          (Math.sin(globalU * 14.0 - this.time * 5.8) * 1.9 +
            Math.sin(globalU * 25.0 + this.time * 8.4) * 0.65) *
          env;
        samples.push([
          x0 + (x1 - x0) * localT + nx * wave,
          y0 + (y1 - y0) * localT + ny * wave,
        ]);
      }
    }
    const lastPt = pts[pts.length - 1];
    samples.push([lastPt[0] - camX, lastPt[1] - camY - 5]);

    const tracePath = (ctx) => {
      ctx.beginPath();
      ctx.moveTo(samples[0][0], samples[0][1]);
      for (let i = 1; i < samples.length; i++) {
        ctx.lineTo(samples[i][0], samples[i][1]);
      }
      ctx.stroke();
    };

    const pulse = 0.78 + 0.22 * Math.sin(this.time * (isGold ? 16 : 8));
    // Soft ethereal silk halo
    eCtx.save();
    eCtx.lineCap = 'round';
    eCtx.lineJoin = 'round';
    eCtx.strokeStyle = isGold
      ? `rgba(255, 214, 78, ${(pulse * 0.34).toFixed(2)})`
      : `rgba(255, 38, 68, ${(pulse * 0.30).toFixed(2)})`;
    eCtx.lineWidth = isGold ? 2.2 : 1.8;
    tracePath(eCtx);

    // Delicate razor-thin Red / Gold silk thread core
    eCtx.strokeStyle = isGold
      ? `rgba(255, 232, 128, ${pulse.toFixed(2)})`
      : `rgba(255, 64, 92, ${pulse.toFixed(2)})`;
    eCtx.lineWidth = isGold ? 1.15 : 0.90;
    tracePath(eCtx);
    eCtx.restore();
  }

  // Global Particle-Only Purple Strength Aura (NO ground ellipse ring — wispy purple flame/miasma behind, beside & in front!)
  drawPurpleAuraLayer(sCtx, eCtx, cx, cy, isBoss, auraStrength, seed, layer) {
    const str = Math.max(0, Math.min(1, auraStrength));
    if (str <= 0.04) return;
    const isFront = layer === 'front';
    const count = isBoss
      ? Math.max(5, Math.round((isFront ? 9 : 14) * (0.45 + 0.55 * str)))
      : Math.max(3, Math.round((isFront ? 5 : 8) * (0.45 + 0.55 * str)));
    const spreadX = isBoss ? 19.5 : 10.5;
    const riseH = isBoss ? 36 : 22;
    const baseY = cy + (isBoss ? 11 : 7);

    sCtx.save();
    eCtx.save();
    for (let i = 0; i < count; i++) {
      const idx = i + (isFront ? 41 : 7);
      const speed = (isBoss ? 1.75 : 1.55) + ((idx * 17) % 10) * 0.09;
      const life = (this.time * speed + idx * 0.271 + seed * 0.19) % 1.0;
      const inv = 1.0 - life;
      // Lateral distribution: back pass surrounds/flanks silhouette, front pass curls across edges & front
      const sideBias = Math.sin(idx * 2.399 + seed * 1.13);
      const sway = Math.sin(this.time * 5.2 + life * 6.5 + idx) * (isBoss ? 4.2 : 2.6);
      const wx = cx + sideBias * spreadX * (isFront ? 0.78 : 1.05) + sway;
      const wy = baseY - life * riseH;

      const fade = Math.sin(life * Math.PI) * str * (isFront ? 0.62 : 0.88);
      if (fade <= 0.03) continue;

      const w = (isBoss ? 4.5 : 3.0) * (0.45 + 0.75 * inv);
      const h = (isBoss ? 7.5 : 4.8) * (0.5 + 0.7 * inv);

      // Dark violet miasma flame body
      sCtx.fillStyle = `rgba(62, 14, 108, ${(fade * 0.74).toFixed(2)})`;
      sCtx.fillRect(Math.round(wx - w * 0.5), Math.round(wy - h * 0.5), Math.max(2, Math.round(w)), Math.max(2, Math.round(h)));

      // Brighter wispy amethyst flame tongue core
      const cw = Math.max(1, Math.round(w * 0.55));
      const ch = Math.max(2, Math.round(h * 0.68));
      eCtx.fillStyle = idx % 3 === 0
        ? `rgba(218, 128, 255, ${(fade * 0.85).toFixed(2)})`
        : `rgba(164, 58, 242, ${(fade * 0.78).toFixed(2)})`;
      eCtx.fillRect(Math.round(wx - cw * 0.5), Math.round(wy - ch * 0.65), cw, ch);
    }
    eCtx.restore();
    sCtx.restore();
  }

  drawDemon(sCtx, eCtx, d, camX, camY, isLocked = false) {
    const isBoss = d.kind === 3;
    const spriteSize = isBoss ? 48 : ENTITY_SPRITE_SIZE;
    const vx = d.vib_x || 0;
    const vy = d.vib_y || 0;
    const dx = Math.round(d.x - camX + vx - spriteSize * 0.5);
    const dy = Math.round(d.y - camY + vy - spriteSize + (isBoss ? 10 : 8));
    if (dx < -54 || dx > VIEW_W + 54 || dy < -54 || dy > VIEW_H + 54) return;

    // Clean Lock-On Ground Foot Ring rendered BENEATH the demon sprite so the body naturally occludes the back arc!
    // Matches Tanjiro's foot ring style (same yellow lock-on color, slightly smaller radius, NO diamond, NO arrow).
    if (isLocked) {
      const lx = d.x - camX + vx;
      const ly = d.y - camY + vy + (isBoss ? 4 : 3);
      const lockR = isBoss ? 17.5 : 10.5;
      sCtx.save();
      sCtx.strokeStyle = 'rgba(13, 11, 10, 0.72)';
      sCtx.lineWidth = 2.2;
      sCtx.beginPath();
      sCtx.arc(lx, ly, lockR, 0, Math.PI * 2);
      sCtx.stroke();
      sCtx.strokeStyle = 'rgba(255, 209, 102, 0.88)';
      sCtx.lineWidth = 1.0;
      sCtx.beginPath();
      sCtx.arc(lx, ly, lockR, 0, Math.PI * 2);
      sCtx.stroke();
      sCtx.restore();
    }

    // Global Purple Strength Aura — Back Pass (animated wispy purple flame/miasma particles ONLY, NO ground circle!)
    const auraCx = d.x - camX + vx;
    const auraCy = d.y - camY + vy - (isBoss ? 12 : 6);
    if (d.threat_aura && d.threat_aura > 0.04) {
      this.drawPurpleAuraLayer(sCtx, eCtx, auraCx, auraCy, isBoss, d.threat_aura, d.id || 1, 'back');
    }

    const key = isBoss
      ? 'boss_teoni'
      : d.kind === 1
        ? 'demon_swift'
        : d.kind === 2
          ? 'demon_brute'
          : 'demon_normal';
    const frame = Math.floor(d.anim_time) % 4;
    const flipX = !isBoss && d.dir_x > 0.15;

    if (d.dashing) {
      sCtx.save();
      sCtx.globalAlpha = 0.65;
      this.assets.drawFrame(sCtx, key, frame, dx, dy, flipX);
      sCtx.restore();
    } else {
      this.assets.drawFrame(sCtx, key, frame, dx, dy, flipX);
    }

    // Global Purple Strength Aura — Front Pass (wispy translucent purple miasma curling in front of sprite!)
    if (d.threat_aura && d.threat_aura > 0.04) {
      this.drawPurpleAuraLayer(sCtx, eCtx, auraCx, auraCy, isBoss, d.threat_aura, d.id || 1, 'front');
    }

    // NOTE: Red circle windup telegraph and solid white hit-flash REMOVED completely!

    // Sunlight Burn / Fire Burn / Slow elemental status feedback (NO solid white hurt flash!)
    if (d.sun_burning) {
      const f = 0.55 + 0.35 * Math.sin(this.time * 22 + d.id);
      eCtx.fillStyle = `rgba(255, 212, 92, ${f.toFixed(2)})`;
      eCtx.fillRect(dx + 8, dy + 4, spriteSize - 16, spriteSize - 10);
    } else if (d.burning) {
      eCtx.fillStyle = 'rgba(255, 115, 35, 0.65)';
      eCtx.fillRect(dx + 11, dy + 8, spriteSize - 22, spriteSize - 18);
    } else if (d.slowed) {
      eCtx.fillStyle = 'rgba(85, 205, 255, 0.45)';
      eCtx.fillRect(dx + 9, dy + spriteSize - 10, spriteSize - 18, 6);
    }

    // Glowing Demon Eyes in emissive pass
    const eyeY = isBoss ? dy + 14 : d.kind === 2 ? dy + 7 : dy + 11;
    if (isBoss) {
      eCtx.fillStyle = '#ff2442';
      eCtx.fillRect(dx + 20, eyeY, 3, 2);
      eCtx.fillRect(dx + 25, eyeY, 3, 2);
    } else {
      eCtx.fillStyle = d.kind === 1 ? '#ffae00' : '#ff2442';
      eCtx.fillRect(dx + 12, eyeY, 2, 2);
      eCtx.fillRect(dx + 18, eyeY, 2, 2);
    }

    // NIGHT-ONLY SHRUNK PINPOINT EYE GLINT (Section 2.3):
    // 1 = Red pinpoint (Normal 1.0x, 0.20s prior, 0.10s dur); 2 = Orange pinpoint (Heavy 1.5x, 0.40s prior, 0.10s dur)
    if (d.telegraph_glint === 1 || d.telegraph_glint === 2) {
      const gx = Math.round(isBoss ? dx + 24 : dx + 16);
      const gy = Math.round(eyeY + 1);
      const glintOuter = d.telegraph_glint === 2 ? '#ff8c1a' : '#ff2244';
      eCtx.fillStyle = glintOuter;
      eCtx.fillRect(gx - 5, gy, 11, 1);
      eCtx.fillRect(gx, gy - 4, 1, 9);
      eCtx.fillRect(gx - 2, gy - 1, 5, 3);
      eCtx.fillStyle = '#fff5e4';
      eCtx.fillRect(gx - 2, gy, 5, 1);
      eCtx.fillRect(gx, gy - 2, 1, 5);
      sCtx.fillStyle = '#fff5e4';
      sCtx.fillRect(gx - 1, gy - 1, 2, 2);
    }

    // Vivid red `!` Line-of-Sight alert icon (trainer_can_see) — compact 2x5 + 2x2 pixel exclamation
    if (d.alert_timer > 0 || d.seeing_player) {
      const ax = Math.round(d.x - camX - 1);
      const ay = Math.round(dy - 11 + Math.sin(this.time * 16) * 1.0);
      sCtx.fillStyle = '#14080e';
      sCtx.fillRect(ax - 1, ay - 1, 4, 10);
      sCtx.fillStyle = '#ff2a4b';
      sCtx.fillRect(ax, ay, 2, 5);
      sCtx.fillRect(ax, ay + 6, 2, 2);
      eCtx.fillStyle = '#ff3858';
      eCtx.fillRect(ax, ay, 2, 5);
      eCtx.fillRect(ax, ay + 6, 2, 2);
    }

    // Diegetic Overhead HP + Posture Bars (regular demons; Teoni uses cinematic Boss Bar!)
    const showBars = !isBoss && (d.spotted_player || d.seeing_player || d.hp < d.max_hp || d.posture < d.max_posture || d.ai_state === 7);
    if (showBars) {
      const bw = d.kind === 2 ? 24 : 18;
      const bx = Math.round(d.x - camX - bw * 0.5);
      const by = dy - 2;
      const hpRatio = Math.max(0, Math.min(1, d.hp / Math.max(1, d.max_hp)));
      const posRatio = Math.max(0, Math.min(1, d.posture / Math.max(1, d.max_posture)));

      sCtx.fillStyle = '#0d0b0a';
      sCtx.fillRect(bx - 1, by - 1, bw + 2, 7);
      sCtx.fillStyle = '#331218';
      sCtx.fillRect(bx, by, bw, 2);
      sCtx.fillStyle = d.kind === 2 ? '#e84860' : '#c93842';
      sCtx.fillRect(bx, by, Math.round(bw * hpRatio), 2);
      sCtx.fillStyle = '#261e12';
      sCtx.fillRect(bx, by + 3, bw, 2);
      sCtx.fillStyle = d.ai_state === 7 ? '#ff3858' : posRatio < 0.25 ? '#f59e0b' : '#e8c374';
      sCtx.fillRect(bx, by + 3, Math.round(bw * posRatio), 2);
    }
  }

  // O(1) solid wall/obstacle check matching Rust `wall_blocks_segment_raw` for slash occlusion
  isSlashOccludedAt(wx, wy) {
    const md = this.mapData;
    if (!md || !md.tiles) return false;
    const tx = Math.floor(wx / TILE_SIZE);
    const ty = Math.floor(wy / TILE_SIZE);
    if (tx < 0 || ty < 0 || tx >= md.width || ty >= md.height) return true;
    if (md.tiles[ty * md.width + tx] === 1) return true;
    // Check wooden bridge side railings (only when outside the bridge corridor opening)
    const bridges = md.bridges;
    if (bridges) {
      for (let i = 0; i < bridges.length; i++) {
        const b = bridges[i];
        if (wx >= b.x - 2 && wx <= b.x + b.w + 2 && wy >= b.y && wy <= b.y + b.h) {
          if (b.w >= b.h) {
            if (wy <= b.y + 3 || wy >= b.y + b.h - 3) return true;
          } else if (wx <= b.x + 3 || wx >= b.x + b.w - 3) {
            return true;
          }
        }
      }
    }
    return false;
  }

  // Returns positive maxR if clear, or negative blockedDist (< 0) when stopped by a solid wall!
  clipSlashRay(ox, oy, cosA, sinA, maxR) {
    if (!this.mapData || maxR <= 4) return maxR;
    const step = 4;
    for (let d = 6; d <= maxR; d += step) {
      if (this.isSlashOccludedAt(ox + cosA * d, oy + sinA * d)) {
        return -Math.max(4, d - 2);
      }
    }
    return maxR;
  }

  // Stepped 2x2 Bayer pixel-art dither threshold (returns true when pixel should be plotted)
  bayerPixel(px, py, density) {
    if (density >= 0.96) return true;
    if (density <= 0.06) return false;
    const bx = px & 1;
    const by = py & 1;
    const threshold = (((bx << 1) | (bx ^ by)) + 0.5) * 0.25;
    return density >= threshold;
  }

  // Crisp Pixel-Art Weighted Slash & Elemental VFX Renderer (Normal, Heavy, Dash, Water, Flame/Hinokami, Demon Claws)
  drawSlashArc(sCtx, eCtx, s, camX, camY) {
    const cx = s.pos.x - camX;
    const cy = s.pos.y - camY - 6;
    const maxR = Math.max(8, s.radius);
    if (cx + maxR + 20 < 0 || cx - maxR - 20 > VIEW_W || cy + maxR + 20 < 0 || cy - maxR - 20 > VIEW_H) {
      return;
    }

    const baseAngle = Math.atan2(s.dir.y, s.dir.x);
    const halfRad = (s.fov_deg * 0.5 * Math.PI) / 180;
    const progress = Math.max(0, Math.min(1, 1 - s.timer / Math.max(0.01, s.duration)));
    const style = s.style || 0; // 0=normal, 1=heavy, 2=dash, 3=skill, 4=ultimate, 5=execution
    const vfxScale = Math.max(0.85, Math.min(2.1, s.scale || 1.0));
    // Crisp stepped pixel animation cadence (~16fps) for authentic pixel-art motion
    const pixStep = Math.floor(this.time * 16);

    // 1. Demon Claws (element 5 = normal crimson, element 6 = heavy molten orange-red)
    if (s.element === 5 || s.element === 6) {
      const isHeavy = s.element === 6;
      const alpha = Math.max(0, 1 - progress * progress);
      const aMin = baseAngle - halfRad;
      const aMax = baseAngle + halfRad;
      const inkCol = `rgba(28, 8, 14, ${(alpha * 0.82).toFixed(2)})`;
      const outerCol = isHeavy
        ? `rgba(255, 112, 32, ${alpha.toFixed(2)})`
        : `rgba(218, 34, 62, ${alpha.toFixed(2)})`;
      const coreCol = isHeavy
        ? `rgba(255, 232, 158, ${alpha.toFixed(2)})`
        : `rgba(255, 198, 206, ${alpha.toFixed(2)})`;

      for (let k = -1; k <= 1; k++) {
        const baseR = maxR * (0.72 + progress * 0.16) + k * 3.5;
        if (baseR <= 4) continue;
        const samples = Math.max(10, Math.min(24, Math.round((s.fov_deg / 180) * 18)));
        for (let j = 0; j <= samples; j++) {
          const u = j / samples;
          const ang = aMin + (aMax - aMin) * u;
          const cosA = Math.cos(ang);
          const sinA = Math.sin(ang);
          const clipped = this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, baseR);
          const drawR = Math.abs(clipped);
          const jag = (j % 2 === 0 ? 1.5 : -1.5) * (1 - Math.abs(u - 0.5) * 1.4);
          const px = Math.round(cx + cosA * (drawR + jag));
          const py = Math.round(cy + sinA * (drawR + jag));
          if (!this.bayerPixel(px, py, alpha * 1.15)) continue;
          const sz = isHeavy && Math.abs(u - 0.5) < 0.3 ? 2 : 1;
          sCtx.fillStyle = inkCol;
          sCtx.fillRect(px - 1, py - 1, sz + 2, sz + 2);
          sCtx.fillStyle = outerCol;
          sCtx.fillRect(px, py, sz, sz);
          if (k === 0 || Math.abs(u - 0.5) < 0.25) {
            eCtx.fillStyle = coreCol;
            eCtx.fillRect(px, py, 1, 1);
          }
        }
      }
      return;
    }

    // 2. Boss Teoni Vine/Arm Whip (element 4)
    if (s.element === 4) {
      const alpha = Math.max(0, 1 - progress * progress);
      const samples = 24;
      for (let j = 0; j <= samples; j++) {
        const u = j / samples;
        const ang = baseAngle - halfRad + halfRad * 2 * u;
        const cosA = Math.cos(ang);
        const sinA = Math.sin(ang);
        const rawR = maxR * (0.76 + progress * 0.14);
        const drawR = Math.abs(this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, rawR));
        const px = Math.round(cx + cosA * drawR);
        const py = Math.round(cy + sinA * drawR);
        if (!this.bayerPixel(px, py, alpha * 1.15)) continue;
        sCtx.fillStyle = `rgba(22, 34, 24, ${(alpha * 0.85).toFixed(2)})`;
        sCtx.fillRect(px - 2, py - 2, 5, 5);
        sCtx.fillStyle = `rgba(116, 178, 132, ${alpha.toFixed(2)})`;
        sCtx.fillRect(px - 1, py - 1, 3, 3);
        if (j % 3 === 0) {
          eCtx.fillStyle = `rgba(235, 92, 108, ${alpha.toFixed(2)})`;
          eCtx.fillRect(px, py, 2, 2);
        }
      }
      return;
    }

    // 3. Dash Attack Piercing Pixel-Art Thrust & Cleave Trail (style === 2)
    if (style === 2) {
      const alpha = Math.max(0, 1 - progress * progress);
      const isFire = s.element === 2;
      const isWater = s.element === 1;
      const isHeavyDash = s.element === 3 || vfxScale > 1.15;
      const cosB = Math.cos(baseAngle);
      const sinB = Math.sin(baseAngle);
      const perpX = -sinB;
      const perpY = cosB;
      const clipForward = this.clipSlashRay(s.pos.x, s.pos.y, cosB, sinB, maxR * 1.15);
      const thrustLen = Math.abs(clipForward);

      const inkHex = isFire ? '#260d10' : isWater ? '#0b2554' : '#180d14';
      const midHex = isFire ? '#ff5e18' : isWater ? '#1684e6' : isHeavyDash ? '#e04258' : '#74c6f5';
      const brightHex = isFire ? '#ffbe2e' : isWater ? '#4ce2ff' : isHeavyDash ? '#ff9e66' : '#c8eaff';
      const coreHex = isFire ? '#fff7c8' : '#f2fdff';

      // Piercing central spearhead + twin swept pixel cleave wings
      const segs = Math.max(10, Math.round(thrustLen / 2.5));
      for (let i = 0; i <= segs; i++) {
        const u = i / segs; // 0 = base near Tanjiro, 1 = piercing tip
        const dist = 4 + u * (thrustLen - 4);
        const halfSpread = (1 - u) * (isHeavyDash ? 11 : 8) * (1 - progress * 0.25);
        const bx = cx + cosB * dist;
        const by = cy + sinB * dist;

        // Center piercing needle
        const px = Math.round(bx);
        const py = Math.round(by);
        if (this.bayerPixel(px, py, alpha * (0.65 + u * 0.6))) {
          const coreW = u > 0.65 ? 2 : 3;
          sCtx.fillStyle = inkHex;
          sCtx.fillRect(px - 1, py - 1, coreW + 2, coreW + 2);
          sCtx.fillStyle = u > 0.45 ? coreHex : brightHex;
          sCtx.fillRect(px, py, coreW, coreW);
          eCtx.fillStyle = u > 0.4 ? coreHex : brightHex;
          eCtx.fillRect(px, py, Math.max(1, coreW - 1), Math.max(1, coreW - 1));
        }

        // Twin swept side-cleave wings
        if (u > 0.15 && u < 0.92) {
          for (let side = -1; side <= 1; side += 2) {
            const wx = Math.round(bx + perpX * side * halfSpread);
            const wy = Math.round(by + perpY * side * halfSpread);
            if (!this.bayerPixel(wx, wy, alpha * 1.05)) continue;
            sCtx.fillStyle = inkHex;
            sCtx.fillRect(wx - 1, wy - 1, 4, 4);
            sCtx.fillStyle = (i & 1) === 0 ? brightHex : midHex;
            sCtx.fillRect(wx, wy, 2, 2);
            eCtx.fillStyle = brightHex;
            eCtx.fillRect(wx, wy, 1, 1);
          }
        }
      }

      // Staggered pixel speed-lines trailing behind dash vector
      for (let lane = -2; lane <= 2; lane++) {
        const off = lane * 4.5;
        const trailStart = -4 - ((lane * 5 + pixStep * 3) & 7);
        const trailLen = 8 + (Math.abs(lane) === 0 ? 6 : 2);
        for (let t = 0; t < trailLen; t += 2) {
          const tx = Math.round(cx + cosB * (trailStart - t) + perpX * off);
          const ty = Math.round(cy + sinB * (trailStart - t) + perpY * off);
          if (!this.bayerPixel(tx, ty, alpha * 0.85)) continue;
          eCtx.fillStyle = lane === 0 ? coreHex : midHex;
          eCtx.fillRect(tx, ty, 2, 1);
        }
      }
      return;
    }

    // 4. Stepped Pixel-Art Crescent Slash (Normal, Heavy, Water Breathing, Flame/Hinokami, Ultimate, Execution)
    const isWater = s.element === 1;
    const isFire = s.element === 2;
    const isHeavy = style === 1 || s.element === 3 || style === 5;
    const isUlt = style === 4;

    // Weight curve: Normal snaps fast and fades cleanly; Heavy has strong early impact flash + weighty deceleration
    const weightEase = isHeavy
      ? 1 - Math.pow(1 - progress, 2.2)
      : 1 - Math.pow(1 - progress, 3.2);
    const alpha = Math.max(0, 1 - Math.pow(progress, isHeavy ? 1.8 : 1.55));
    const impactFlash = isHeavy && progress < 0.24 ? 1.0 - progress / 0.24 : 0;

    // Vary sweep direction & slight angular tilt per combo_step (1, 2, 3)
    const sweepDir = s.combo_step === 2 ? -1 : 1;
    const comboTilt = s.combo_step === 1 ? -0.10 : s.combo_step === 2 ? 0.10 : 0.0;
    const aStart = baseAngle + comboTilt - halfRad * sweepDir;
    const aSpan = halfRad * 2 * sweepDir;

    // Palette definitions (explicit stepped pixel-art color bands — zero blurry gradients!)
    let inkCol, outerCol, midCol, brightCol, coreCol;
    if (isFire) {
      inkCol = '#240d10';      // Charcoal soot rim
      outerCol = '#b81d18';    // Deep crimson flame edge
      midCol = '#ff5c1a';      // Blazing vermilion orange
      brightCol = '#ffbe2e';   // Molten gold inner fire
      coreCol = '#fff6cc';     // White-hot solar core
    } else if (isWater) {
      inkCol = '#0c2656';      // Deep indigo outline
      outerCol = '#1264c9';    // Rich cobalt water body
      midCol = '#28a8f5';      // Flowing azure ribbon
      brightCol = '#58e4ff';   // Bright cyan crest
      coreCol = '#f0fdff';     // Crisp white foam highlight
    } else if (isHeavy) {
      inkCol = '#1c0a12';      // Deep dark ink rim
      outerCol = '#9e2234';    // Heavy crimson wake
      midCol = '#dc4458';      // Weighted steel-crimson body
      brightCol = '#f7be86';   // Impact gold accent
      coreCol = '#fff6dc';     // Razor bright highlight
    } else {
      inkCol = '#0e1726';      // Crisp dark ink outline
      outerCol = '#4888b8';    // Cool steel edge
      midCol = '#9ad2f5';      // Crisp silver-azure blade wake
      brightCol = '#d6f0ff';   // Bright inner edge
      coreCol = '#ffffff';     // Pure pixel highlight
    }

    const layers = isUlt || vfxScale >= 1.55 ? 2 : 1;
    const baseThick = (isHeavy ? 6.8 : isFire || isWater ? 5.6 : 4.2) * (0.78 + 0.30 * vfxScale);
    const totalSamples = Math.max(16, Math.min(44, Math.round((s.fov_deg / 110) * 18 * (0.9 + 0.15 * vfxScale))));
    // Emissive intensity capped cleanly so bright Flame/Water skills NEVER wash out Tanjiro or demons!
    const emAlpha = Math.min(isFire ? 0.72 : 0.78, alpha * (isFire ? 0.76 : 0.84));

    for (let layer = 0; layer < layers; layer++) {
      const layerSign = layer === 0 ? 1 : -1;
      const layerRadScale = layer === 0
        ? (0.74 + weightEase * 0.22)
        : (0.56 + weightEase * 0.26);
      const layerThick = layer === 0 ? baseThick : baseThick * 0.68;

      // Sweeping leading edge vs trailing dithered smear across lifetime
      const headU = Math.min(1.0, 0.42 + weightEase * 0.78);
      const tailU = Math.max(0.0, progress * 0.62 - 0.14);

      for (let j = 0; j <= totalSamples; j++) {
        const u = j / totalSamples;
        if (u > headU || u < tailU) continue;

        const arcPos = (u - tailU) / Math.max(0.05, headU - tailU); // 0=tail, 1=leading edge
        const taper = Math.pow(Math.sin(Math.min(1, Math.max(0, arcPos)) * Math.PI), 0.65);
        const ang = aStart + aSpan * u * layerSign + (layer === 1 ? 0.35 : 0);
        const cosA = Math.cos(ang);
        const sinA = Math.sin(ang);

        // Elemental edge modulation: Water flows in crisp stepped waves; Flame licks in jagged tongues
        let radMod = 0;
        if (isWater) {
          radMod = Math.sin(u * Math.PI * 5.0 + pixStep * 0.65) * (2.2 * vfxScale);
        } else if (isFire) {
          const jagHash = ((j * 7 + pixStep * 3 + layer * 11) & 7) - 3;
          radMod = jagHash * 0.85 * vfxScale;
        }

        const desiredR = maxR * layerRadScale + radMod;
        const clipped = this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, desiredR);
        const drawR = Math.abs(clipped);
        const wasBlocked = clipped < 0;

        // If occluded by a solid wall, plot a crisp 2px wall-contact spark pixel and skip painting behind wall!
        if (wasBlocked) {
          if (j % 3 === 0 && alpha > 0.25) {
            const wx = Math.round(cx + cosA * drawR);
            const wy = Math.round(cy + sinA * drawR);
            eCtx.fillStyle = coreCol;
            eCtx.fillRect(wx, wy, 2, 2);
          }
          continue;
        }

        const localThick = Math.max(1.5, layerThick * (0.28 + 0.72 * taper) * (1 - progress * 0.32));
        const density = alpha * (0.35 + 0.85 * arcPos);

        // Plot radial stepped pixel slices from inner core -> mid body -> outer rim
        const radialSteps = Math.max(2, Math.min(7, Math.ceil(localThick * 0.85)));
        for (let rIdx = 0; rIdx < radialSteps; rIdx++) {
          const rf = rIdx / Math.max(1, radialSteps - 1); // 0=inner leading edge, 1=outer wake
          const rr = drawR - (rf - 0.35) * localThick;
          if (rr < 4) continue;
          const px = Math.round(cx + cosA * rr);
          const py = Math.round(cy + sinA * rr);

          // Ordered Bayer pixel-art dither dissolve along trailing wake & fadeout
          const ditherDensity = density * (1.12 - rf * 0.42);
          if (!this.bayerPixel(px, py, ditherDensity)) continue;

          // Select crisp stepped pixel band color
          let col;
          if (impactFlash > 0.35 && rf < 0.45) {
            col = coreCol;
          } else if (rf < 0.24 && arcPos > 0.32) {
            col = coreCol;
          } else if (rf < 0.52) {
            col = brightCol;
          } else if (rf < 0.82) {
            col = midCol;
          } else {
            col = outerCol;
          }

          const pixSz = (isHeavy || vfxScale > 1.35) && rf < 0.6 ? 2 : 1;

          // Dark outer ink outline pixel on outer boundary for razor-sharp pixel-art silhouette
          if (rIdx === radialSteps - 1 || rIdx === 0) {
            sCtx.fillStyle = inkCol;
            sCtx.fillRect(px - 1, py - 1, pixSz + 2, pixSz + 2);
          }
          sCtx.fillStyle = col;
          sCtx.fillRect(px, py, pixSz, pixSz);

          // Controlled emissive bloom strictly on bright inner bands (never flooding sprites!)
          if (rf < 0.55 && emAlpha > 0.08) {
            eCtx.globalAlpha = rf < 0.25 ? emAlpha : emAlpha * 0.62;
            eCtx.fillStyle = rf < 0.25 ? coreCol : brightCol;
            eCtx.fillRect(px, py, pixSz, pixSz);
          }
        }

        // Elemental pixel-art flourishes along outer crest!
        if (isWater && (j + pixStep) % 3 === 0 && arcPos > 0.22 && alpha > 0.18) {
          // Hokusai-style stepped pixel foaming wave curl & water spray pixels
          const curlR = drawR + localThick * 0.55 + 2;
          if (this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, curlR) > 0) {
            const fx = Math.round(cx + cosA * curlR);
            const fy = Math.round(cy + sinA * curlR);
            sCtx.fillStyle = inkCol;
            sCtx.fillRect(fx - 1, fy - 1, 4, 4);
            sCtx.fillStyle = coreCol;
            sCtx.fillRect(fx, fy, 2, 2);
            // Trailing spray pixel offset tangentially
            const sx2 = Math.round(fx - sinA * 2 * sweepDir);
            const sy2 = Math.round(fy + cosA * 2 * sweepDir);
            sCtx.fillStyle = brightCol;
            sCtx.fillRect(sx2, sy2, 1, 1);
            eCtx.fillStyle = coreCol;
            eCtx.fillRect(fx, fy, 1, 1);
          }
        } else if (isFire && (j + pixStep) % 2 === 0 && arcPos > 0.18 && alpha > 0.16) {
          // Jagged stepped pixel flame tongues licking outward from fire arc!
          const tongueLen = (3 + ((j * 5 + pixStep) & 3) * 2) * (0.85 + 0.35 * vfxScale);
          for (let tl = 2; tl <= tongueLen; tl += 2) {
            const tr = drawR + localThick * 0.42 + tl;
            if (this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, tr) < 0) break;
            const wag = ((tl + pixStep) & 2) ? 1 : -1;
            const fx = Math.round(cx + cosA * tr - sinA * wag);
            const fy = Math.round(cy + sinA * tr + cosA * wag);
            const tFrac = tl / tongueLen;
            sCtx.fillStyle = tFrac > 0.65 ? outerCol : tFrac > 0.35 ? midCol : brightCol;
            sCtx.fillRect(fx, fy, tFrac > 0.6 ? 1 : 2, tFrac > 0.6 ? 1 : 2);
            if (tFrac < 0.5 && emAlpha > 0.1) {
              eCtx.globalAlpha = emAlpha * 0.65;
              eCtx.fillStyle = brightCol;
              eCtx.fillRect(fx, fy, 1, 1);
            }
          }
        }
      }

      // Brief frame-by-frame pixel smear afterimage ribbon trailing behind main crescent
      if (layer === 0 && progress > 0.12 && progress < 0.78) {
        const ghostR = maxR * (0.64 + weightEase * 0.14);
        const ghostAlpha = alpha * 0.48;
        const gSamples = Math.max(8, Math.round(totalSamples * 0.55));
        for (let g = 0; g <= gSamples; g++) {
          const u = g / gSamples;
          if (u > headU * 0.82 || u < tailU * 0.65) continue;
          const ang = aStart + aSpan * u;
          const cosA = Math.cos(ang);
          const sinA = Math.sin(ang);
          if (this.clipSlashRay(s.pos.x, s.pos.y, cosA, sinA, ghostR) < 0) continue;
          const gx = Math.round(cx + cosA * ghostR);
          const gy = Math.round(cy + sinA * ghostR);
          if (!this.bayerPixel(gx, gy, ghostAlpha)) continue;
          sCtx.fillStyle = midCol;
          sCtx.fillRect(gx, gy, 1, 1);
        }
      }
    }
    eCtx.globalAlpha = 1.0;
  }

  // Pack visible, unexpired (< 600s) blood decals into pre-allocated staging Float32Array (zero allocations!)
  packVisibleBloodDecals(camX, camY) {
    let visible = 0;
    const minX = camX - VIS_MARGIN;
    const maxX = camX + VIEW_W + VIS_MARGIN;
    const minY = camY - VIS_MARGIN;
    const maxY = camY + VIEW_H + VIS_MARGIN;

    for (let i = 0; i < this.bloodCount; i++) {
      const src = i * BLOOD_STRIDE;
      if (this.bloodSlots[src + 7] < 0.5) continue;

      const age = this.time - this.bloodSlots[src + 6];
      if (age >= BLOOD_LIFETIME_SEC) {
        this.bloodSlots[src + 7] = 0.0; // Expired after 10 full minutes
        continue;
      }

      const bx = this.bloodSlots[src + 0];
      const by = this.bloodSlots[src + 1];
      if (bx < minX || bx > maxX || by < minY || by > maxY) continue;

      let alpha = 1.0;
      if (age > BLOOD_FADE_START_SEC) {
        alpha = 1.0 - (age - BLOOD_FADE_START_SEC) / (BLOOD_LIFETIME_SEC - BLOOD_FADE_START_SEC);
      }

      const dst = visible * BLOOD_STRIDE;
      this.bloodStaging[dst + 0] = bx;
      this.bloodStaging[dst + 1] = by;
      this.bloodStaging[dst + 2] = this.bloodSlots[src + 2];
      this.bloodStaging[dst + 3] = this.bloodSlots[src + 3];
      this.bloodStaging[dst + 4] = this.bloodSlots[src + 4];
      this.bloodStaging[dst + 5] = this.bloodSlots[src + 5];
      this.bloodStaging[dst + 6] = alpha;
      this.bloodStaging[dst + 7] = 0.0;
      visible++;
    }

    this.bloodActiveVisible = visible;
    return visible;
  }

  renderWebGL2(state, camX, camY, focusedSenseData = null) {
    const gl = this.gl;

    // Upload ground, entities, and emissive 480x270 canvases
    gl.bindTexture(gl.TEXTURE_2D, this.groundTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.groundCanvas);

    gl.bindTexture(gl.TEXTURE_2D, this.entitiesTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.entitiesCanvas);

    gl.bindTexture(gl.TEXTURE_2D, this.emissiveTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.emissiveCanvas);

    // ---- PASS 0: Ground + Instanced Blood Ring Buffer + Entities/Roofs/Canopies -> sceneFbo ----
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sceneFbo);
    gl.viewport(0, 0, FB_W, FB_H);
    gl.disable(gl.BLEND);

    // 0A. Phase 2.3 & 2.5: Dedicated WebGL2 Clear Reflective Water & Outdoor Ground-Only Wet Shader!
    // Runs strictly at ground level BEFORE blood decals, characters, trees, fire, and building roofs!
    if (this.groundWaterProg && this.tileMapTex) {
      const worldW = this.mapData.width * TILE_SIZE;
      const worldH = this.mapData.height * TILE_SIZE;
      gl.useProgram(this.groundWaterProg);
      gl.bindVertexArray(this.fullscreenVao);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.groundTex);
      gl.uniform1i(this.groundWaterUniforms.u_ground, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.tileMapTex);
      gl.uniform1i(this.groundWaterUniforms.u_tileMap, 1);
      gl.uniform2f(this.groundWaterUniforms.u_camPos, camX, camY);
      gl.uniform2f(this.groundWaterUniforms.u_viewSize, VIEW_W, VIEW_H);
      gl.uniform2f(this.groundWaterUniforms.u_worldSize, worldW, worldH);
      gl.uniform1f(this.groundWaterUniforms.u_dawnProgress, state.dawn_progress);
      gl.uniform1f(this.groundWaterUniforms.u_weatherRain, this.weatherRainSmooth);
      gl.uniform1f(this.groundWaterUniforms.u_time, this.time);
      gl.uniform1f(this.groundWaterUniforms.u_lightningAmt, this.lightningAmt);
      gl.uniform3fv(this.groundWaterUniforms.u_lightningColor, this.lightningColor);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
    } else {
      gl.useProgram(this.blitProg);
      gl.bindVertexArray(this.fullscreenVao);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.groundTex);
      gl.uniform1i(this.blitUniforms.u_tex, 0);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
    }

    // 0B. Single Instanced Draw Call for ALL frustum-culled 10-minute blood splatter decals!
    const visibleBlood = this.packVisibleBloodDecals(camX, camY);
    if (visibleBlood > 0) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.useProgram(this.bloodProg);
      gl.bindVertexArray(this.bloodVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.bloodVbo);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.bloodStaging.subarray(0, visibleBlood * BLOOD_STRIDE));
      gl.uniform2f(this.bloodUniforms.u_camPos, camX, camY);
      gl.uniform2f(this.bloodUniforms.u_viewSize, VIEW_W, VIEW_H);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, visibleBlood);
    }

    // 0C. Composite Entities, Building Roofs & Layer 3 Canopies over Ground + Blood Decals
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(this.blitProg);
    gl.bindVertexArray(this.fullscreenVao);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.entitiesTex);
    gl.uniform1i(this.blitUniforms.u_tex, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
    gl.disable(gl.BLEND);

    // ---- PASS 1: 2D Raycasted Shadows & Dynamic Point Lights -> litFbo ----
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.litFbo);
    gl.viewport(0, 0, FB_W, FB_H);
    gl.useProgram(this.lightProg);
    gl.bindVertexArray(this.fullscreenVao);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.sceneTex);
    gl.uniform1i(this.lightUniforms.u_scene, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.occluderTex);
    gl.uniform1i(this.lightUniforms.u_occluder, 1);

    const worldW = this.mapData.width * TILE_SIZE;
    const worldH = this.mapData.height * TILE_SIZE;
    gl.uniform2f(this.lightUniforms.u_camPos, camX, camY);
    gl.uniform2f(this.lightUniforms.u_viewSize, VIEW_W, VIEW_H);
    gl.uniform2f(this.lightUniforms.u_worldSize, worldW, worldH);
    gl.uniform1f(this.lightUniforms.u_dawnProgress, state.dawn_progress);
    gl.uniform1f(this.lightUniforms.u_weatherRain, this.weatherRainSmooth);
    gl.uniform1f(this.lightUniforms.u_time, this.time);
    gl.uniform1f(this.lightUniforms.u_lightningAmt, this.lightningAmt);
    gl.uniform3fv(this.lightUniforms.u_lightningColor, this.lightningColor);

    const lights = state.lights || [];
    const count = Math.min(20, lights.length);
    for (let i = 0; i < count; i++) {
      const l = lights[i];
      this.lightPosRad[i * 4 + 0] = l.x;
      this.lightPosRad[i * 4 + 1] = l.y;
      this.lightPosRad[i * 4 + 2] = l.radius;
      this.lightPosRad[i * 4 + 3] = l.intensity;
      this.lightColors[i * 3 + 0] = l.r;
      this.lightColors[i * 3 + 1] = l.g;
      this.lightColors[i * 3 + 2] = l.b;
    }
    gl.uniform1i(this.lightUniforms.u_lightCount, count);
    gl.uniform4fv(this.lightUniforms.u_lightPosRad, this.lightPosRad);
    gl.uniform3fv(this.lightUniforms.u_lightColor, this.lightColors);

    gl.drawArrays(gl.TRIANGLES, 0, 6);

    // ---- PASS 2: Emissive Bloom + Drifting Fog + Black Night Vignette + Volumetric Sunbeams -> Screen ----
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, FB_W, FB_H);
    gl.useProgram(this.postProg);
    gl.bindVertexArray(this.fullscreenVao);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.litTex);
    gl.uniform1i(this.postUniforms.u_litScene, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.emissiveTex);
    gl.uniform1i(this.postUniforms.u_emissive, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, this.occluderTex);
    gl.uniform1i(this.postUniforms.u_occluder, 2);

    gl.uniform2f(this.postUniforms.u_texelSize, 1.0 / FB_W, 1.0 / FB_H);
    gl.uniform2f(this.postUniforms.u_camPos, camX, camY);
    gl.uniform2f(this.postUniforms.u_viewSize, VIEW_W, VIEW_H);
    gl.uniform2f(this.postUniforms.u_worldSize, worldW, worldH);
    gl.uniform1f(this.postUniforms.u_dawnProgress, state.dawn_progress);
    gl.uniform1f(this.postUniforms.u_hitFlash, state.hit_flash);
    gl.uniform1f(this.postUniforms.u_cinematicGrade, state.cinematic_grade || 0.0);
    gl.uniform1f(this.postUniforms.u_camZoom, state.cam_zoom || 1.0);
    gl.uniform1f(this.postUniforms.u_time, this.time);
    const senseDark = focusedSenseData ? (focusedSenseData.darkness || 0.0) : 0.0;
    const pUvX = (state.player_x - camX) / VIEW_W;
    const pUvY = (state.player_y - camY - 6) / VIEW_H;
    gl.uniform1f(this.postUniforms.u_focusedSense, senseDark);
    gl.uniform2f(this.postUniforms.u_playerUv, pUvX, pUvY);
    gl.uniform1f(this.postUniforms.u_weatherFog, this.weatherFogSmooth);
    gl.uniform1f(this.postUniforms.u_weatherRain, this.weatherRainSmooth);
    gl.uniform1f(this.postUniforms.u_lightningAmt, this.lightningAmt);
    gl.uniform3fv(this.postUniforms.u_lightningColor, this.lightningColor);

    gl.drawArrays(gl.TRIANGLES, 0, 6);
  }

  renderFallback2D(state, camX, camY, focusedSenseData = null) {
    const ctx = this.fallbackCtx;
    if (!ctx) return;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, FB_W, FB_H);
    ctx.drawImage(this.groundCanvas, 0, 0);

    // Draw visible blood splatter decals from the same 1024-slot ring buffer
    const visibleBlood = this.packVisibleBloodDecals(camX, camY);
    ctx.save();
    ctx.scale(RENDER_SCALE, RENDER_SCALE);
    for (let i = 0; i < visibleBlood; i++) {
      const off = i * BLOOD_STRIDE;
      const bx = this.bloodStaging[off + 0] - camX;
      const by = this.bloodStaging[off + 1] - camY;
      const dx = this.bloodStaging[off + 2];
      const dy = this.bloodStaging[off + 3];
      const sc = this.bloodStaging[off + 4];
      const al = this.bloodStaging[off + 6];
      ctx.save();
      ctx.translate(bx, by);
      ctx.rotate(Math.atan2(dy, dx));
      ctx.fillStyle = `rgba(118, 16, 26, ${(al * 0.85).toFixed(2)})`;
      ctx.fillRect(-sc * 0.45, -sc * 0.25, sc * 0.9, sc * 0.5);
      ctx.fillRect(sc * 0.35, -sc * 0.12, sc * 0.3, sc * 0.24);
      ctx.restore();
    }
    ctx.restore();

    ctx.drawImage(this.entitiesCanvas, 0, 0);

    // Darker Night -> Burnt Orange -> Warm Amber -> Soft Golden Morning atmospheric tint
    const dawn = state.dawn_progress || 0;
    if (dawn < 0.72) {
      const nightAlpha = Math.max(0.06, 0.58 * (1 - dawn / 0.72));
      ctx.fillStyle = `rgba(7, 10, 22, ${nightAlpha.toFixed(2)})`;
      ctx.fillRect(0, 0, FB_W, FB_H);
    }
    if (dawn > 0.04 && dawn < 0.78) {
      const orangeAlpha = Math.sin(Math.min(1, dawn / 0.78) * Math.PI) * 0.24;
      ctx.fillStyle = `rgba(196, 76, 28, ${orangeAlpha.toFixed(2)})`;
      ctx.fillRect(0, 0, FB_W, FB_H);
    }
    if (dawn >= 0.45) {
      const goldAlpha = ((dawn - 0.45) / 0.55) * 0.16;
      ctx.fillStyle = `rgba(246, 204, 126, ${goldAlpha.toFixed(2)})`;
      ctx.fillRect(0, 0, FB_W, FB_H);
    }

    // Strong black outer vignette at night opening smoothly with sunrise
    const vigGrad = ctx.createRadialGradient(FB_W * 0.5, FB_H * 0.5, FB_H * 0.26, FB_W * 0.5, FB_H * 0.5, FB_W * 0.62);
    vigGrad.addColorStop(0, 'rgba(0,0,0,0)');
    vigGrad.addColorStop(1, `rgba(0,0,0,${(0.88 - dawn * 0.62).toFixed(2)})`);
    ctx.fillStyle = vigGrad;
    ctx.fillRect(0, 0, FB_W, FB_H);

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    ctx.drawImage(this.emissiveCanvas, 0, 0);
    ctx.restore();

    // [SPRINT 3 - BAB 5]: Fallback 2D Foggy & Rain atmosphere tints
    if (this.weatherFogSmooth > 0.02) {
      const px = (state.player_x - camX) * RENDER_SCALE;
      const py = (state.player_y - camY - 6) * RENDER_SCALE;
      ctx.save();
      const fg = ctx.createRadialGradient(px, py, 55, px, py, 340);
      fg.addColorStop(0, `rgba(176, 188, 208, ${(this.weatherFogSmooth * 0.14).toFixed(3)})`);
      fg.addColorStop(1, `rgba(160, 176, 200, ${(this.weatherFogSmooth * 0.62).toFixed(3)})`);
      ctx.fillStyle = fg;
      ctx.fillRect(0, 0, FB_W, FB_H);
      ctx.restore();
    }
    if (this.weatherRainSmooth > 0.02) {
      ctx.save();
      ctx.fillStyle = `rgba(28, 42, 68, ${(this.weatherRainSmooth * 0.16).toFixed(3)})`;
      ctx.fillRect(0, 0, FB_W, FB_H);
      ctx.restore();
    }
    if (this.lightningAmt > 0.005) {
      const r = Math.round(this.lightningColor[0] * 255);
      const g = Math.round(this.lightningColor[1] * 255);
      const b = Math.round(this.lightningColor[2] * 255);
      ctx.save();
      const lg = ctx.createLinearGradient(0, 0, 0, FB_H);
      lg.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${(this.lightningAmt * 0.42).toFixed(3)})`);
      lg.addColorStop(1, `rgba(${r}, ${g}, ${b}, ${(this.lightningAmt * 0.14).toFixed(3)})`);
      ctx.fillStyle = lg;
      ctx.fillRect(0, 0, FB_W, FB_H);
      ctx.restore();
    }

    // Phase 1.4 Fallback 2D Pure Darkness Mask (zero ground circle; ONLY emissive lights + Tanjiro sprite on overlay!)
    const senseDark = focusedSenseData ? (focusedSenseData.darkness || 0.0) : 0.0;
    if (senseDark > 0.01) {
      ctx.save();
      ctx.fillStyle = `rgba(0, 0, 0, ${Math.min(1, senseDark).toFixed(3)})`;
      ctx.fillRect(0, 0, FB_W, FB_H);
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = Math.min(1, senseDark * 0.95);
      ctx.drawImage(this.emissiveCanvas, 0, 0);
      ctx.restore();
    }
  }

  drawVectorTalismans(sCtx, eCtx, talismans, camX, camY) {
    for (let i = 0; i < talismans.length; i++) {
      const t = talismans[i];
      // Phase 1.3: Strict one-by-one talisman discovery — hidden until revealed via Focused Sense (T)!
      if (!t.revealed || t.collected) continue;
      const bob = Math.sin(this.time * 4.2 + i * 1.7) * 2.2;
      const tx = Math.round(t.x - camX);
      const ty = Math.round(t.y - camY + bob);
      if (tx < -24 || tx > VIEW_W + 24 || ty < -24 || ty > VIEW_H + 24) continue;

      // Ground golden seal ring
      const pulse = 0.55 + 0.35 * Math.sin(this.time * 5.0 + i);
      eCtx.save();
      eCtx.strokeStyle = `rgba(244, 210, 122, ${(pulse * 0.85).toFixed(2)})`;
      eCtx.lineWidth = 1.4;
      eCtx.beginPath();
      eCtx.ellipse(tx, Math.round(t.y - camY + 2), 9, 4.5, 0, 0, Math.PI * 2);
      eCtx.stroke();
      eCtx.restore();

      // Floating parchment Ofuda Talisman sprite
      sCtx.save();
      sCtx.fillStyle = '#2d1e12';
      sCtx.fillRect(tx - 6, ty - 14, 12, 16);
      sCtx.fillStyle = '#f5e6c4';
      sCtx.fillRect(tx - 5, ty - 13, 10, 14);
      // Crimson vermilion brush strokes
      sCtx.fillStyle = '#c82838';
      sCtx.fillRect(tx - 3, ty - 11, 6, 2);
      sCtx.fillRect(tx - 1, ty - 9, 2, 7);
      sCtx.fillRect(tx - 3, ty - 5, 6, 1.5);
      // Crisp gold trim
      sCtx.strokeStyle = '#f4c762';
      sCtx.lineWidth = 1;
      sCtx.strokeRect(tx - 5.5, ty - 13.5, 11, 15);
      sCtx.restore();

      // Radiant emissive aura so talisman shimmers in the forest & during Focused Sense
      eCtx.save();
      eCtx.fillStyle = `rgba(246, 206, 108, ${(0.38 + pulse * 0.35).toFixed(2)})`;
      eCtx.fillRect(tx - 4, ty - 12, 8, 12);
      eCtx.fillStyle = `rgba(255, 244, 198, ${(pulse * 0.7).toFixed(2)})`;
      eCtx.fillRect(tx - 2, ty - 10, 4, 8);
      eCtx.restore();
    }
  }

  drawExitBridgeFogWall(sCtx, eCtx, eb, camX, camY) {
    const bx = eb.x - camX;
    const by = eb.y - camY;
    if (bx + eb.w < -64 || bx > VIEW_W + 64 || by + eb.h < -64 || by > VIEW_H + 64) return;

    // Dense billowing mystical fog curtain sealing the Exit Bridge
    sCtx.save();
    const wallGrad = sCtx.createLinearGradient(bx, by + eb.h + 8, bx, by - 12);
    wallGrad.addColorStop(0, 'rgba(204, 214, 236, 0.12)');
    wallGrad.addColorStop(0.18, 'rgba(218, 228, 248, 0.88)');
    wallGrad.addColorStop(0.65, 'rgba(228, 236, 252, 0.96)');
    wallGrad.addColorStop(1, 'rgba(212, 224, 246, 0.92)');
    sCtx.fillStyle = wallGrad;
    sCtx.fillRect(bx - 12, by - 14, eb.w + 24, eb.h + 18);

    // Layered animated swirling fog puffs
    for (let i = 0; i < 16; i++) {
      const t = this.time * (0.65 + (i % 4) * 0.22) + i * 1.37;
      const fx = bx - 6 + ((i * 19) % (eb.w + 14)) + Math.sin(t) * 6.5;
      const fy = by + ((i * 23) % (eb.h - 4)) + Math.cos(t * 0.8) * 3.5;
      const rad = 14 + (i % 3) * 6 + Math.sin(t * 1.4) * 2.5;
      sCtx.fillStyle = i % 2 === 0 ? 'rgba(236, 242, 255, 0.42)' : 'rgba(180, 194, 230, 0.34)';
      sCtx.beginPath();
      sCtx.arc(fx, fy, rad, 0, Math.PI * 2);
      sCtx.fill();
    }
    sCtx.restore();

    // Emissive wisteria-silver seal shimmer at the south fog front
    const sealX = bx + eb.w * 0.5;
    const sealY = by + eb.h - 10;
    const pulse = 0.52 + 0.35 * Math.sin(this.time * 3.4);
    eCtx.save();
    eCtx.strokeStyle = `rgba(186, 208, 255, ${(pulse * 0.85).toFixed(2)})`;
    eCtx.lineWidth = 2.0;
    eCtx.beginPath();
    eCtx.moveTo(bx - 4, sealY);
    eCtx.lineTo(bx + eb.w + 4, sealY);
    eCtx.stroke();
    eCtx.strokeStyle = `rgba(214, 184, 255, ${(pulse * 0.9).toFixed(2)})`;
    eCtx.beginPath();
    eCtx.arc(sealX, sealY - 8, 9 + Math.sin(this.time * 2.6) * 1.4, 0, Math.PI * 2);
    eCtx.stroke();
    eCtx.restore();
  }

  renderOverlay(state, camX, camY, mouseScreen, focusedSenseData = null) {
    const ctx = this.ovCtx;
    const S = 2; // 960x540 crisp overlay over 480x270 pixel viewport
    ctx.clearRect(0, 0, VIEW_W * S, VIEW_H * S);

    const zoom = Math.max(1.0, state.cam_zoom || 1.0);
    ctx.save();
    if (zoom > 1.001) {
      ctx.translate(VIEW_W * S * 0.5, VIEW_H * S * 0.5);
      ctx.scale(zoom, zoom);
      ctx.translate(-VIEW_W * S * 0.5, -VIEW_H * S * 0.5);
    }

    const pSx = (state.player_x - camX) * S;
    const pSy = (state.player_y - camY - 6) * S;

    // Phase 1.4: Composite ONLY Tanjiro's character sprite cleanly over the pure #000000 Focused Sense mask
    // (zero visible ground circle underneath Tanjiro!)
    if (focusedSenseData && focusedSenseData.darkness > 0.02) {
      const px = state.player_x - camX + (state.player_vib_x || 0);
      const py = state.player_y - camY + (state.player_vib_y || 0);
      const dx = Math.round(px - ENTITY_SPRITE_SIZE * 0.5);
      const dy = Math.round(py - ENTITY_SPRITE_SIZE + 8);
      const dirKeys = ['tanjiro_walk_down', 'tanjiro_walk_up', 'tanjiro_walk_left', 'tanjiro_walk_right'];
      const key = dirKeys[state.player_facing] || 'tanjiro_walk_down';
      const frame = state.player_moving ? Math.floor(state.player_anim) % 4 : 0;
      ctx.save();
      ctx.globalAlpha = Math.min(1, focusedSenseData.darkness);
      ctx.imageSmoothingEnabled = false;
      ctx.scale(S, S);
      this.assets.drawFrame(ctx, key, frame, dx, dy);
      ctx.restore();
    }

    // 1. Lock-On Target Indicator now renders cleanly as a Y-sorted crimson/white ground foot ring
    // beneath the locked enemy in drawDemon (no diamond reticle, no arrow!).

    // 1C. Diegetic World Prompts (Herb Heal, Stealth Execute, Posture-Break Execute)
    ctx.font = '700 9px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif';
    ctx.textAlign = 'center';
    if (state.nearby_herb_id) {
      const herb = (state.herbs || []).find((h) => h.id === state.nearby_herb_id);
      if (herb) {
        const hx = Math.round((herb.x - camX) * S);
        const hy = Math.round((herb.y - camY - 18) * S);
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText('[F] HEAL HERB', hx + 1, hy + 1);
        ctx.fillStyle = '#5ce09e';
        ctx.fillText('[F] HEAL HERB', hx, hy);
      }
    }
    // Talisman label & prompt when revealed & nearby
    if (state.talisman_quest_active && state.talismans) {
      for (let i = 0; i < state.talismans.length; i++) {
        const t = state.talismans[i];
        if (!t.revealed || t.collected) continue;
        const tx = Math.round((t.x - camX) * S);
        const ty = Math.round((t.y - camY - 20) * S);
        if (tx < -40 || tx > VIEW_W * S + 40 || ty < -40 || ty > VIEW_H * S + 40) continue;
        const label = `TALISMAN ${t.id}`;
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText(label, tx + 1, ty + 1);
        ctx.fillStyle = '#f4d27a';
        ctx.fillText(label, tx, ty);
      }
    }
    // Exit Bridge Fog Seal diegetic interaction prompt
    if (state.near_exit_bridge && !state.bridge_open && state.exit_bridge) {
      const eb = state.exit_bridge;
      const ex = Math.round((eb.x + eb.w * 0.5 - camX) * S);
      const ey = Math.round((eb.y + eb.h - 16 - camY) * S);
      const count = (state.collected_vectors || []).length;
      const msg = count >= 4 ? '[F] DISPEL FOG SEAL' : `FOG SEAL (${count}/4 TALISMANS)`;
      ctx.fillStyle = '#0d0b0a';
      ctx.fillText(msg, ex + 1, ey + 1);
      ctx.fillStyle = count >= 4 ? '#ffd166' : '#c7d6ff';
      ctx.fillText(msg, ex, ey);
    }
    if (state.stealth_thread && state.stealth_thread.active && state.stealth_thread.in_kill_range) {
      const sd = (state.demons || []).find((d) => d.id === state.stealth_thread.demon_id);
      if (sd) {
        const sx = Math.round((sd.x - camX) * S);
        const sy = Math.round((sd.y - camY - 28) * S);
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText('Execute', sx + 1, sy + 1);
        ctx.fillStyle = '#ffd166';
        ctx.fillText('Execute', sx, sy);
      }
    } else if (state.executable_demon_id && !(state.struggle && state.struggle.active) && !state.exec_stage) {
      const ed = (state.demons || []).find((d) => d.id === state.executable_demon_id);
      if (ed) {
        const ex = Math.round((ed.x - camX) * S);
        const ey = Math.round((ed.y - camY - (ed.kind === 3 ? 44 : 28)) * S);
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText('Execute', ex + 1, ey + 1);
        ctx.fillStyle = '#ff4b69';
        ctx.fillText('Execute', ex, ey);
      }
    }

    // 2. Olfactory Sense Directional Scent Wisps
    for (let i = 0; i < state.scents.length; i++) {
      const sc = state.scents[i];
      const ang = Math.atan2(sc.dir_y, sc.dir_x);
      const r = 52;
      const sx = pSx + sc.dir_x * r;
      const sy = pSy + sc.dir_y * r;
      ctx.save();
      ctx.translate(sx, sy);
      ctx.rotate(ang);
      ctx.fillStyle = sc.opening_thread
        ? 'rgba(255, 240, 140, 0.92)'
        : sc.kind === 2
          ? 'rgba(255, 80, 120, 0.72)'
          : 'rgba(125, 207, 255, 0.55)';
      ctx.beginPath();
      ctx.moveTo(7, 0);
      ctx.lineTo(-3, -3.5);
      ctx.lineTo(-1.5, 0);
      ctx.lineTo(-3, 3.5);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    }

    // 3. Linear Algebra Chapter 3 Vector Debug Overlay (V / F3)
    if (this.showVectors) {
      this.drawVectorDebugOverlay(ctx, state, camX, camY, S);
    }

    // 4. Floating Combat Numbers & Breathing Form Callouts
    ctx.textAlign = 'center';
    for (let i = 0; i < state.texts.length; i++) {
      const t = state.texts[i];
      const tx = Math.round((t.pos.x - camX) * S);
      const ty = Math.round((t.pos.y - camY) * S);
      const alpha = Math.max(0, Math.min(1, t.life / t.max_life));
      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.font = t.large ? '700 13px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif' : '700 10px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif';
      ctx.fillStyle = '#0d0b0a';
      ctx.fillText(t.text, tx + 2, ty + 2);
      ctx.fillStyle = t.color;
      ctx.fillText(t.text, tx, ty);
      ctx.restore();
    }

    ctx.restore();

    // [SPRINT 3 - BAB 5]: Rain (weather == 2) Diagonal Falling Raindrops, Subtle Wind Gusts & Ground Splashes
    if (this.weatherRainSmooth > 0.04 && !state.in_map_2) {
      this.drawRainWeatherOverlay(ctx, camX, camY, VIEW_W * S, VIEW_H * S, this.weatherRainSmooth);
    }

    // 5. Floating Exit Bridge Directional Arrow (active once 07:00 Talisman Quest begins, while still in Map 1)
    if (state.talisman_quest_active && !state.in_map_2 && state.exit_bridge) {
      const eb = state.exit_bridge;
      const nav = this.computeOrbitalEdgePoint(
        state.player_x,
        state.player_y,
        eb.x + eb.w * 0.5,
        eb.y + eb.h * 0.5,
        VIEW_W * S,
        VIEW_H * S,
      );
      if (nav && nav.dist > 110) {
        const bob = Math.sin(this.time * 4.5) * 4;
        const drawX = nav.x + nav.cos * bob;
        const drawY = nav.y + nav.sin * bob;

        ctx.save();
        ctx.translate(drawX, drawY);
        ctx.rotate(nav.ang);
        ctx.shadowColor = 'rgba(244, 210, 122, 0.75)';
        ctx.shadowBlur = 8;
        ctx.fillStyle = state.bridge_open ? '#7ce8ff' : '#f4d27a';
        ctx.strokeStyle = '#0d0b0a';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(13, 0);
        ctx.lineTo(-7, -8);
        ctx.lineTo(-3, 0);
        ctx.lineTo(-7, 8);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.restore();

        ctx.save();
        ctx.font = '700 8.5px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif';
        ctx.textAlign = 'center';
        const tag = state.bridge_open ? 'EXIT BRIDGE' : 'EXIT';
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText(tag, drawX + 1, drawY + 19);
        ctx.fillStyle = state.bridge_open ? '#9beeff' : '#f4d27a';
        ctx.fillText(tag, drawX, drawY + 18);
        ctx.restore();
      }
    }

    // 5B. Phase 1.4: Focused Sense Center-Dot Navigator (glowing red dot flying smoothly into orbital/edge tracking, NO text label!)
    if (focusedSenseData && focusedSenseData.phase === 'guiding' && focusedSenseData.target && !state.in_map_2) {
      const tgt = focusedSenseData.target;
      const nav = this.computeOrbitalEdgePoint(
        state.player_x,
        state.player_y,
        tgt.x,
        tgt.y,
        VIEW_W * S,
        VIEW_H * S,
      );
      if (nav && nav.dist > 44) {
        const fRaw = Math.max(0, Math.min(1, focusedSenseData.navFlyProgress ?? 1));
        const fEase = 1 - Math.pow(1 - fRaw, 3); // smooth ease-out from center dot to orbital edge!
        const origin = focusedSenseData.navOrigin || { x: VIEW_W * S * 0.5, y: VIEW_H * S * 0.5 };
        const bob = Math.sin(this.time * 4.8) * 3.2 * fEase;
        const gx = origin.x + (nav.x + nav.cos * bob - origin.x) * fEase;
        const gy = origin.y + (nav.y + nav.sin * bob - origin.y) * fEase;
        const dotR = 14.0 - 6.6 * fEase; // Scales smoothly down from 14 -> 7.4!
        const pulse = 1 + Math.sin(this.time * 6.5) * 0.14;

        ctx.save();
        // Outer crimson beacon halo
        ctx.strokeStyle = `rgba(255, 58, 86, ${(0.45 * pulse).toFixed(2)})`;
        ctx.lineWidth = 2.0;
        ctx.beginPath();
        ctx.arc(gx, gy, dotR * (1.45 + 0.25 * Math.sin(this.time * 5.2)), 0, Math.PI * 2);
        ctx.stroke();

        // Solid glowing red navigator dot (NO arrow, NO text label!)
        ctx.shadowColor = 'rgba(255, 38, 68, 0.95)';
        ctx.shadowBlur = 16;
        ctx.fillStyle = '#ff2d4d';
        ctx.strokeStyle = '#ff98a8';
        ctx.lineWidth = 1.8;
        ctx.beginPath();
        ctx.arc(gx, gy, dotR, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();

        // Bright incandescent core
        ctx.fillStyle = '#fff1f4';
        ctx.beginPath();
        ctx.arc(gx, gy, dotR * 0.42, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
    }

    // 6. Focused Sense (T) 3-Dot Progressive Red-Thread Rhythm Minigame & Center-Dot Merge Animation
    if (focusedSenseData && (focusedSenseData.phase === 'rhythm' || focusedSenseData.phase === 'merging')) {
      this.drawFocusedSenseMinigame(ctx, focusedSenseData, VIEW_W * S, VIEW_H * S);
    }

    // Custom Nichirin Sword CSS cursor replaces the old canvas pixel-bracket reticle cleanly (Section 4.1)!
  }

  computeOrbitalEdgePoint(fromX, fromY, toX, toY, w, h) {
    const dx = toX - fromX;
    const dy = toY - fromY;
    const dist = Math.hypot(dx, dy);
    if (dist < 1e-3) return null;
    const ang = Math.atan2(dy, dx);
    const cx = w * 0.5;
    const cy = h * 0.5;
    const rx = cx - 64;
    const ry = cy - 58;
    const cos = Math.cos(ang);
    const sin = Math.sin(ang);
    const scale = Math.min(
      Math.abs(cos) > 1e-4 ? rx / Math.abs(cos) : 1e9,
      Math.abs(sin) > 1e-4 ? ry / Math.abs(sin) : 1e9,
    );
    return {
      x: cx + cos * Math.min(scale, 260),
      y: cy + sin * Math.min(scale, 185),
      ang,
      cos,
      sin,
      dist,
    };
  }

  drawRainWeatherOverlay(ctx, camX, camY, w, h, intensity) {
    // Phase 2.5: Heavy Downpour (2-layer dense falling rain streaks) + Straight Multi-Thickness Wind Streaks!
    // (Ground splashes now render exclusively on outdoor ground tiles via drawOutdoorGroundRainSplashes!)
    ctx.save();
    const t = this.time;
    const windDx = -10.5;
    const dropDy = 28.0;

    // 1A. Background softer downpour layer (105 streaks)
    ctx.lineCap = 'round';
    ctx.lineWidth = 1.05;
    ctx.strokeStyle = `rgba(162, 198, 236, ${(0.28 * intensity).toFixed(3)})`;
    ctx.beginPath();
    for (let i = 0; i < 105; i++) {
      const seed = i * 71.19 + 13.3;
      const spd = 480 + (i % 5) * 62;
      const sx = (((seed * 17.3 - t * spd * 0.36 - camX * 1.25) % (w + 110)) + (w + 110)) % (w + 110) - 55;
      const sy = (((seed * 9.7 + t * spd - camY * 1.25) % (h + 110)) + (h + 110)) % (h + 110) - 55;
      const lenScale = 0.68 + (i % 3) * 0.22;
      ctx.moveTo(sx, sy);
      ctx.lineTo(sx + windDx * lenScale, sy + dropDy * lenScale);
    }
    ctx.stroke();

    // 1B. Foreground heavy crisp downpour layer (85 brighter thick streaks)
    ctx.lineWidth = 1.65;
    ctx.strokeStyle = `rgba(202, 228, 255, ${(0.44 * intensity).toFixed(3)})`;
    ctx.beginPath();
    for (let i = 0; i < 85; i++) {
      const seed = i * 97.13 + 311.7;
      const spd = 620 + (i % 4) * 78;
      const sx = (((seed * 13.7 - t * spd * 0.38 - camX * 1.65) % (w + 110)) + (w + 110)) % (w + 110) - 55;
      const sy = (((seed * 7.3 + t * spd - camY * 1.65) % (h + 110)) + (h + 110)) % (h + 110) - 55;
      const lenScale = 0.85 + (i % 3) * 0.28;
      ctx.moveTo(sx, sy);
      ctx.lineTo(sx + windDx * lenScale, sy + dropDy * lenScale);
    }
    ctx.stroke();

    // 2. Phase 2.5: Straight Diagonal/Horizontal Wind Streaks of Varied Thicknesses (NO curved/bent lines!)
    for (let g = 0; g < 14; g++) {
      const thick = WIND_THICKNESSES[g % WIND_THICKNESSES.length];
      const spd = 390 + (g % 5) * 65;
      const len = 72 + (g % 4) * 34;
      const slopeY = 10 + (g % 3) * 8; // crisp straight slight diagonal slash
      const gx = ((((g * 197.5 - t * spd) % (w + 320)) + (w + 320)) % (w + 320)) - 160;
      const gy = 28 + ((g * 67) % (h - 56));
      const alpha = (0.12 + (g % 3) * 0.055) * intensity;
      ctx.lineWidth = thick;
      ctx.strokeStyle = `rgba(214, 232, 252, ${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.moveTo(gx, gy);
      ctx.lineTo(gx - len, gy + slopeY);
      ctx.stroke();
    }
    ctx.restore();
  }

  drawFocusedSenseMinigame(ctx, data, w, h) {
    const dots = data.dots || [];
    const laneTop = 148;
    const laneBot = 46;

    // Phase 1.4: Bounded randomized dot positions (Left, Center, Right)
    // During merging, Left & Right glide smoothly into the Center Dot's exact position!
    const mRaw = data.phase === 'merging' ? Math.max(0, Math.min(1, data.mergeProgress || 0)) : 0;
    const mEase = mRaw < 0.5 ? 4 * mRaw * mRaw * mRaw : 1 - Math.pow(-2 * mRaw + 2, 3) / 2;

    const basePos = [
      { x: dots[0]?.x ?? w * 0.5 - 150, y: dots[0]?.y ?? h * 0.5 },
      { x: dots[1]?.x ?? w * 0.5, y: dots[1]?.y ?? h * 0.5 },
      { x: dots[2]?.x ?? w * 0.5 + 150, y: dots[2]?.y ?? h * 0.5 },
    ];
    const centerAnchor = basePos[1];
    const pos = basePos.map((bp) => ({
      x: bp.x + (centerAnchor.x - bp.x) * mEase,
      y: bp.y + (centerAnchor.y - bp.y) * mEase,
    }));

    const lerpPt = (a, b, t) => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
    const midLC = lerpPt(pos[0], pos[1], 0.5);
    const midCR = lerpPt(pos[1], pos[2], 0.5);

    ctx.save();

    // 1. Connecting Gray Thread Paths (Left <-> Center <-> Right)
    if (mEase < 0.96) {
      ctx.strokeStyle = 'rgba(130, 138, 152, 0.55)';
      ctx.lineWidth = 4;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(pos[0].x, pos[0].y);
      ctx.lineTo(pos[1].x, pos[1].y);
      ctx.lineTo(pos[2].x, pos[2].y);
      ctx.stroke();

      // 2. Progressive Physical Red Energy Lines traveling outward along each dot's segment (NO fade-in!)
      ctx.shadowColor = 'rgba(255, 48, 78, 0.9)';
      ctx.shadowBlur = 10;
      ctx.strokeStyle = '#ff3858';
      ctx.lineWidth = 4.5;

      const fL = dots[0] ? dots[0].fillRatio : 0;
      if (fL > 0.005) {
        const endL = lerpPt(pos[0], midLC, fL);
        ctx.beginPath();
        ctx.moveTo(pos[0].x, pos[0].y);
        ctx.lineTo(endL.x, endL.y);
        ctx.stroke();
      }
      const fC = dots[1] ? dots[1].fillRatio : 0;
      if (fC > 0.005) {
        const endCL = lerpPt(pos[1], midLC, fC);
        const endCR = lerpPt(pos[1], midCR, fC);
        ctx.beginPath();
        ctx.moveTo(pos[1].x, pos[1].y);
        ctx.lineTo(endCL.x, endCL.y);
        ctx.moveTo(pos[1].x, pos[1].y);
        ctx.lineTo(endCR.x, endCR.y);
        ctx.stroke();
      }
      const fR = dots[2] ? dots[2].fillRatio : 0;
      if (fR > 0.005) {
        const endR = lerpPt(pos[2], midCR, fR);
        ctx.beginPath();
        ctx.moveTo(pos[2].x, pos[2].y);
        ctx.lineTo(endR.x, endR.y);
        ctx.stroke();
      }
      ctx.shadowBlur = 0;
    }

    // 3. Independent Vertical Pulse Lanes (ONLY for unconnected dots during rhythm phase!)
    if (data.phase === 'rhythm') {
      for (let i = 0; i < 3; i++) {
        const dot = dots[i];
        if (!dot || dot.completed) continue;
        const dx = pos[i].x;
        const dy = pos[i].y;

        const railGrad = ctx.createLinearGradient(dx, dy - laneTop, dx, dy + laneBot);
        railGrad.addColorStop(0, 'rgba(170, 178, 194, 0.0)');
        railGrad.addColorStop(0.55, 'rgba(170, 178, 194, 0.28)');
        railGrad.addColorStop(0.82, 'rgba(255, 86, 108, 0.35)');
        railGrad.addColorStop(1, 'rgba(170, 178, 194, 0.0)');
        ctx.strokeStyle = railGrad;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(dx, dy - laneTop);
        ctx.lineTo(dx, dy + laneBot);
        ctx.stroke();

        // Draw Tap AND Elongated Hold Red Pulses
        for (let pIdx = 0; pIdx < dot.pulses.length; pIdx++) {
          const pulse = dot.pulses[pIdx];
          const headY = dy + pulse.y * laneTop;

          if (pulse.kind === 'hold') {
            const tailY = dy + (pulse.y - pulse.tailLen) * laneTop;
            // While actively holding, clamp leading edge smoothly at dot center so the bar drains into the dot!
            const clampedHeadY = pulse.holding ? Math.min(headY, dy) : headY;
            const inZone = !pulse.missed && (pulse.holding || Math.abs(pulse.y) <= 0.175);

            ctx.save();
            ctx.lineCap = 'round';
            ctx.shadowColor = pulse.holding
              ? 'rgba(255, 214, 128, 0.98)'
              : inZone
                ? 'rgba(255, 196, 110, 0.95)'
                : 'rgba(255, 42, 74, 0.9)';
            ctx.shadowBlur = pulse.holding ? 18 : 12;

            // Elongated glowing red hold bar body
            ctx.strokeStyle = pulse.missed
              ? 'rgba(135, 58, 68, 0.32)'
              : pulse.holding
                ? '#ffd98a'
                : '#ff3456';
            ctx.lineWidth = pulse.holding ? 11 : 9;
            ctx.beginPath();
            ctx.moveTo(dx, tailY);
            ctx.lineTo(dx, clampedHeadY);
            ctx.stroke();

            // Inner incandescent hold core stripe
            if (!pulse.missed) {
              ctx.strokeStyle = pulse.holding ? '#ffffff' : '#ffccd5';
              ctx.lineWidth = 3.5;
              ctx.beginPath();
              ctx.moveTo(dx, tailY);
              ctx.lineTo(dx, clampedHeadY);
              ctx.stroke();

              // Bright head orb + tail cap
              ctx.fillStyle = inZone ? '#ffeaa7' : '#ff5270';
              ctx.beginPath();
              ctx.arc(dx, clampedHeadY, inZone ? 8.2 : 6.8, 0, Math.PI * 2);
              ctx.fill();
              ctx.fillStyle = '#fff5f7';
              ctx.beginPath();
              ctx.arc(dx, tailY, 4.0, 0, Math.PI * 2);
              ctx.fill();
            }
            ctx.restore();
          } else {
            const distFromDot = Math.abs(pulse.y);
            const inZone = !pulse.missed && distFromDot <= 0.175;
            ctx.save();
            ctx.shadowColor = inZone ? 'rgba(255, 210, 120, 0.95)' : 'rgba(255, 42, 74, 0.9)';
            ctx.shadowBlur = inZone ? 16 : 11;
            ctx.fillStyle = pulse.missed
              ? 'rgba(140, 62, 72, 0.28)'
              : inZone
                ? '#ffe29a'
                : '#ff3858';
            ctx.beginPath();
            ctx.arc(dx, headY, inZone ? 8.5 : 6.8, 0, Math.PI * 2);
            ctx.fill();
            if (!pulse.missed) {
              ctx.fillStyle = '#fff3f5';
              ctx.beginPath();
              ctx.arc(dx, headY, inZone ? 4.0 : 2.8, 0, Math.PI * 2);
              ctx.fill();
            }
            ctx.restore();
          }
        }
      }
    }

    // 4. The 3 Circular Dots (converging into the Center Dot during merge!)
    for (let i = 0; i < 3; i++) {
      const dot = dots[i] || { fillRatio: 0, completed: false, hitFlash: 0, missFlash: 0, ripples: [], keyLabel: '' };
      const dx = pos[i].x;
      const dy = pos[i].y;

      for (const rip of dot.ripples || []) {
        ctx.strokeStyle = `rgba(255, 92, 114, ${Math.max(0, rip.alpha).toFixed(2)})`;
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        ctx.arc(dx, dy, 14 + rip.r, 0, Math.PI * 2);
        ctx.stroke();
      }

      const radius = data.phase === 'merging' ? 14 + (i === 1 ? mEase * 2.5 : -mEase * 2.0) : 14 + dot.hitFlash * 3.5;

      ctx.save();
      ctx.fillStyle = dot.completed
        ? '#ff2d4d'
        : dot.missFlash > 0.1
          ? 'rgba(116, 30, 42, 0.94)'
          : 'rgba(18, 21, 28, 0.92)';
      ctx.shadowColor = dot.completed || dot.hitFlash > 0.1 ? 'rgba(255, 45, 77, 0.95)' : 'rgba(0,0,0,0.6)';
      ctx.shadowBlur = dot.completed ? 18 : dot.hitFlash > 0.1 ? 14 : 6;
      ctx.beginPath();
      ctx.arc(dx, dy, Math.max(4, radius), 0, Math.PI * 2);
      ctx.fill();

      ctx.lineWidth = 3;
      ctx.strokeStyle = dot.completed
        ? '#ff8da0'
        : dot.missFlash > 0.15
          ? '#ff6b78'
          : 'rgba(155, 164, 180, 0.72)';
      ctx.stroke();

      if (!dot.completed && dot.fillRatio > 0.005) {
        ctx.strokeStyle = '#ff3858';
        ctx.lineWidth = 3.6;
        ctx.beginPath();
        ctx.arc(dx, dy, Math.max(4, radius), -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * dot.fillRatio);
        ctx.stroke();
      }

      if (dot.completed) {
        ctx.fillStyle = '#ffeef1';
        ctx.beginPath();
        ctx.arc(dx, dy, 5.5 + (i === 1 ? mEase * 2.0 : 0), 0, Math.PI * 2);
        ctx.fill();
      }

      // Centered directional arrow inside each dot (Left, Down, Right) — never fades out when lit!
      const arrowSize = 5.5;
      ctx.shadowBlur = 0;
      ctx.strokeStyle = dot.completed ? '#1c0b10' : '#f1f5f9';
      ctx.lineWidth = 2.2;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.beginPath();
      if (i === 0) {
        // Left arrow (<-)
        ctx.moveTo(dx + arrowSize * 0.75, dy);
        ctx.lineTo(dx - arrowSize * 0.75, dy);
        ctx.moveTo(dx - arrowSize * 0.15, dy - arrowSize * 0.65);
        ctx.lineTo(dx - arrowSize * 0.75, dy);
        ctx.lineTo(dx - arrowSize * 0.15, dy + arrowSize * 0.65);
      } else if (i === 1) {
        // Down arrow (v)
        ctx.moveTo(dx, dy - arrowSize * 0.75);
        ctx.lineTo(dx, dy + arrowSize * 0.75);
        ctx.moveTo(dx - arrowSize * 0.65, dy + arrowSize * 0.15);
        ctx.lineTo(dx, dy + arrowSize * 0.75);
        ctx.lineTo(dx + arrowSize * 0.65, dy + arrowSize * 0.15);
      } else {
        // Right arrow (->)
        ctx.moveTo(dx - arrowSize * 0.75, dy);
        ctx.lineTo(dx + arrowSize * 0.75, dy);
        ctx.moveTo(dx + arrowSize * 0.15, dy - arrowSize * 0.65);
        ctx.lineTo(dx + arrowSize * 0.75, dy);
        ctx.lineTo(dx + arrowSize * 0.15, dy + arrowSize * 0.65);
      }
      ctx.stroke();
      ctx.restore();
    }

    // Converging shockwave halo centered on the Center Dot
    if (data.phase === 'merging' && mEase > 0.62) {
      const f = (mEase - 0.62) / 0.38;
      ctx.save();
      ctx.strokeStyle = `rgba(255, 80, 108, ${(1 - f).toFixed(2)})`;
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(centerAnchor.x, centerAnchor.y, 18 + f * 58, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }

    if (data.phase === 'rhythm') {
      ctx.save();
      ctx.font = '700 10px "Inter", "Segoe UI", system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillStyle = 'rgba(235, 226, 214, 0.76)';
      ctx.fillText('FOCUSED SENSE  •  TAP OR HOLD RED PULSES', w * 0.5, 42);
      ctx.restore();
    }

    ctx.restore();
  }

  // Real-Time Top-Down Minimap centered on Tanjiro
  renderMinimap(minimapCanvas, state) {
    if (!minimapCanvas || !this.minimapBase || !this.mapData || !state) return;
    const ctx = minimapCanvas.getContext('2d');
    const W = minimapCanvas.width;
    const H = minimapCanvas.height;
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = '#0d0b0a';
    ctx.fillRect(0, 0, W, H);

    // Show an 80x80-tile tactical radius around Tanjiro across the expanded 192x192 world
    const spanTiles = 80;
    const pTileX = state.player_x / TILE_SIZE;
    const pTileY = state.player_y / TILE_SIZE;
    const srcX = Math.max(0, Math.min(this.mapData.width - spanTiles, pTileX - spanTiles * 0.5));
    const srcY = Math.max(0, Math.min(this.mapData.height - spanTiles, pTileY - spanTiles * 0.5));

    ctx.drawImage(this.minimapBase, srcX, srcY, spanTiles, spanTiles, 0, 0, W, H);

    const scale = W / spanTiles;

    // Draw detected / nearby demons (Teoni Boss gets a larger distinct crimson diamond blip!)
    const enemies = state.minimap_enemies || [];
    for (let i = 0; i < enemies.length; i++) {
      const e = enemies[i];
      const ex = (e[0] / TILE_SIZE - srcX) * scale;
      const ey = (e[1] / TILE_SIZE - srcY) * scale;
      if (ex < 2 || ex > W - 2 || ey < 2 || ey > H - 2) continue;
      const alerted = e[2] > 0.5;
      const isBoss = e[3] >= 2.5;
      if (isBoss) {
        ctx.fillStyle = '#0d0b0a';
        ctx.fillRect(Math.round(ex - 4), Math.round(ey - 4), 9, 9);
        ctx.fillStyle = '#ff2a4b';
        ctx.fillRect(Math.round(ex - 3), Math.round(ey - 3), 7, 7);
        ctx.fillStyle = '#ffd166';
        ctx.fillRect(Math.round(ex - 1), Math.round(ey - 1), 3, 3);
      } else {
        ctx.fillStyle = '#0d0b0a';
        ctx.fillRect(Math.round(ex - 2), Math.round(ey - 2), 5, 5);
        ctx.fillStyle = alerted ? '#ff3858' : '#d69e49';
        ctx.fillRect(Math.round(ex - 1), Math.round(ey - 1), 3, 3);
      }
    }

    // Draw Tanjiro position & directional triangle pointing STRICTLY along WASD movement direction (NOT cursor! Section 4.2)
    const px = (pTileX - srcX) * scale;
    const py = (pTileY - srcY) * scale;
    const mdx = state.move_dir_x !== undefined ? state.move_dir_x : 0;
    const mdy = state.move_dir_y !== undefined ? state.move_dir_y : -1;
    const ang = Math.atan2(mdy, mdx);
    ctx.save();
    ctx.translate(px, py);
    ctx.rotate(ang);
    ctx.fillStyle = '#0d0b0a';
    ctx.beginPath();
    ctx.moveTo(6, 0);
    ctx.lineTo(-4, -4.5);
    ctx.lineTo(-2, 0);
    ctx.lineTo(-4, 4.5);
    ctx.closePath();
    ctx.fill();

    ctx.fillStyle = '#52b88d';
    ctx.beginPath();
    ctx.moveTo(4.5, 0);
    ctx.lineTo(-3, -3);
    ctx.lineTo(-1, 0);
    ctx.lineTo(-3, 3);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }

  // [SPRINT 1 - BAB 3 - VISUALISASI VEKTOR]: Real-time Chapter 3 vector debug overlay (FOV cones, a_hat, v, n, v_slide)
  drawVectorDebugOverlay(ctx, state, camX, camY, S) {
    const px = (state.player_x - camX) * S;
    const py = (state.player_y - camY) * S;
    const tel = state.telemetry;

    ctx.save();
    ctx.font = '600 9.5px "JetBrains Mono", "Consolas", monospace';

    // A. Demon Line-of-Sight FOV Cones (trainer_can_see) & Unit Facing Vectors f_hat
    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      const dx = (d.x - camX) * S;
      const dy = (d.y - camY) * S;
      if (dx < -160 || dx > VIEW_W * S + 160 || dy < -160 || dy > VIEW_H * S + 160) continue;

      const ang = Math.atan2(d.dir_y, d.dir_x);
      const half = (d.sight_fov * 0.5 * Math.PI) / 180;
      const r = d.sight_range * S;

      ctx.fillStyle = d.seeing_player ? 'rgba(247, 118, 142, 0.22)' : 'rgba(122, 162, 247, 0.11)';
      ctx.strokeStyle = d.seeing_player ? 'rgba(255, 75, 105, 0.85)' : 'rgba(122, 162, 247, 0.50)';
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(dx, dy);
      ctx.arc(dx, dy, r, ang - half, ang + half);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();

      this.drawArrow(ctx, dx, dy, dx + d.dir_x * 32, dy + d.dir_y * 32, '#bb9af7', 1.6);

      if (d.opening_thread_timer > 0) {
        const dist = Math.hypot(d.x - state.player_x, d.y - state.player_y);
        this.drawArrow(ctx, px, py, dx, dy, '#fde047', 1.8);
        ctx.fillStyle = '#fef08a';
        ctx.textAlign = 'center';
        ctx.fillText(`||d||=${dist.toFixed(1)}`, (px + dx) * 0.5, (py + dy) * 0.5 - 6);
      }
    }

    // B. Tanjiro Normalized Aim Unit Vector (cyan)
    this.drawArrow(ctx, px, py, px + tel.aim_dir[0] * 54, py + tel.aim_dir[1] * 54, '#38bdf8', 2.0);
    ctx.fillStyle = '#7dd3fc';
    ctx.textAlign = 'left';
    ctx.fillText('a_hat', px + tel.aim_dir[0] * 58, py + tel.aim_dir[1] * 58);

    // C. Tanjiro Velocity Vector v (emerald)
    if (tel.player_speed > 2) {
      const vx = tel.player_vel[0] * 0.55;
      const vy = tel.player_vel[1] * 0.55;
      this.drawArrow(ctx, px, py, px + vx, py + vy, '#4ade80', 2.4);
      ctx.fillStyle = '#86efac';
      ctx.fillText(`v (${tel.player_speed.toFixed(0)})`, px + vx + 5, py + vy);
    }

    // D. Active Wall Collision Normal n & Slide Vector v_slide (slide_along_wall)
    if (tel.wall_contact_active) {
      const nx = tel.last_wall_normal[0] * 42;
      const ny = tel.last_wall_normal[1] * 42;
      this.drawArrow(ctx, px, py, px + nx, py + ny, '#fbbf24', 2.2);
      ctx.fillStyle = '#fde68a';
      ctx.fillText('n', px + nx + 4, py + ny);

      const sx = tel.last_wall_slide[0] * 0.6;
      const sy = tel.last_wall_slide[1] * 0.6;
      if (Math.hypot(sx, sy) > 2) {
        this.drawArrow(ctx, px, py, px + sx, py + sy, '#a3e635', 2.2);
        ctx.fillStyle = '#d9f99d';
        ctx.fillText('v_slide', px + sx + 4, py + sy);
      }
    }

    ctx.restore();
  }

  drawArrow(ctx, x0, y0, x1, y1, color, width = 2) {
    const dx = x1 - x0;
    const dy = y1 - y0;
    const len = Math.hypot(dx, dy);
    if (len < 2) return;
    const ang = Math.atan2(dy, dx);
    const head = Math.min(8, len * 0.35);

    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = width;
    ctx.beginPath();
    ctx.moveTo(x0, y0);
    ctx.lineTo(x1, y1);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x1 - head * Math.cos(ang - 0.45), y1 - head * Math.sin(ang - 0.45));
    ctx.lineTo(x1 - head * Math.cos(ang + 0.45), y1 - head * Math.sin(ang + 0.45));
    ctx.closePath();
    ctx.fill();
  }

  createProgram(vsSrc, fsSrc) {
    const gl = this.gl;
    const vs = this.compileShader(gl.VERTEX_SHADER, vsSrc);
    const fs = this.compileShader(gl.FRAGMENT_SHADER, fsSrc);
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      throw new Error('Shader link error: ' + gl.getProgramInfoLog(prog));
    }
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    return prog;
  }

  compileShader(type, src) {
    const gl = this.gl;
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      throw new Error('Shader compile error: ' + gl.getShaderInfoLog(sh));
    }
    return sh;
  }

  createTexture(w, h, filter) {
    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    return tex;
  }

  cacheUniforms() {
    const gl = this.gl;
    this.blitUniforms.u_tex = gl.getUniformLocation(this.blitProg, 'u_tex');

    const gwu = [
      'u_ground', 'u_tileMap', 'u_camPos', 'u_viewSize', 'u_worldSize',
      'u_dawnProgress', 'u_weatherRain', 'u_time', 'u_lightningAmt', 'u_lightningColor',
    ];
    for (const name of gwu) {
      this.groundWaterUniforms[name] = gl.getUniformLocation(this.groundWaterProg, name);
    }

    this.bloodUniforms.u_camPos = gl.getUniformLocation(this.bloodProg, 'u_camPos');
    this.bloodUniforms.u_viewSize = gl.getUniformLocation(this.bloodProg, 'u_viewSize');

    const lu = [
      'u_scene', 'u_occluder', 'u_camPos', 'u_viewSize', 'u_worldSize',
      'u_dawnProgress', 'u_weatherRain', 'u_time', 'u_lightningAmt', 'u_lightningColor',
      'u_lightCount', 'u_lightPosRad', 'u_lightColor',
    ];
    for (const name of lu) {
      this.lightUniforms[name] = gl.getUniformLocation(this.lightProg, name);
    }

    const pu = [
      'u_litScene', 'u_emissive', 'u_occluder', 'u_texelSize',
      'u_camPos', 'u_viewSize', 'u_worldSize', 'u_dawnProgress',
      'u_hitFlash', 'u_cinematicGrade', 'u_camZoom', 'u_time',
      'u_focusedSense', 'u_playerUv', 'u_weatherFog', 'u_weatherRain',
      'u_lightningAmt', 'u_lightningColor',
    ];
    for (const name of pu) {
      this.postUniforms[name] = gl.getUniformLocation(this.postProg, name);
    }
  }
}
