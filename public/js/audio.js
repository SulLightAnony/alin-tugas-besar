// Procedural Retro Web Audio Synthesizer for Demon Slayer Counterfeit
// Zero external dependencies; auto-resumes on first user gesture.

export class SoundEngine {
  constructor() {
    this.ctx = null;
    this.master = null;
    this.muted = false;
    this.volume = 0.45;
    this.noiseBuffer = null;
  }

  unlock() {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      this.ctx = new AudioCtx();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.muted ? 0 : this.volume;
      this.master.connect(this.ctx.destination);
      this.noiseBuffer = this.createNoiseBuffer();
    }
    if (this.ctx && this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
  }

  setMuted(muted) {
    this.muted = muted;
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.muted ? 0 : this.volume, this.ctx.currentTime, 0.015);
    }
  }

  setVolume(v) {
    this.volume = Math.max(0, Math.min(1, v));
    if (this.master && this.ctx && !this.muted) {
      this.master.gain.setTargetAtTime(this.volume, this.ctx.currentTime, 0.015);
    }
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
