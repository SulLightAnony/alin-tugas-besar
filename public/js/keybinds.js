// Customizable Keybind Manager (Main + Alternative) for Demon Slayer Counterfeit 2.0
// Persists cleanly to localStorage and syncs JSON with Rust WASM / SQLite keybinds_json.

const STORAGE_KEY = 'dsc2_keybinds_v1';

export const KEYBIND_ACTIONS = [
  { id: 'moveUp',        label: 'Move Up',                  group: 'Movement',       main: 'KeyW',        alt: 'ArrowUp',    note: '8-directional vector movement' },
  { id: 'moveDown',      label: 'Move Down',                group: 'Movement',       main: 'KeyS',        alt: 'ArrowDown',  note: '8-directional vector movement' },
  { id: 'moveLeft',      label: 'Move Left',                group: 'Movement',       main: 'KeyA',        alt: 'ArrowLeft',  note: '8-directional vector movement' },
  { id: 'moveRight',     label: 'Move Right',               group: 'Movement',       main: 'KeyD',        alt: 'ArrowRight', note: '8-directional vector movement' },
  { id: 'lightAttack',   label: 'Light Attack / Execute',   group: 'Combat',         main: 'MouseLeft',   alt: 'KeyJ',       note: '3-hit combo, Standard Execution' },
  { id: 'heavyAttack',   label: 'Heavy Attack',             group: 'Combat',         main: 'MouseRight',  alt: 'KeyK',       note: 'Heavy cleave (Phase 2 kit)' },
  { id: 'blockParry',    label: 'Block & Parry',            group: 'Combat',         main: 'KeyF',        alt: 'ShiftLeft',  note: 'Tap <= 0.3s Parry; Hold Block' },
  { id: 'dash',          label: 'Dash (i-frames)',          group: 'Combat',         main: 'Space',       alt: 'KeyQ',       note: 'Invulnerable Breathing Dash' },
  { id: 'interact',      label: 'Interact (Herbs/Objects)', group: 'Exploration',    main: 'KeyF',        alt: 'KeyE',       note: 'Context-aware forest interaction' },
  { id: 'focusedSense',  label: 'Focused Sense (Scent)',    group: 'Exploration',    main: 'KeyT',        alt: '',           note: 'Channel scent thread to sense targets' },
  { id: 'senseLeft',     label: 'Focused Sense — Left Dot', group: 'Exploration',    main: 'ArrowLeft',   alt: '',           note: 'Hit left rhythm pulse during Focused Sense' },
  { id: 'senseCenter',   label: 'Focused Sense — Mid Dot',  group: 'Exploration',    main: 'ArrowDown',   alt: '',           note: 'Hit center rhythm pulse during Focused Sense' },
  { id: 'senseRight',    label: 'Focused Sense — Right Dot',group: 'Exploration',    main: 'ArrowRight',  alt: '',           note: 'Hit right rhythm pulse during Focused Sense' },
  { id: 'lockOn',        label: 'Lock-On Enemy',            group: 'Combat',         main: 'MouseMiddle', alt: 'Tab',        note: 'Toggle target lock' },
  { id: 'skill1',        label: 'Active Skill 1',           group: 'Breathing Arts', main: 'Digit1',      alt: 'KeyZ',       note: 'Water / Sun Breathing Slot 1' },
  { id: 'skill2',        label: 'Active Skill 2',           group: 'Breathing Arts', main: 'Digit2',      alt: 'KeyX',       note: 'Water / Sun Breathing Slot 2' },
  { id: 'ultimate',      label: 'Ultimate Skill',           group: 'Breathing Arts', main: 'KeyR',        alt: 'KeyC',       note: 'Activates Ultimate at 100% ULT' },
  { id: 'characterMenu', label: 'Character & Skill Tree',   group: 'Interface',      main: 'KeyI',        alt: 'KeyU',       note: 'Stats, Breathing Arts & Support' },
  { id: 'vectorDebug',   label: 'Vector Debug Telemetry',   group: 'Interface',      main: 'KeyV',        alt: 'F3',         note: 'Chapter 3 Linear Algebra overlay' },
  { id: 'pauseMenu',     label: 'Pause / Keybind Settings', group: 'Interface',      main: 'Escape',      alt: 'KeyP',       note: 'Pause clock & rebind controls' },
];

