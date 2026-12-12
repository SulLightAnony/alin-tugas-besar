// Modular Drop-In AssetManager for Demon Slayer Counterfeit 2.5 (Update 2)
// Locked Pixel Grid Standard: 64x64 Pre-Baked Gritty Procedural Tile Atlas, 3/4 Overhead Props,
// 32x32 Character/Demon Frames, 16x16 World Logic Units, 24x24 Skill Icons

export const TILE_SIZE = 16;
export const TILE_TEX_SIZE = 64; // High-detail 64x64 px procedural tiles baked ONCE at startup!
export const ENTITY_SPRITE_SIZE = 32;

function createCanvas(w, h) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  return { canvas: c, ctx };
}

function px(ctx, x, y, w, h, color) {
  ctx.fillStyle = color;
  ctx.fillRect(Math.floor(x), Math.floor(y), Math.floor(w), Math.floor(h));
}

// Fast deterministic integer hash & 2D smooth value noise for pre-baked 64x64 procedural pixel textures
function hash2i(x, y, seed) {
  let n = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(seed, 1442695041);
  n = (n ^ (n >>> 13)) >>> 0;
  n = Math.imul(n, 1274126177) >>> 0;
  return ((n ^ (n >>> 16)) >>> 0) / 4294967295;
}

function tileableNoise2D(x, y, period, seed) {
  const gx = ((x % period) + period) % period;
  const gy = ((y % period) + period) % period;
  const x0 = Math.floor(gx);
  const y0 = Math.floor(gy);
  const x1 = (x0 + 1) % period;
  const y1 = (y0 + 1) % period;
  const fx = gx - x0;
  const fy = gy - y0;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);
  const n00 = hash2i(x0, y0, seed);
  const n10 = hash2i(x1, y0, seed);
  const n01 = hash2i(x0, y1, seed);
  const n11 = hash2i(x1, y1, seed);
  const nx0 = n00 + (n10 - n00) * sx;
  const nx1 = n01 + (n11 - n01) * sx;
  return nx0 + (nx1 - nx0) * sy;
}

function fbmTileable(u, v, baseFreq, seed) {
  let sum = 0;
  let amp = 0.56;
  let norm = 0;
  let freq = baseFreq;
  for (let o = 0; o < 3; o++) {
    sum += tileableNoise2D(u * freq, v * freq, freq, seed + o * 97) * amp;
    norm += amp;
    amp *= 0.48;
    freq *= 2;
  }
  return sum / norm;
}

function clampByte(v) {
  return v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
}

function lerpRgb(a, b, t) {
  const k = t < 0 ? 0 : t > 1 ? 1 : t;
  return [
    clampByte(a[0] + (b[0] - a[0]) * k),
    clampByte(a[1] + (b[1] - a[1]) * k),
    clampByte(a[2] + (b[2] - a[2]) * k),
  ];
}

export class AssetManager {
  constructor() {
    this.manifest = null;
    this.sheets = new Map();
    this.props = new Map();
    this.tileAtlas = null;
    this.iconUrls = new Map();
    this.portraitUrls = new Map();
    this.ready = false;
  }

  async init() {
    // 1. Build crisp programmatic pixel-art sheets immediately
    this.buildProgrammaticAssets();

    // 2. Load manifest.json and silently upgrade any asset whose PNG exists in public/assets/
    try {
      const resp = await fetch('assets/manifest.json', { cache: 'no-cache' });
      if (resp.ok) {
        this.manifest = await resp.json();
        const entries = Object.entries(this.manifest.sprites || {});
        await Promise.all(entries.map(([key, meta]) => this.tryLoadCustomSheet(key, meta)));
      }
    } catch {
      // Programmatic pixel-art placeholders stay active seamlessly
    }

    this.ready = true;
  }

  async tryLoadCustomSheet(key, meta) {
    return new Promise((resolve) => {
      const img = new Image();
      img.onload = () => {
        this.sheets.set(key, {
          source: img,
          frameWidth: meta.frameWidth || ENTITY_SPRITE_SIZE,
          frameHeight: meta.frameHeight || ENTITY_SPRITE_SIZE,
          frames: meta.frames || Math.max(1, Math.floor(img.width / (meta.frameWidth || 32))),
          isCustom: true,
        });
        if (key.startsWith('portrait_')) {
          this.portraitUrls.set(key, meta.path);
        }
        resolve(true);
      };
      img.onerror = () => resolve(false);
      img.src = meta.path;
    });
  }

  drawFrame(ctx, key, frameIndex, dx, dy, flipX = false, destW = null, destH = null) {
    const sheet = this.sheets.get(key);
    if (!sheet) return;
    const f = ((Math.floor(frameIndex) % sheet.frames) + sheet.frames) % sheet.frames;
    const sx = f * sheet.frameWidth;
    const sw = sheet.frameWidth;
    const sh = sheet.frameHeight;
    const dw = destW !== null ? destW : (sheet.worldW || sw);
    const dh = destH !== null ? destH : (sheet.worldH || sh);

    if (flipX) {
      ctx.save();
      ctx.translate(Math.round(dx + dw), Math.round(dy));
      ctx.scale(-1, 1);
      ctx.drawImage(sheet.source, sx, 0, sw, sh, 0, 0, dw, dh);
      ctx.restore();
    } else {
      ctx.drawImage(sheet.source, sx, 0, sw, sh, Math.round(dx), Math.round(dy), dw, dh);
    }
  }

  getSkillIconUrl(skillId) {
    return this.iconUrls.get(skillId) || '';
  }

  getPortraitUrl(speaker, emotion) {
    const key = `portrait_${speaker}_${emotion}`;
    if (this.portraitUrls.has(key)) return this.portraitUrls.get(key);
    // Expression alias table so semantic emotions map cleanly to copied PNG names!
    if (speaker === 'tanjiro') {
      const aliasMap = {
        tense: 'serious',
        determined: 'determined_smile',
        worried: 'panic_worried',
        shocked: 'shocked_heavy',
        injured: 'panic_heavy',
      };
      const aliased = aliasMap[emotion];
      if (aliased && this.portraitUrls.has(`portrait_tanjiro_${aliased}`)) {
        return this.portraitUrls.get(`portrait_tanjiro_${aliased}`);
      }
      if (this.portraitUrls.has('portrait_tanjiro_serious')) {
        return this.portraitUrls.get('portrait_tanjiro_serious');
      }
    }
    const fallbackKey = speaker === 'teoni' ? 'portrait_teoni_neutral' : 'portrait_tanjiro_neutral';
    return this.portraitUrls.get(fallbackKey) || '';
  }

  getSupportPortraitUrl(id) {
    return this.portraitUrls.get(`portrait_support_${id}`) || '';
  }

  buildProgrammaticAssets() {
    // Phase 2.1: Detailed 64x64 Tanjiro Sprite Sheets (scaled cleanly to 32x32 world units at 2x pixel density!)
    for (const dir of ['down', 'up', 'left', 'right']) {
      this.sheets.set(`tanjiro_idle_${dir}`, this.makeTanjiroSheet(dir, 'idle'));
      this.sheets.set(`tanjiro_walk_${dir}`, this.makeTanjiroSheet(dir, 'walk'));
      this.sheets.set(`tanjiro_guard_${dir}`, this.makeTanjiroSheet(dir, 'guard'));
      this.sheets.set(`tanjiro_parry_${dir}`, this.makeTanjiroSheet(dir, 'parry'));
      this.sheets.set(`tanjiro_dash_${dir}`, this.makeTanjiroSheet(dir, 'dash'));
      this.sheets.set(`tanjiro_hurt_${dir}`, this.makeTanjiroSheet(dir, 'hurt'));
    }
    this.sheets.set('tanjiro_slash', this.sheets.get('tanjiro_walk_down'));
    this.sheets.set('tanjiro_guard', this.sheets.get('tanjiro_guard_down'));

    // 3 Forest Demon Archetypes (32x32 x 4 frames) + Boss Teoni (48x48 x 4 frames)
    this.sheets.set('demon_normal', this.makeDemonSheet('normal'));
    this.sheets.set('demon_swift', this.makeDemonSheet('swift'));
    this.sheets.set('demon_brute', this.makeDemonSheet('brute'));
    this.sheets.set('boss_teoni', this.makeTeoniSheet());

    // 16x16 Compatibility Tileset + Pre-Baked 64x64 Gritty Dark-Fantasy Procedural Atlas & 3/4 Props
    this.sheets.set('tileset_forest', this.makeForestTileset());
    this.sheets.set('building_roof', this.makeRoofTile());
    this.tileAtlas = this.buildProceduralTileAtlas64();
    this.buildWorldPropSprites();
    this.sheets.set('herb_heal', this.makeHerbSprite());

    // Landmarks & Parallax Props
    this.sheets.set('stone_lantern', this.makeLanternSheet(0));
    this.sheets.set('wisteria_lantern', this.makeLanternSheet(1));
    this.sheets.set('torii_gate', this.makeToriiGate());
    this.sheets.set('canopy_parallax', this.makeCanopySheet());
    // Phase 2.2: Atmospheric Translucent Cloud Parallax Sheets (night / dawn-day / overcast rain)
    this.sheets.set('cloud_night', this.makeCloudSheet('night'));
    this.sheets.set('cloud_day', this.makeCloudSheet('day'));
    this.sheets.set('cloud_rain', this.makeCloudSheet('rain'));

    // 8 Skill Icons (24x24 pixel art)
    for (let id = 1; id <= 8; id++) {
      const sheet = this.makeSkillIcon(id);
      this.sheets.set(`icon_skill_${id}`, sheet);
      this.iconUrls.set(id, sheet.source.toDataURL());
    }

    // 7 Expressive 48x48 Emotion Portraits (auto-upgraded if PNG exists in public/assets/portraits/)
    for (const emo of ['neutral', 'determined', 'tense', 'shocked', 'injured']) {
      const key = `portrait_tanjiro_${emo}`;
      const sheet = this.makeTanjiroPortrait(emo);
      this.sheets.set(key, sheet);
      this.portraitUrls.set(key, sheet.source.toDataURL());
    }
    for (const emo of ['menacing', 'enraged']) {
      const key = `portrait_teoni_${emo}`;
      const sheet = this.makeTeoniPortrait(emo);
      this.sheets.set(key, sheet);
      this.portraitUrls.set(key, sheet.source.toDataURL());
    }
    // 3 Support Corps Portraits (Nezuko, Zenitsu, Inosuke — auto-upgraded if PNG exists in assets/portraits/support/)
    for (const supId of ['nezuko', 'zenitsu', 'inosuke']) {
      const key = `portrait_support_${supId}`;
      const sheet = this.makeSupportPortrait(supId);
      this.sheets.set(key, sheet);
      this.portraitUrls.set(key, sheet.source.toDataURL());
    }
  }

