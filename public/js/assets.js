// Modular Drop-In AssetManager for Demon Slayer Counterfeit
// Strict Pixel Grid Standard: 32x32 Character/Demon Frames, 16x16 World Tiles, 24x24 Skill Icons

export const TILE_SIZE = 16;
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

export class AssetManager {
  constructor() {
    this.manifest = null;
    this.sheets = new Map(); // key -> { canvas/image, frameWidth, frameHeight, frames, isCustom }
    this.iconUrls = new Map(); // skillId -> dataURL
    this.ready = false;
  }

  async init() {
    // 1. Build crisp programmatic pixel-art sheets immediately (guaranteed instant readiness)
    this.buildProgrammaticAssets();

    // 2. Load manifest.json and automatically upgrade any key whose PNG exists in public/assets/
    try {
      const resp = await fetch('assets/manifest.json', { cache: 'no-cache' });
      if (resp.ok) {
        this.manifest = await resp.json();
        const entries = Object.entries(this.manifest.sprites || {});
        await Promise.all(
          entries.map(([key, meta]) => this.tryLoadCustomSheet(key, meta))
        );
      }
    } catch {
      // Offline or manifest unavailable: programmatic pixel-art sheets stay active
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
        if (key.startsWith('icon_skill_')) {
          const id = Number(key.replace('icon_skill_', ''));
          this.iconUrls.set(id, meta.path);
        }
        resolve(true);
      };
      img.onerror = () => resolve(false);
      img.src = meta.path;
    });
  }

  drawFrame(ctx, key, frameIndex, dx, dy, flipX = false) {
    const sheet = this.sheets.get(key);
    if (!sheet) return;
    const f = ((Math.floor(frameIndex) % sheet.frames) + sheet.frames) % sheet.frames;
    const sx = f * sheet.frameWidth;
    const w = sheet.frameWidth;
    const h = sheet.frameHeight;

    if (flipX) {
      ctx.save();
      ctx.translate(Math.round(dx + w), Math.round(dy));
      ctx.scale(-1, 1);
      ctx.drawImage(sheet.source, sx, 0, w, h, 0, 0, w, h);
      ctx.restore();
    } else {
      ctx.drawImage(sheet.source, sx, 0, w, h, Math.round(dx), Math.round(dy), w, h);
    }
  }

  getSkillIconUrl(skillId) {
    return this.iconUrls.get(skillId) || '';
  }

  buildProgrammaticAssets() {
    // Tanjiro 32x32 walk sheets (4 directions × 4 frames)
    this.sheets.set('tanjiro_walk_down', this.makeTanjiroSheet('down'));
    this.sheets.set('tanjiro_walk_up', this.makeTanjiroSheet('up'));
    this.sheets.set('tanjiro_walk_left', this.makeTanjiroSheet('left'));
    this.sheets.set('tanjiro_walk_right', this.makeTanjiroSheet('right'));
    this.sheets.set('tanjiro_slash', this.makeTanjiroSheet('down'));

    // Demons 32x32 sheets (4 frames each)
    this.sheets.set('demon_stalker', this.makeDemonSheet('stalker'));
    this.sheets.set('demon_feral', this.makeDemonSheet('feral'));
    this.sheets.set('demon_brute', this.makeDemonSheet('brute'));

    // 16x16 Forest Tileset (5 tile types × 16px = 80x16)
    this.sheets.set('tileset_forest', this.makeForestTileset());

    // Shrine Torch prop (16x24, 3 flicker frames)
    this.sheets.set('shrine_torch', this.makeTorchSheet());

    // 8 Skill Icons (24x24 pixel art)
    for (let id = 1; id <= 8; id++) {
      const sheet = this.makeSkillIcon(id);
      this.sheets.set(`icon_skill_${id}`, sheet);
      this.iconUrls.set(id, sheet.source.toDataURL());
    }
  }

  makeTanjiroSheet(dir) {
    const frames = 4;
    const { canvas, ctx } = createCanvas(32 * frames, 32);

    for (let f = 0; f < frames; f++) {
      const ox = f * 32;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const legL = f === 1 ? -1 : f === 3 ? 1 : 0;
      const legR = -legL;

      // Ground contact shadow (bottom-center over 16x16 foot hitbox)
      px(ctx, ox + 10, 28, 12, 3, 'rgba(6, 10, 18, 0.55)');

      // Feet / Zori sandals & white kyahan leg wraps
      px(ctx, ox + 12, 25 + legL, 3, 4, '#dfe6ee');
      px(ctx, ox + 17, 25 + legR, 3, 4, '#dfe6ee');
      px(ctx, ox + 12, 28 + legL, 3, 2, '#5c3a21');
      px(ctx, ox + 17, 28 + legR, 3, 2, '#5c3a21');

      // Dark Demon Slayer Corps hakama pants
      px(ctx, ox + 11, 21 + bob, 10, 5, '#191f2b');
      px(ctx, ox + 11, 20 + bob, 10, 1, '#e8edf5'); // White belt

      // Torso: Iconic Green & Black Ichimatsu Checkered Haori
      const haoriTop = 13 + bob;
      const haoriX = dir === 'left' || dir === 'right' ? 11 : 9;
      const haoriW = dir === 'left' || dir === 'right' ? 10 : 14;
      for (let hy = 0; hy < 9; hy++) {
        for (let hx = 0; hx < haoriW; hx++) {
          const check = (Math.floor(hx / 2) + Math.floor(hy / 2)) % 2 === 0;
          px(ctx, ox + haoriX + hx, haoriTop + hy, 1, 1, check ? '#1b9e6e' : '#10151c');
        }
      }
      // Center Corps uniform lapel when facing down
      if (dir === 'down') {
        px(ctx, ox + 14, haoriTop, 4, 7, '#1b202c');
        px(ctx, ox + 15, haoriTop + 2, 2, 1, '#d8c593'); // Brass button
        px(ctx, ox + 15, haoriTop + 4, 2, 1, '#d8c593');
      }

      // Nichirin katana scabbard on waist
      if (dir === 'left') {
        px(ctx, ox + 16, 19 + bob, 9, 2, '#0d1016');
        px(ctx, ox + 14, 19 + bob, 2, 2, '#a32638');
      } else if (dir === 'right') {
        px(ctx, ox + 7, 19 + bob, 9, 2, '#0d1016');
        px(ctx, ox + 16, 19 + bob, 2, 2, '#a32638');
      } else {
        px(ctx, ox + 7, 18 + bob, 3, 5, '#0d1016');
      }

      // Head & Burgundy Hair
      const headY = 5 + bob;
      // Hair base silhouette
      px(ctx, ox + 10, headY, 12, 9, '#32101a');
      px(ctx, ox + 9, headY + 2, 14, 6, '#32101a');
      // Burgundy hair highlights & spiky top tufts
      px(ctx, ox + 11, headY - 1, 3, 2, '#6c1f33');
      px(ctx, ox + 15, headY - 2, 4, 3, '#6c1f33');
      px(ctx, ox + 19, headY, 3, 2, '#5a1a2b');
      px(ctx, ox + 10, headY + 2, 2, 3, '#5a1a2b');
      px(ctx, ox + 20, headY + 2, 2, 3, '#5a1a2b');

      if (dir === 'down') {
        // Face
        px(ctx, ox + 11, headY + 4, 10, 5, '#f6d2b6');
        // Forehead scar (upper left)
        px(ctx, ox + 12, headY + 3, 2, 2, '#9c2235');
        // Dark crimson eyes
        px(ctx, ox + 12, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 18, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 12, headY + 6, 1, 1, '#ffccd5');
        px(ctx, ox + 18, headY + 6, 1, 1, '#ffccd5');
        // Hanafuda earrings
        px(ctx, ox + 10, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 10, headY + 9, 1, 1, '#e63946');
        px(ctx, ox + 21, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 21, headY + 9, 1, 1, '#e63946');
      } else if (dir === 'up') {
        // Back of spiky burgundy hair
        px(ctx, ox + 10, headY + 2, 12, 7, '#2d0f18');
        px(ctx, ox + 12, headY + 2, 8, 4, '#5a1b2c');
        // Hanafuda earrings peeking on sides
        px(ctx, ox + 9, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 22, headY + 8, 1, 3, '#f2f5f9');
      } else if (dir === 'left') {
        px(ctx, ox + 10, headY + 4, 7, 5, '#f6d2b6');
        px(ctx, ox + 11, headY + 3, 2, 2, '#9c2235');
        px(ctx, ox + 11, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 11, headY + 6, 1, 1, '#ffccd5');
        px(ctx, ox + 16, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 16, headY + 9, 1, 1, '#e63946');
      } else {
        px(ctx, ox + 15, headY + 4, 7, 5, '#f6d2b6');
        px(ctx, ox + 19, headY + 3, 2, 2, '#9c2235');
        px(ctx, ox + 19, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 20, headY + 6, 1, 1, '#ffccd5');
        px(ctx, ox + 15, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 15, headY + 9, 1, 1, '#e63946');
      }
    }

    return { source: canvas, frameWidth: 32, frameHeight: 32, frames, isCustom: false };
  }

  makeDemonSheet(kind) {
    const frames = 4;
    const { canvas, ctx } = createCanvas(32 * frames, 32);

    for (let f = 0; f < frames; f++) {
      const ox = f * 32;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const step = f === 1 ? -1 : f === 3 ? 1 : 0;

      if (kind === 'stalker') {
        // Pale violet-grey hunched stalker demon with tattered indigo robe & crimson eyes
        px(ctx, ox + 10, 28, 12, 3, 'rgba(6, 5, 14, 0.58)');
        px(ctx, ox + 12, 24 + step, 3, 5, '#8c839e');
        px(ctx, ox + 17, 24 - step, 3, 5, '#8c839e');
        // Tattered robe
        px(ctx, ox + 9, 15 + bob, 14, 10, '#2a223b');
        px(ctx, ox + 11, 16 + bob, 10, 7, '#3b2e52');
        px(ctx, ox + 9, 24 + bob, 3, 2, '#1d172a');
        px(ctx, ox + 20, 24 + bob, 3, 2, '#1d172a');
        // Long clawed arms
        px(ctx, ox + 6, 16 + bob + step, 3, 7, '#a79db8');
        px(ctx, ox + 23, 16 + bob - step, 3, 7, '#a79db8');
        px(ctx, ox + 6, 22 + bob + step, 2, 2, '#ff3355');
        px(ctx, ox + 24, 22 + bob - step, 2, 2, '#ff3355');
        // Head & wild dark-violet hair
        px(ctx, ox + 10, 7 + bob, 12, 9, '#b8aec9');
        px(ctx, ox + 9, 5 + bob, 14, 5, '#1b1429');
        px(ctx, ox + 11, 4 + bob, 4, 2, '#2d1f47');
        px(ctx, ox + 17, 4 + bob, 4, 2, '#2d1f47');
        // Glowing demon eyes & fanged grin
        px(ctx, ox + 12, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 18, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 13, 14 + bob, 6, 1, '#2c0b16');
      } else if (kind === 'feral') {
        // Fast crimson-maned agile predator demon
        px(ctx, ox + 8, 28, 16, 3, 'rgba(12, 4, 10, 0.58)');
        px(ctx, ox + 10, 23 + step, 3, 6, '#7a2538');
        px(ctx, ox + 19, 23 - step, 3, 6, '#7a2538');
        // Hunched muscular torso
        px(ctx, ox + 9, 15 + bob, 14, 9, '#4f1727');
        px(ctx, ox + 11, 16 + bob, 10, 6, '#872941');
        // Razor claws extended wide
        px(ctx, ox + 4, 15 + bob, 5, 4, '#c4455d');
        px(ctx, ox + 23, 15 + bob, 5, 4, '#c4455d');
        px(ctx, ox + 3, 18 + bob, 2, 3, '#fff0f3');
        px(ctx, ox + 27, 18 + bob, 2, 3, '#fff0f3');
        // Wild crimson mane & amber-red predator eyes
        px(ctx, ox + 8, 7 + bob, 16, 9, '#8c162c');
        px(ctx, ox + 10, 9 + bob, 12, 7, '#d6b4b8');
        px(ctx, ox + 11, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 18, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 12, 11 + bob, 1, 2, '#c1121f');
        px(ctx, ox + 19, 11 + bob, 1, 2, '#c1121f');
      } else {
        // Brute Horned Oni (huge silhouette filling 32x32!)
        px(ctx, ox + 6, 28, 20, 3, 'rgba(6, 6, 16, 0.65)');
        px(ctx, ox + 9, 23 + step, 5, 6, '#393259');
        px(ctx, ox + 18, 23 - step, 5, 6, '#393259');
        // Massive torso & tattered war loincloth
        px(ctx, ox + 5, 11 + bob, 22, 13, '#4c4073');
        px(ctx, ox + 7, 12 + bob, 18, 9, '#625294');
        // Glowing blood-vein markings across chest
        px(ctx, ox + 11, 14 + bob, 2, 5, '#e63956');
        px(ctx, ox + 19, 14 + bob, 2, 5, '#e63956');
        px(ctx, ox + 13, 16 + bob, 6, 2, '#e63956');
        // Heavy fists
        px(ctx, ox + 2, 15 + bob + step, 4, 8, '#3f3563');
        px(ctx, ox + 26, 15 + bob - step, 4, 8, '#3f3563');
        // Oni Head & Curved Ivory Horns
        px(ctx, ox + 10, 4 + bob, 12, 9, '#5d4e8c');
        px(ctx, ox + 7, 1 + bob, 3, 5, '#f2e8cf'); // Left horn
        px(ctx, ox + 22, 1 + bob, 3, 5, '#f2e8cf'); // Right horn
        px(ctx, ox + 6, 0 + bob, 2, 2, '#ffffff');
        px(ctx, ox + 24, 0 + bob, 2, 2, '#ffffff');
        // Fierce crimson eyes & fangs
        px(ctx, ox + 12, 7 + bob, 3, 2, '#ff2a55');
        px(ctx, ox + 17, 7 + bob, 3, 2, '#ff2a55');
        px(ctx, ox + 12, 11 + bob, 2, 2, '#ffffff');
        px(ctx, ox + 18, 11 + bob, 2, 2, '#ffffff');
      }
    }

    return { source: canvas, frameWidth: 32, frameHeight: 32, frames, isCustom: false };
  }

  makeForestTileset() {
    const frames = 5;
    const { canvas, ctx } = createCanvas(16 * frames, 16);

    // Tile 0: Moonlit Forest Grass
    {
      const ox = 0;
      px(ctx, ox, 0, 16, 16, '#1f362c');
      px(ctx, ox + 2, 3, 2, 1, '#2a4a3b');
      px(ctx, ox + 10, 2, 2, 2, '#182b23');
      px(ctx, ox + 6, 8, 3, 1, '#2b4d3d');
      px(ctx, ox + 12, 12, 2, 1, '#315946');
      px(ctx, ox + 3, 13, 1, 2, '#2a4a3b');
      // Subtle fallen wisteria petal
      px(ctx, ox + 11, 6, 1, 1, '#8c7ae6');
    }

    // Tile 1: Solid Obstacle (Dark Pine Canopy / Mossy Shrine Stone Wall)
    {
      const ox = 16;
      px(ctx, ox, 0, 16, 16, '#131d21');
      // Top bevel highlight
      px(ctx, ox + 1, 1, 14, 10, '#223836');
      px(ctx, ox + 2, 2, 12, 7, '#2d4b45');
      px(ctx, ox + 3, 2, 10, 2, '#3d6359');
      // Pine needles / stone crevices
      px(ctx, ox + 4, 5, 2, 2, '#182b29');
      px(ctx, ox + 10, 6, 3, 2, '#182b29');
      // Dark front base wall face
      px(ctx, ox, 11, 16, 5, '#0f161b');
      px(ctx, ox + 2, 12, 5, 3, '#1a252e');
      px(ctx, ox + 9, 12, 5, 3, '#1a252e');
    }

    // Tile 2: Frozen Mist / Ice Ground
    {
      const ox = 32;
      px(ctx, ox, 0, 16, 16, '#5ca8cc');
      px(ctx, ox + 1, 1, 14, 14, '#7ac6e8');
      // Crystalline frost sheen & specular cracks
      px(ctx, ox + 2, 2, 5, 2, '#bce9ff');
      px(ctx, ox + 4, 4, 2, 2, '#d8f4ff');
      px(ctx, ox + 9, 8, 4, 2, '#b3e3fa');
      px(ctx, ox + 7, 6, 1, 5, '#4b92b5');
      px(ctx, ox + 8, 10, 3, 1, '#4b92b5');
      px(ctx, ox + 12, 3, 2, 1, '#ffffff');
    }

    // Tile 3: Blood Demon Gust / Wind Zone
    {
      const ox = 48;
      px(ctx, ox, 0, 16, 16, '#361b2a');
      px(ctx, ox + 1, 1, 14, 14, '#432135');
      // Swirling wind-carved glyphs
      px(ctx, ox + 2, 4, 7, 1, '#9e4770');
      px(ctx, ox + 8, 5, 2, 1, '#cf6a95');
      px(ctx, ox + 5, 9, 8, 1, '#9e4770');
      px(ctx, ox + 4, 10, 2, 1, '#cf6a95');
      px(ctx, ox + 2, 13, 5, 1, '#7a3355');
    }

    // Tile 4: Moonlit Shrine Stone Courtyard
    {
      const ox = 64;
      px(ctx, ox, 0, 16, 16, '#2d3242');
      px(ctx, ox + 1, 1, 6, 6, '#3b4257');
      px(ctx, ox + 8, 1, 7, 6, '#373e52');
      px(ctx, ox + 1, 8, 8, 7, '#373e52');
      px(ctx, ox + 10, 8, 5, 7, '#3f475e');
      // Subtle top stone edge highlight
      px(ctx, ox + 1, 1, 6, 1, '#4c5670');
      px(ctx, ox + 10, 8, 5, 1, '#4c5670');
    }

    return { source: canvas, frameWidth: 16, frameHeight: 16, frames, isCustom: false };
  }

  makeTorchSheet() {
    const frames = 3;
    const { canvas, ctx } = createCanvas(16 * frames, 24);
    for (let f = 0; f < frames; f++) {
      const ox = f * 16;
      const shift = f === 1 ? -1 : f === 2 ? 1 : 0;
      // Stone brazier stand
      px(ctx, ox + 5, 19, 6, 4, '#444b5e');
      px(ctx, ox + 6, 12, 4, 8, '#323847');
      px(ctx, ox + 4, 10, 8, 3, '#545d73');
      // Animated fire flame
      px(ctx, ox + 5 + shift, 5, 6, 6, '#ff6b1a');
      px(ctx, ox + 6 + shift, 3, 4, 6, '#ffaa2b');
      px(ctx, ox + 7, 6, 2, 4, '#fff2a6');
    }
    return { source: canvas, frameWidth: 16, frameHeight: 24, frames, isCustom: false };
  }

  makeSkillIcon(id) {
    const { canvas, ctx } = createCanvas(24, 24);
    const isFire = id === 8;
    const isUlt = id === 7 || id === 8;

    // Frame background
    px(ctx, 0, 0, 24, 24, isFire ? '#2b120e' : isUlt ? '#0b2233' : '#111b2c');
    px(ctx, 1, 1, 22, 22, isFire ? '#3d1912' : isUlt ? '#11324a' : '#18263d');

    if (id === 1) {
      // Water Surface Slash: horizontal gleaming cyan blade wave
      px(ctx, 3, 11, 18, 3, '#22b8ff');
      px(ctx, 5, 10, 14, 2, '#99ecff');
      px(ctx, 15, 8, 5, 2, '#ffffff');
      px(ctx, 4, 14, 12, 2, '#1d6fd9');
    } else if (id === 2) {
      // Water Wheel: spinning circular cyan ring
      ctx.strokeStyle = '#38d2ff';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(12, 12, 7, 0, Math.PI * 2);
      ctx.stroke();
      px(ctx, 10, 3, 4, 3, '#d6f8ff');
      px(ctx, 10, 18, 4, 3, '#1f7ee8');
    } else if (id === 3) {
      // Flowing Dance: graceful S-curve ribbon
      px(ctx, 4, 16, 6, 3, '#44d4ff');
      px(ctx, 8, 12, 7, 3, '#73daca');
      px(ctx, 12, 8, 7, 3, '#b8f7ff');
      px(ctx, 16, 5, 4, 3, '#ffffff');
    } else if (id === 4) {
      // Striking Tide: triple stacked slash crescents
      px(ctx, 4, 6, 14, 2, '#8ce8ff');
      px(ctx, 6, 11, 14, 2, '#38c7ff');
      px(ctx, 4, 16, 14, 2, '#1b8cff');
    } else if (id === 5) {
      // Whirlpool: concentric swirling spiral
      px(ctx, 5, 5, 14, 2, '#4cc9ff');
      px(ctx, 17, 5, 2, 12, '#4cc9ff');
      px(ctx, 7, 17, 12, 2, '#2491eb');
      px(ctx, 5, 8, 2, 10, '#2491eb');
      px(ctx, 9, 9, 6, 6, '#a8f0ff');
      px(ctx, 11, 11, 2, 2, '#ffffff');
    } else if (id === 6) {
      // Waterfall Basin: heavy downward torrent + splash
      px(ctx, 9, 3, 6, 12, '#27a3ff');
      px(ctx, 11, 3, 2, 12, '#bceeff');
      px(ctx, 4, 16, 16, 3, '#52d4ff');
      px(ctx, 2, 14, 4, 2, '#c8f5ff');
      px(ctx, 18, 14, 4, 2, '#c8f5ff');
    } else if (id === 7) {
      // Tenth Form: Constant Flux (Water Dragon)
      px(ctx, 4, 15, 6, 4, '#1c8eff');
      px(ctx, 8, 11, 6, 4, '#38d2ff');
      px(ctx, 11, 6, 8, 5, '#8cf0ff');
      px(ctx, 16, 5, 4, 4, '#ffffff');
      px(ctx, 18, 6, 1, 1, '#081826'); // Dragon eye
      px(ctx, 5, 7, 4, 2, '#5ce1ff');
    } else if (id === 8) {
      // Hinokami Kagura: Solar Fire Ring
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
}
