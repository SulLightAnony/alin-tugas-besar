// Procedural Retro Web Audio Synthesizer for Demon Slayer Counterfeit
// Zero external dependencies; auto-resumes on first user gesture.

export class SoundEngine {
  constructor() {
    this.ctx = null;
    this.master = null;
    this.muted = false;
    this.masterVolume = 0.75;
    this.sfxVolume = 0.65;
    this.noiseBuffer = null;
  }

  effectiveGain() {
    return this.muted ? 0 : Math.max(0, Math.min(1, this.masterVolume * this.sfxVolume));
  }

  unlock() {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      this.ctx = new AudioCtx();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.effectiveGain();
      this.master.connect(this.ctx.destination);
      this.noiseBuffer = this.createNoiseBuffer();
    }
    if (this.ctx && this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
  }

  setMuted(muted) {
    this.muted = Boolean(muted);
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.effectiveGain(), this.ctx.currentTime, 0.015);
    }
  }

  setMasterVolume(v) {
    this.masterVolume = Math.max(0, Math.min(1, Number(v)));
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.effectiveGain(), this.ctx.currentTime, 0.015);
    }
  }

  setSfxVolume(v) {
    this.sfxVolume = Math.max(0, Math.min(1, Number(v)));
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.effectiveGain(), this.ctx.currentTime, 0.015);
    }
  }

  setVolume(v) {
    this.setMasterVolume(v);
  }

  createNoiseBuffer() {
    const length = this.ctx.sampleRate * 1.0;
    const buffer = this.ctx.createBuffer(1, length, this.ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = Math.random() * 2 - 1;
    }
    return buffer;
  }

  playList(events) {
    if (!events || events.length === 0 || this.muted || !this.ctx || this.ctx.state !== 'running') {
      return;
    }
    // Deduplicate identical simultaneous sounds in the same frame
    const seen = new Set();
    for (const ev of events) {
      if (seen.has(ev)) continue;
      seen.add(ev);
      this.play(ev);
    }
  }

  play(name) {
    if (this.muted || !this.ctx || this.ctx.state !== 'running') return;
    const t = this.ctx.currentTime;

    switch (name) {
      case 'slash1':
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
        // Weighty heavy steel cleave (2.5x / 3.0x)
        this.playSlash(t, 820, 150, 0.24, 0.48);
        this.tone(t, 'sawtooth', 190, 62, 0.20, 0.24);
        break;
      case 'parry_clang':
        // Crisp high-pitched Sekiro-style metallic CLANG! (sharp dual-harmonic steel ring)
        this.noise(t, 0.055, 4200, 4.5, 0.36);
        this.tone(t, 'triangle', 1568, 1480, 0.32, 0.30);
        this.tone(t, 'sine', 2349, 2217, 0.38, 0.26);
        this.tone(t + 0.01, 'square', 3136, 2960, 0.16, 0.14);
        break;
      case 'block_thud':
        // Dull heavy guard impact thud
        this.tone(t, 'triangle', 165, 58, 0.14, 0.36);
        this.noise(t, 0.075, 780, 1.4, 0.28);
        break;
      case 'posture_break':
        // Resonant guard shatter drop
        this.noise(t, 0.16, 1900, 1.2, 0.34);
        this.tone(t, 'sawtooth', 320, 58, 0.34, 0.32);
        this.tone(t + 0.04, 'sine', 880, 440, 0.28, 0.16);
        break;
      case 'exec_sleb':
        // Stage 3 Execution: heavy visceral blade-bite contact pause (`sleb`)
        this.noiseSweep(t, 0.24, 1450, 260, 1.8, 0.44);
        this.tone(t, 'sawtooth', 148, 48, 0.34, 0.38);
        this.tone(t + 0.02, 'triangle', 620, 220, 0.22, 0.22);
        break;
      case 'exec_srekk':
        // Stage 4 Execution: crisp high-velocity snap-through sever (`srekk`)
        this.noiseSweep(t, 0.22, 4600, 680, 2.8, 0.48);
        this.tone(t, 'sine', 2640, 820, 0.20, 0.26);
        this.tone(t + 0.015, 'square', 1760, 440, 0.14, 0.18);
        this.tone(t + 0.03, 'sawtooth', 110, 34, 0.36, 0.34);
        break;
      case 'decapitate':
        // High-velocity razor shear + deep cinematic severance thump
        this.noiseSweep(t, 0.28, 3600, 480, 2.2, 0.44);
        this.tone(t, 'sine', 2200, 660, 0.26, 0.24);
        this.tone(t + 0.03, 'sawtooth', 120, 36, 0.42, 0.40);
        break;
      case 'struggle_clash':
        // Metallic grinding spark on spam-click
        this.noise(t, 0.04, 3400, 3.8, 0.24);
        this.tone(t, 'square', 980, 1420, 0.06, 0.14);
        break;
      case 'stealth_snap':
        // Taut red string snap when stepping outside Stealth Red Thread
        this.tone(t, 'sawtooth', 1240, 340, 0.14, 0.24);
        this.noise(t, 0.06, 2200, 2.5, 0.20);
        break;
      case 'herb_heal':
        // Restorative bamboo/crystal triad chime
        [523.25, 659.25, 783.99, 1046.5].forEach((freq, i) => {
          this.tone(t + i * 0.055, 'sine', freq, freq * 1.01, 0.22, 0.18);
        });
        break;
      case 'teoni_roar':
        // Deep distorted multi-arm demonic tremor roar
        this.noiseSweep(t, 0.72, 160, 480, 1.1, 0.44);
        this.tone(t, 'sawtooth', 98, 46, 0.70, 0.32);
        this.tone(t + 0.04, 'square', 73, 38, 0.65, 0.22);
        break;
      case 'teoni_slam':
        // Crushing dual-palm shockwave impact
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
        this.tone(t, 'triangle', 170, 52, 0.11, 0.34);
        this.noise(t, 0.06, 1600, 1.2, 0.22);
        break;
      case 'opening_thread_crit':
        // High-resonance taut thread snap + crystalline bell chime + deep finisher impact
        this.tone(t, 'sine', 1975, 2637, 0.36, 0.28);
        this.tone(t + 0.02, 'triangle', 987, 1318, 0.40, 0.20);
        this.tone(t, 'sawtooth', 140, 42, 0.24, 0.35);
        this.noise(t, 0.14, 2400, 2.0, 0.26);
        break;
      case 'water_skill':
        // Sweeping resonant ocean wave rush + crisp water chime
        this.noiseSweep(t, 0.42, 420, 2100, 2.8, 0.36);
        this.tone(t, 'sine', 523, 784, 0.22, 0.14);
        this.tone(t + 0.07, 'sine', 659, 1046, 0.24, 0.12);
        break;
      case 'hinokami_roar':
        // Blazing solar fire roar + dramatic fifth chord
        this.noiseSweep(t, 0.65, 180, 950, 1.4, 0.45);
        this.tone(t, 'sawtooth', 146.8, 220, 0.50, 0.22);
        this.tone(t + 0.04, 'triangle', 293.6, 440, 0.55, 0.20);
        this.tone(t + 0.08, 'sine', 587.3, 880, 0.45, 0.14);
        break;
      case 'dodge':
        this.noiseSweep(t, 0.14, 1800, 550, 1.6, 0.24);
        break;
      case 'alert':
        // Crisp metallic ! LOS alert sting
        this.tone(t, 'square', 880, 1174, 0.07, 0.14);
        this.tone(t + 0.06, 'square', 1318, 1318, 0.09, 0.14);
        break;
      case 'exp_pickup':
        this.tone(t, 'sine', 784, 1174, 0.08, 0.12);
        break;
      case 'level_up':
        // Taisho pentatonic ascending fanfare (D5 - F5 - G5 - A5 - D6)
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
        // Crisp hinoki wood tick on menu cursor traversal
        this.tone(t, 'triangle', 340, 190, 0.032, 0.14);
        this.noise(t, 0.018, 1250, 3.0, 0.08);
        break;
      case 'ui_equip':
        // Metallic Nichirin latch + high ring on binding a Breathing Art
        this.noise(t, 0.04, 2800, 3.5, 0.22);
        this.tone(t, 'square', 660, 990, 0.055, 0.12);
        this.tone(t + 0.035, 'triangle', 1320, 1760, 0.12, 0.16);
        break;
      case 'ui_confirm':
        // Firm cedar seal stamp confirmation
        this.tone(t, 'triangle', 220, 110, 0.06, 0.20);
        this.tone(t + 0.03, 'triangle', 520, 698, 0.09, 0.15);
        break;
      case 'ui_back':
        // Low muted wood thock on closing modal
        this.tone(t, 'triangle', 260, 145, 0.055, 0.14);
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
    }
  }

  playSlash(t, startFreq, endFreq, dur, gainVal) {
    this.noiseSweep(t, dur, startFreq, endFreq, 2.2, gainVal);
    this.tone(t, 'sine', startFreq * 0.65, endFreq * 0.65, dur * 0.75, gainVal * 0.32);
  }

  tone(t, type, f0, f1, dur, peak) {
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(f0, t);
    osc.frequency.exponentialRampToValueAtTime(Math.max(20, f1), t + dur);

    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(peak, t + 0.01);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    osc.connect(g);
    g.connect(this.master);
    osc.start(t);
    osc.stop(t + dur + 0.02);
  }

  noise(t, dur, freq, q, peak) {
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
    g.connect(this.master);
    src.start(t);
    src.stop(t + dur + 0.02);
  }

  noiseSweep(t, dur, f0, f1, q, peak) {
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
    g.connect(this.master);
    src.start(t);
    src.stop(t + dur + 0.02);
  }
}