  // Phase 2.1: High-Detail 64x64 Programmatic Tanjiro Sprite (scaled cleanly to 32x32 world units!)
  // Rich anatomical proportions, shaded checkered ichimatsu haori folds, scarf/collar, obi belt,
  // Nichirin scabbard, hanafuda earrings, and distinct idle/walk/guard/parry/dash/hurt poses.
  makeTanjiroSheet(dir, pose = 'walk') {
    const frames = pose === 'walk' || pose === 'idle' ? 4 : 2;
    const S = 64;
    const { canvas, ctx } = createCanvas(S * frames, S);

    for (let f = 0; f < frames; f++) {
      const ox = f * S;
      let bob = 0;
      let leanX = 0;
      let crouch = 0;
      let legL = 0;
      let legR = 0;
      let coatFlare = 0;
      let earringSway = 0;

      if (pose === 'idle') {
        bob = f === 1 ? -1 : f === 2 ? -2 : f === 3 ? -1 : 0;
        earringSway = f === 1 ? 1 : f === 3 ? -1 : 0;
      } else if (pose === 'walk') {
        bob = f === 1 || f === 3 ? -2 : 0;
        legL = f === 1 ? -3 : f === 3 ? 3 : 0;
        legR = -legL;
        coatFlare = f === 1 || f === 3 ? 2 : 0;
        earringSway = f === 1 ? -1 : f === 3 ? 1 : 0;
      } else if (pose === 'guard') {
        crouch = 3;
        bob = 2;
        legL = -2;
        legR = 2;
        coatFlare = 2;
      } else if (pose === 'parry') {
        crouch = 2;
        bob = 0;
        legL = -3;
        legR = 3;
        coatFlare = 4;
        earringSway = 2;
      } else if (pose === 'dash') {
        crouch = 3;
        bob = 2;
        leanX = dir === 'left' ? -4 : dir === 'right' ? 4 : 0;
        legL = -4;
        legR = 4;
        coatFlare = 6;
        earringSway = dir === 'left' ? 3 : -3;
      } else if (pose === 'hurt') {
        bob = 2;
        leanX = dir === 'left' ? 3 : dir === 'right' ? -3 : (f === 0 ? -2 : 2);
        crouch = 2;
        coatFlare = 3;
      }

      // Soft contact base shadow
      px(ctx, ox + 19, 55, 26, 5, 'rgba(6, 10, 18, 0.52)');
      px(ctx, ox + 22, 57, 20, 3, 'rgba(4, 7, 14, 0.42)');

      // --- LEGS: Zori Sandals, White Kyahan Shin Wraps & Pleated Dark Hakama ---
      const lFootX = dir === 'left' || dir === 'right' ? 27 + legL : 22;
      const rFootX = dir === 'left' || dir === 'right' ? 31 + legR : 35;
      const lFootY = 48 + (dir === 'down' || dir === 'up' ? legL : 0);
      const rFootY = 48 + (dir === 'down' || dir === 'up' ? legR : 0);

      // Left leg wrap + sandal
      px(ctx, ox + lFootX, lFootY, 7, 7, '#dfe6ef');
      px(ctx, ox + lFootX + 1, lFootY + 1, 5, 1, '#bcc7d6');
      px(ctx, ox + lFootX + 1, lFootY + 4, 5, 1, '#bcc7d6');
      px(ctx, ox + lFootX - 1, lFootY + 6, 8, 3, '#6e472b');
      px(ctx, ox + lFootX + 1, lFootY + 6, 4, 2, '#b82e3b'); // crimson zori thong

      // Right leg wrap + sandal
      px(ctx, ox + rFootX, rFootY, 7, 7, '#dfe6ef');
      px(ctx, ox + rFootX + 1, rFootY + 1, 5, 1, '#bcc7d6');
      px(ctx, ox + rFootX + 1, rFootY + 4, 5, 1, '#bcc7d6');
      px(ctx, ox + rFootX, rFootY + 6, 8, 3, '#6e472b');
      px(ctx, ox + rFootX + 2, rFootY + 6, 4, 2, '#b82e3b');

      // Pleated Corps Hakama trousers
      const hipY = 39 + bob + crouch;
      px(ctx, ox + 20 + leanX, hipY, 24, 11, '#141924');
      px(ctx, ox + 22 + leanX, hipY + 1, 8, 9, '#1c2333');
      px(ctx, ox + 34 + leanX, hipY + 1, 8, 9, '#1c2333');
      px(ctx, ox + 31 + leanX, hipY + 2, 2, 8, '#0c0f17'); // center pleat crease

      // Crisp White Corps Belt (Obi) + Brass Buckle
      px(ctx, ox + 20 + leanX, hipY - 2, 24, 3, '#ebeef4');
      px(ctx, ox + 20 + leanX, hipY, 24, 1, '#c3cad6');
      if (dir === 'down') {
        px(ctx, ox + 30 + leanX, hipY - 2, 4, 3, '#d4af5f');
      }

      // --- NICHIRIN SCABBARD (SAYA) AT WAIST ---
      if (dir === 'left') {
        px(ctx, ox + 32 + leanX, hipY - 3, 19, 3, '#0e1118');
        px(ctx, ox + 32 + leanX, hipY - 3, 19, 1, '#2a3345');
        px(ctx, ox + 29 + leanX, hipY - 3, 4, 3, '#a82638');
        px(ctx, ox + 49 + leanX, hipY - 3, 2, 3, '#c8a65a');
      } else if (dir === 'right') {
        px(ctx, ox + 13 + leanX, hipY - 3, 19, 3, '#0e1118');
        px(ctx, ox + 13 + leanX, hipY - 3, 19, 1, '#2a3345');
        px(ctx, ox + 31 + leanX, hipY - 3, 4, 3, '#a82638');
        px(ctx, ox + 13 + leanX, hipY - 3, 2, 3, '#c8a65a');
      } else {
        px(ctx, ox + 14 + leanX, hipY - 5, 5, 11, '#0d1017');
        px(ctx, ox + 15 + leanX, hipY - 5, 3, 2, '#c8a65a');
        px(ctx, ox + 15 + leanX, hipY - 2, 3, 2, '#a82638');
      }

      // --- TORSO: ICHIMATSU GREEN/BLACK HAORI WITH DRAPED FOLDS & CORPS GAKURAN ---
      const haoriTop = 24 + bob + crouch;
      const isSide = dir === 'left' || dir === 'right';
      const haoriX = (isSide ? 21 : 17) + leanX;
      const haoriW = isSide ? 22 : 30;
      const haoriH = 18;

      // Subtle fluttering lower haori tail wings
      if (coatFlare > 0) {
        px(ctx, ox + haoriX - coatFlare, haoriTop + 12, coatFlare + 2, 6, '#147a54');
        px(ctx, ox + haoriX + haoriW - 2, haoriTop + 12, coatFlare + 2, 6, '#0e131a');
      }

      // Main checkered Ichimatsu pattern (4x4 crisp checks with shaded pleats!)
      for (let hy = 0; hy < haoriH; hy += 2) {
        for (let hx = 0; hx < haoriW; hx += 2) {
          const check = (Math.floor(hx / 4) + Math.floor(hy / 4)) % 2 === 0;
          const edgeShadow = hx <= 2 || hx >= haoriW - 4 || hy >= haoriH - 2;
          const col = check
            ? (edgeShadow ? '#137752' : '#1fa875')
            : (edgeShadow ? '#0a0d12' : '#121821');
          px(ctx, ox + haoriX + hx, haoriTop + hy, 2, 2, col);
        }
      }
      // Subtle top shoulder highlight & crisp dark outline
      px(ctx, ox + haoriX + 2, haoriTop, haoriW - 4, 2, '#2ac48a');
      px(ctx, ox + haoriX - 1, haoriTop + 2, 1, haoriH - 2, '#090c10');
      px(ctx, ox + haoriX + haoriW, haoriTop + 2, 1, haoriH - 2, '#090c10');

      // Demon Slayer Corps Black Gakuran Uniform & Stand Collar (front/side reveal)
      if (dir === 'down') {
        px(ctx, ox + 27 + leanX, haoriTop, 10, 15, '#191f2b');
        px(ctx, ox + 28 + leanX, haoriTop - 2, 8, 4, '#131721'); // high stand collar
        px(ctx, ox + 30 + leanX, haoriTop - 2, 4, 2, '#e6edf6'); // crisp white inner neckband
        // Gold uniform buttons
        px(ctx, ox + 31 + leanX, haoriTop + 4, 2, 2, '#e2c574');
        px(ctx, ox + 31 + leanX, haoriTop + 9, 2, 2, '#e2c574');
        // Shaded vertical haori lapel folds
        px(ctx, ox + 26 + leanX, haoriTop + 1, 1, 16, '#080a0f');
        px(ctx, ox + 37 + leanX, haoriTop + 1, 1, 16, '#080a0f');
      } else if (dir === 'up') {
        px(ctx, ox + 27 + leanX, haoriTop - 2, 10, 4, '#131721'); // rear collar
        px(ctx, ox + 31 + leanX, haoriTop + 2, 2, 15, 'rgba(6, 9, 14, 0.45)'); // back seam fold
      } else if (dir === 'left') {
        px(ctx, ox + 22 + leanX, haoriTop - 2, 7, 4, '#131721');
        px(ctx, ox + 21 + leanX, haoriTop + 1, 4, 14, '#1a202c');
      } else {
        px(ctx, ox + 35 + leanX, haoriTop - 2, 7, 4, '#131721');
        px(ctx, ox + 39 + leanX, haoriTop + 1, 4, 14, '#1a202c');
      }

      // Hands / Wrists
      if (pose === 'guard' || pose === 'parry') {
        px(ctx, ox + 25 + leanX, haoriTop + 5, 5, 4, '#f3cdb0');
        px(ctx, ox + 34 + leanX, haoriTop + 5, 5, 4, '#f3cdb0');
      } else if (dir === 'down') {
        const armShift = pose === 'walk' ? (f === 1 ? -2 : f === 3 ? 2 : 0) : 0;
        px(ctx, ox + 16 + leanX, haoriTop + 12 + armShift, 4, 4, '#f3cdb0');
        px(ctx, ox + 44 + leanX, haoriTop + 12 - armShift, 4, 4, '#f3cdb0');
      }

      // --- HEAD: LAYERED BURGUNDY HAIR, FOREHEAD SCAR, EYES & HANAFUDA EARRINGS ---
      const headY = 7 + bob + Math.floor(crouch * 0.7);
      const hx = leanX;

      // Deep dark-burgundy hair base volume
      px(ctx, ox + 20 + hx, headY + 2, 24, 17, '#2c0d17');
      px(ctx, ox + 18 + hx, headY + 5, 28, 12, '#2c0d17');
      // Layered jagged hair spikes & ruby-burgundy top highlights
      px(ctx, ox + 22 + hx, headY - 1, 6, 4, '#5e1a2d');
      px(ctx, ox + 29 + hx, headY - 3, 8, 6, '#702036');
      px(ctx, ox + 37 + hx, headY, 6, 4, '#5e1a2d');
      px(ctx, ox + 17 + hx, headY + 4, 4, 6, '#4c1424');
      px(ctx, ox + 43 + hx, headY + 4, 4, 6, '#4c1424');
      px(ctx, ox + 24 + hx, headY + 2, 16, 3, '#4f1626');

      if (dir === 'down') {
        // Face with chin shading
        px(ctx, ox + 22 + hx, headY + 8, 20, 11, '#f7d5b9');
        px(ctx, ox + 24 + hx, headY + 18, 16, 2, '#e2b796');
        // Iconic forehead scar (upper-left brow)
        px(ctx, ox + 23 + hx, headY + 6, 5, 4, '#9c2235');
        px(ctx, ox + 24 + hx, headY + 7, 3, 2, '#c73446');
        // Expressive crimson-burgundy eyes + catchlights
        if (pose === 'hurt') {
          px(ctx, ox + 24 + hx, headY + 12, 4, 3, '#ffffff');
          px(ctx, ox + 36 + hx, headY + 12, 4, 3, '#ffffff');
          px(ctx, ox + 25 + hx, headY + 13, 2, 2, '#4a121d');
          px(ctx, ox + 37 + hx, headY + 13, 2, 2, '#4a121d');
        } else {
          px(ctx, ox + 24 + hx, headY + 11, 5, 4, '#4a121d');
          px(ctx, ox + 35 + hx, headY + 11, 5, 4, '#4a121d');
          px(ctx, ox + 25 + hx, headY + 11, 2, 2, '#ffccd5');
          px(ctx, ox + 36 + hx, headY + 11, 2, 2, '#ffccd5');
          // Firm eyebrows
          px(ctx, ox + 23 + hx, headY + 10, 6, 1, '#260a12');
          px(ctx, ox + 35 + hx, headY + 10, 6, 1, '#260a12');
        }
        // Subtle nose & mouth
        px(ctx, ox + 30 + hx, headY + 16, 4, 1, '#a06458');
        // Fluttering Hanafuda Earrings (left & right!)
        px(ctx, ox + 19 + hx + earringSway, headY + 15, 3, 7, '#f4f7fb');
        px(ctx, ox + 20 + hx + earringSway, headY + 17, 2, 2, '#e63946');
        px(ctx, ox + 19 + hx + earringSway, headY + 20, 3, 1, '#2b2f3a');
        px(ctx, ox + 42 + hx + earringSway, headY + 15, 3, 7, '#f4f7fb');
        px(ctx, ox + 42 + hx + earringSway, headY + 17, 2, 2, '#e63946');
        px(ctx, ox + 42 + hx + earringSway, headY + 20, 3, 1, '#2b2f3a');
      } else if (dir === 'up') {
        // Back of head hair layers
        px(ctx, ox + 20 + hx, headY + 5, 24, 14, '#290d16');
        px(ctx, ox + 23 + hx, headY + 4, 18, 8, '#54192a');
        px(ctx, ox + 26 + hx, headY + 11, 12, 5, '#3b121e');
        px(ctx, ox + 18 + hx + earringSway, headY + 15, 3, 6, '#f4f7fb');
        px(ctx, ox + 43 + hx + earringSway, headY + 15, 3, 6, '#f4f7fb');
      } else if (dir === 'left') {
        px(ctx, ox + 20 + hx, headY + 8, 14, 11, '#f7d5b9');
        px(ctx, ox + 21 + hx, headY + 18, 11, 2, '#e2b796');
        px(ctx, ox + 21 + hx, headY + 6, 4, 4, '#9c2235');
        px(ctx, ox + 22 + hx, headY + 11, 4, 4, '#4a121d');
        px(ctx, ox + 22 + hx, headY + 11, 2, 2, '#ffccd5');
        px(ctx, ox + 21 + hx, headY + 10, 5, 1, '#260a12');
        // Earring on visible side
        px(ctx, ox + 32 + hx + earringSway, headY + 15, 3, 7, '#f4f7fb');
        px(ctx, ox + 33 + hx + earringSway, headY + 17, 2, 2, '#e63946');
      } else {
        px(ctx, ox + 30 + hx, headY + 8, 14, 11, '#f7d5b9');
        px(ctx, ox + 32 + hx, headY + 18, 11, 2, '#e2b796');
        px(ctx, ox + 39 + hx, headY + 6, 4, 4, '#9c2235');
        px(ctx, ox + 38 + hx, headY + 11, 4, 4, '#4a121d');
        px(ctx, ox + 40 + hx, headY + 11, 2, 2, '#ffccd5');
        px(ctx, ox + 38 + hx, headY + 10, 5, 1, '#260a12');
        px(ctx, ox + 29 + hx + earringSway, headY + 15, 3, 7, '#f4f7fb');
        px(ctx, ox + 29 + hx + earringSway, headY + 17, 2, 2, '#e63946');
      }

      // Subtle bright silver-gold parry gleam rim on parry pose
      if (pose === 'parry') {
        px(ctx, ox + haoriX, haoriTop, haoriW, 2, 'rgba(255, 240, 170, 0.85)');
      }
    }

    return {
      source: canvas,
      frameWidth: S,
      frameHeight: S,
      worldW: ENTITY_SPRITE_SIZE,
      worldH: ENTITY_SPRITE_SIZE,
      frames,
      isCustom: false,
    };
  }

