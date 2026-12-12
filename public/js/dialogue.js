// Unified Bilingual Dialogue & Voice-Over Engine
// Reads runtime public/assets/dialogue.json edited via Sound Master Studio, displays expression portraits & moods,
// plays recorded VO per line with smooth ~150ms fade-out on skip/advance, and falls back to dialogue_type SFX when vo.file is null.

export const DIALOGUE_SCRIPTS = {
  opening: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Vigilant & Tense',
      emotion: 'serious',
      text: 'The wisteria blossoms end at this ridge... From here up the summit of Mount Fujikasane, demons prowl freely until dawn.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Focused',
      emotion: 'neutral',
      text: 'Total Concentration... Steady my lungs, quiet my footsteps, and remember every training drill Master Urokodaki gave me.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Determined',
      emotion: 'determined_smile',
      text: 'Wait for me, Nezuko. I will live through this night and see morning light again.',
    },
  ],
  camp_warning: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Urgent & Worried',
      emotion: 'panic_worried',
      text: 'I cannot linger inside a shelter for too long—if I stay still, the demons circling outside will pinpoint my scent.',
    },
  ],
  teoni: [
    {
      speaker: 'teoni',
      speakerName: 'Teoni',
      mood: 'Sadistic & Mocking',
      emotion: 'neutral',
      text: 'Hehehehe... Another little fox cub reeking of Sakonji Urokodaki\'s Water Breathing. Forty-seven years trapped inside this wisteria cage, and he still sends me fresh snacks!',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Furious Resolve',
      emotion: 'angry',
      text: 'Silence! Water Breathing, First Form—my blade will cleave straight through your thickened neck and finally let their souls rest!',
    },
  ],
  teoni_phase2: [
    {
      speaker: 'teoni',
      speakerName: 'Teoni',
      mood: 'Enraged',
      emotion: 'neutral',
      text: 'Grrrraaagh!! Damn that old man Urokodaki—chaining me in the dark while the years rotted away! I will crush every bone in your body before dawn touches this peak!',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Shocked & Braced',
      emotion: 'shocked_panic',
      text: 'A massive surge of violet miasma is tearing out of him! Keep my blade low, watch his arms, and never let the Opening Thread slip!',
    },
  ],
  victory: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Exhausted & Solemn',
      emotion: 'exhausted_sleepy',
      text: 'The scent of blood and hatred has vanished into ashes... Sabito, Makomo, everyone—it is finally over.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      mood: 'Relieved & Warm',
      emotion: 'smile_soft',
      text: 'Golden morning light is spilling over the wisteria trees. Dawn is here—I survived Mount Fujikasane.',
    },
  ],
};

const SCENE_ALIASES = {
  opening: 'opening',
  exploration: 'exploration',
  camp_warning: 'exploration',
  boss_intro: 'boss_intro',
  teoni: 'boss_intro',
  boss_phase2: 'boss_phase2',
  teoni_phase2: 'boss_phase2',
  victory: 'victory',
};

const CHARS_PER_SEC = 42;
const HOLD_SKIP_SEC = 0.60;

export class DialogueEngine {
  constructor(assets, sound, callbacks = {}) {
    this.assets = assets;
    this.sound = sound;
    this.onStart = callbacks.onStart || (() => {});
    this.onComplete = callbacks.onComplete || (() => {});

    this.manifest = null;
    this.expressionsByKey = new Map();
    this.linesByScene = new Map();

    this.active = false;
    this.lines = [];
    this.lineIndex = 0;
    this.charFloat = 0;
    this.lineFinished = false;
    this.hasActiveVo = false;

    // Hold-click (>= 0.6s) skip tracking (clean progress bar ONLY — no text label!)
    this.holding = false;
    this.holdTime = 0;
    this.holdTriggeredSkip = false;
    this.lastBlipChar = -1;
    this.rafId = null;
    this.lastTs = 0;

    this.el = {};
  }