export function mouseButtonToCode(button) {
  if (button === 0) return 'MouseLeft';
  if (button === 1) return 'MouseMiddle';
  if (button === 2) return 'MouseRight';
  return `Mouse${button}`;
}

export function formatKeyCode(code) {
  if (!code) return '---';
  if (code === 'MouseLeft') return 'LMB';
  if (code === 'MouseRight') return 'RMB';
  if (code === 'MouseMiddle') return 'MMB';
  if (code === 'Space') return 'SPC';
  if (code === 'Escape') return 'ESC';
  if (code === 'Tab') return 'TAB';
  if (code === 'ShiftLeft') return 'L-SHF';
  if (code === 'ShiftRight') return 'R-SHF';
  if (code === 'ControlLeft') return 'L-CTL';
  if (code === 'ControlRight') return 'R-CTL';
  if (code === 'AltLeft') return 'L-ALT';
  if (code === 'AltRight') return 'R-ALT';
  if (code === 'ArrowUp') return 'UP';
  if (code === 'ArrowDown') return 'DN';
  if (code === 'ArrowLeft') return 'LT';
  if (code === 'ArrowRight') return 'RT';
  if (code === 'Enter') return 'ENT';
  if (code === 'Backspace') return 'BSP';
  if (code.startsWith('Key') && code.length === 4) return code.slice(3);
  if (code.startsWith('Digit') && code.length === 6) return code.slice(5);
  if (code.startsWith('Numpad')) return 'N' + code.slice(6);
  return code.toUpperCase().slice(0, 6);
}

export class KeybindManager {
  constructor() {
    this.bindings = this.createDefaults();
  }

  createDefaults() {
    const map = {};
    for (const a of KEYBIND_ACTIONS) {
      map[a.id] = { main: a.main, alt: a.alt };
    }
    return map;
  }

  load(serverKeybindsJson = null) {
    const next = this.createDefaults();

    // 1. Apply localStorage cache first
    try {
      const localRaw = localStorage.getItem(STORAGE_KEY);
      if (localRaw) {
        this.mergeParsed(next, JSON.parse(localRaw));
      }
    } catch {
      // Ignore corrupt localStorage
    }

    // 2. Apply SQLite server keybinds_json if non-empty (authoritative per account)
    if (serverKeybindsJson && typeof serverKeybindsJson === 'string') {
      try {
        const parsed = JSON.parse(serverKeybindsJson);
        if (parsed && typeof parsed === 'object' && Object.keys(parsed).length > 0) {
          this.mergeParsed(next, parsed);
        }
      } catch {
        // Ignore malformed server JSON
      }
    }

    this.bindings = next;
    this.saveLocal();
    return this.exportJson();
  }

  mergeParsed(target, parsed) {
    if (!parsed || typeof parsed !== 'object') return;
    for (const a of KEYBIND_ACTIONS) {
      const entry = parsed[a.id];
      if (!entry || typeof entry !== 'object') continue;
      if (typeof entry.main === 'string' && entry.main.length > 0) {
        target[a.id].main = entry.main;
      }
      if (typeof entry.alt === 'string') {
        target[a.id].alt = entry.alt;
      }
    }
  }

  saveLocal() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.bindings));
    } catch {
      // Storage quota or private mode
    }
  }

  exportJson() {
    return JSON.stringify(this.bindings);
  }

  get(actionId) {
    return this.bindings[actionId] || { main: '', alt: '' };
  }

  getPrimaryLabel(actionId) {
    const b = this.get(actionId);
    return formatKeyCode(b.main || b.alt);
  }

  matches(actionId, code) {
    if (!code) return false;
    const b = this.bindings[actionId];
    if (!b) return false;
    return b.main === code || (b.alt && b.alt === code);
  }

  setBinding(actionId, slot, code) {
    if (!this.bindings[actionId]) return this.exportJson();
    if (slot !== 'main' && slot !== 'alt') return this.exportJson();
    this.bindings[actionId][slot] = code || '';
    this.saveLocal();
    return this.exportJson();
  }

  resetDefaults() {
    this.bindings = this.createDefaults();
    this.saveLocal();
    return this.exportJson();
  }
}