  makeDemonSheet(kind) {
    const frames = 4;
    const { canvas, ctx } = createCanvas(32 * frames, 32);

    for (let f = 0; f < frames; f++) {
      const ox = f * 32;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const step = f === 1 ? -1 : f === 3 ? 1 : 0;
      const armSwing = f === 1 ? -2 : f === 3 ? 2 : 0;

      if (kind === 'normal') {
        // Detailed Standard Forest Demon: hunched predator silhouette, ragged kimono, veins & blood-tipped claws
        px(ctx, ox + 9, 28, 14, 3, 'rgba(6, 5, 14, 0.58)');
        // Striding clawed legs with dark outline
        px(ctx, ox + 10, 23 + step, 5, 6, '#171124');
        px(ctx, ox + 11, 24 + step, 3, 5, '#8a7ea3');
        px(ctx, ox + 11, 28 + step, 3, 1, '#584e70');
        px(ctx, ox + 17, 23 - step, 5, 6, '#171124');
        px(ctx, ox + 18, 24 - step, 3, 5, '#8a7ea3');
        px(ctx, ox + 18, 28 - step, 3, 1, '#584e70');

        // Ragged torn dark violet kimono & frayed hem
        px(ctx, ox + 8, 14 + bob, 16, 11, '#140f21');
        px(ctx, ox + 9, 15 + bob, 14, 9, '#2b2040');
        px(ctx, ox + 11, 16 + bob, 10, 7, '#3f305c');
        px(ctx, ox + 13, 16 + bob, 6, 4, '#9a8eb3'); // exposed gaunt pale chest
        px(ctx, ox + 14, 17 + bob, 4, 1, '#75688f'); // rib shadow
        px(ctx, ox + 14, 19 + bob, 4, 1, '#75688f');
        px(ctx, ox + 10, 21 + bob, 12, 2, '#5c1a30'); // tattered crimson obi sash
        px(ctx, ox + 9, 23 + bob, 3, 2, '#241a36');
        px(ctx, ox + 20, 23 + bob, 3, 2, '#241a36');

        // Hunched sinewy arms + crimson-stained claws
        px(ctx, ox + 5, 15 + bob + armSwing, 4, 8, '#171124');
        px(ctx, ox + 6, 16 + bob + armSwing, 3, 6, '#a99dc0');
        px(ctx, ox + 6, 21 + bob + armSwing, 1, 3, '#e62e4d');
        px(ctx, ox + 8, 21 + bob + armSwing, 1, 2, '#c91f3d');
        px(ctx, ox + 23, 15 + bob - armSwing, 4, 8, '#171124');
        px(ctx, ox + 23, 16 + bob - armSwing, 3, 6, '#a99dc0');
        px(ctx, ox + 23, 21 + bob - armSwing, 1, 2, '#c91f3d');
        px(ctx, ox + 25, 21 + bob - armSwing, 1, 3, '#e62e4d');

        // Sculpted pale head, wild shaggy hair, glowing eyes & fanged snarl
        px(ctx, ox + 9, 6 + bob, 14, 10, '#140f21');
        px(ctx, ox + 10, 7 + bob, 12, 8, '#c2b8d6');
        px(ctx, ox + 11, 8 + bob, 10, 6, '#d4cce6');
        px(ctx, ox + 8, 4 + bob, 16, 5, '#1a122b');
        px(ctx, ox + 10, 3 + bob, 4, 3, '#2c1f47');
        px(ctx, ox + 16, 3 + bob, 5, 3, '#24193b');
        px(ctx, ox + 9, 8 + bob, 2, 4, '#1a122b');
        px(ctx, ox + 21, 8 + bob, 2, 4, '#1a122b');
        // Brow shadow + crimson eyes + teeth
        px(ctx, ox + 11, 10 + bob, 4, 1, '#584c70');
        px(ctx, ox + 17, 10 + bob, 4, 1, '#584c70');
        px(ctx, ox + 12, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 18, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 13, 14 + bob, 6, 2, '#2b0914');
        px(ctx, ox + 14, 14 + bob, 1, 1, '#f4eef7');
        px(ctx, ox + 17, 14 + bob, 1, 1, '#f4eef7');
      } else if (kind === 'swift') {
        // Detailed Swift Demon: crouched crimson assassin, fluttering tattered scarf, elongated scythe claws
        px(ctx, ox + 7, 28, 18, 3, 'rgba(12, 4, 10, 0.58)');
        // Digitigrade fast legs
        px(ctx, ox + 9, 22 + step, 4, 7, '#1d070e');
        px(ctx, ox + 10, 23 + step, 3, 5, '#8c2940');
        px(ctx, ox + 19, 22 - step, 4, 7, '#1d070e');
        px(ctx, ox + 19, 23 - step, 3, 5, '#8c2940');

        // Fluttering torn crimson waist sash / scarf
        const scarfSway = f === 0 ? 0 : f === 1 ? 1 : f === 2 ? 2 : 1;
        px(ctx, ox + 22, 16 + bob + scarfSway, 5, 3, '#6e1427');
        px(ctx, ox + 25, 17 + bob + scarfSway, 4, 2, '#a31f39');

        // Lean crouched torso & shoulder markings
        px(ctx, ox + 8, 14 + bob, 16, 10, '#1d070e');
        px(ctx, ox + 9, 15 + bob, 14, 8, '#541628');
        px(ctx, ox + 11, 16 + bob, 10, 6, '#8f2943');
        px(ctx, ox + 13, 17 + bob, 6, 4, '#c2576b');
        px(ctx, ox + 15, 16 + bob, 2, 6, '#2b0a14'); // dark spine/chest stripe

        // Elongated sinewy forearms + razor bone-white scythe claws
        px(ctx, ox + 3, 14 + bob + armSwing, 6, 5, '#1d070e');
        px(ctx, ox + 4, 15 + bob + armSwing, 5, 3, '#c74860');
        px(ctx, ox + 2, 18 + bob + armSwing, 2, 4, '#fff2f5');
        px(ctx, ox + 4, 19 + bob + armSwing, 1, 3, '#ffd6de');
        px(ctx, ox + 23, 14 + bob - armSwing, 6, 5, '#1d070e');
        px(ctx, ox + 23, 15 + bob - armSwing, 5, 3, '#c74860');
        px(ctx, ox + 28, 18 + bob - armSwing, 2, 4, '#fff2f5');
        px(ctx, ox + 27, 19 + bob - armSwing, 1, 3, '#ffd6de');

        // Sharp wild spiked crimson hair, pale feral mask face, slit amber eyes
        px(ctx, ox + 7, 6 + bob, 18, 10, '#1d070e');
        px(ctx, ox + 8, 7 + bob, 16, 8, '#8a142b');
        px(ctx, ox + 6, 4 + bob, 4, 4, '#a61c36');
        px(ctx, ox + 12, 3 + bob, 8, 4, '#6e1023');
        px(ctx, ox + 22, 4 + bob, 4, 4, '#a61c36');
        px(ctx, ox + 10, 9 + bob, 12, 7, '#dfc0c4');
        px(ctx, ox + 11, 10 + bob, 10, 5, '#eed6d9');
        px(ctx, ox + 11, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 18, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 12, 11 + bob, 1, 2, '#b80f20');
        px(ctx, ox + 19, 11 + bob, 1, 2, '#b80f20');
        px(ctx, ox + 13, 14 + bob, 6, 1, '#3d0b16');
      } else {
        // Detailed Brute Oni Demon: massive muscular shoulders, bone horns, crimson war veins, wrist shackles & tusks
        px(ctx, ox + 5, 28, 22, 3, 'rgba(6, 6, 16, 0.68)');
        // Thick stomping pillar legs
        px(ctx, ox + 8, 22 + step, 6, 7, '#161229');
        px(ctx, ox + 9, 23 + step, 4, 6, '#43386b');
        px(ctx, ox + 18, 22 - step, 6, 7, '#161229');
        px(ctx, ox + 19, 23 - step, 4, 6, '#43386b');

        // Hulking muscular torso with layered pec/ab shading & crimson demon sigil markings
        px(ctx, ox + 4, 10 + bob, 24, 14, '#161229');
        px(ctx, ox + 5, 11 + bob, 22, 12, '#4e4178');
        px(ctx, ox + 7, 12 + bob, 18, 9, '#68579e');
        px(ctx, ox + 8, 13 + bob, 7, 4, '#7d6ab8'); // left pectoral highlight
        px(ctx, ox + 17, 13 + bob, 7, 4, '#7d6ab8'); // right pectoral highlight
        px(ctx, ox + 15, 12 + bob, 2, 9, '#392f59'); // sternum crease
        px(ctx, ox + 10, 14 + bob, 2, 5, '#e63956'); // crimson vein markings
        px(ctx, ox + 20, 14 + bob, 2, 5, '#e63956');
        px(ctx, ox + 12, 17 + bob, 8, 2, '#d62845');
        px(ctx, ox + 8, 21 + bob, 16, 2, '#2a2245'); // heavy belt

        // Massive biceps, iron wrist shackles & heavy clawed fists
        px(ctx, ox + 1, 13 + bob + step, 5, 11, '#161229');
        px(ctx, ox + 2, 14 + bob + step, 3, 9, '#574885');
        px(ctx, ox + 2, 20 + bob + step, 3, 2, '#9aa5b5'); // iron shackle
        px(ctx, ox + 2, 23 + bob + step, 3, 2, '#e8dfd0'); // knuckle claws
        px(ctx, ox + 26, 13 + bob - step, 5, 11, '#161229');
        px(ctx, ox + 27, 14 + bob - step, 3, 9, '#574885');
        px(ctx, ox + 27, 20 + bob - step, 3, 2, '#9aa5b5');
        px(ctx, ox + 27, 23 + bob - step, 3, 2, '#e8dfd0');

        // Horned oni head, heavy brow ridge, burning eyes & jagged underbite tusks
        px(ctx, ox + 9, 3 + bob, 14, 10, '#161229');
        px(ctx, ox + 10, 4 + bob, 12, 9, '#625294');
        px(ctx, ox + 11, 5 + bob, 10, 7, '#7563ad');
        // Curved ivory oni horns
        px(ctx, ox + 6, 0 + bob, 4, 6, '#161229');
        px(ctx, ox + 7, 1 + bob, 3, 4, '#f2e8cf');
        px(ctx, ox + 8, 4 + bob, 2, 2, '#c9b896');
        px(ctx, ox + 22, 0 + bob, 4, 6, '#161229');
        px(ctx, ox + 22, 1 + bob, 3, 4, '#f2e8cf');
        px(ctx, ox + 22, 4 + bob, 2, 2, '#c9b896');
        // Glowing red eyes & heavy jaw tusks
        px(ctx, ox + 11, 7 + bob, 4, 2, '#ff2a55');
        px(ctx, ox + 17, 7 + bob, 4, 2, '#ff2a55');
        px(ctx, ox + 12, 7 + bob, 1, 1, '#ffd6e0');
        px(ctx, ox + 18, 7 + bob, 1, 1, '#ffd6e0');
        px(ctx, ox + 11, 11 + bob, 10, 2, '#1f0b14');
        px(ctx, ox + 12, 10 + bob, 2, 3, '#f5ebd6');
        px(ctx, ox + 18, 10 + bob, 2, 3, '#f5ebd6');
      }
    }

    return { source: canvas, frameWidth: 32, frameHeight: 32, frames, isCustom: false };
  }

  makeForestTileset() {
    const frames = 6;
    const { canvas, ctx } = createCanvas(16 * frames, 16);

    // Tile 0: Mount Fujikasane Forest Moss / Grass
    {
      const ox = 0;
      px(ctx, ox, 0, 16, 16, '#233b30');
      px(ctx, ox + 2, 3, 2, 1, '#2f5241');
      px(ctx, ox + 10, 2, 2, 2, '#1b2e25');
      px(ctx, ox + 6, 8, 3, 1, '#315443');
      px(ctx, ox + 12, 12, 2, 1, '#37614c');
      px(ctx, ox + 3, 13, 1, 2, '#2d4d3e');
      px(ctx, ox + 11, 6, 1, 1, '#a78bfa'); // Wisteria blossom speck
    }

    // Tile 1: Solid Obstacle (Mountain Pine / Mossy Boulder / Building Wall)
    {
      const ox = 16;
      px(ctx, ox, 0, 16, 16, '#141e22');
      px(ctx, ox + 1, 1, 14, 10, '#233a38');
      px(ctx, ox + 2, 2, 12, 7, '#2f4f49');
      px(ctx, ox + 3, 2, 10, 2, '#41695f');
      px(ctx, ox + 4, 5, 2, 2, '#182b29');
      px(ctx, ox + 10, 6, 3, 2, '#182b29');
      px(ctx, ox, 11, 16, 5, '#0f161b');
      px(ctx, ox + 2, 12, 5, 3, '#1d2933');
      px(ctx, ox + 9, 12, 5, 3, '#1d2933');
    }

    // Tile 2: Frozen Lake Semi-Translucent Ice (reveals Layer 1 0.85x sky/moon reflection beneath!)
    {
      const ox = 32;
      px(ctx, ox, 0, 16, 16, 'rgba(116, 188, 224, 0.56)');
      px(ctx, ox + 1, 1, 14, 14, 'rgba(146, 214, 244, 0.44)');
      // Crisp frost rim & crystalline ice cracks
      px(ctx, ox + 2, 2, 5, 2, 'rgba(218, 245, 255, 0.78)');
      px(ctx, ox + 4, 4, 2, 2, 'rgba(235, 250, 255, 0.85)');
      px(ctx, ox + 9, 8, 4, 2, 'rgba(195, 236, 252, 0.70)');
      px(ctx, ox + 7, 6, 1, 5, 'rgba(72, 134, 168, 0.65)');
      px(ctx, ox + 8, 10, 3, 1, 'rgba(72, 134, 168, 0.65)');
      px(ctx, ox + 12, 3, 2, 1, 'rgba(245, 252, 255, 0.90)');
    }

    // Tile 3: Unused fallback (identical to Forest Grass — Wind Zone removed)
    ctx.drawImage(canvas, 0, 0, 16, 16, 48, 0, 16, 16);

    // Tile 4: Winding Forest Dirt & Mountain Gravel Trail
    {
      const ox = 64;
      px(ctx, ox, 0, 16, 16, '#4a3e32');
      px(ctx, ox + 1, 2, 5, 3, '#57493b');
      px(ctx, ox + 8, 1, 6, 4, '#42372c');
      px(ctx, ox + 2, 9, 6, 5, '#544638');
      px(ctx, ox + 10, 8, 4, 5, '#5e4f40');
      px(ctx, ox + 4, 6, 2, 1, '#6e5e4d');
      px(ctx, ox + 12, 13, 2, 1, '#6e5e4d');
    }

    // Tile 5: Enterable Building Interior Wooden Plank Floor
    {
      const ox = 80;
      px(ctx, ox, 0, 16, 16, '#5c422c');
      px(ctx, ox, 0, 16, 1, '#3d2a1b');
      px(ctx, ox, 4, 16, 1, '#3d2a1b');
      px(ctx, ox, 8, 16, 1, '#3d2a1b');
      px(ctx, ox, 12, 16, 1, '#3d2a1b');
      px(ctx, ox + 1, 1, 14, 2, '#6b4d34');
      px(ctx, ox + 1, 5, 14, 2, '#664830');
      px(ctx, ox + 1, 9, 14, 2, '#6b4d34');
      px(ctx, ox + 1, 13, 14, 2, '#664830');
      // Plank vertical seams & nail heads
      px(ctx, ox + 7, 1, 1, 3, '#3d2a1b');
      px(ctx, ox + 12, 5, 1, 3, '#3d2a1b');
      px(ctx, ox + 4, 9, 1, 3, '#3d2a1b');
      px(ctx, ox + 10, 13, 1, 3, '#3d2a1b');
    }

    return { source: canvas, frameWidth: 16, frameHeight: 16, frames, isCustom: false };
  }

  makeRoofTile() {
    const { canvas, ctx } = createCanvas(16, 16);
    // Dark Taisho Kawara slate roof tiles
    px(ctx, 0, 0, 16, 16, '#262833');
    for (let y = 0; y < 16; y += 4) {
      px(ctx, 0, y, 16, 1, '#171922');
      px(ctx, 0, y + 1, 16, 2, '#343847');
      for (let x = (y % 8 === 0 ? 0 : 4); x < 16; x += 8) {
        px(ctx, x, y + 1, 1, 3, '#1c1f29');
        px(ctx, x + 2, y + 1, 3, 1, '#494e63');
      }
    }
    return { source: canvas, frameWidth: 16, frameHeight: 16, frames: 1, isCustom: false };
  }

