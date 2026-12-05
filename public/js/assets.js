// Modular Drop-In AssetManager for Demon Slayer Counterfeit 2.0
// Locked Pixel Grid Standard: 32x32 Character/Demon Frames, 16x16 World Tiles, 24x24 Skill Icons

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
    this.sheets = new Map();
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

  getPortraitUrl(speaker, emotion) {
    const key = `portrait_${speaker}_${emotion}`;
    if (this.portraitUrls.has(key)) return this.portraitUrls.get(key);
    const fallbackKey = speaker === 'teoni' ? 'portrait_teoni_menacing' : 'portrait_tanjiro_neutral';
    return this.portraitUrls.get(fallbackKey) || '';
  }

  buildProgrammaticAssets() {
    // Tanjiro 32x32 walk sheets (4 directions x 4 frames) + guard stance
    this.sheets.set('tanjiro_walk_down', this.makeTanjiroSheet('down'));
    this.sheets.set('tanjiro_walk_up', this.makeTanjiroSheet('up'));
    this.sheets.set('tanjiro_walk_left', this.makeTanjiroSheet('left'));
    this.sheets.set('tanjiro_walk_right', this.makeTanjiroSheet('right'));
    this.sheets.set('tanjiro_slash', this.makeTanjiroSheet('down'));
    this.sheets.set('tanjiro_guard', this.makeTanjiroSheet('down'));

    // 3 Forest Demon Archetypes (32x32 x 4 frames) + Boss Teoni (48x48 x 4 frames)
    this.sheets.set('demon_normal', this.makeDemonSheet('normal'));
    this.sheets.set('demon_swift', this.makeDemonSheet('swift'));
    this.sheets.set('demon_brute', this.makeDemonSheet('brute'));
    this.sheets.set('boss_teoni', this.makeTeoniSheet());

    // 16x16 Mount Fujikasane Tileset & Items
    this.sheets.set('tileset_forest', this.makeForestTileset());
    this.sheets.set('building_roof', this.makeRoofTile());
    this.sheets.set('herb_heal', this.makeHerbSprite());

    // Landmarks & Parallax Props
    this.sheets.set('stone_lantern', this.makeLanternSheet(0));
    this.sheets.set('wisteria_lantern', this.makeLanternSheet(1));
    this.sheets.set('torii_gate', this.makeToriiGate());
    this.sheets.set('canopy_parallax', this.makeCanopySheet());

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
  }

  makeTanjiroSheet(dir) {
    const frames = 4;
    const { canvas, ctx } = createCanvas(32 * frames, 32);

    for (let f = 0; f < frames; f++) {
      const ox = f * 32;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const legL = f === 1 ? -1 : f === 3 ? 1 : 0;
      const legR = -legL;

      px(ctx, ox + 10, 28, 12, 3, 'rgba(6, 10, 18, 0.55)');
      px(ctx, ox + 12, 25 + legL, 3, 4, '#dfe6ee');
      px(ctx, ox + 17, 25 + legR, 3, 4, '#dfe6ee');
      px(ctx, ox + 12, 28 + legL, 3, 2, '#5c3a21');
      px(ctx, ox + 17, 28 + legR, 3, 2, '#5c3a21');

      px(ctx, ox + 11, 21 + bob, 10, 5, '#191f2b');
      px(ctx, ox + 11, 20 + bob, 10, 1, '#e8edf5');

      const haoriTop = 13 + bob;
      const haoriX = dir === 'left' || dir === 'right' ? 11 : 9;
      const haoriW = dir === 'left' || dir === 'right' ? 10 : 14;
      for (let hy = 0; hy < 9; hy++) {
        for (let hx = 0; hx < haoriW; hx++) {
          const check = (Math.floor(hx / 2) + Math.floor(hy / 2)) % 2 === 0;
          px(ctx, ox + haoriX + hx, haoriTop + hy, 1, 1, check ? '#1b9e6e' : '#10151c');
        }
      }
      if (dir === 'down') {
        px(ctx, ox + 14, haoriTop, 4, 7, '#1b202c');
        px(ctx, ox + 15, haoriTop + 2, 2, 1, '#d8c593');
        px(ctx, ox + 15, haoriTop + 4, 2, 1, '#d8c593');
      }

      if (dir === 'left') {
        px(ctx, ox + 16, 19 + bob, 9, 2, '#0d1016');
        px(ctx, ox + 14, 19 + bob, 2, 2, '#a32638');
      } else if (dir === 'right') {
        px(ctx, ox + 7, 19 + bob, 9, 2, '#0d1016');
        px(ctx, ox + 16, 19 + bob, 2, 2, '#a32638');
      } else {
        px(ctx, ox + 7, 18 + bob, 3, 5, '#0d1016');
      }

      const headY = 5 + bob;
      px(ctx, ox + 10, headY, 12, 9, '#32101a');
      px(ctx, ox + 9, headY + 2, 14, 6, '#32101a');
      px(ctx, ox + 11, headY - 1, 3, 2, '#6c1f33');
      px(ctx, ox + 15, headY - 2, 4, 3, '#6c1f33');
      px(ctx, ox + 19, headY, 3, 2, '#5a1a2b');
      px(ctx, ox + 10, headY + 2, 2, 3, '#5a1a2b');
      px(ctx, ox + 20, headY + 2, 2, 3, '#5a1a2b');

      if (dir === 'down') {
        px(ctx, ox + 11, headY + 4, 10, 5, '#f6d2b6');
        px(ctx, ox + 12, headY + 3, 2, 2, '#9c2235');
        px(ctx, ox + 12, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 18, headY + 6, 2, 2, '#4a121d');
        px(ctx, ox + 12, headY + 6, 1, 1, '#ffccd5');
        px(ctx, ox + 18, headY + 6, 1, 1, '#ffccd5');
        px(ctx, ox + 10, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 10, headY + 9, 1, 1, '#e63946');
        px(ctx, ox + 21, headY + 8, 1, 3, '#f2f5f9');
        px(ctx, ox + 21, headY + 9, 1, 1, '#e63946');
      } else if (dir === 'up') {
        px(ctx, ox + 10, headY + 2, 12, 7, '#2d0f18');
        px(ctx, ox + 12, headY + 2, 8, 4, '#5a1b2c');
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

      if (kind === 'normal') {
        px(ctx, ox + 10, 28, 12, 3, 'rgba(6, 5, 14, 0.58)');
        px(ctx, ox + 12, 24 + step, 3, 5, '#8c839e');
        px(ctx, ox + 17, 24 - step, 3, 5, '#8c839e');
        px(ctx, ox + 9, 15 + bob, 14, 10, '#2a223b');
        px(ctx, ox + 11, 16 + bob, 10, 7, '#3b2e52');
        px(ctx, ox + 6, 16 + bob + step, 3, 7, '#a79db8');
        px(ctx, ox + 23, 16 + bob - step, 3, 7, '#a79db8');
        px(ctx, ox + 6, 22 + bob + step, 2, 2, '#ff3355');
        px(ctx, ox + 24, 22 + bob - step, 2, 2, '#ff3355');
        px(ctx, ox + 10, 7 + bob, 12, 9, '#b8aec9');
        px(ctx, ox + 9, 5 + bob, 14, 5, '#1b1429');
        px(ctx, ox + 12, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 18, 11 + bob, 2, 2, '#ff2442');
        px(ctx, ox + 13, 14 + bob, 6, 1, '#2c0b16');
      } else if (kind === 'swift') {
        px(ctx, ox + 8, 28, 16, 3, 'rgba(12, 4, 10, 0.58)');
        px(ctx, ox + 10, 23 + step, 3, 6, '#7a2538');
        px(ctx, ox + 19, 23 - step, 3, 6, '#7a2538');
        px(ctx, ox + 9, 15 + bob, 14, 9, '#4f1727');
        px(ctx, ox + 11, 16 + bob, 10, 6, '#872941');
        px(ctx, ox + 4, 15 + bob, 5, 4, '#c4455d');
        px(ctx, ox + 23, 15 + bob, 5, 4, '#c4455d');
        px(ctx, ox + 3, 18 + bob, 2, 3, '#fff0f3');
        px(ctx, ox + 27, 18 + bob, 2, 3, '#fff0f3');
        px(ctx, ox + 8, 7 + bob, 16, 9, '#8c162c');
        px(ctx, ox + 10, 9 + bob, 12, 7, '#d6b4b8');
        px(ctx, ox + 11, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 18, 11 + bob, 3, 2, '#ffb703');
        px(ctx, ox + 12, 11 + bob, 1, 2, '#c1121f');
        px(ctx, ox + 19, 11 + bob, 1, 2, '#c1121f');
      } else {
        px(ctx, ox + 6, 28, 20, 3, 'rgba(6, 6, 16, 0.65)');
        px(ctx, ox + 9, 23 + step, 5, 6, '#393259');
        px(ctx, ox + 18, 23 - step, 5, 6, '#393259');
        px(ctx, ox + 5, 11 + bob, 22, 13, '#4c4073');
        px(ctx, ox + 7, 12 + bob, 18, 9, '#625294');
        px(ctx, ox + 11, 14 + bob, 2, 5, '#e63956');
        px(ctx, ox + 19, 14 + bob, 2, 5, '#e63956');
        px(ctx, ox + 13, 16 + bob, 6, 2, '#e63956');
        px(ctx, ox + 2, 15 + bob + step, 4, 8, '#3f3563');
        px(ctx, ox + 26, 15 + bob - step, 4, 8, '#3f3563');
        px(ctx, ox + 10, 4 + bob, 12, 9, '#5d4e8c');
        px(ctx, ox + 7, 1 + bob, 3, 5, '#f2e8cf');
        px(ctx, ox + 22, 1 + bob, 3, 5, '#f2e8cf');
        px(ctx, ox + 12, 7 + bob, 3, 2, '#ff2a55');
        px(ctx, ox + 17, 7 + bob, 3, 2, '#ff2a55');
        px(ctx, ox + 12, 11 + bob, 2, 2, '#eee4cf');
        px(ctx, ox + 18, 11 + bob, 2, 2, '#eee4cf');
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

  // Boss: Teoni / Hand Demon (48x48 x 4 frames) — hulking grotesque mass of writhing pale-green arms
  makeTeoniSheet() {
    const frames = 4;
    const { canvas, ctx } = createCanvas(48 * frames, 48);

    for (let f = 0; f < frames; f++) {
      const ox = f * 48;
      const bob = f === 1 || f === 3 ? -1 : 0;
      const armShift = f === 1 ? -2 : f === 3 ? 2 : 0;

      // Wide hulking ground shadow
      px(ctx, ox + 8, 41, 32, 5, 'rgba(6, 8, 12, 0.65)');

      // Thick mossy-jade lower limbs
      px(ctx, ox + 13, 35 + bob, 8, 8, '#3d5948');
      px(ctx, ox + 27, 35 + bob, 8, 8, '#3d5948');
      px(ctx, ox + 12, 40 + bob, 9, 3, '#26382d');
      px(ctx, ox + 27, 40 + bob, 9, 3, '#26382d');

      // Massive grotesque torso covered in intertwined arms
      px(ctx, ox + 10, 14 + bob, 28, 24, '#5a7d65');
      px(ctx, ox + 8, 18 + bob, 32, 17, '#4c6e57');
      px(ctx, ox + 12, 16 + bob, 24, 18, '#6e9479');

      // Writhing outer grasping arms (left & right clusters)
      px(ctx, ox + 3, 14 + bob + armShift, 8, 5, '#7ba386');
      px(ctx, ox + 2, 22 + bob - armShift, 9, 5, '#688f73');
      px(ctx, ox + 4, 29 + bob + armShift, 8, 4, '#54755e');
      px(ctx, ox + 37, 14 + bob - armShift, 8, 5, '#7ba386');
      px(ctx, ox + 37, 22 + bob + armShift, 9, 5, '#688f73');
      px(ctx, ox + 36, 29 + bob - armShift, 8, 4, '#54755e');

      // Clawed hands / fingers gripping shoulders & crown
      px(ctx, ox + 11, 8 + bob, 7, 8, '#8ab395');
      px(ctx, ox + 30, 8 + bob, 7, 8, '#8ab395');
      px(ctx, ox + 16, 6 + bob, 16, 10, '#6e9479');
      // Dark creases between intertwined arms
      px(ctx, ox + 13, 20 + bob, 22, 2, '#2d4235');
      px(ctx, ox + 15, 27 + bob, 18, 2, '#2d4235');
      px(ctx, ox + 23, 14 + bob, 2, 20, '#2d4235');

      // Face peeking between clutching palms (pale greenish-grey + burning amber-red eyes)
      px(ctx, ox + 18, 11 + bob, 12, 9, '#93b59c');
      px(ctx, ox + 17, 13 + bob, 3, 6, '#587862'); // clutching fingers left
      px(ctx, ox + 28, 13 + bob, 3, 6, '#587862'); // clutching fingers right
      // Glowing slit eyes & snarling teeth
      px(ctx, ox + 20, 14 + bob, 3, 2, '#ff2e4c');
      px(ctx, ox + 25, 14 + bob, 3, 2, '#ff2e4c');
      px(ctx, ox + 21, 14 + bob, 1, 1, '#ffd166');
      px(ctx, ox + 26, 14 + bob, 1, 1, '#ffd166');
      px(ctx, ox + 20, 18 + bob, 8, 2, '#1f1014');
      px(ctx, ox + 21, 18 + bob, 2, 1, '#eee4cf');
      px(ctx, ox + 25, 18 + bob, 2, 1, '#eee4cf');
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
}