  async initManifest() {
    try {
      const resp = await fetch('assets/dialogue.json', { cache: 'no-cache' });
      if (!resp.ok) return false;
      const doc = await resp.json();
      if (!doc || !Array.isArray(doc.lines)) return false;

      this.manifest = doc;
      this.expressionsByKey.clear();
      if (Array.isArray(doc.expressions)) {
        for (const ex of doc.expressions) {
          if (ex && ex.key) {
            this.expressionsByKey.set(ex.key, ex);
          }
        }
      }

      this.linesByScene.clear();
      for (const raw of doc.lines) {
        if (!raw || !raw.scene) continue;
        const scene = String(raw.scene);
        if (!this.linesByScene.has(scene)) this.linesByScene.set(scene, []);
        this.linesByScene.get(scene).push(raw);
      }
      for (const arr of this.linesByScene.values()) {
        arr.sort((a, b) => (Number(a.order) || 0) - (Number(b.order) || 0));
      }

      if (this.sound && typeof this.sound.registerDialogueVoFiles === 'function') {
        this.sound.registerDialogueVoFiles(doc);
      }
      return true;
    } catch {
      return false;
    }
  }

  resolveLines(scriptKeyOrLines) {
    if (Array.isArray(scriptKeyOrLines)) return scriptKeyOrLines;
    if (typeof scriptKeyOrLines !== 'string') return [];

    const canonicalScene = SCENE_ALIASES[scriptKeyOrLines] || scriptKeyOrLines;
    if (this.linesByScene.has(canonicalScene)) {
      return this.linesByScene.get(canonicalScene);
    }
    return DIALOGUE_SCRIPTS[scriptKeyOrLines] || [];
  }

  resolvePortraitUrl(line) {
    if (line?.expression && this.expressionsByKey.has(line.expression)) {
      const expr = this.expressionsByKey.get(line.expression);
      if (expr?.imagePath) return expr.imagePath;
    }
    const speakerSlug = String(line?.speaker || '').toLowerCase().includes('teoni') ? 'teoni' : 'tanjiro';
    const emotion = line?.emotion || line?.expression || 'serious';
    return this.assets.getPortraitUrl(speakerSlug, emotion);
  }