  makeLanternSheet(kind) {
    const frames = 3;
    const { canvas, ctx } = createCanvas(16 * frames, 24);
    for (let f = 0; f < frames; f++) {
      const ox = f * 16;
      const shift = f === 1 ? -1 : f === 2 ? 1 : 0;
      // Mossy stone pedestal
      px(ctx, ox + 4, 19, 8, 4, '#4b5263');
      px(ctx, ox + 6, 12, 4, 7, '#3c4252');
      // Lantern firebox & stone cap
      px(ctx, ox + 4, 5, 8, 7, '#5a6378');
      px(ctx, ox + 2, 3, 12, 3, '#414859');
      px(ctx, ox + 6, 1, 4, 2, '#5a6378');
      if (kind === 0) {
        // Warm amber Stone Lantern flame
        px(ctx, ox + 5, 6, 6, 5, '#e8761c');
        px(ctx, ox + 6 + shift, 7, 4, 3, '#ffd166');
      } else {
        // Wisteria Lantern glow + hanging wisteria blossoms
        px(ctx, ox + 5, 6, 6, 5, '#8b6be6');
        px(ctx, ox + 6 + shift, 7, 4, 3, '#ddd6fe');
        px(ctx, ox + 2, 6, 2, 5, '#a78bfa');
        px(ctx, ox + 12, 6, 2, 6, '#c4b5fd');
      }
    }
    return { source: canvas, frameWidth: 16, frameHeight: 24, frames, isCustom: false };
  }

  makeToriiGate() {
    const { canvas, ctx } = createCanvas(96, 56);
    // Vermilion & dark cedar Mount Fujikasane Wisteria Torii
    px(ctx, 2, 4, 92, 6, '#1c1514');
    px(ctx, 0, 2, 96, 3, '#1c1514');
    px(ctx, 6, 9, 84, 5, '#9e262e');
    px(ctx, 10, 19, 76, 4, '#8c2028');
    // Pillars
    px(ctx, 16, 14, 8, 42, '#8c2028');
    px(ctx, 72, 14, 8, 42, '#8c2028');
    px(ctx, 15, 48, 10, 8, '#1a1718');
    px(ctx, 71, 48, 10, 8, '#1a1718');
    // Center brass name plaque
    px(ctx, 44, 13, 8, 9, '#1b1716');
    px(ctx, 45, 14, 6, 7, '#c79a4b');
    // Hanging purple wisteria vines across the lintel
    const vines = [10, 26, 36, 56, 66, 82];
    for (const vx of vines) {
      px(ctx, vx, 14, 4, 12, '#7c5cbf');
      px(ctx, vx + 1, 16, 2, 14, '#b794f4');
      px(ctx, vx + 1, 26, 2, 5, '#e9d8fd');
    }
    return { source: canvas, frameWidth: 96, frameHeight: 56, frames: 1, isCustom: false };
  }

  makeCanopySheet() {
    const { canvas, ctx } = createCanvas(128, 64);
    // Frame 0: Elevated Dark Pine Canopy (64x64)
    {
      const drawCluster = (cx, cy, r, col) => {
        ctx.fillStyle = col;
        for (let dy = -r; dy <= r; dy += 2) {
          for (let dx = -r; dx <= r; dx += 2) {
            if (dx * dx + dy * dy <= r * r) {
              ctx.fillRect(cx + dx, cy + dy, 2, 2);
            }
          }
        }
      };
      drawCluster(32, 34, 24, '#0d1a16');
      drawCluster(24, 28, 18, '#142922');
      drawCluster(40, 30, 16, '#142922');
      drawCluster(30, 24, 14, '#1d3b31');
      drawCluster(28, 20, 8, '#285243');
    }

    // Frame 1: Elevated Wisteria Blossom Canopy (64x64)
    {
      const ox = 64;
      const drawCluster = (cx, cy, r, col) => {
        ctx.fillStyle = col;
        for (let dy = -r; dy <= r; dy += 2) {
          for (let dx = -r; dx <= r; dx += 2) {
            if (dx * dx + dy * dy <= r * r) {
              ctx.fillRect(ox + cx + dx, cy + dy, 2, 2);
            }
          }
        }
      };
      drawCluster(32, 32, 23, '#281d42');
      drawCluster(24, 28, 16, '#44306e');
      drawCluster(40, 30, 15, '#59408f');
      drawCluster(32, 22, 12, '#8b6be6');
      drawCluster(28, 18, 6, '#c4b5fd');
    }
    return { source: canvas, frameWidth: 64, frameHeight: 64, frames: 2, isCustom: false };
  }

