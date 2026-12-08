// Clean Cinematic English Dialogue Engine (Update 3 — Section 4.5)
// Typewriter effect, 1-Click Finish / 2nd-Click Advance, Hold-Click Skip (clean progress bar ONLY),
// Emotion Portrait Swapping, zero Auto-Next, zero n/n counter, zero helper text clutter.

export const DIALOGUE_SCRIPTS = {
  opening: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'serious',
      text: 'The night air smells sharp with ash and iron... Wisteria lines the lower ridge, trapping every demon inside Mount Fujikasane.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'neutral',
      text: 'Final Selection begins now. I have to endure until sunrise breaks at 06:00 and keep my breathing steady in the dark.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'determined_smile',
      text: 'Watch their stance, deflect their strikes, and follow the red thread when they leave an opening. I will not fall here.',
    },
  ],
  camp_warning: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'panic_worried',
      text: "I can't stay for a long time, or the demons will find me.",
    },
  ],
  teoni: [
    {
      speaker: 'teoni',
      speakerName: 'Teoni, the Hand Demon',
      emotion: 'menacing',
      text: 'Hehehe... another little fox cub carrying Urokodaki\'s scent. Nearly fifty years trapped in this forest, and still he sends me fresh prey.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'shocked_heavy',
      text: 'Dozens of grotesque arms coiled around his body! The stench of blood on this demon is overwhelming...',
    },
    {
      speaker: 'teoni',
      speakerName: 'Teoni, the Hand Demon',
      emotion: 'enraged',
      text: 'Your blade will snap against my neck just like all thirteen of his other students! Come closer so I can crush you!',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'angry',
      text: 'No more! Total Concentration—I will sever your neck and avenge every disciple who fell on Mount Fujikasane!',
    },
  ],
  victory: [
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'exhausted_sleepy',
      text: 'The heavy scent of malice is fading... Teoni has finally crumbled into ash.',
    },
    {
      speaker: 'tanjiro',
      speakerName: 'Tanjiro Kamado',
      emotion: 'smile_soft',
      text: 'Golden sunlight is pouring through the wisteria canopy. Dawn has arrived—I survived Final Selection.',
    },
  ],
};

const CHARS_PER_SEC = 42;
const HOLD_SKIP_SEC = 0.60;

export class DialogueEngine {
  constructor(assets, sound, callbacks = {}) {
    this.assets = assets;
    this.sound = sound;
    this.onStart = callbacks.onStart || (() => {});
    this.onComplete = callbacks.onComplete || (() => {});

    this.active = false;
    this.lines = [];
    this.lineIndex = 0;
    this.charFloat = 0;
    this.lineFinished = false;

    // Hold-click (>= 0.6s) skip tracking (clean progress bar ONLY — no text label!)
    this.holding = false;
    this.holdTime = 0;
    this.holdTriggeredSkip = false;
    this.lastBlipChar = -1;
    this.rafId = null;
    this.lastTs = 0;

    this.el = {};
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
    const lines = typeof scriptKeyOrLines === 'string'
      ? DIALOGUE_SCRIPTS[scriptKeyOrLines]
      : scriptKeyOrLines;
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
    this.el.speaker.textContent = (line.speakerName || line.speaker).toUpperCase();
    this.el.speaker.style.color = line.speaker === 'teoni' ? '#ff5470' : '#ffffff';
    this.el.text.textContent = '';
    if (this.el.nextHint) {
      this.el.nextHint.classList.add('hidden');
    }

    const url = this.assets.getPortraitUrl(line.speaker, line.emotion);
    this.el.portrait.src = url;
    this.el.portrait.alt = line.speakerName || line.speaker;
    this.updateSkipProgress(0);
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
    if (!this.lineFinished) {
      const fullText = this.lines[this.lineIndex].text;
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
    this.stopLoop();
    this.updateSkipProgress(0);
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

    const fullText = this.lines[this.lineIndex].text;
    if (!this.lineFinished) {
      this.charFloat = Math.min(fullText.length, this.charFloat + CHARS_PER_SEC * dt);
      const count = Math.floor(this.charFloat);
      if (count !== this.lastBlipChar) {
        this.el.text.textContent = fullText.slice(0, count);
        if (count > 0 && count % 5 === 0 && fullText[count - 1] !== ' ') {
          this.sound.play('ui_focus');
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