  mount(domMap) {
    this.el = domMap;

    const onDown = (e) => {
      if (!this.active) return;
      if (e.button !== undefined && e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      this.startHold();
    };

    const onUp = (e) => {
      if (!this.active || !this.holding) return;
      if (e.button !== undefined && e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      this.endHoldAndTap();
    };

    this.el.box.addEventListener('mousedown', onDown);
    this.el.backdrop.addEventListener('mousedown', onDown);
    window.addEventListener('mouseup', onUp);

    window.addEventListener('keydown', (e) => {
      if (!this.active) return;
      if (e.code === 'Space' || e.code === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) this.startHold();
      } else if (e.code === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        this.skipAll();
      }
    }, true);

    window.addEventListener('keyup', (e) => {
      if (!this.active) return;
      if (e.code === 'Space' || e.code === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        if (this.holding) this.endHoldAndTap();
      }
    }, true);
  }

  start(scriptKeyOrLines, onDone = null) {
    const lines = this.resolveLines(scriptKeyOrLines);
    if (!lines || lines.length === 0) {
      if (onDone) onDone();
      return;
    }

    this.active = true;
    this.lines = lines;
    this.lineIndex = 0;
    this.onDoneOnce = onDone;
    this.holding = false;
    this.holdTime = 0;
    this.holdTriggeredSkip = false;

    this.el.backdrop.classList.remove('hidden');
    this.onStart();
    this.loadLine(0);
    this.startLoop();
  }

  loadLine(idx) {
    this.lineIndex = idx;
    this.charFloat = 0;
    this.lineFinished = false;
    this.lastBlipChar = -1;

    const line = this.lines[idx];
    const displayName = line.speakerName || line.speaker || 'Tanjiro Kamado';
    const isTeoni = displayName.toLowerCase().includes('teoni');

    this.el.speaker.textContent = displayName.toUpperCase();
    this.el.speaker.style.color = isTeoni ? '#ff5470' : '#ffffff';

    if (this.el.mood) {
      const moodStr = String(line.mood || '').trim();
      this.el.mood.textContent = moodStr;
      this.el.mood.classList.toggle('hidden', !moodStr);
    }

    this.el.text.textContent = '';
    if (this.el.nextHint) {
      this.el.nextHint.classList.add('hidden');
    }

    const url = this.resolvePortraitUrl(line);
    this.el.portrait.src = url;
    this.el.portrait.alt = displayName;
    this.updateSkipProgress(0);

    const hasVo = Boolean(line.vo && line.vo.file);
    this.hasActiveVo = hasVo;
    if (hasVo && typeof this.sound.playDialogueVo === 'function') {
      this.sound.playDialogueVo(line.vo);
    } else if (typeof this.sound.stopDialogueVo === 'function') {
      this.sound.stopDialogueVo(150);
    }
  }

  startHold() {
    this.holding = true;
    this.holdTime = 0;
    this.holdTriggeredSkip = false;
  }

  endHoldAndTap() {
    const skipped = this.holdTriggeredSkip;
    this.holding = false;
    this.holdTime = 0;
    this.updateSkipProgress(0);
    if (skipped) return;

    // 1st Click finishes typewriter immediately; 2nd Click advances to next line
    const line = this.lines[this.lineIndex];
    const fullText = String(line?.text_en ?? line?.text ?? '');
    if (!this.lineFinished) {
      this.charFloat = fullText.length;
      this.el.text.textContent = fullText;
      this.lineFinished = true;
      if (this.el.nextHint) this.el.nextHint.classList.remove('hidden');
      this.sound.play('ui_focus');
    } else {
      this.advanceLine();
    }
  }

  advanceLine() {
    this.sound.play('ui_confirm');
    if (this.lineIndex + 1 < this.lines.length) {
      this.loadLine(this.lineIndex + 1);
    } else {
      this.finish();
    }
  }

  skipAll() {
    this.sound.play('ui_back');
    this.finish();
  }

  finish() {
    if (!this.active) return;
    this.active = false;
    this.holding = false;
    this.holdTime = 0;
    this.hasActiveVo = false;
    this.stopLoop();
    this.updateSkipProgress(0);
    if (typeof this.sound.stopDialogueVo === 'function') {
      this.sound.stopDialogueVo(150);
    }
    this.el.backdrop.classList.add('hidden');
    const cb = this.onDoneOnce;
    this.onDoneOnce = null;
    this.onComplete();
    if (cb) cb();
  }

  updateSkipProgress(ratio) {
    if (!this.el.skipBar || !this.el.skipFill) return;
    const clamped = Math.max(0, Math.min(1, ratio));
    this.el.skipBar.classList.toggle('active', clamped > 0.03);
    this.el.skipFill.style.width = `${(clamped * 100).toFixed(1)}%`;
  }

  startLoop() {
    this.stopLoop();
    this.lastTs = performance.now();
    const tick = (now) => {
      if (!this.active) return;
      const dt = Math.min(0.05, Math.max(0.001, (now - this.lastTs) / 1000));
      this.lastTs = now;
      this.update(dt);
      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  stopLoop() {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  update(dt) {
    if (this.holding) {
      this.holdTime += dt;
      const ratio = this.holdTime / HOLD_SKIP_SEC;
      this.updateSkipProgress(ratio);
      if (this.holdTime >= HOLD_SKIP_SEC) {
        this.holdTriggeredSkip = true;
        this.skipAll();
        return;
      }
    }

    const line = this.lines[this.lineIndex];
    const fullText = String(line?.text_en ?? line?.text ?? '');
    if (!this.lineFinished) {
      this.charFloat = Math.min(fullText.length, this.charFloat + CHARS_PER_SEC * dt);
      const count = Math.floor(this.charFloat);
      if (count !== this.lastBlipChar) {
        this.el.text.textContent = fullText.slice(0, count);
        // Only play synthetic typewriter SFX when this line has NO recorded Voice-Over audio!
        if (!this.hasActiveVo && count > 0 && count % 5 === 0 && fullText[count - 1] !== ' ') {
          this.sound.play('dialogue_type');
        }
        this.lastBlipChar = count;
      }
      if (count >= fullText.length) {
        this.lineFinished = true;
        if (this.el.nextHint) this.el.nextHint.classList.remove('hidden');
      }
    }
  }
}