  // Phase 2.2: Soft Translucent Cloud / Cloud-Shadow Parallax Sprites (replaces fast leaves on top layer!)
  makeCloudSheet(mood) {
    const fw = 160;
    const fh = 80;
    const frames = 3;
    const { canvas, ctx } = createCanvas(fw * frames, fh);

    const palettes = {
      night: ['rgba(18, 26, 46, 0.28)', 'rgba(34, 48, 78, 0.22)', 'rgba(64, 84, 122, 0.14)'],
      day:   ['rgba(218, 212, 200, 0.16)', 'rgba(245, 240, 228, 0.22)', 'rgba(255, 252, 244, 0.18)'],
      rain:  ['rgba(38, 48, 64, 0.34)', 'rgba(58, 70, 90, 0.28)', 'rgba(84, 96, 118, 0.18)'],
    };
    const cols = palettes[mood] || palettes.night;

    const puff = (cx, cy, rx, ry, col) => {
      const grad = ctx.createRadialGradient(cx, cy - ry * 0.12, rx * 0.12, cx, cy, rx);
      grad.addColorStop(0, col);
      grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.save();
      ctx.translate(cx, cy);
      ctx.scale(1, ry / rx);
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(0, 0, rx, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    };

    for (let f = 0; f < frames; f++) {
      const ox = f * fw;
      // Soft wispy multi-puff cloud clusters (zero hard pixel edges!)
      puff(ox + 56 + f * 4, 44, 48, 22, cols[0]);
      puff(ox + 98 - f * 3, 42, 46, 20, cols[0]);
      puff(ox + 76, 36, 44, 22, cols[1]);
      puff(ox + 44, 48, 32, 14, cols[1]);
      puff(ox + 114, 46, 34, 15, cols[1]);
      puff(ox + 74 + f * 3, 30, 30, 14, cols[2]);
    }

    return { source: canvas, frameWidth: fw, frameHeight: fh, frames, isCustom: false };
  }

  makeSkillIcon(id) {
    const { canvas, ctx } = createCanvas(24, 24);
    const isFire = id === 8;
    const isUlt = id === 7 || id === 8;

    px(ctx, 0, 0, 24, 24, isFire ? '#2b120e' : isUlt ? '#0b2233' : '#111b2c');
    px(ctx, 1, 1, 22, 22, isFire ? '#3d1912' : isUlt ? '#11324a' : '#18263d');

    if (id === 1) {
      px(ctx, 3, 11, 18, 3, '#22b8ff');
      px(ctx, 5, 10, 14, 2, '#99ecff');
      px(ctx, 15, 8, 5, 2, '#eee4cf');
      px(ctx, 4, 14, 12, 2, '#1d6fd9');
    } else if (id === 2) {
      ctx.strokeStyle = '#38d2ff';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(12, 12, 7, 0, Math.PI * 2);
      ctx.stroke();
      px(ctx, 10, 3, 4, 3, '#d6f8ff');
      px(ctx, 10, 18, 4, 3, '#1f7ee8');
    } else if (id === 3) {
      px(ctx, 4, 16, 6, 3, '#44d4ff');
      px(ctx, 8, 12, 7, 3, '#73daca');
      px(ctx, 12, 8, 7, 3, '#b8f7ff');
      px(ctx, 16, 5, 4, 3, '#eee4cf');
    } else if (id === 4) {
      px(ctx, 4, 6, 14, 2, '#8ce8ff');
      px(ctx, 6, 11, 14, 2, '#38c7ff');
      px(ctx, 4, 16, 14, 2, '#1b8cff');
    } else if (id === 5) {
      px(ctx, 5, 5, 14, 2, '#4cc9ff');
      px(ctx, 17, 5, 2, 12, '#4cc9ff');
      px(ctx, 7, 17, 12, 2, '#2491eb');
      px(ctx, 5, 8, 2, 10, '#2491eb');
      px(ctx, 9, 9, 6, 6, '#a8f0ff');
      px(ctx, 11, 11, 2, 2, '#eee4cf');
    } else if (id === 6) {
      px(ctx, 9, 3, 6, 12, '#27a3ff');
      px(ctx, 11, 3, 2, 12, '#bceeff');
      px(ctx, 4, 16, 16, 3, '#52d4ff');
      px(ctx, 2, 14, 4, 2, '#c8f5ff');
      px(ctx, 18, 14, 4, 2, '#c8f5ff');
    } else if (id === 7) {
      px(ctx, 4, 15, 6, 4, '#1c8eff');
      px(ctx, 8, 11, 6, 4, '#38d2ff');
      px(ctx, 11, 6, 8, 5, '#8cf0ff');
      px(ctx, 16, 5, 4, 4, '#eee4cf');
      px(ctx, 18, 6, 1, 1, '#081826');
      px(ctx, 5, 7, 4, 2, '#5ce1ff');
    } else if (id === 8) {
      ctx.strokeStyle = '#ff6b1a';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(12, 12, 7, 0, Math.PI * 2);
      ctx.stroke();
      px(ctx, 10, 4, 4, 4, '#ffd166');
      px(ctx, 10, 16, 4, 4, '#ff4d29');
      px(ctx, 4, 10, 4, 4, '#ff8c29');
      px(ctx, 16, 10, 4, 4, '#ffd166');
      px(ctx, 9, 9, 6, 6, '#fff3b0');
    }

    return { source: canvas, frameWidth: 24, frameHeight: 24, frames: 1, isCustom: false };
  }

  // Boss: Teoni / Hand Demon (48x48 x 4 frames) — richly sculpted grotesque mass of writhing pale-jade arms & clutching hands
  makeTeoniSheet() {
    const frames = 4;
    const { canvas, ctx } = createCanvas(48 * frames, 48);

    for (let f = 0; f < frames; f++) {
      const ox = f * 48;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const armA = f === 1 ? -2 : f === 3 ? 2 : 0;
      const armB = f === 1 ? 2 : f === 3 ? -2 : 0;
      const legStep = f === 1 ? -1 : f === 3 ? 1 : 0;

      // Wide hulking ground shadow
      px(ctx, ox + 7, 42, 34, 5, 'rgba(6, 8, 12, 0.68)');

      // Heavy anatomical mossy-jade legs + dark outlines + clawed feet
      px(ctx, ox + 11, 34 + bob + legStep, 10, 10, '#18241d');
      px(ctx, ox + 12, 35 + bob + legStep, 8, 8, '#3c5947');
      px(ctx, ox + 13, 35 + bob + legStep, 5, 5, '#527860');
      px(ctx, ox + 11, 41 + bob + legStep, 9, 3, '#25382c');
      px(ctx, ox + 11, 43 + bob + legStep, 2, 1, '#d8d2be');
      px(ctx, ox + 15, 43 + bob + legStep, 2, 1, '#d8d2be');

      px(ctx, ox + 27, 34 + bob - legStep, 10, 10, '#18241d');
      px(ctx, ox + 28, 35 + bob - legStep, 8, 8, '#3c5947');
      px(ctx, ox + 30, 35 + bob - legStep, 5, 5, '#527860');
      px(ctx, ox + 28, 41 + bob - legStep, 9, 3, '#25382c');
      px(ctx, ox + 31, 43 + bob - legStep, 2, 1, '#d8d2be');
      px(ctx, ox + 35, 43 + bob - legStep, 2, 1, '#d8d2be');

      // Hulking dark silhouette core + layered intertwined muscular arm-mass torso
      px(ctx, ox + 8, 12 + bob, 32, 26, '#18241d');
      px(ctx, ox + 9, 13 + bob, 30, 24, '#476953');
      px(ctx, ox + 11, 14 + bob, 26, 21, '#60876d');
      px(ctx, ox + 13, 16 + bob, 22, 16, '#76a183');

      // Deep coiled anatomical creases & sinew highlights between wrapped torso arms
      px(ctx, ox + 11, 19 + bob, 26, 2, '#22362a');
      px(ctx, ox + 12, 25 + bob, 24, 2, '#22362a');
      px(ctx, ox + 14, 31 + bob, 20, 2, '#22362a');
      px(ctx, ox + 22, 14 + bob, 3, 21, '#263b2f');
      px(ctx, ox + 13, 17 + bob, 8, 2, '#8db899');
      px(ctx, ox + 27, 22 + bob, 8, 2, '#8db899');
      px(ctx, ox + 14, 28 + bob, 8, 2, '#82ad8f');

      // 8 Writhing Outer Arms & Articulated Clawed Hands (4 left, 4 right, animated per frame!)
      // Upper-left crown arm
      px(ctx, ox + 4, 7 + bob + armA, 10, 6, '#18241d');
      px(ctx, ox + 5, 8 + bob + armA, 8, 4, '#87b093');
      px(ctx, ox + 3, 6 + bob + armA, 3, 3, '#9bc4a7');
      px(ctx, ox + 2, 5 + bob + armA, 2, 2, '#e6dec8'); // curved talon
      // Mid-left grasping arm
      px(ctx, ox + 1, 16 + bob + armB, 10, 6, '#18241d');
      px(ctx, ox + 2, 17 + bob + armB, 9, 4, '#739c7f');
      px(ctx, ox + 1, 17 + bob + armB, 2, 1, '#e6dec8');
      px(ctx, ox + 0, 19 + bob + armB, 2, 2, '#e6dec8');
      // Lower-left coiled arm
      px(ctx, ox + 2, 24 + bob + armA, 9, 5, '#18241d');
      px(ctx, ox + 3, 25 + bob + armA, 8, 3, '#5d8268');
      px(ctx, ox + 2, 27 + bob + armA, 2, 2, '#d8d0ba');
      // Hip-left clutching arm
      px(ctx, ox + 5, 31 + bob + armB, 7, 4, '#476953');
      px(ctx, ox + 4, 33 + bob + armB, 2, 2, '#cfc7b0');

      // Upper-right crown arm
      px(ctx, ox + 34, 7 + bob + armB, 10, 6, '#18241d');
      px(ctx, ox + 35, 8 + bob + armB, 8, 4, '#87b093');
      px(ctx, ox + 42, 6 + bob + armB, 3, 3, '#9bc4a7');
      px(ctx, ox + 44, 5 + bob + armB, 2, 2, '#e6dec8');
      // Mid-right grasping arm
      px(ctx, ox + 37, 16 + bob + armA, 10, 6, '#18241d');
      px(ctx, ox + 37, 17 + bob + armA, 9, 4, '#739c7f');
      px(ctx, ox + 45, 17 + bob + armA, 2, 1, '#e6dec8');
      px(ctx, ox + 46, 19 + bob + armA, 2, 2, '#e6dec8');
      // Lower-right coiled arm
      px(ctx, ox + 37, 24 + bob + armB, 9, 5, '#18241d');
      px(ctx, ox + 37, 25 + bob + armB, 8, 3, '#5d8268');
      px(ctx, ox + 44, 27 + bob + armB, 2, 2, '#d8d0ba');
      // Hip-right clutching arm
      px(ctx, ox + 36, 31 + bob + armA, 7, 4, '#476953');
      px(ctx, ox + 42, 33 + bob + armA, 2, 2, '#cfc7b0');

      // Crown of interlaced arms framing shoulders & nape
      px(ctx, ox + 10, 5 + bob, 28, 9, '#18241d');
      px(ctx, ox + 11, 6 + bob, 8, 7, '#8ab396');
      px(ctx, ox + 29, 6 + bob, 8, 7, '#8ab396');
      px(ctx, ox + 17, 4 + bob, 14, 7, '#759e81');
      px(ctx, ox + 19, 5 + bob, 10, 2, '#9ac2a6'); // crown knuckles
      px(ctx, ox + 15, 7 + bob, 2, 4, '#2a4032');
      px(ctx, ox + 31, 7 + bob, 2, 4, '#2a4032');

      // Haunting pale face peeking strictly between twin clutching hands
      px(ctx, ox + 17, 10 + bob, 14, 11, '#18241d');
      px(ctx, ox + 18, 11 + bob, 12, 9, '#a6c4ad');
      px(ctx, ox + 19, 12 + bob, 10, 7, '#b9d4bf');
      // Clutching articulated fingers framing both cheeks
      px(ctx, ox + 16, 12 + bob, 3, 7, '#4c6e57');
      px(ctx, ox + 17, 13 + bob, 2, 1, '#84ad90');
      px(ctx, ox + 17, 15 + bob, 2, 1, '#84ad90');
      px(ctx, ox + 17, 17 + bob, 2, 1, '#84ad90');
      px(ctx, ox + 29, 12 + bob, 3, 7, '#4c6e57');
      px(ctx, ox + 29, 13 + bob, 2, 1, '#84ad90');
      px(ctx, ox + 29, 15 + bob, 2, 1, '#84ad90');
      px(ctx, ox + 29, 17 + bob, 2, 1, '#84ad90');

      // Glowing crimson-gold slit eyes, dark brow crease & snarling fangs
      px(ctx, ox + 19, 13 + bob, 4, 1, '#314738');
      px(ctx, ox + 25, 13 + bob, 4, 1, '#314738');
      px(ctx, ox + 20, 14 + bob, 3, 2, '#ff2244');
      px(ctx, ox + 25, 14 + bob, 3, 2, '#ff2244');
      px(ctx, ox + 21, 14 + bob, 1, 1, '#ffe066');
      px(ctx, ox + 26, 14 + bob, 1, 1, '#ffe066');
      px(ctx, ox + 20, 18 + bob, 8, 2, '#240b12');
      px(ctx, ox + 21, 18 + bob, 1, 1, '#f4ebd6');
      px(ctx, ox + 23, 18 + bob, 2, 1, '#f4ebd6');
      px(ctx, ox + 26, 18 + bob, 1, 1, '#f4ebd6');
    }

    return { source: canvas, frameWidth: 48, frameHeight: 48, frames, isCustom: false };
  }

  // Medicinal Forest Herb (16x16) — glowing emerald leaves + wisteria blossom tip
  makeHerbSprite() {
    const { canvas, ctx } = createCanvas(16, 16);
    px(ctx, 4, 12, 8, 3, 'rgba(6, 14, 10, 0.5)');
    px(ctx, 7, 6, 2, 8, '#1e6e48');
    px(ctx, 3, 8, 4, 3, '#2fa86f');
    px(ctx, 9, 8, 4, 3, '#2fa86f');
    px(ctx, 4, 6, 3, 2, '#5ce09e');
    px(ctx, 9, 6, 3, 2, '#5ce09e');
    px(ctx, 6, 3, 4, 4, '#b794f4');
    px(ctx, 7, 2, 2, 2, '#e9d8fd');
    return { source: canvas, frameWidth: 16, frameHeight: 16, frames: 1, isCustom: false };
  }

  // Expressive 48x48 Tanjiro Pixel Portraits (neutral, determined, tense, shocked, injured)
  makeTanjiroPortrait(emotion) {
    const { canvas, ctx } = createCanvas(48, 48);
    // Warm lacquered backdrop
    px(ctx, 0, 0, 48, 48, '#171413');
    px(ctx, 2, 2, 44, 44, '#211c1a');

    // Ichimatsu Haori shoulders
    for (let y = 36; y < 48; y += 3) {
      for (let x = 6; x < 42; x += 3) {
        const chk = (Math.floor(x / 3) + Math.floor(y / 3)) % 2 === 0;
        px(ctx, x, y, 3, 3, chk ? '#1b9e6e' : '#11151a');
      }
    }
    // Corps uniform collar
    px(ctx, 18, 35, 12, 13, '#1a1f29');
    px(ctx, 20, 34, 8, 3, '#f3d0b5');

    // Spiky burgundy hair silhouette
    px(ctx, 10, 6, 28, 22, '#2e0f18');
    px(ctx, 8, 12, 32, 14, '#2e0f18');
    px(ctx, 13, 3, 6, 5, '#6c1f33');
    px(ctx, 21, 2, 8, 6, '#7a2338');
    px(ctx, 30, 4, 6, 5, '#5a1a2b');
    px(ctx, 9, 10, 4, 8, '#5a1a2b');
    px(ctx, 35, 10, 4, 8, '#5a1a2b');

    // Face & Hanafuda earrings
    px(ctx, 13, 14, 22, 20, '#f4cfb3');
    px(ctx, 15, 32, 18, 3, '#e3b899');
    // Left & right hanafuda earrings
    px(ctx, 10, 27, 3, 7, '#eee4cf');
    px(ctx, 11, 29, 1, 2, '#d93842');
    px(ctx, 35, 27, 3, 7, '#eee4cf');
    px(ctx, 36, 29, 1, 2, '#d93842');

    // Forehead scar
    px(ctx, 15, 14, 5, 4, '#9e2638');
    px(ctx, 16, 15, 3, 2, '#c93848');

    // Expressive eyebrows, eyes, mouth & emotion markers!
    if (emotion === 'determined') {
      px(ctx, 15, 19, 6, 2, '#2b0d14');
      px(ctx, 19, 20, 3, 2, '#2b0d14');
      px(ctx, 27, 19, 6, 2, '#2b0d14');
      px(ctx, 26, 20, 3, 2, '#2b0d14');
      px(ctx, 16, 22, 5, 4, '#4a121d');
      px(ctx, 27, 22, 5, 4, '#4a121d');
      px(ctx, 17, 23, 2, 2, '#ffccd5');
      px(ctx, 28, 23, 2, 2, '#ffccd5');
      px(ctx, 20, 29, 8, 2, '#7d3a36'); // firm set mouth
    } else if (emotion === 'tense') {
      px(ctx, 15, 20, 6, 2, '#2b0d14');
      px(ctx, 27, 20, 6, 2, '#2b0d14');
      px(ctx, 16, 23, 5, 3, '#4a121d');
      px(ctx, 27, 23, 5, 3, '#4a121d');
      px(ctx, 17, 23, 2, 1, '#ffccd5');
      px(ctx, 28, 23, 2, 1, '#ffccd5');
      px(ctx, 21, 30, 6, 2, '#7d3a36');
      // Crisp pixel sweat drop
      px(ctx, 32, 16, 2, 4, '#7dd3fc');
      px(ctx, 32, 19, 2, 1, '#eee4cf');
    } else if (emotion === 'shocked') {
      px(ctx, 15, 17, 6, 2, '#2b0d14');
      px(ctx, 27, 17, 6, 2, '#2b0d14');
      px(ctx, 15, 21, 6, 6, '#eee4cf');
      px(ctx, 27, 21, 6, 6, '#eee4cf');
      px(ctx, 17, 23, 2, 2, '#3d0e17');
      px(ctx, 29, 23, 2, 2, '#3d0e17');
      px(ctx, 21, 29, 6, 4, '#5e2328'); // open gasp
    } else if (emotion === 'injured') {
      px(ctx, 15, 20, 6, 2, '#2b0d14');
      px(ctx, 27, 20, 6, 2, '#2b0d14');
      px(ctx, 16, 23, 5, 2, '#4a121d');
      px(ctx, 27, 23, 5, 3, '#4a121d');
      px(ctx, 28, 23, 2, 1, '#ffccd5');
      // Battle scrapes & crimson trickle
      px(ctx, 29, 17, 4, 2, '#b82838');
      px(ctx, 16, 27, 4, 2, '#b82838');
      px(ctx, 17, 29, 1, 3, '#9c1c2c');
      px(ctx, 21, 30, 6, 2, '#7d3a36');
    } else {
      // neutral
      px(ctx, 16, 19, 5, 2, '#2b0d14');
      px(ctx, 27, 19, 5, 2, '#2b0d14');
      px(ctx, 16, 22, 5, 5, '#4a121d');
      px(ctx, 27, 22, 5, 5, '#4a121d');
      px(ctx, 17, 23, 2, 2, '#ffccd5');
      px(ctx, 28, 23, 2, 2, '#ffccd5');
      px(ctx, 21, 30, 6, 2, '#8a4c44');
    }

    return { source: canvas, frameWidth: 48, frameHeight: 48, frames: 1, isCustom: false };
  }

  // Expressive 48x48 Support Corps Portraits (Nezuko, Zenitsu, Inosuke) — rendered grayscale with padlock while locked!
  makeSupportPortrait(id) {
    const { canvas, ctx } = createCanvas(48, 48);
    px(ctx, 0, 0, 48, 48, '#161414');
    px(ctx, 2, 2, 44, 44, '#211d1c');

    if (id === 'nezuko') {
      // Pink Asanoha kimono & dark haori shoulders
      px(ctx, 6, 36, 36, 12, '#221c20');
      px(ctx, 16, 36, 16, 12, '#d87a96');
      px(ctx, 18, 39, 12, 3, '#c93842');
      // Flowing black hair with vermilion-orange tips
      px(ctx, 8, 6, 32, 32, '#1a1418');
      px(ctx, 6, 14, 36, 22, '#1a1418');
      px(ctx, 7, 30, 8, 8, '#c96238');
      px(ctx, 33, 30, 8, 8, '#c96238');
      // Pink hair ribbon
      px(ctx, 11, 10, 6, 4, '#f08aa8');
      // Pale face + bright rose eyes + green bamboo muzzle
      px(ctx, 14, 14, 20, 20, '#f5d8c6');
      px(ctx, 16, 20, 5, 5, '#e86896');
      px(ctx, 27, 20, 5, 5, '#e86896');
      px(ctx, 17, 21, 2, 2, '#ffd6e6');
      px(ctx, 28, 21, 2, 2, '#ffd6e6');
      // Bamboo gag & red ribbon strap
      px(ctx, 13, 28, 22, 2, '#b82e3b');
      px(ctx, 17, 26, 14, 6, '#3e8c54');
      px(ctx, 19, 27, 10, 2, '#62b878');
    } else if (id === 'zenitsu') {
      // Golden yellow triangle haori shoulders
      px(ctx, 6, 36, 36, 12, '#d99e2b');
      px(ctx, 12, 39, 5, 5, '#f2e8cf');
      px(ctx, 31, 39, 5, 5, '#f2e8cf');
      px(ctx, 18, 36, 12, 12, '#1b1f29');
      // Blonde-to-orange layered bob hair
      px(ctx, 9, 6, 30, 22, '#e8b938');
      px(ctx, 8, 12, 32, 14, '#e8b938');
      px(ctx, 9, 22, 6, 6, '#de7824');
      px(ctx, 33, 22, 6, 6, '#de7824');
      px(ctx, 15, 11, 18, 4, '#f4cf58');
      // Face + thick brows + amber eyes
      px(ctx, 14, 15, 20, 19, '#f5d4b8');
      px(ctx, 16, 19, 5, 2, '#b07b1e');
      px(ctx, 27, 19, 5, 2, '#b07b1e');
      px(ctx, 16, 22, 5, 4, '#c48120');
      px(ctx, 27, 22, 5, 4, '#c48120');
      px(ctx, 17, 23, 2, 2, '#fff0b8');
      px(ctx, 28, 23, 2, 2, '#fff0b8');
      px(ctx, 21, 30, 6, 2, '#8a5244');
    } else {
      // Inosuke — iconic grey-beige wild boar mask + fur collar + emerald/blue eyes!
      px(ctx, 6, 36, 36, 12, '#7d6854');
      px(ctx, 12, 38, 24, 10, '#d8b496');
      // Boar ears
      px(ctx, 8, 5, 8, 9, '#7a7570');
      px(ctx, 32, 5, 8, 9, '#7a7570');
      px(ctx, 10, 7, 4, 5, '#c9938e');
      px(ctx, 34, 7, 4, 5, '#c9938e');
      // Fluffy boar head silhouette
      px(ctx, 10, 10, 28, 26, '#8f8880');
      px(ctx, 8, 14, 32, 18, '#9e978e');
      px(ctx, 14, 12, 20, 20, '#b0a9a0');
      // Fierce bright blue-cyan boar mask eyes
      px(ctx, 14, 18, 6, 5, '#19222e');
      px(ctx, 28, 18, 6, 5, '#19222e');
      px(ctx, 15, 19, 4, 3, '#38bdf8');
      px(ctx, 29, 19, 4, 3, '#38bdf8');
      px(ctx, 16, 20, 2, 1, '#e0f7ff');
      px(ctx, 30, 20, 2, 1, '#e0f7ff');
      // Pinkish boar snout & nostrils + tusks
      px(ctx, 18, 25, 12, 8, '#d99898');
      px(ctx, 20, 27, 2, 3, '#4a2024');
      px(ctx, 26, 27, 2, 3, '#4a2024');
      px(ctx, 14, 28, 3, 5, '#f2eadc');
      px(ctx, 31, 28, 3, 5, '#f2eadc');
    }

    return { source: canvas, frameWidth: 48, frameHeight: 48, frames: 1, isCustom: false };
  }

  // Expressive 48x48 Teoni (Hand Demon) Pixel Portraits (menacing, enraged)
  makeTeoniPortrait(emotion) {
    const { canvas, ctx } = createCanvas(48, 48);
    const enraged = emotion === 'enraged';
    px(ctx, 0, 0, 48, 48, enraged ? '#1f0d12' : '#111714');
    px(ctx, 2, 2, 44, 44, enraged ? '#2e1218' : '#1a241e');

    // Writhing background arms framing Teoni's face
    px(ctx, 3, 8, 12, 38, '#4a6b54');
    px(ctx, 33, 8, 12, 38, '#4a6b54');
    px(ctx, 8, 4, 32, 12, '#5a7d65');

    // Pale moss-green demonic face
    px(ctx, 12, 12, 24, 28, '#87ab91');
    px(ctx, 14, 14, 20, 24, '#99bd9f');

    // Clutching fingers gripping cheeks & brow
    px(ctx, 8, 16, 7, 18, '#668c71');
    px(ctx, 33, 16, 7, 18, '#668c71');
    px(ctx, 11, 20, 5, 3, '#3b5744');
    px(ctx, 32, 20, 5, 3, '#3b5744');

    // Burning demonic eyes (wider & blazing red-gold when enraged)
    px(ctx, 15, 19, 7, enraged ? 6 : 4, '#1c090e');
    px(ctx, 26, 19, 7, enraged ? 6 : 4, '#1c090e');
    px(ctx, 17, 20, 4, enraged ? 4 : 2, '#ff2442');
    px(ctx, 27, 20, 4, enraged ? 4 : 2, '#ff2442');
    px(ctx, 18, 21, 2, 2, '#ffd166');
    px(ctx, 28, 21, 2, 2, '#ffd166');

    // Snarling fangs
    px(ctx, 16, 29, 16, enraged ? 8 : 5, '#1e0b10');
    px(ctx, 18, 29, 3, 3, '#eee4cf');
    px(ctx, 23, 29, 2, 2, '#eee4cf');
    px(ctx, 27, 29, 3, 3, '#eee4cf');
    if (enraged) {
      px(ctx, 19, 34, 3, 3, '#eee4cf');
      px(ctx, 26, 34, 3, 3, '#eee4cf');
      // Crimson rage veins on brow
      px(ctx, 22, 14, 4, 3, '#c93842');
    }

    return { source: canvas, frameWidth: 48, frameHeight: 48, frames: 1, isCustom: false };
  }

  // Expressive 48x48 Support Corps Portraits (Nezuko, Zenitsu, Inosuke) — rendered grayscale with padlock while locked!
  makeSupportPortrait(id) {
    const { canvas, ctx } = createCanvas(48, 48);
    px(ctx, 0, 0, 48, 48, '#161414');
    px(ctx, 2, 2, 44, 44, '#211d1c');

    if (id === 'nezuko') {
      // Pink Asanoha kimono & dark haori shoulders
      px(ctx, 6, 36, 36, 12, '#221c20');
      px(ctx, 16, 36, 16, 12, '#d87a96');
      px(ctx, 18, 39, 12, 3, '#c93842');
      // Flowing black hair with vermilion-orange tips
      px(ctx, 8, 6, 32, 32, '#1a1418');
      px(ctx, 6, 14, 36, 22, '#1a1418');
      px(ctx, 7, 30, 8, 8, '#c96238');
      px(ctx, 33, 30, 8, 8, '#c96238');
      // Pink hair ribbon
      px(ctx, 11, 10, 6, 4, '#f08aa8');
      // Pale face + bright rose eyes + green bamboo muzzle
      px(ctx, 14, 14, 20, 20, '#f5d8c6');
      px(ctx, 16, 20, 5, 5, '#e86896');
      px(ctx, 27, 20, 5, 5, '#e86896');
      px(ctx, 17, 21, 2, 2, '#ffd6e6');
      px(ctx, 28, 21, 2, 2, '#ffd6e6');
      // Bamboo gag & red ribbon strap
      px(ctx, 13, 28, 22, 2, '#b82e3b');
      px(ctx, 17, 26, 14, 6, '#3e8c54');
      px(ctx, 19, 27, 10, 2, '#62b878');
    } else if (id === 'zenitsu') {
      // Golden yellow triangle haori shoulders
      px(ctx, 6, 36, 36, 12, '#d99e2b');
      px(ctx, 12, 39, 5, 5, '#f2e8cf');
      px(ctx, 31, 39, 5, 5, '#f2e8cf');
      px(ctx, 18, 36, 12, 12, '#1b1f29');
      // Blonde-to-orange layered bob hair
      px(ctx, 9, 6, 30, 22, '#e8b938');
      px(ctx, 8, 12, 32, 14, '#e8b938');
      px(ctx, 9, 22, 6, 6, '#de7824');
      px(ctx, 33, 22, 6, 6, '#de7824');
      px(ctx, 15, 11, 18, 4, '#f4cf58');
      // Face + thick brows + amber eyes
      px(ctx, 14, 15, 20, 19, '#f5d4b8');
      px(ctx, 16, 19, 5, 2, '#b07b1e');
      px(ctx, 27, 19, 5, 2, '#b07b1e');
      px(ctx, 16, 22, 5, 4, '#c48120');
      px(ctx, 27, 22, 5, 4, '#c48120');
      px(ctx, 17, 23, 2, 2, '#fff0b8');
      px(ctx, 28, 23, 2, 2, '#fff0b8');
      px(ctx, 21, 30, 6, 2, '#8a5244');
    } else {
      // Inosuke — iconic grey-beige wild boar mask + fur collar + emerald/blue eyes!
      px(ctx, 6, 36, 36, 12, '#7d6854');
      px(ctx, 12, 38, 24, 10, '#d8b496');
      // Boar ears
      px(ctx, 8, 5, 8, 9, '#7a7570');
      px(ctx, 32, 5, 8, 9, '#7a7570');
      px(ctx, 10, 7, 4, 5, '#c9938e');
      px(ctx, 34, 7, 4, 5, '#c9938e');
      // Fluffy boar head silhouette
      px(ctx, 10, 10, 28, 26, '#8f8880');
      px(ctx, 8, 14, 32, 18, '#9e978e');
      px(ctx, 14, 12, 20, 20, '#b0a9a0');
      // Fierce bright blue-cyan boar mask eyes
      px(ctx, 14, 18, 6, 5, '#19222e');
      px(ctx, 28, 18, 6, 5, '#19222e');
      px(ctx, 15, 19, 4, 3, '#38bdf8');
      px(ctx, 29, 19, 4, 3, '#38bdf8');
      px(ctx, 16, 20, 2, 1, '#e0f7ff');
      px(ctx, 30, 20, 2, 1, '#e0f7ff');
      // Pinkish boar snout & nostrils + tusks
      px(ctx, 18, 25, 12, 8, '#d99898');
      px(ctx, 20, 27, 2, 3, '#4a2024');
      px(ctx, 26, 27, 2, 3, '#4a2024');
      px(ctx, 14, 28, 3, 5, '#f2eadc');
      px(ctx, 31, 28, 3, 5, '#f2eadc');
    }

    return { source: canvas, frameWidth: 48, frameHeight: 48, frames: 1, isCustom: false };
  }

  // ===========================================================================
  // UPDATE 2 (Section 3.2): PRE-BAKED 64x64 GRITTY PROCEDURAL TEXTURE ATLAS
  // Baked ONCE at initialization into a single 512x256 offscreen canvas (zero per-frame cost!)
  // Layout (8 cols x 4 rows of 64x64 tiles):
  //   Row 0: [0..3] Forest Moss/Grass (4 variants), [4..6] Muddy Dirt Trail (3 variants), [7] Rain Puddle v0
  //   Row 1: [0..1] Forest Root/Cliff Floor, [2..4] Frozen Lake Ice (3 variants), [5..6] Riverbed Water, [7] Rain Puddle v1
  //   Row 2: [0..1] Interior Cedar Planks, [2] Bridge Horiz, [3] Bridge Vert, [4..7] Building Wall Textures (4 styles)
  //   Row 3: [0..4] 5 Distinct Building Roofs (Wood Shingle, Ruined Kawara, Guardhouse Kawara, Thatch, Mossy Slate)
  // ===========================================================================
  drawAtlasTile(ctx, col, row, dx, dy, destSize, rot90 = 0, flipX = false, flipY = false) {
    if (!this.tileAtlas) return;
    const sx = col * TILE_TEX_SIZE;
    const sy = row * TILE_TEX_SIZE;
    if (rot90 === 0 && !flipX && !flipY) {
      ctx.drawImage(this.tileAtlas, sx, sy, TILE_TEX_SIZE, TILE_TEX_SIZE, dx, dy, destSize, destSize);
      return;
    }
    ctx.save();
    ctx.translate(dx + destSize * 0.5, dy + destSize * 0.5);
    if (rot90) ctx.rotate((rot90 & 3) * Math.PI * 0.5);
    if (flipX || flipY) ctx.scale(flipX ? -1 : 1, flipY ? -1 : 1);
    ctx.drawImage(
      this.tileAtlas,
      sx,
      sy,
      TILE_TEX_SIZE,
      TILE_TEX_SIZE,
      -destSize * 0.5,
      -destSize * 0.5,
      destSize,
      destSize
    );
    ctx.restore();
  }

  drawPropSprite(ctx, kind, variant, worldX, worldY, flipX = false) {
    const key = `prop_${kind}_${variant % 3}`;
    const sp = this.props.get(key) || this.props.get(`prop_${kind}_0`);
    if (!sp) return;
    const dw = sp.worldW;
    const dh = sp.worldH;
    const dx = Math.round(worldX - dw * 0.5);
    const dy = Math.round(worldY - sp.footWorldY);
    if (flipX) {
      ctx.save();
      ctx.translate(Math.round(worldX), dy);
      ctx.scale(-1, 1);
      ctx.drawImage(sp.canvas, 0, 0, sp.canvas.width, sp.canvas.height, Math.round(-dw * 0.5), 0, dw, dh);
      ctx.restore();
    } else {
      ctx.drawImage(sp.canvas, 0, 0, sp.canvas.width, sp.canvas.height, dx, dy, dw, dh);
    }
  }

  buildProceduralTileAtlas64() {
    const cols = 8;
    const rows = 4;
    const S = TILE_TEX_SIZE; // 64
    const { canvas, ctx } = createCanvas(cols * S, rows * S);

    const bakeCell = (col, row, fn) => {
      const img = ctx.createImageData(S, S);
      const data = img.data;
      for (let y = 0; y < S; y++) {
        for (let x = 0; x < S; x++) {
          const rgba = fn(x, y, x / S, y / S);
          const idx = (y * S + x) * 4;
          data[idx + 0] = rgba[0];
          data[idx + 1] = rgba[1];
          data[idx + 2] = rgba[2];
          data[idx + 3] = rgba[3] !== undefined ? rgba[3] : 255;
        }
      }
      ctx.putImageData(img, col * S, row * S);
    };

    // --- Row 0, Cols 0..3: Gritty Damp Mount Fujikasane Forest Moss / Grass (4 variants) ---
    for (let v = 0; v < 4; v++) {
      const seed = 101 + v * 43;
      bakeCell(v, 0, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 4, seed);
        const micro = hash2i(x, y, seed + 17);
        const blade = hash2i(x >> 1, y, seed + 59);
        const soil = fbmTileable(u, vCoord, 8, seed + 211);
        let col;
        if (soil < 0.27) {
          // Damp pine-needle earth showing through moss
          col = lerpRgb([22, 24, 19], [38, 36, 26], soil / 0.27);
        } else if (n < 0.50) {
          col = lerpRgb([23, 39, 30], [34, 56, 42], (n - 0.25) / 0.25);
        } else {
          col = lerpRgb([34, 56, 42], [49, 77, 54], (n - 0.50) / 0.50);
        }
        // Fine grass blade highlight & shadow pixel grain
        const grain = (micro - 0.5) * 14 + (blade > 0.78 && (y & 1) === 0 ? 11 : blade < 0.16 ? -9 : 0);
        col[0] = clampByte(col[0] + grain * 0.75);
        col[1] = clampByte(col[1] + grain);
        col[2] = clampByte(col[2] + grain * 0.65);
        // Sparse fallen pale violet wisteria petals on variant 2 & 3
        if (v >= 2 && micro > 0.9925) {
          return [148, 126, 196, 255];
        }
        return [col[0], col[1], col[2], 255];
      });
    }

