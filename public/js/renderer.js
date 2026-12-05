// Multi-Pass WebGL2 Pixel-Art Renderer for Demon Slayer Counterfeit 2.0
// Architecture:
// - 8x8 Chunk-Cached Seamless World (128x128 tiles = 2048x2048px) with Visual Frustum Culling (+32px)
// - 3-Layer Top-Down Parallax: Layer 1 (0.85x Frozen Lake sky reflection & mist), Layer 2 (1.0x gameplay + fading roofs), Layer 3 (1.22x canopies & fireflies/petals)
// - Fixed-Capacity 1024-Slot WebGL2 Instanced Ring Buffer for 10-Minute (600s) Persistent Blood Splatter Decals (zero per-frame heap allocations)
// - 2D Raycasted Shadows (128x128 occluder), Readable Moonlight Night -> Volumetric Dawn Sunbeams, Zero Full-Screen Red Damage Flash
// - Orbiting Rotating Aim Arrow, Enemy Overhead HP + Posture Bars, Real-Time Minimap & V-Key Vector Debug Telemetry

import { TILE_SIZE, ENTITY_SPRITE_SIZE } from './assets.js';

export const VIEW_W = 480;
export const VIEW_H = 270;

const CHUNK_PX = 256; // 16 tiles * 16 px
const BLOOD_MAX_SLOTS = 1024;
const BLOOD_STRIDE = 8; // [x, y, dirX, dirY, scale, variant, createdAt, active]
const BLOOD_LIFETIME_SEC = 600.0; // 10 full minutes
const BLOOD_FADE_START_SEC = 580.0;
const VIS_MARGIN = 32; // 2-tile visual frustum culling safety margin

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
  constructor(displayCanvas, overlayCanvas, assets) {
    this.displayCanvas = displayCanvas;
    this.overlayCanvas = overlayCanvas;
    this.assets = assets;

    this.displayCanvas.width = VIEW_W;
    this.displayCanvas.height = VIEW_H;
    this.overlayCanvas.width = VIEW_W * 2;
    this.overlayCanvas.height = VIEW_H * 2;
    this.ovCtx = this.overlayCanvas.getContext('2d');

    // Offscreen crisp 480x270 buffers:
    // 1. groundCanvas: Layer 1 (0.85x sky reflection) + visible 1.0x ground chunks + ice shimmer
    this.groundCanvas = document.createElement('canvas');
    this.groundCanvas.width = VIEW_W;
    this.groundCanvas.height = VIEW_H;
    this.groundCtx = this.groundCanvas.getContext('2d');
    this.groundCtx.imageSmoothingEnabled = false;

    // 2. entitiesCanvas: Y-sorted characters/demons/lanterns/torii + fading roofs + Layer 3 (1.22x) canopies
    this.entitiesCanvas = document.createElement('canvas');
    this.entitiesCanvas.width = VIEW_W;
    this.entitiesCanvas.height = VIEW_H;
    this.entitiesCtx = this.entitiesCanvas.getContext('2d');
    this.entitiesCtx.imageSmoothingEnabled = false;

    // 3. emissiveCanvas: Bloom mask (lantern glows, slashes, Opening Threads, fireflies, demon eyes)
    this.emissiveCanvas = document.createElement('canvas');
    this.emissiveCanvas.width = VIEW_W;
    this.emissiveCanvas.height = VIEW_H;
    this.emissiveCtx = this.emissiveCanvas.getContext('2d');
    this.emissiveCtx.imageSmoothingEnabled = false;

    // Chunked world cache (8x8 canvases of 256x256 px each)
    this.chunks = [];
    this.chunksX = 8;
    this.chunksY = 8;
    this.mapData = null;

    // Layer 1 (0.85x) pre-rendered tileable sky/water reflection textures (night & dawn)
    this.skyReflectNight = this.buildSkyReflectionCanvas(false);
    this.skyReflectDawn = this.buildSkyReflectionCanvas(true);

    // Pre-rendered static 128x128 minimap terrain base
    this.minimapBase = null;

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
    for (let i = 0; i < 36; i++) {
      const h = ((i * 2654435761) ^ 0x5f3759df) >>> 0;
      this.ambientMotes.push({
        x: h % 2048,
        y: (h >>> 11) % 2048,
        phase: (i * 1.37) % (Math.PI * 2),
        speedX: ((i % 7) - 3) * 3.2 + 4.5,
        speedY: ((i % 5) - 2) * 2.4 + 2.8,
      });
    }

    // Reusable Y-sort draw array (avoids per-frame GC spikes)
    this.drawList = [];

    // WebGL2 state
    this.gl = null;
    this.useWebGL2 = false;
    this.fallbackCtx = null;
    this.showVectors = false;
    this.time = 0;

    // Cached GL handles
    this.fullscreenVao = null;
    this.bloodVao = null;
    this.bloodVbo = null;
    this.blitProg = null;
    this.bloodProg = null;
    this.lightProg = null;
    this.postProg = null;

    this.groundTex = null;
    this.entitiesTex = null;
    this.emissiveTex = null;
    this.occluderTex = null;
    this.sceneTex = null;
    this.sceneFbo = null;
    this.litTex = null;
    this.litFbo = null;

    this.blitUniforms = {};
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

      const [lightFrag, postFrag, bloodVert, bloodFrag] = await Promise.all([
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

      // Offscreen WebGL textures & FBOs
      this.groundTex = this.createTexture(VIEW_W, VIEW_H, gl.NEAREST);
      this.entitiesTex = this.createTexture(VIEW_W, VIEW_H, gl.NEAREST);
      this.emissiveTex = this.createTexture(VIEW_W, VIEW_H, gl.LINEAR);
      this.sceneTex = this.createTexture(VIEW_W, VIEW_H, gl.NEAREST);
      this.litTex = this.createTexture(VIEW_W, VIEW_H, gl.NEAREST);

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
    const chunkTiles = mapInit.chunk_tiles || 16;
    this.chunksX = Math.ceil(mapInit.width / chunkTiles);
    this.chunksY = Math.ceil(mapInit.height / chunkTiles);
    this.chunks = new Array(this.chunksX * this.chunksY);

    // Helper to check if a wall tile belongs to an enterable building perimeter
    const isBuildingWall = (tx, ty) => {
      const wx = tx * TILE_SIZE + 8;
      const wy = ty * TILE_SIZE + 8;
      for (const b of mapInit.buildings || []) {
        if (wx >= b.roof_x && wx < b.roof_x + b.roof_w && wy >= b.roof_y && wy < b.roof_y + b.roof_h) {
          return true;
        }
      }
      return false;
    };

    // 1. Pre-render 8x8 static ground chunks (256x256 px each) ONCE!
    // Note: Tile 2 (Frozen Lake) stays semi-translucent so Layer 1 (0.85x) sky reflection gleams underneath!
    for (let cy = 0; cy < this.chunksY; cy++) {
      for (let cx = 0; cx < this.chunksX; cx++) {
        const cCanvas = document.createElement('canvas');
        cCanvas.width = chunkTiles * TILE_SIZE;
        cCanvas.height = chunkTiles * TILE_SIZE;
        const ctx = cCanvas.getContext('2d');
        ctx.imageSmoothingEnabled = false;

        for (let ly = 0; ly < chunkTiles; ly++) {
          const ty = cy * chunkTiles + ly;
          if (ty >= mapInit.height) continue;
          for (let lx = 0; lx < chunkTiles; lx++) {
            const tx = cx * chunkTiles + lx;
            if (tx >= mapInit.width) continue;

            const tile = mapInit.tiles[ty * mapInit.width + tx];
            const px = lx * TILE_SIZE;
            const py = ly * TILE_SIZE;

            if (tile === 1 && isBuildingWall(tx, ty)) {
              // Aged cedar & plaster hut/shrine wall timber
              ctx.fillStyle = '#2d231c';
              ctx.fillRect(px, py, 16, 16);
              ctx.fillStyle = '#4a382b';
              ctx.fillRect(px + 1, py + 1, 14, 14);
              ctx.fillStyle = '#735a45';
              ctx.fillRect(px + 2, py + 2, 12, 3);
              ctx.fillStyle = '#211914';
              ctx.fillRect(px, py + 13, 16, 3);
              ctx.fillRect(px + 7, py + 2, 2, 12);
            } else {
              this.assets.drawFrame(ctx, 'tileset_forest', tile, px, py);
            }

            // Deterministic forest micro-details (fallen wisteria petals, grass tufts, ice shore rim)
            const hash = ((tx * 73856093) ^ (ty * 19349663)) >>> 0;
            if (tile === 0 && hash % 6 === 0) {
              ctx.fillStyle = hash % 18 === 0 ? '#a78bfa' : '#2f5744';
              ctx.fillRect(px + (hash % 12) + 2, py + ((hash >>> 4) % 12) + 2, 2, 1);
            } else if (tile === 4 && hash % 5 === 0) {
              ctx.fillStyle = '#4c3e32';
              ctx.fillRect(px + (hash % 11) + 2, py + ((hash >>> 5) % 11) + 2, 2, 2);
            } else if (tile === 2) {
              // Crisp frosted shoreline edge next to non-ice tiles
              if (ty > 0 && mapInit.tiles[(ty - 1) * mapInit.width + tx] !== 2) {
                ctx.fillStyle = 'rgba(204, 240, 255, 0.55)';
                ctx.fillRect(px, py, 16, 2);
              }
              if (tx > 0 && mapInit.tiles[ty * mapInit.width + (tx - 1)] !== 2) {
                ctx.fillStyle = 'rgba(182, 232, 255, 0.45)';
                ctx.fillRect(px, py, 2, 16);
              }
            }
          }
        }

        this.chunks[cy * this.chunksX + cx] = cCanvas;
      }
    }

    // 2. Build static 128x128 Minimap base canvas (1px per tile)
    this.buildMinimapBase(mapInit);

    // 3. Upload 128x128 solid wall occluder texture for WebGL2 2D Raycasted Shadows & Sunbeams
    if (this.useWebGL2 && this.gl) {
      const gl = this.gl;
      if (this.occluderTex) gl.deleteTexture(this.occluderTex);
      const occBytes = new Uint8Array(mapInit.width * mapInit.height * 4);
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
    }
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
      let r = 28;
      let g = 40;
      let b = 33;
      if (t === 1) {
        r = 14; g = 20; b = 17; // Solid trees / cliff walls
      } else if (t === 2) {
        r = 62; g = 132; b = 168; // Frozen Lake
      } else if (t === 4) {
        r = 79; g = 64; b = 49; // Dirt trails
      } else if (t === 5) {
        r = 138; g = 98; b = 60; // Wooden building interior
      }
      const off = i * 4;
      d[off + 0] = r;
      d[off + 1] = g;
      d[off + 2] = b;
      d[off + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);

    // Highlight building footprints
    ctx.fillStyle = '#a67b4d';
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

  render(state, mouseScreen, dt) {
    if (!state || !this.mapData) return;
    if (!state.paused) {
      this.time += dt;
    }

    // Ingest any new blood splatter decals emitted by WASM this frame
    if (state.blood_events && state.blood_events.length > 0) {
      this.pushBloodEvents(state.blood_events);
    }

    const camX = Math.round(state.cam_x + state.shake_x);
    const camY = Math.round(state.cam_y + state.shake_y);

    const gCtx = this.groundCtx;
    const sCtx = this.entitiesCtx;
    const eCtx = this.emissiveCtx;

    gCtx.clearRect(0, 0, VIEW_W, VIEW_H);
    sCtx.clearRect(0, 0, VIEW_W, VIEW_H);
    eCtx.clearRect(0, 0, VIEW_W, VIEW_H);

    // =========================================================================
    // LAYER 1 (0.85x PARALLAX): Reflective Sky/Moonlight Water beneath Frozen Lake + Low Mist
    // =========================================================================
    this.drawLayer1Parallax(gCtx, camX, camY, state.dawn_progress);

    // =========================================================================
    // LAYER 2A (1.0x GROUND): Frustum-Culled 8x8 Chunk Blitting + Ice Specular
    // =========================================================================
    const minCx = Math.max(0, Math.floor((camX - VIS_MARGIN) / CHUNK_PX));
    const maxCx = Math.min(this.chunksX - 1, Math.floor((camX + VIEW_W + VIS_MARGIN) / CHUNK_PX));
    const minCy = Math.max(0, Math.floor((camY - VIS_MARGIN) / CHUNK_PX));
    const maxCy = Math.min(this.chunksY - 1, Math.floor((camY + VIEW_H + VIS_MARGIN) / CHUNK_PX));

    for (let cy = minCy; cy <= maxCy; cy++) {
      for (let cx = minCx; cx <= maxCx; cx++) {
        const chunkCanvas = this.chunks[cy * this.chunksX + cx];
        if (!chunkCanvas) continue;
        const dx = cx * CHUNK_PX - camX;
        const dy = cy * CHUNK_PX - camY;
        gCtx.drawImage(chunkCanvas, dx, dy);
      }
    }

    // Subtle animated ice glints on visible Tile 2 Frozen Lake tiles + low drifting mist
    this.drawAnimatedEnvironment(gCtx, eCtx, camX, camY, state.dawn_progress);

    // =========================================================================
    // LAYER 2B (1.0x GAMEPLAY ENTITIES): Hazards, Herbs, Stealth Thread, Demons, Teoni, Tanjiro, Roofs
    // =========================================================================
    // Teoni Subterranean Arm Grab & Crushing Slam Ground Hazard Circles
    this.drawHazards(sCtx, eCtx, state.hazards || [], camX, camY);

    // Stealth Red Thread Curved Corridor (regular unaware demons only!)
    this.drawStealthThread(sCtx, eCtx, state.stealth_thread, camX, camY);

    // Ground rings
    for (let i = 0; i < state.rings.length; i++) {
      const r = state.rings[i];
      const rx = r.pos.x - camX;
      const ry = r.pos.y - camY;
      const alpha = Math.max(0, Math.min(1, r.life / r.max_life));
      eCtx.strokeStyle = `rgba(${r.color[0]},${r.color[1]},${r.color[2]},${alpha.toFixed(2)})`;
      eCtx.lineWidth = 2.5;
      eCtx.beginPath();
      eCtx.arc(rx, ry, Math.max(1, r.radius), 0, Math.PI * 2);
      eCtx.stroke();
    }

    // Dash afterimages
    for (let i = 0; i < state.afterimages.length; i++) {
      const a = state.afterimages[i];
      const sx = Math.round(a.pos.x - camX - ENTITY_SPRITE_SIZE * 0.5);
      const sy = Math.round(a.pos.y - camY - ENTITY_SPRITE_SIZE + 8);
      eCtx.save();
      eCtx.globalAlpha = Math.max(0, a.alpha * 0.65);
      eCtx.fillStyle = a.is_fire ? '#ff7b29' : '#44d4ff';
      eCtx.fillRect(sx + 10, sy + 7, 12, 22);
      eCtx.restore();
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

    // Y-Sorted Draw List: Torii Gate, Frustum-Culled Lanterns, Demons, Tanjiro
    this.drawList.length = 0;
    if (this.mapData.torii) {
      const tx = this.mapData.torii[0];
      const ty = this.mapData.torii[1];
      if (tx >= camX - 64 && tx <= camX + VIEW_W + 64 && ty >= camY - 64 && ty <= camY + VIEW_H + 64) {
        this.drawList.push({ y: ty + 6, type: 'torii', x: tx, data: null });
      }
    }
    const lanterns = this.mapData.lanterns || [];
    for (let i = 0; i < lanterns.length; i++) {
      const l = lanterns[i];
      if (l.x < camX - VIS_MARGIN || l.x > camX + VIEW_W + VIS_MARGIN || l.y < camY - VIS_MARGIN || l.y > camY + VIEW_H + VIS_MARGIN) {
        continue;
      }
      this.drawList.push({ y: l.y, type: 'lantern', x: l.x, data: l });
    }
    for (let i = 0; i < state.demons.length; i++) {
      const d = state.demons[i];
      this.drawList.push({ y: d.y, type: 'demon', x: d.x, data: d });
    }
    this.drawList.push({ y: state.player_y, type: 'player', x: state.player_x, data: null });
    this.drawList.sort((a, b) => a.y - b.y);

    const lanternFrame = Math.floor(this.time * 7) % 3;
    for (let i = 0; i < this.drawList.length; i++) {
      const item = this.drawList[i];
      if (item.type === 'torii') {
        const tx = Math.round(item.x - camX - 48);
        const ty = Math.round(item.y - camY - 48);
        this.assets.drawFrame(sCtx, 'torii_gate', 0, tx, ty);
      } else if (item.type === 'lantern') {
        const lx = Math.round(item.x - camX - 8);
        const ly = Math.round(item.y - camY - 18);
        const isWisteria = item.data.kind === 1;
        this.assets.drawFrame(sCtx, isWisteria ? 'wisteria_lantern' : 'stone_lantern', lanternFrame, lx, ly);
        // Emissive glow core
        eCtx.fillStyle = isWisteria ? '#9f7aea' : '#ff9933';
        eCtx.fillRect(lx + 5, ly + 6, 6, 5);
        eCtx.fillStyle = isWisteria ? '#e9d8fd' : '#fff0b3';
        eCtx.fillRect(lx + 7, ly + 7, 2, 3);
      } else if (item.type === 'demon') {
        this.drawDemon(sCtx, eCtx, item.data, camX, camY);
      } else {
        this.drawPlayer(sCtx, eCtx, state, camX, camY);
      }
    }

    // Tenth Form: Constant Flux orbiting aura
    if (state.constant_flux_timer > 0) {
      const px = state.player_x - camX;
      const py = state.player_y - camY - 6;
      for (let seg = 0; seg < 14; seg++) {
        const ang = state.constant_flux_angle - seg * 0.24;
        const rad = 46 + Math.sin(this.time * 9 + seg * 0.5) * 6;
        const sx = px + Math.cos(ang) * rad;
        const sy = py + Math.sin(ang) * rad;
        const sz = Math.max(2, 7 - seg * 0.35);
        eCtx.fillStyle = seg === 0 ? '#eee4cf' : seg < 5 ? '#7cf0ff' : '#1ea6ff';
        eCtx.fillRect(Math.round(sx - sz * 0.5), Math.round(sy - sz * 0.5), Math.round(sz), Math.round(sz));
      }
    }

    // Red Opening Thread (Posture-Broken Execution Window!)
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
        const pulse = 0.76 + 0.24 * Math.sin(this.time * 24);
        eCtx.save();
        eCtx.strokeStyle = isBroken
          ? `rgba(255, 58, 86, ${pulse})`
          : inRange
            ? `rgba(255, 245, 175, ${pulse})`
            : `rgba(215, 248, 255, ${pulse * 0.88})`;
        eCtx.lineWidth = isBroken ? 2.2 : inRange ? 1.8 : 1.1;
        eCtx.beginPath();
        eCtx.moveTo(pBladeX, pBladeY);
        const mx = (pBladeX + dx) * 0.5;
        const my = (pBladeY + dy) * 0.5 - 3 * Math.sin(this.time * 18);
        eCtx.quadraticCurveTo(mx, my, dx, dy);
        eCtx.stroke();

        // Glowing crimson execution node on neck
        eCtx.strokeStyle = isBroken ? '#ff3858' : inRange ? '#ffe57f' : '#eee4cf';
        eCtx.lineWidth = isBroken ? 1.8 : 1.2;
        eCtx.beginPath();
        eCtx.arc(dx, dy, (isBroken ? 8 : 6) + Math.sin(this.time * 18) * 1.5, 0, Math.PI * 2);
        eCtx.stroke();
        eCtx.restore();
      }
    }

    // Slash Arcs & Projectiles
    for (let i = 0; i < state.slashes.length; i++) {
      this.drawSlashArc(sCtx, eCtx, state.slashes[i], camX, camY);
    }
    for (let i = 0; i < state.projectiles.length; i++) {
      const p = state.projectiles[i];
      const px = p[0] - camX;
      const py = p[1] - camY;
      const ang = Math.atan2(p[3], p[2]);
      const isFire = p[4] >= 1.5;
      eCtx.save();
      eCtx.translate(px, py);
      eCtx.rotate(ang);
      eCtx.strokeStyle = isFire ? '#ff8c2b' : '#44e0ff';
      eCtx.lineWidth = 3.5;
      eCtx.beginPath();
      eCtx.arc(-4, 0, 11, -0.9, 0.9);
      eCtx.stroke();
      eCtx.strokeStyle = '#eee4cf';
      eCtx.lineWidth = 1.4;
      eCtx.beginPath();
      eCtx.arc(-3, 0, 11, -0.7, 0.7);
      eCtx.stroke();
      eCtx.restore();
    }

    // World Particles
    for (let i = 0; i < state.particles.length; i++) {
      const p = state.particles[i];
      const px = Math.round(p.pos.x - camX);
      const py = Math.round(p.pos.y - camY);
      if (px < -4 || px > VIEW_W + 4 || py < -4 || py > VIEW_H + 4) continue;
      const alpha = Math.max(0, Math.min(1, p.life / p.max_life));
      const col = `rgba(${p.color[0]},${p.color[1]},${p.color[2]},${(alpha * (p.color[3] / 255)).toFixed(2)})`;
      const sz = Math.max(1, Math.round(p.size));
      if (p.emissive) {
        eCtx.fillStyle = col;
        eCtx.fillRect(px, py, sz, sz);
      } else {
        sCtx.fillStyle = col;
        sCtx.fillRect(px, py, sz, sz);
      }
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
      this.renderWebGL2(state, camX, camY);
    } else {
      this.renderFallback2D(state, camX, camY);
    }

    // =========================================================================
    // PASS 3: CRISP HI-RES OVERLAY (Orbiting Aim Arrow, Scent Wisps, Combat Text, V-Key Vectors)
    // =========================================================================
    this.renderOverlay(state, camX, camY, mouseScreen);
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
      const rx = Math.round(b.roof_x - camX) - 3;
      const ry = Math.round(b.roof_y - camY) - 6;
      const rw = Math.round(b.roof_w) + 6;
      const rh = Math.round(b.roof_h) + 4;

      sCtx.save();
      sCtx.globalAlpha = Math.max(0.08, Math.min(1.0, alpha));

      // Ground eaves drop shadow
      sCtx.fillStyle = '#090b10';
      sCtx.fillRect(rx - 1, ry + rh, rw + 2, 4);

      // Tile Kawara roof shingles across roof footprint
      const cols = Math.ceil(rw / 16);
      const rows = Math.ceil(rh / 16);
      sCtx.beginPath();
      sCtx.rect(rx, ry, rw, rh);
      sCtx.clip();
      for (let ty = 0; ty < rows; ty++) {
        for (let tx = 0; tx < cols; tx++) {
          this.assets.drawFrame(sCtx, 'building_roof', 0, rx + tx * 16, ry + ty * 16);
        }
      }

      // Pitched dark-cedar center ridge beam + gable fascia trim
      const midY = Math.round(ry + rh * 0.5) - 2;
      sCtx.fillStyle = '#181a24';
      sCtx.fillRect(rx, midY - 1, rw, 6);
      sCtx.fillStyle = '#5c667a';
      sCtx.fillRect(rx + 2, midY, rw - 4, 2);
      sCtx.fillStyle = '#c79a4b'; // Brass roof ridge endcaps
      sCtx.fillRect(rx + 2, midY - 1, 4, 4);
      sCtx.fillRect(rx + rw - 6, midY - 1, 4, 4);

      // Crisp dark eaves perimeter border
      sCtx.strokeStyle = '#12151f';
      sCtx.lineWidth = 2;
      sCtx.strokeRect(rx + 1, ry + 1, rw - 2, rh - 2);
      sCtx.restore();
    }
  }

  drawLayer3Parallax(sCtx, eCtx, state, camX, camY) {
    // 1. Elevated pine & wisteria tree canopies moving at exact 1.22x camera parallax!
    const camCx = camX + VIEW_W * 0.5;
    const camCy = camY + VIEW_H * 0.5;
    const pSx = state.player_x - camX;
    const pSy = state.player_y - camY - 8;

    const canopies = this.mapData.canopies || [];
    for (let i = 0; i < canopies.length; i++) {
      const c = canopies[i];
      // Exact 1.22x camera scroll derivative while staying anchored near world trees!
      const sx = (c.x - camCx) * 1.22 + VIEW_W * 0.5;
      const sy = (c.y - camCy) * 1.22 + VIEW_H * 0.5;
      if (sx < -44 || sx > VIEW_W + 44 || sy < -44 || sy > VIEW_H + 44) continue;

      const distToPlayer = Math.hypot(sx - pSx, sy - pSy);
      const canopyAlpha = distToPlayer < 40 ? 0.36 : 0.84;

      sCtx.save();
      sCtx.globalAlpha = canopyAlpha;
      this.assets.drawFrame(sCtx, 'canopy_parallax', c.kind === 1 ? 1 : 0, Math.round(sx - 32), Math.round(sy - 32));
      sCtx.restore();
    }

    // 2. Foreground ambient fireflies (night) -> drifting golden dust & wisteria petals (dawn) at 1.22x parallax
    const dawn = state.dawn_progress;
    for (let i = 0; i < this.ambientMotes.length; i++) {
      const m = this.ambientMotes[i];
      const wx = (((m.x + this.time * m.speedX) % 2048) + 2048) % 2048;
      const wy = (((m.y + this.time * m.speedY) % 2048) + 2048) % 2048;
      const sx = (wx - camCx) * 1.22 + VIEW_W * 0.5;
      const sy = (wy - camCy) * 1.22 + VIEW_H * 0.5;
      if (sx < -4 || sx > VIEW_W + 4 || sy < -4 || sy > VIEW_H + 4) continue;

      const pulse = 0.45 + 0.55 * Math.sin(this.time * 4.2 + m.phase);
      const rx = Math.round(sx);
      const ry = Math.round(sy);
      if (dawn < 0.55) {
        // Moonlit forest fireflies (emissive glow)
        const a = (pulse * (1.0 - dawn * 1.4)).toFixed(2);
        eCtx.fillStyle = i % 3 === 0 ? `rgba(196, 181, 253, ${a})` : `rgba(190, 245, 130, ${a})`;
        eCtx.fillRect(rx, ry, 2, 2);
      } else {
        // Sunlit golden dust motes & wisteria petals
        const a = (pulse * 0.85).toFixed(2);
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

  drawPlayer(sCtx, eCtx, state, camX, camY) {
    const dx = Math.round(state.player_x - camX - ENTITY_SPRITE_SIZE * 0.5);
    const dy = Math.round(state.player_y - camY - ENTITY_SPRITE_SIZE + 8);

    const dirKeys = ['tanjiro_walk_down', 'tanjiro_walk_up', 'tanjiro_walk_left', 'tanjiro_walk_right'];
    const key = dirKeys[state.player_facing] || 'tanjiro_walk_down';
    const frame = state.player_moving ? Math.floor(state.player_anim) % 4 : 0;

    // Brief i-frame blink
    const blink = state.iframe_timer > 0 && state.dash_timer <= 0 && Math.floor(this.time * 24) % 2 === 0;
    if (!blink) {
      this.assets.drawFrame(sCtx, key, frame, dx, dy);
    }

    // Crisp character-only hit-flash (NO full-screen red flash!)
    if (state.hurt_flash > 0) {
      sCtx.fillStyle = 'rgba(255, 232, 214, 0.85)';
      sCtx.fillRect(dx + 10, dy + 6, 12, 22);
      eCtx.fillStyle = 'rgba(235, 94, 103, 0.55)';
      eCtx.fillRect(dx + 10, dy + 6, 12, 22);
    }

    // Held Nichirin Blade aligned with normalized 360-degree aim vector (or raised guard stance!)
    const cx = state.player_x - camX;
    const cy = state.player_y - camY - 7;
    const ang = Math.atan2(state.aim_y, state.aim_x);
    const isFire = state.hinokami_timer > 0;
    const isWater = state.flowing_dance_timer > 0 || state.constant_flux_timer > 0;

    if (state.parry_active || state.guarding) {
      // Defensive raised blade arc across guard direction
      sCtx.save();
      sCtx.translate(cx, cy);
      sCtx.rotate(ang);
      sCtx.fillStyle = state.parry_active ? '#ffd166' : '#c79a4b';
      sCtx.fillRect(9, -8, 2, 16);
      sCtx.fillStyle = '#eee4cf';
      sCtx.fillRect(10, -7, 1, 14);
      sCtx.restore();

      eCtx.save();
      eCtx.translate(cx, cy);
      eCtx.rotate(ang);
      eCtx.strokeStyle = state.parry_active ? 'rgba(255, 232, 130, 0.95)' : 'rgba(199, 154, 75, 0.45)';
      eCtx.lineWidth = state.parry_active ? 2.4 : 1.4;
      eCtx.beginPath();
      eCtx.arc(0, 0, 12, -0.85, 0.85);
      eCtx.stroke();
      eCtx.restore();
    } else {
      sCtx.save();
      sCtx.translate(cx, cy);
      sCtx.rotate(ang);
      sCtx.fillStyle = '#c4a464';
      sCtx.fillRect(4, -1, 3, 2);
      sCtx.fillStyle = isFire ? '#ff9933' : '#1b2330';
      sCtx.fillRect(7, -1, 12, 2);
      sCtx.fillStyle = isFire ? '#fff0a6' : '#a8c7e0';
      sCtx.fillRect(8, -1, 11, 1);
      sCtx.restore();

      if (isFire || isWater) {
        eCtx.save();
        eCtx.translate(cx, cy);
        eCtx.rotate(ang);
        eCtx.fillStyle = isFire ? '#ff7b29' : '#44d4ff';
        eCtx.fillRect(7, -1, 12, 2);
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

    // Soft translucent corridor floor guide showing safe stealth zone
    sCtx.save();
    sCtx.strokeStyle = 'rgba(185, 32, 54, 0.18)';
    sCtx.lineWidth = Math.max(10, thread.corridor_width * 1.1);
    sCtx.lineCap = 'round';
    sCtx.lineJoin = 'round';
    sCtx.beginPath();
    sCtx.moveTo(pts[0][0] - camX, pts[0][1] - camY);
    for (let i = 1; i < pts.length; i++) {
      sCtx.lineTo(pts[i][0] - camX, pts[i][1] - camY);
    }
    sCtx.stroke();
    sCtx.restore();

    // Glowing taut Crimson Red Thread (Sukima no Ito stealth path!)
    const pulse = 0.72 + 0.28 * Math.sin(this.time * 14);
    eCtx.save();
    eCtx.strokeStyle = thread.in_kill_range
      ? `rgba(255, 224, 130, ${pulse})`
      : `rgba(255, 42, 74, ${pulse})`;
    eCtx.lineWidth = thread.in_kill_range ? 2.2 : 1.5;
    eCtx.beginPath();
    eCtx.moveTo(pts[0][0] - camX, pts[0][1] - camY - 4);
    for (let i = 1; i < pts.length; i++) {
      eCtx.lineTo(pts[i][0] - camX, pts[i][1] - camY - 4);
    }
    eCtx.stroke();
    eCtx.restore();
  }

  drawDemon(sCtx, eCtx, d, camX, camY) {
    const isBoss = d.kind === 3;
    const spriteSize = isBoss ? 48 : ENTITY_SPRITE_SIZE;
    const dx = Math.round(d.x - camX - spriteSize * 0.5);
    const dy = Math.round(d.y - camY - spriteSize + (isBoss ? 10 : 8));
    if (dx < -54 || dx > VIEW_W + 54 || dy < -54 || dy > VIEW_H + 54) return;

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

    // Windup ring before strike
    if (d.ai_state === 3) {
      eCtx.strokeStyle = isBoss ? 'rgba(255, 72, 95, 0.92)' : 'rgba(255, 55, 80, 0.78)';
      eCtx.lineWidth = isBoss ? 2.0 : 1.3;
      eCtx.beginPath();
      eCtx.arc(d.x - camX, d.y - camY - (isBoss ? 14 : 6), isBoss ? 22 : 13, 0, Math.PI * 2);
      eCtx.stroke();
    }

    // Hurt / Burn / Slow feedback
    if (d.hurt_flash > 0) {
      eCtx.fillStyle = 'rgba(248, 240, 224, 0.85)';
      eCtx.fillRect(dx + 8, dy + 6, spriteSize - 16, spriteSize - 12);
    } else if (d.burning) {
      eCtx.fillStyle = 'rgba(255, 115, 35, 0.65)';
      eCtx.fillRect(dx + 11, dy + 8, spriteSize - 22, spriteSize - 18);
    } else if (d.slowed) {
      eCtx.fillStyle = 'rgba(85, 205, 255, 0.45)';
      eCtx.fillRect(dx + 9, dy + spriteSize - 10, spriteSize - 18, 6);
    }

    // Glowing Demon Eyes in emissive pass
    if (isBoss) {
      eCtx.fillStyle = '#ff2442';
      eCtx.fillRect(dx + 20, dy + 14, 3, 2);
      eCtx.fillRect(dx + 25, dy + 14, 3, 2);
    } else {
      const eyeY = d.kind === 2 ? dy + 7 : dy + 11;
      eCtx.fillStyle = d.kind === 1 ? '#ffae00' : '#ff2442';
      eCtx.fillRect(dx + 12, eyeY, 2, 2);
      eCtx.fillRect(dx + 18, eyeY, 2, 2);
    }

    // NIGHT-ONLY 0.3s TELEGRAPH GLINT (Section 5.2 — crisp red/white eye/claw starburst strictly at night!)
    if (d.telegraph_glint) {
      const gx = Math.round(d.x - camX + d.dir_x * (isBoss ? 14 : 8));
      const gy = Math.round(d.y - camY - (isBoss ? 22 : 12));
      eCtx.fillStyle = '#ff2a4b';
      eCtx.fillRect(gx - 9, gy - 1, 18, 2);
      eCtx.fillRect(gx - 1, gy - 9, 2, 18);
      eCtx.fillRect(gx - 4, gy - 4, 8, 8);
      eCtx.fillStyle = '#fff5e4';
      eCtx.fillRect(gx - 6, gy, 12, 1);
      eCtx.fillRect(gx, gy - 6, 1, 12);
      eCtx.fillRect(gx - 2, gy - 2, 4, 4);

      sCtx.fillStyle = '#fff5e4';
      sCtx.fillRect(gx - 2, gy - 2, 4, 4);
    }

    // Vivid red `!` Line-of-Sight alert icon (trainer_can_see)
    if (d.alert_timer > 0 || d.seeing_player) {
      const ax = Math.round(d.x - camX - 2);
      const ay = Math.round(dy - 14 + Math.sin(this.time * 16) * 1.2);
      sCtx.fillStyle = '#14080e';
      sCtx.fillRect(ax - 1, ay - 1, 6, 13);
      sCtx.fillStyle = '#ff2a4b';
      sCtx.fillRect(ax, ay, 4, 7);
      sCtx.fillRect(ax, ay + 9, 4, 2);
      eCtx.fillStyle = '#ff3858';
      eCtx.fillRect(ax, ay, 4, 7);
      eCtx.fillRect(ax, ay + 9, 4, 2);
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

  drawSlashArc(sCtx, eCtx, s, camX, camY) {
    const cx = s.pos.x - camX;
    const cy = s.pos.y - camY - 6;
    const baseAngle = Math.atan2(s.dir.y, s.dir.x);
    const halfRad = (s.fov_deg * 0.5 * Math.PI) / 180;
    const progress = 1 - s.timer / s.duration;
    const alpha = Math.max(0, 1 - progress * progress);

    const outerColor =
      s.element === 4
        ? `rgba(118, 178, 134, ${alpha})`
        : s.element === 3
          ? `rgba(235, 58, 76, ${alpha})`
          : s.element === 2
            ? `rgba(255, 110, 30, ${alpha})`
            : s.element === 1
              ? `rgba(42, 200, 255, ${alpha})`
              : `rgba(130, 215, 255, ${alpha * 0.9})`;
    const innerColor =
      s.element === 4
        ? `rgba(235, 92, 108, ${alpha})`
        : s.element === 3
          ? `rgba(255, 224, 180, ${alpha})`
          : s.element === 2
            ? `rgba(255, 238, 150, ${alpha})`
            : `rgba(235, 252, 255, ${alpha})`;

    const drawTo = (ctx, widthScale) => {
      ctx.save();
      ctx.translate(cx, cy);
      const sweepDir = s.combo_step === 2 ? -1 : 1;
      const a0 = baseAngle - halfRad * sweepDir;
      const a1 = baseAngle + halfRad * sweepDir;

      ctx.strokeStyle = outerColor;
      ctx.lineWidth = (s.combo_step === 3 ? 11 : 7) * widthScale * (1 - progress * 0.35);
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.arc(0, 0, s.radius * (0.76 + progress * 0.14), Math.min(a0, a1), Math.max(a0, a1));
      ctx.stroke();

      ctx.strokeStyle = innerColor;
      ctx.lineWidth = (s.combo_step === 3 ? 3.5 : 2.2) * widthScale;
      ctx.beginPath();
      ctx.arc(0, 0, s.radius * (0.84 + progress * 0.12), Math.min(a0, a1), Math.max(a0, a1));
      ctx.stroke();
      ctx.restore();
    };

    drawTo(sCtx, 0.85);
    drawTo(eCtx, 1.0);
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

  renderWebGL2(state, camX, camY) {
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
    gl.viewport(0, 0, VIEW_W, VIEW_H);
    gl.disable(gl.BLEND);

    // 0A. Blit Layer 1 + Ground Chunks
    gl.useProgram(this.blitProg);
    gl.bindVertexArray(this.fullscreenVao);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.groundTex);
    gl.uniform1i(this.blitUniforms.u_tex, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 6);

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
    gl.viewport(0, 0, VIEW_W, VIEW_H);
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
    gl.uniform1f(this.lightUniforms.u_time, this.time);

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

    // ---- PASS 2: Emissive Bloom + Volumetric Diagonal Sunbeams + Night-to-Dawn Grading -> Screen ----
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, VIEW_W, VIEW_H);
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

    gl.uniform2f(this.postUniforms.u_texelSize, 1.0 / VIEW_W, 1.0 / VIEW_H);
    gl.uniform2f(this.postUniforms.u_camPos, camX, camY);
    gl.uniform2f(this.postUniforms.u_viewSize, VIEW_W, VIEW_H);
    gl.uniform2f(this.postUniforms.u_worldSize, worldW, worldH);
    gl.uniform1f(this.postUniforms.u_dawnProgress, state.dawn_progress);
    gl.uniform1f(this.postUniforms.u_hitFlash, state.hit_flash);
    gl.uniform1f(this.postUniforms.u_cinematicGrade, state.cinematic_grade || 0.0);
    gl.uniform1f(this.postUniforms.u_camZoom, state.cam_zoom || 1.0);
    gl.uniform1f(this.postUniforms.u_time, this.time);

    gl.drawArrays(gl.TRIANGLES, 0, 6);
  }

  renderFallback2D(state, camX, camY) {
    const ctx = this.fallbackCtx;
    if (!ctx) return;
    ctx.clearRect(0, 0, VIEW_W, VIEW_H);
    ctx.drawImage(this.groundCanvas, 0, 0);

    // Draw visible blood splatter decals from the same 1024-slot ring buffer
    const visibleBlood = this.packVisibleBloodDecals(camX, camY);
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

    ctx.drawImage(this.entitiesCanvas, 0, 0);

    // Readable moonlight -> golden dawn atmospheric tint
    if (state.dawn_progress < 0.85) {
      const nightAlpha = Math.max(0.05, 0.36 * (1 - state.dawn_progress));
      ctx.fillStyle = `rgba(14, 22, 46, ${nightAlpha.toFixed(2)})`;
      ctx.fillRect(0, 0, VIEW_W, VIEW_H);
    }
    if (state.dawn_progress > 0.25) {
      const sunAlpha = (state.dawn_progress - 0.25) * 0.22;
      ctx.fillStyle = `rgba(255, 204, 112, ${sunAlpha.toFixed(2)})`;
      ctx.fillRect(0, 0, VIEW_W, VIEW_H);
    }

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    ctx.drawImage(this.emissiveCanvas, 0, 0);
    ctx.restore();
  }

  renderOverlay(state, camX, camY, mouseScreen) {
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

    // 1. Diegetic Rotating Aim Arrow orbiting Tanjiro along normalized aim vector (or Lock-On target)
    const aimAng = Math.atan2(state.aim_y, state.aim_x);
    const orbitR = 32;
    const arrowX = pSx + state.aim_x * orbitR;
    const arrowY = pSy + state.aim_y * orbitR;
    const arrowCol = state.lock_on_id
      ? '#ffd166'
      : state.hinokami_timer > 0
        ? '#ff8c38'
        : state.rhythm_ready
          ? '#e8c374'
          : '#eee4cf';

    ctx.save();
    ctx.translate(arrowX, arrowY);
    ctx.rotate(aimAng);
    ctx.fillStyle = '#0d0b0a';
    ctx.beginPath();
    ctx.moveTo(10, 0);
    ctx.lineTo(-4, -7);
    ctx.lineTo(-1, 0);
    ctx.lineTo(-4, 7);
    ctx.closePath();
    ctx.fill();

    ctx.fillStyle = arrowCol;
    ctx.beginPath();
    ctx.moveTo(7, 0);
    ctx.lineTo(-2, -4.5);
    ctx.lineTo(0.5, 0);
    ctx.lineTo(-2, 4.5);
    ctx.closePath();
    ctx.fill();
    ctx.restore();

    // 1B. Lock-On Diamond Reticle (Section 5.5)
    if (state.lock_on_id) {
      const target = (state.demons || []).find((d) => d.id === state.lock_on_id);
      if (target) {
        const tx = (target.x - camX) * S;
        const ty = (target.y - camY - (target.kind === 3 ? 20 : 10)) * S;
        const rad = (target.kind === 3 ? 24 : 16) + Math.sin(this.time * 10) * 2;
        ctx.save();
        ctx.translate(tx, ty);
        ctx.strokeStyle = '#0d0b0a';
        ctx.lineWidth = 4;
        ctx.beginPath();
        ctx.moveTo(0, -rad);
        ctx.lineTo(rad, 0);
        ctx.lineTo(0, rad);
        ctx.lineTo(-rad, 0);
        ctx.closePath();
        ctx.stroke();

        ctx.strokeStyle = '#ffd166';
        ctx.lineWidth = 2;
        ctx.stroke();

        ctx.fillStyle = '#eee4cf';
        ctx.fillRect(-2, -2, 4, 4);
        ctx.restore();
      }
    }

    // 1C. Diegetic World Prompts (Herb Heal, Stealth Execute, Posture-Break Execute)
    ctx.font = 'bold 10px Silkscreen, monospace';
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
    if (state.stealth_thread && state.stealth_thread.active && state.stealth_thread.in_kill_range) {
      const sd = (state.demons || []).find((d) => d.id === state.stealth_thread.demon_id);
      if (sd) {
        const sx = Math.round((sd.x - camX) * S);
        const sy = Math.round((sd.y - camY - 28) * S);
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText('[LMB] STEALTH KILL', sx + 1, sy + 1);
        ctx.fillStyle = '#ff4b69';
        ctx.fillText('[LMB] STEALTH KILL', sx, sy);
      }
    } else if (state.executable_demon_id && !(state.struggle && state.struggle.active)) {
      const ed = (state.demons || []).find((d) => d.id === state.executable_demon_id);
      if (ed) {
        const ex = Math.round((ed.x - camX) * S);
        const ey = Math.round((ed.y - camY - (ed.kind === 3 ? 44 : 28)) * S);
        ctx.fillStyle = '#0d0b0a';
        ctx.fillText('[LMB / SKILL] EXECUTE', ex + 1, ey + 1);
        ctx.fillStyle = '#ff4b69';
        ctx.fillText('[LMB / SKILL] EXECUTE', ex, ey);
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
      ctx.font = t.large ? 'bold 14px Silkscreen, monospace' : 'bold 11px Silkscreen, monospace';
      ctx.fillStyle = '#0d0b0a';
      ctx.fillText(t.text, tx + 2, ty + 2);
      ctx.fillStyle = t.color;
      ctx.fillText(t.text, tx, ty);
      ctx.restore();
    }

    ctx.restore();

    // 5. Crisp Pixel-Bracket Mouse Reticle (unzoomed screen coordinates)
    if (mouseScreen && state.stage_status === 0 && !state.paused) {
      const mx = Math.round(mouseScreen.x * S);
      const my = Math.round(mouseScreen.y * S);
      const arm = state.rhythm_ready ? 10 : 8;
      const ringCol = state.rhythm_ready
        ? '#e8c374'
        : state.hinokami_timer > 0
          ? '#de7535'
          : '#43a9c9';
      ctx.fillStyle = '#0d0b0a';
      ctx.fillRect(mx - 2, my - 2, 6, 6);
      ctx.fillStyle = '#eee4cf';
      ctx.fillRect(mx - 1, my - 1, 4, 4);

      ctx.fillStyle = ringCol;
      ctx.fillRect(mx - arm, my - arm, 6, 2);
      ctx.fillRect(mx - arm, my - arm, 2, 6);
      ctx.fillRect(mx + arm - 4, my - arm, 6, 2);
      ctx.fillRect(mx + arm, my - arm, 2, 6);
      ctx.fillRect(mx - arm, my + arm, 6, 2);
      ctx.fillRect(mx - arm, my + arm - 4, 2, 6);
      ctx.fillRect(mx + arm - 4, my + arm, 6, 2);
      ctx.fillRect(mx + arm, my + arm - 4, 2, 6);
    }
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

    // Show a 64x64-tile (1024x1024 px) tactical radius around Tanjiro
    const spanTiles = 64;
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

    // Draw Tanjiro position & directional facing arrow
    const px = (pTileX - srcX) * scale;
    const py = (pTileY - srcY) * scale;
    const ang = Math.atan2(state.aim_y, state.aim_x);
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

  drawVectorDebugOverlay(ctx, state, camX, camY, S) {
    const px = (state.player_x - camX) * S;
    const py = (state.player_y - camY) * S;
    const tel = state.telemetry;

    ctx.save();
    ctx.font = 'bold 10px Silkscreen, monospace';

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

    this.bloodUniforms.u_camPos = gl.getUniformLocation(this.bloodProg, 'u_camPos');
    this.bloodUniforms.u_viewSize = gl.getUniformLocation(this.bloodProg, 'u_viewSize');

    const lu = [
      'u_scene', 'u_occluder', 'u_camPos', 'u_viewSize', 'u_worldSize',
      'u_dawnProgress', 'u_time', 'u_lightCount', 'u_lightPosRad', 'u_lightColor',
    ];
    for (const name of lu) {
      this.lightUniforms[name] = gl.getUniformLocation(this.lightProg, name);
    }

    const pu = [
      'u_litScene', 'u_emissive', 'u_occluder', 'u_texelSize',
      'u_camPos', 'u_viewSize', 'u_worldSize', 'u_dawnProgress',
      'u_hitFlash', 'u_cinematicGrade', 'u_camZoom', 'u_time',
    ];
    for (const name of pu) {
      this.postUniforms[name] = gl.getUniformLocation(this.postProg, name);
    }
  }
}