    // --- Row 0, Cols 4..6: Gritty Damp Mountain Dirt & Gravel Trails (3 variants) ---
    for (let v = 0; v < 3; v++) {
      const seed = 311 + v * 53;
      bakeCell(4 + v, 0, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 4, seed);
        const grit = fbmTileable(u, vCoord, 12, seed + 37);
        const micro = hash2i(x, y, seed + 91);
        let col = lerpRgb([46, 37, 29], [78, 63, 49], n);
        // Damp dark mud crevices
        if (grit < 0.30) {
          col = lerpRgb([30, 24, 19], col, grit / 0.30);
        } else if (grit > 0.78) {
          // Embedded grey-ochre mountain gravel pebbles
          col = lerpRgb(col, [108, 96, 82], (grit - 0.78) / 0.22);
        }
        // Subtle crisp grit speckle
        const d = (micro - 0.5) * 16;
        return [clampByte(col[0] + d), clampByte(col[1] + d * 0.9), clampByte(col[2] + d * 0.8), 255];
      });
    }

    // --- Row 0 Col 7 & Row 1 Col 7: Walkable Rain Puddles (2 organic muddy reflective depressions) ---
    for (let v = 0; v < 2; v++) {
      const seed = 521 + v * 71;
      bakeCell(7, v, (x, y, u, vCoord) => {
        const cx = u - 0.5 + (v === 1 ? 0.04 : -0.03);
        const cy = vCoord - 0.5 + (v === 1 ? -0.04 : 0.02);
        const warp = (fbmTileable(u, vCoord, 4, seed) - 0.5) * 0.24;
        const dist = Math.hypot(cx * 1.08, cy * 1.16) + warp;
        const micro = (hash2i(x, y, seed + 13) - 0.5) * 12;
        if (dist < 0.36) {
          // Deep glossy dark puddle water surface (reflection pass overlays cleanly on top!)
          const depth = 1.0 - dist / 0.36;
          const c = lerpRgb([24, 34, 44], [12, 20, 32], depth);
          const rimHighlight = dist > 0.31 ? 14 : 0;
          return [clampByte(c[0] + rimHighlight), clampByte(c[1] + rimHighlight), clampByte(c[2] + rimHighlight + 6), 255];
        }
        // Wet darkened mud collar transitioning cleanly into damp forest dirt
        const collar = Math.max(0, Math.min(1, (dist - 0.36) / 0.14));
        const c = lerpRgb([29, 25, 21], [54, 45, 36], collar);
        return [clampByte(c[0] + micro), clampByte(c[1] + micro), clampByte(c[2] + micro * 0.8), 255];
      });
    }

    // --- Row 1, Cols 0..1: Solid Forest Root Soil & Cracked Cliff Floor (sits under 3/4 trees & rocks) ---
    for (let v = 0; v < 2; v++) {
      const seed = 641 + v * 59;
      bakeCell(v, 1, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 4, seed);
        const root = Math.abs(Math.sin((u * 3.0 + n * 1.8) * Math.PI));
        const micro = (hash2i(x, y, seed + 23) - 0.5) * 14;
        let col = lerpRgb([14, 21, 18], [26, 38, 31], n);
        if (root < 0.14) {
          // Dark gnarled root ridge
          col = lerpRgb([28, 22, 18], [44, 34, 26], root / 0.14);
        }
        return [clampByte(col[0] + micro), clampByte(col[1] + micro), clampByte(col[2] + micro * 0.9), 255];
      });
    }

    // --- Row 1, Cols 2..4: Semi-Translucent Frozen Lake Ice (3 crystalline variants; Layer 1 sky shows beneath!) ---
    for (let v = 0; v < 3; v++) {
      const seed = 787 + v * 61;
      bakeCell(2 + v, 1, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 4, seed);
        const ridge = Math.abs(fbmTileable(u, vCoord, 8, seed + 19) - 0.5);
        const crack = ridge < 0.028;
        const frost = n > 0.67;
        let r = 98 + n * 48;
        let g = 166 + n * 54;
        let b = 206 + n * 42;
        let a = 128 + n * 42;
        if (crack) {
          // Razor-sharp crystalline ice fracture highlight & shadow
          r = 220; g = 244; b = 255; a = 212;
        } else if (frost) {
          r += 34; g += 30; b += 24; a += 35;
        }
        const sp = (hash2i(x, y, seed + 41) - 0.5) * 14;
        return [clampByte(r + sp), clampByte(g + sp), clampByte(b + sp), clampByte(a)];
      });
    }

    // --- Row 1, Cols 5..6: Flowing Mountain Riverbed (dark mossy cobbles + deep current depth) ---
    for (let v = 0; v < 2; v++) {
      const seed = 919 + v * 67;
      bakeCell(5 + v, 1, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 4, seed);
        const stone = fbmTileable(u, vCoord, 10, seed + 29);
        const ripple = Math.sin((u * 2.0 + vCoord * 5.0 + n * 1.4) * Math.PI) * 0.5 + 0.5;
        let col = lerpRgb([11, 22, 30], [22, 44, 56], n * 0.65 + ripple * 0.35);
        if (stone > 0.68) {
          // Submerged dark mossy river pebbles visible faintly under water
          col = lerpRgb(col, [32, 54, 58], (stone - 0.68) / 0.32);
        }
        const d = (hash2i(x, y, seed + 7) - 0.5) * 8;
        return [clampByte(col[0] + d), clampByte(col[1] + d), clampByte(col[2] + d + 4), 255];
      });
    }

    // --- Row 2, Cols 0..1: Dark Aged Taisho Cedar Interior Planks (tile 5) ---
    for (let v = 0; v < 2; v++) {
      const seed = 1031 + v * 47;
      bakeCell(v, 2, (x, y, u, vCoord) => {
        const plankH = 16;
        const plankRow = Math.floor(y / plankH);
        const localY = y % plankH;
        const seamX = (plankRow * 23 + v * 17 + 14) % S;
        const grain = fbmTileable(u * 0.5, vCoord * 2.5, 4, seed + plankRow * 13);
        const isSeam = localY === 0 || localY === plankH - 1 || x === seamX;
        let col = lerpRgb([66, 46, 30], [98, 70, 46], grain);
        if (plankRow % 2 === 1) {
          col = [clampByte(col[0] - 6), clampByte(col[1] - 5), clampByte(col[2] - 4)];
        }
        if (isSeam) {
          col = [34, 23, 15];
        } else if ((x === seamX + 3 || x === seamX - 3) && (localY === 3 || localY === plankH - 4)) {
          col = [26, 22, 22]; // Iron floor nail head
        }
        const micro = (hash2i(x, y, seed) - 0.5) * 9;
        return [clampByte(col[0] + micro), clampByte(col[1] + micro * 0.8), clampByte(col[2] + micro * 0.7), 255];
      });
    }

    // --- Row 2, Col 2 (Horizontal Bridge E-W) & Col 3 (Vertical Bridge N-S) ---
    for (let orient = 0; orient < 2; orient++) {
      const seed = 1153 + orient * 83;
      bakeCell(2 + orient, 2, (x, y, u, vCoord) => {
        const cross = orient === 0 ? x : y;
        const along = orient === 0 ? y : x;
        const plankW = 12;
        const idx = Math.floor(cross / plankW);
        const local = cross % plankW;
        const gap = local === 0;
        const beamEdge = along < 5 || along >= S - 5;
        if (gap && !beamEdge) {
          // Dark river peek between weathered bridge planks!
          return [14, 24, 30, 255];
        }
        const grain = fbmTileable(orient === 0 ? u * 2.0 : u * 0.5, orient === 0 ? vCoord * 0.5 : vCoord * 2.0, 4, seed + idx * 19);
        let col = beamEdge
          ? lerpRgb([52, 36, 24], [76, 54, 36], grain)
          : lerpRgb([78, 56, 37], [112, 82, 54], grain);
        // Mossy wear near outer edge rails
        if ((along >= 4 && along <= 8) || (along >= S - 9 && along <= S - 5)) {
          if (hash2i(x >> 1, y >> 1, seed + 7) > 0.72) {
            col = lerpRgb(col, [42, 66, 44], 0.55);
          }
        }
        // Iron bridge bolts
        if ((along === 7 || along === S - 8) && local === 6) {
          col = [34, 34, 38];
        }
        const d = (hash2i(x, y, seed + 3) - 0.5) * 11;
        return [clampByte(col[0] + d), clampByte(col[1] + d * 0.9), clampByte(col[2] + d * 0.8), 255];
      });
    }

    // --- Row 2, Cols 4..7: Building Wall Base Textures (4 architectural styles) ---
    for (let st = 0; st < 4; st++) {
      const seed = 1297 + st * 41;
      bakeCell(4 + st, 2, (x, y, u, vCoord) => {
        const grain = fbmTileable(u, vCoord, 6, seed);
        const isPost = x < 6 || x >= S - 6 || y < 5 || y >= S - 6;
        let col;
        if (st === 0) {
          // Dark cabin cedar logs
          const logSeam = y % 16 === 0;
          col = logSeam ? [24, 17, 12] : lerpRgb([58, 41, 28], [86, 63, 44], grain);
        } else if (st === 1) {
          // Cracked white-ash shrine plaster + aged vermilion timber posts
          col = isPost ? lerpRgb([86, 28, 30], [116, 38, 40], grain) : lerpRgb([118, 112, 102], [148, 141, 128], grain);
        } else if (st === 2) {
          // Fortified dark-charcoal guardhouse siding
          col = isPost ? [26, 24, 28] : lerpRgb([46, 42, 48], [68, 62, 72], grain);
        } else {
          // Weathered mossy tea-shed wood & stone footing
          col = y > 46 ? lerpRgb([52, 56, 58], [76, 80, 82], grain) : lerpRgb([64, 52, 38], [94, 76, 56], grain);
        }
        const d = (hash2i(x, y, seed + 5) - 0.5) * 12;
        return [clampByte(col[0] + d), clampByte(col[1] + d), clampByte(col[2] + d), 255];
      });
    }

    // --- Row 3, Cols 0..4: 5 Distinct 64x64 Building Roof Textures ---
    for (let st = 0; st < 5; st++) {
      const seed = 1481 + st * 67;
      bakeCell(st, 3, (x, y, u, vCoord) => {
        const n = fbmTileable(u, vCoord, 6, seed);
        const micro = (hash2i(x, y, seed + 11) - 0.5) * 12;
        let col;
        if (st === 0) {
          // Style 0: Woodcutter's Cabin — mossy weathered cedar wood shingles
          const rowH = 12;
          const rIdx = Math.floor(y / rowH);
          const ly = y % rowH;
          const colW = 10;
          const lx = (x + (rIdx % 2) * 5) % colW;
          col = ly === 0 || lx === 0 ? [28, 22, 17] : lerpRgb([64, 48, 34], [92, 70, 48], n);
          if (n > 0.68) col = lerpRgb(col, [42, 68, 46], (n - 0.68) / 0.32); // Roof moss!
        } else if (st === 1) {
          // Style 1: Ruined Mountain Shrine — dark slate Kawara tiles + moss & aged cracks
          const rowH = 14;
          const ly = y % rowH;
          const lx = (x + (Math.floor(y / rowH) % 2) * 8) % 16;
          const curve = Math.sin((lx / 16) * Math.PI);
          col = ly === 0 || lx === 0 ? [18, 20, 27] : lerpRgb([36, 40, 52], [68, 74, 92], curve * 0.65 + n * 0.35);
          if (n > 0.72) col = lerpRgb(col, [44, 68, 52], 0.5);
        } else if (st === 2) {
          // Style 2: Wisteria Guardhouse — deep indigo-charcoal Kawara + scattered violet wisteria blossoms
          const rowH = 12;
          const ly = y % rowH;
          const lx = (x + (Math.floor(y / rowH) % 2) * 8) % 16;
          const curve = Math.sin((lx / 16) * Math.PI);
          col = ly === 0 || lx === 0 ? [16, 15, 25] : lerpRgb([32, 30, 48], [62, 58, 86], curve * 0.6 + n * 0.4);
          if (hash2i(x >> 1, y >> 1, seed + 93) > 0.968) return [156, 128, 218, 255];
        } else if (st === 3) {
          // Style 3: Weathered Tea Shed — layered golden-brown mountain straw/thatch
          const streak = fbmTileable(u * 3.0, vCoord * 0.7, 6, seed + 31);
          const tie = y % 16 === 0;
          col = tie ? [46, 36, 24] : lerpRgb([78, 63, 40], [116, 95, 62], streak);
          if (n > 0.75) col = lerpRgb(col, [48, 66, 42], 0.45);
        } else {
          // Style 4: Mossy Watchtower Cottage — dark pine-slate shingles steeped in forest moss
          const rowH = 12;
          const ly = y % rowH;
          const lx = (x + (Math.floor(y / rowH) % 2) * 6) % 12;
          col = ly === 0 || lx === 0 ? [15, 22, 20] : lerpRgb([28, 44, 38], [52, 74, 60], n);
        }
        return [clampByte(col[0] + micro), clampByte(col[1] + micro), clampByte(col[2] + micro), 255];
      });
    }

    return canvas;
  }

  // ===========================================================================
  // UPDATE 2 (Section 3.1 & 3.3): PRE-BAKED 3/4 OVERHEAD UPRIGHT WORLD PROPS
  // Rendered at 2x pixel density (matches 960x540 RENDER_SCALE=2 framebuffer)
  // Upright orientation locked — horizontal flip + silhouette variety ONLY!
  // ===========================================================================
  buildWorldPropSprites() {
    // Helper: Paint organic dithered pixel foliage ellipse with top-left moonlight highlight & deep dark underside
    const foliageBlob = (ctx, cx, cy, rx, ry, darkCol, midCol, lightCol, seed) => {
      const x0 = Math.floor(cx - rx - 1);
      const x1 = Math.ceil(cx + rx + 1);
      const y0 = Math.floor(cy - ry - 1);
      const y1 = Math.ceil(cy + ry + 1);
      for (let py = y0; py <= y1; py += 2) {
        for (let pxPos = x0; pxPos <= x1; pxPos += 2) {
          const nx = (pxPos - cx) / rx;
          const ny = (py - cy) / ry;
          const jitter = (hash2i(pxPos >> 1, py >> 1, seed) - 0.5) * 0.28;
          const d = nx * nx + ny * ny + jitter;
          if (d <= 1.0) {
            const shade = -nx * 0.35 - ny * 0.55 + (hash2i(pxPos, py, seed + 17) - 0.5) * 0.35;
            ctx.fillStyle = shade > 0.26 ? lightCol : shade > -0.22 ? midCol : darkCol;
            ctx.fillRect(pxPos, py, 2, 2);
          }
        }
      }
    };

    // Helper: Furrowed 3/4 vertical bark trunk with flared roots
    const drawTrunk = (ctx, cx, baseY, topY, halfW, darkBark, midBark, lightBark, seed) => {
      for (let py = topY; py <= baseY; py += 2) {
        const t = (py - topY) / Math.max(1, baseY - topY);
        const flare = t > 0.78 ? (t - 0.78) * 2.2 : 0;
        const w = Math.max(2, halfW * (0.76 + t * 0.32 + flare));
        for (let pxPos = Math.floor(cx - w); pxPos <= Math.ceil(cx + w); pxPos += 2) {
          const u = (pxPos - (cx - w)) / Math.max(1, w * 2);
          const ridge = hash2i(pxPos >> 1, py >> 2, seed);
          ctx.fillStyle = u < 0.32 && ridge > 0.35 ? lightBark : u > 0.68 || ridge < 0.25 ? darkBark : midBark;
          ctx.fillRect(pxPos, py, 2, 2);
        }
      }
    };

    // --- 0: Short Sapling (3 variants, world 24x34 -> canvas 48x68) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(48, 68);
      const greens = [
        ['#0f1f18', '#1b382a', '#2c543e'],
        ['#12241a', '#21402e', '#345e43'],
        ['#14211b', '#20362b', '#314f3f'],
      ][v];
      drawTrunk(ctx, 24, 62, 34, 3, '#1e1612', '#34261e', '#4b382b', 10 + v);
      foliageBlob(ctx, 24, 34, 14, 11, greens[0], greens[1], greens[2], 20 + v);
      foliageBlob(ctx, 19, 24, 10, 9, greens[0], greens[1], greens[2], 30 + v);
      foliageBlob(ctx, 28, 22, 10, 9, greens[0], greens[1], greens[2], 40 + v);
      foliageBlob(ctx, 24, 14, 8, 7, greens[0], greens[1], greens[2], 50 + v);
      this.props.set(`prop_0_${v}`, { canvas, worldW: 48, worldH: 68, footWorldY: 62 });
    }

    // --- 1: Medium Mountain Pine (Phase 2.2: 2x scaled -> world 68x104) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(68, 104);
      const greens = [
        ['#0c1a16', '#163028', '#254c3d'],
        ['#0e1f19', '#1a382c', '#2b5542'],
        ['#0d191b', '#172e31', '#26494b'],
      ][v];
      drawTrunk(ctx, 34, 98, 42, 5.5, '#1a120f', '#2e2119', '#453327', 110 + v);
      // Tiered jagged dark mountain conifer boughs
      foliageBlob(ctx, 34, 64, 24, 13, greens[0], greens[1], greens[2], 120 + v);
      foliageBlob(ctx, 34, 48, 20, 12, greens[0], greens[1], greens[2], 130 + v);
      foliageBlob(ctx, 34, 32, 15, 11, greens[0], greens[1], greens[2], 140 + v);
      foliageBlob(ctx, 34, 18, 9, 9, greens[0], greens[1], greens[2], 150 + v);
      this.props.set(`prop_1_${v}`, { canvas, worldW: 68, worldH: 104, footWorldY: 98 });
    }

    // --- 2: Tall Ancient Cedar (Phase 2.2: 2x scaled -> world 80x140) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(80, 140);
      const greens = [
        ['#091412', '#122620', '#1f3f34'],
        ['#0b1713', '#152c23', '#234737'],
        ['#0a1316', '#132429', '#213c42'],
      ][v];
      drawTrunk(ctx, 40, 132, 48, 7.5, '#18110e', '#2b1f18', '#423025', 210 + v);
      // Moss clinging to lower ancient cedar trunk
      foliageBlob(ctx, 35, 114, 5, 8, '#13261a', '#1f3e29', '#2f593b', 215 + v);
      foliageBlob(ctx, 40, 74, 29, 15, greens[0], greens[1], greens[2], 220 + v);
      foliageBlob(ctx, 34, 56, 24, 14, greens[0], greens[1], greens[2], 230 + v);
      foliageBlob(ctx, 46, 50, 22, 13, greens[0], greens[1], greens[2], 240 + v);
      foliageBlob(ctx, 40, 34, 18, 13, greens[0], greens[1], greens[2], 250 + v);
      foliageBlob(ctx, 40, 18, 11, 10, greens[0], greens[1], greens[2], 260 + v);
      this.props.set(`prop_2_${v}`, { canvas, worldW: 80, worldH: 140, footWorldY: 132 });
    }

    // --- 3: Wide Gnarled Oak (Phase 2.2: 2x scaled -> world 104x108) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(104, 108);
      const greens = [
        ['#111c14', '#1e3321', '#2f4e31'],
        ['#141e16', '#243825', '#385437'],
        ['#171b14', '#293121', '#3e4a31'],
      ][v];
      drawTrunk(ctx, 52, 100, 52, 9, '#1b1410', '#31241c', '#4a382c', 310 + v);
      // Heavy twisted lateral limbs
      drawTrunk(ctx, 38, 66, 50, 4, '#1b1410', '#31241c', '#4a382c', 312 + v);
      drawTrunk(ctx, 66, 68, 52, 4, '#1b1410', '#31241c', '#4a382c', 314 + v);
      foliageBlob(ctx, 30, 46, 22, 16, greens[0], greens[1], greens[2], 320 + v);
      foliageBlob(ctx, 74, 48, 22, 16, greens[0], greens[1], greens[2], 330 + v);
      foliageBlob(ctx, 52, 34, 28, 19, greens[0], greens[1], greens[2], 340 + v);
      foliageBlob(ctx, 42, 22, 18, 13, greens[0], greens[1], greens[2], 350 + v);
      foliageBlob(ctx, 64, 24, 16, 12, greens[0], greens[1], greens[2], 360 + v);
      this.props.set(`prop_3_${v}`, { canvas, worldW: 104, worldH: 108, footWorldY: 100 });
    }

    // --- 4: Mount Fujikasane Wisteria Tree (Phase 2.2: 2x scaled -> world 96x120) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(96, 120);
      drawTrunk(ctx, 48, 112, 50, 7.5, '#1e161a', '#34262c', '#4e3b43', 410 + v);
      drawTrunk(ctx, 34, 68, 48, 4, '#1e161a', '#34262c', '#4e3b43', 412 + v);
      drawTrunk(ctx, 62, 66, 48, 4, '#1e161a', '#34262c', '#4e3b43', 414 + v);
      // Deep violet-indigo canopy base
      foliageBlob(ctx, 48, 36, 30, 19, '#1f1636', '#3a2961', '#5c4194', 420 + v);
      foliageBlob(ctx, 28, 42, 18, 14, '#241a3d', '#443070', '#6d4fa8', 430 + v);
      foliageBlob(ctx, 68, 42, 18, 14, '#241a3d', '#443070', '#6d4fa8', 440 + v);
      // Cascading vertical Wisteria blossom curtains!
      const curtains = [18, 26, 34, 42, 52, 60, 68, 76];
      for (let i = 0; i < curtains.length; i++) {
        const cx = curtains[i] + ((v + i) % 3) - 1;
        const top = 36 + ((i * 7 + v * 5) % 14);
        const len = 24 + ((i * 11 + v * 9) % 24);
        for (let dy = 0; dy < len; dy += 2) {
          const frac = dy / len;
          const w = frac < 0.7 ? 4 : 2;
          ctx.fillStyle = frac < 0.35 ? '#6d4db3' : frac < 0.72 ? '#9f7aea' : '#d6bcfa';
          ctx.fillRect(cx - w * 0.5, top + dy, w, 2);
        }
      }
      this.props.set(`prop_4_${v}`, { canvas, worldW: 96, worldH: 120, footWorldY: 112 });
    }

    // --- 5: Dense Tangled Bush (3 variants, world 22x18 -> canvas 44x36) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(44, 36);
      foliageBlob(ctx, 22, 22, 16, 10, '#0e1d15', '#1b3424', '#2c5036', 510 + v);
      foliageBlob(ctx, 14, 18, 10, 8, '#102117', '#1f3b29', '#31593d', 520 + v);
      foliageBlob(ctx, 30, 19, 10, 8, '#102117', '#1f3b29', '#31593d', 530 + v);
      if (v === 2) {
        // Rare wild wisteria / forest berry specks
        px(ctx, 16, 16, 2, 2, '#9f7aea');
        px(ctx, 26, 18, 2, 2, '#b794f4');
        px(ctx, 22, 12, 2, 2, '#9f7aea');
      }
      this.props.set(`prop_5_${v}`, { canvas, worldW: 22, worldH: 18, footWorldY: 16 });
    }

    // --- 6: Tall Grass / River Reeds (3 variants, world 16x16 -> canvas 32x32) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(32, 32);
      const blades = [6, 10, 14, 18, 22, 25];
      for (let i = 0; i < blades.length; i++) {
        const bx = blades[i];
        const h = 10 + ((i * 5 + v * 3) % 12);
        const lean = (i < 3 ? -1 : 1) * (1 + (i % 2));
        for (let step = 0; step < h; step += 2) {
          const t = step / h;
          const gx = bx + Math.round(lean * t * 3);
          const gy = 28 - step;
          ctx.fillStyle = t < 0.35 ? '#12241a' : t < 0.72 ? '#23442e' : '#3a6845';
          ctx.fillRect(gx, gy, 2, 2);
        }
      }
      this.props.set(`prop_6_${v}`, { canvas, worldW: 16, worldH: 16, footWorldY: 14 });
    }

    // --- 7: Fallen Broken Mossy Log (3 variants, world 34x16 -> canvas 68x32) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(68, 32);
      // Ground shadow under log
      px(ctx, 6, 24, 56, 5, 'rgba(6, 9, 12, 0.55)');
      // Horizontal cylinder log with dark bark ridges & splintered ends
      for (let y = 12; y <= 24; y += 2) {
        const shade = (y - 12) / 12;
        for (let x = 8; x <= 58; x += 2) {
          const r = hash2i(x >> 2, y >> 1, 700 + v);
          let col = shade < 0.32 ? '#4d392a' : shade < 0.72 ? '#36271c' : '#1e1510';
          if (r > 0.76 && shade < 0.45) col = '#2a4d33'; // Wet forest moss strip on top!
          ctx.fillStyle = col;
          ctx.fillRect(x, y, 2, 2);
        }
      }
      // Splintered hollow wood cross-section on left/right end
      px(ctx, 56, 14, 6, 10, '#5e4633');
      px(ctx, 58, 16, 3, 6, '#261a12');
      // Tiny pale forest shelf mushrooms
      if (v !== 1) {
        px(ctx, 24, 14, 4, 2, '#c8bfa6');
        px(ctx, 28, 16, 4, 2, '#a89f87');
      }
      this.props.set(`prop_7_${v}`, { canvas, worldW: 34, worldH: 16, footWorldY: 13 });
    }

    // --- 8: Moss-Covered Mountain Boulder (3 variants, world 28x24 -> canvas 56x48) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(56, 48);
      px(ctx, 8, 38, 40, 6, 'rgba(6, 9, 14, 0.58)');
      for (let y = 10; y <= 40; y += 2) {
        for (let x = 8; x <= 48; x += 2) {
          const nx = (x - 28) / 19;
          const ny = (y - 27) / 14;
          const crag = (hash2i(x >> 2, y >> 2, 810 + v) - 0.5) * 0.24;
          if (nx * nx + ny * ny + crag <= 1.0) {
            const topLight = -ny * 0.65 - nx * 0.3;
            const moss = ny < -0.15 && hash2i(x >> 1, y >> 1, 825 + v) > 0.48;
            if (moss) {
              ctx.fillStyle = topLight > 0.2 ? '#34593d' : '#203b28';
            } else {
              ctx.fillStyle = topLight > 0.3 ? '#66707a' : topLight > -0.15 ? '#434b54' : '#242930';
            }
            ctx.fillRect(x, y, 2, 2);
          }
        }
      }
      // Crisp dark stone fissure crack
      px(ctx, 24, 20, 2, 10, '#181c21');
      px(ctx, 26, 28, 4, 2, '#181c21');
      this.props.set(`prop_8_${v}`, { canvas, worldW: 28, worldH: 24, footWorldY: 21 });
    }

    // --- 9: Wooden Porch Crate / Firewood Stack / Split Fence (3 variants, world 22x20 -> canvas 44x40) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(44, 40);
      px(ctx, 6, 33, 32, 5, 'rgba(6, 8, 12, 0.55)');
      if (v === 0) {
        // 3/4 Supply Crate (top lid + front face + diagonal brace)
        px(ctx, 8, 10, 28, 10, '#6e5036');
        px(ctx, 10, 12, 24, 6, '#826042');
        px(ctx, 8, 20, 28, 14, '#4a3523');
        px(ctx, 10, 22, 24, 10, '#5c422c');
        px(ctx, 8, 10, 28, 2, '#291c12');
        px(ctx, 8, 20, 28, 2, '#291c12');
        px(ctx, 8, 32, 28, 2, '#291c12');
        px(ctx, 8, 10, 2, 24, '#291c12');
        px(ctx, 34, 10, 2, 24, '#291c12');
        for (let k = 0; k < 10; k += 2) px(ctx, 12 + k * 2, 22 + k, 4, 2, '#3a281a');
      } else if (v === 1) {
        // Stacked Cut Firewood Logs
        const logs = [[12, 26], [22, 26], [32, 26], [17, 19], [27, 19], [22, 12]];
        for (const [lx, ly] of logs) {
          px(ctx, lx - 5, ly - 3, 10, 7, '#3b291c');
          px(ctx, lx - 3, ly - 2, 6, 5, '#8c6948');
          px(ctx, lx - 1, ly, 2, 2, '#5c4129');
        }
      } else {
        // Weathered Split-Rail Wooden Fence Post
        px(ctx, 8, 12, 5, 22, '#3e2c1e');
        px(ctx, 31, 12, 5, 22, '#3e2c1e');
        px(ctx, 10, 13, 2, 20, '#634832');
        px(ctx, 33, 13, 2, 20, '#634832');
        px(ctx, 6, 17, 32, 4, '#59402b');
        px(ctx, 6, 25, 32, 4, '#4a3523');
      }
      this.props.set(`prop_9_${v}`, { canvas, worldW: 22, worldH: 20, footWorldY: 18 });
    }

    // --- 10: Pebbles, Twigs & Forest Debris (3 variants, world 16x12 -> canvas 32x24) ---
    for (let v = 0; v < 3; v++) {
      const { canvas, ctx } = createCanvas(32, 24);
      const stones = [
        [6, 14, 6, 4],
        [15, 10, 8, 5],
        [22, 16, 5, 4],
        [11, 18, 4, 3],
      ];
      for (let i = 0; i < stones.length; i++) {
        const [sx, sy, sw, sh] = stones[i];
        const ox = ((v * 5 + i * 3) % 5) - 2;
        px(ctx, sx + ox, sy, sw, sh, '#2d3338');
        px(ctx, sx + ox + 1, sy, sw - 2, sh - 2, i % 2 === 0 ? '#576068' : '#4a5248');
      }
      if (v === 1) {
        // Fallen twig
        px(ctx, 6, 8, 14, 2, '#3b2b1e');
        px(ctx, 16, 6, 4, 2, '#4d3827');
      } else if (v === 2) {
        // Fallen wisteria petal cluster
        px(ctx, 10, 8, 2, 2, '#a78bfa');
        px(ctx, 20, 12, 2, 2, '#c4b5fd');
      }
      this.props.set(`prop_10_${v}`, { canvas, worldW: 16, worldH: 12, footWorldY: 10 });
    }
  }
}
