// Modular & Reusable Focused Sense Rhythm Minigame Controller (Phase 1.4 Overhaul)
// Features:
// - Bounded randomized 3-dot spatial layout (re-rolled ONLY after successful completion!)
// - Hidden total points range 15-30 (NEVER displayed numerically!)
// - Lower base spawn rate with subtle progressive scaling as points/progress increase
// - Tap & Long-Press (Hold) Red Pulses with strict single-lane exclusivity
// - Wrong-press (-1) and Missed-pulse (-1) penalties clamped >= 0
// - Center-dot merge -> smooth orbital/edge red-dot navigator (NO text label)

const OVERLAY_W = 960;
const OVERLAY_H = 540;

function randRange(min, max) {
  return min + Math.random() * (max - min);
}

export class FocusedSenseController {
  constructor(sound = null) {
    this.sound = sound;
    // 'idle' | 'rhythm' | 'merging' | 'guiding'
    this.phase = 'idle';
    this.target = null;        // Active revealed target { id, x, y, label }
    this.darkness = 0.0;       // Smoothly animated 0..1 pitch-black darkness weight
    this.mergeProgress = 0.0;  // 0..1 during Left & Right -> Center Dot merge
    this.navFlyProgress = 1.0; // 0..1 smooth flight from Center Dot outward to orbital/edge navigator
    this.navOrigin = { x: OVERLAY_W * 0.5, y: OVERLAY_H * 0.5 };
    this.hiddenTotalRequired = 0; // Hidden 15..30 total points (NEVER shown!)
    this.dotLayout = this.rollBoundedDotLayout(); // Re-rolled ONLY after successful completion!
    this.dots = this.createEmptyDots();
  }

  /**
   * Generate 3 organic, non-overlapping dot positions strictly within Left / Center / Right sub-regions.
   * Guarantees left.x < center.x < right.x with generous separation and zero overlap.
   */
  rollBoundedDotLayout() {
    return [
      { x: Math.round(randRange(195, 335)), y: Math.round(randRange(215, 345)) }, // Left zone
      { x: Math.round(randRange(430, 530)), y: Math.round(randRange(200, 335)) }, // Center zone
      { x: Math.round(randRange(625, 765)), y: Math.round(randRange(215, 345)) }, // Right zone
    ];
  }

  createEmptyDots() {
    return [0, 1, 2].map((index) => ({
      index,
      actionId: index === 0 ? 'senseLeft' : index === 1 ? 'senseCenter' : 'senseRight',
      points: 0,
      required: 5,
      completed: false,
      fillSmooth: 0.0,
      pulses: [], // { kind: 'tap'|'hold', y: -1..1.4, speed, tailLen, holding, holdProgress, missed }
      spawnTimer: 0.7 + index * 0.48,
      hitFlash: 0.0,
      missFlash: 0.0,
      ripples: [],
    }));
  }

  isChanneling() {
    return this.phase === 'rhythm' || this.phase === 'merging';
  }

  isGuiding() {
    return this.phase === 'guiding' && !!this.target;
  }

  /**
   * Toggle Focused Sense on/off.
   * Accepts any generic list of uncollected targets (or a count/availability check).
   * Note: In Phase 1.3 one-by-one mode, the target is revealed UPON completion via setNavigatorTarget().
   */
  toggle(targets) {
    if (this.isChanneling()) {
      this.cancel();
      return { started: false, cancelled: true };
    }
    return this.start(targets);
  }

  start(targets) {
    const valid = Array.isArray(targets)
      ? targets.filter((t) => t && Number.isFinite(t.x) && Number.isFinite(t.y))
      : [];
    if (valid.length === 0) {
      this.cancel();
      return { started: false, cancelled: false, reason: 'no_targets' };
    }

    // Store candidate target (overridden by reveal_next_talisman on completion if one-by-one mode is used)
    const pick = valid[Math.floor(Math.random() * valid.length)];
    this.target = { id: pick.id, x: pick.x, y: pick.y, label: pick.label || String(pick.id) };

    // Hidden required total points strictly between 15 and 30 inclusive (NEVER displayed numerically!)
    const totalPoints = 15 + Math.floor(Math.random() * 16); // 15..30
    this.hiddenTotalRequired = totalPoints;

    // Distribute across 3 dots (minimum 5 each so all 3 dots require steady rhythmic play)
    const reqs = [5, 5, 5];
    let rem = totalPoints - 15;
    while (rem > 0) {
      const idx = Math.floor(Math.random() * 3);
      reqs[idx] += 1;
      rem -= 1;
    }

    // Keep existing this.dotLayout (it is ONLY re-rolled after a successful completion!)
    this.dots = this.createEmptyDots();
    for (let i = 0; i < 3; i++) {
      this.dots[i].required = reqs[i];
      this.dots[i].spawnTimer = 0.55 + Math.random() * 0.75 + i * 0.42;
    }

    this.phase = 'rhythm';
    this.mergeProgress = 0.0;
    return { started: true, cancelled: false, targetId: this.target.id };
  }

  /**
   * Immediately cancel Focused Sense (pressing T again or taking enemy damage).
   * Resets progress to 0 and preserves this.dotLayout unchanged for the next attempt!
   */
  cancel() {
    this.phase = 'idle';
    this.mergeProgress = 0.0;
    this.dots = this.createEmptyDots();
  }

  /**
   * Assign the newly revealed/spawned target upon completion and trigger center-dot navigator flight.
   */
  setNavigatorTarget(target) {
    if (!target || !Number.isFinite(target.x) || !Number.isFinite(target.y)) {
      this.target = null;
      this.phase = 'idle';
      return;
    }
    this.target = { id: target.id, x: target.x, y: target.y, label: target.label || String(target.id) };
    this.phase = 'guiding';
    this.navFlyProgress = 0.0;
  }

  clearGuideIfTarget(targetId) {
    if (this.target && this.target.id === targetId) {
      this.target = null;
      if (this.phase === 'guiding') {
        this.phase = 'idle';
      }
    }
  }

  computeScalingFactor() {
    const total = Math.max(15, this.hiddenTotalRequired || 15);
    const totalNorm = Math.max(0, Math.min(1, (total - 15) / 15)); // 0 at 15 pts, 1 at 30 pts
    const earned = this.dots.reduce((acc, d) => acc + d.points, 0);
    const progNorm = Math.max(0, Math.min(1, earned / total));
    // Subtle, gradual escalation (never abrupt!)
    return totalNorm * 0.22 + progNorm * 0.22;
  }

  awardPoints(dot, amount) {
    dot.points = Math.min(dot.required, dot.points + amount);
    dot.hitFlash = 1.0;
    dot.ripples.push({ r: 0.0, alpha: 1.0 });
    this.sound?.play('sense_ding');

    let completedDot = false;
    if (dot.points >= dot.required) {
      dot.completed = true;
      dot.pulses.length = 0;
      completedDot = true;
    }

    const completedAll = this.dots.every((d) => d.completed);
    if (completedAll) {
      this.phase = 'merging';
      this.mergeProgress = 0.0;
      this.navOrigin = { x: this.dotLayout[1].x, y: this.dotLayout[1].y };
      this.sound?.play('sense_complete');
    }
    return { completedDot, completedAll };
  }

  penalizeDot(dot) {
    dot.points = Math.max(0, dot.points - 1);
    dot.missFlash = 0.9;
    this.sound?.play('sense_miss');
  }

  /**
   * Handle keydown for Left (0), Center (1), or Right (2) lane.
   * - Overlapping 'tap' pulse -> +1 point + "ding"
   * - Overlapping 'hold' pulse head -> latches hold until tail passes dot
   * - Pressing when NO pulse overlaps dot -> -1 point penalty (clamped >= 0)!
   */
  handleLaneDown(laneIndex) {
    if (this.phase !== 'rhythm') {
      return { hit: false, penalized: false, completedDot: false, completedAll: false };
    }
    const dot = this.dots[laneIndex];
    if (!dot || dot.completed) {
      return { hit: false, penalized: false, completedDot: false, completedAll: false };
    }

    // If a hold pulse is already being held on this lane, ignore duplicate keydown
    if (dot.pulses.some((p) => p.kind === 'hold' && p.holding)) {
      return { hit: false, penalized: false, completedDot: false, completedAll: false };
    }

    const HIT_WINDOW = 0.175;
    let bestIdx = -1;
    let bestDist = HIT_WINDOW + 1.0;
    for (let i = 0; i < dot.pulses.length; i++) {
      const p = dot.pulses[i];
      if (p.missed || p.holding) continue;
      const dist = Math.abs(p.y);
      if (dist <= HIT_WINDOW && dist < bestDist) {
        bestDist = dist;
        bestIdx = i;
      }
    }

    if (bestIdx < 0) {
      // Phase 1.4: Wrong-press penalty (-1 point on this dot, clamped >= 0)!
      this.penalizeDot(dot);
      return { hit: false, penalized: true, completedDot: false, completedAll: false };
    }

    const pulse = dot.pulses[bestIdx];
    if (pulse.kind === 'hold') {
      pulse.holding = true;
      pulse.holdProgress = 0.0;
      dot.hitFlash = 0.65;
      this.sound?.play('sense_hold_start');
      return { hit: true, holding: true, penalized: false, completedDot: false, completedAll: false };
    }

    // Tap pulse hit!
    dot.pulses.splice(bestIdx, 1);
    const { completedDot, completedAll } = this.awardPoints(dot, 1);
    return { hit: true, holding: false, penalized: false, completedDot, completedAll };
  }

  /**
   * Handle keyup for Left (0), Center (1), or Right (2) lane (used for Hold Red Pulses).
   * Releasing early before tail reaches dot fails & penalizes (-1); releasing right at tail completes (+2 + "ding").
   */
  handleLaneUp(laneIndex) {
    if (this.phase !== 'rhythm') {
      return { completedHold: false, failedHold: false, completedAll: false };
    }
    const dot = this.dots[laneIndex];
    if (!dot || dot.completed) {
      return { completedHold: false, failedHold: false, completedAll: false };
    }
    const idx = dot.pulses.findIndex((p) => p.kind === 'hold' && p.holding);
    if (idx < 0) {
      return { completedHold: false, failedHold: false, completedAll: false };
    }
    const pulse = dot.pulses[idx];
    const tailY = pulse.y - pulse.tailLen;
    if (tailY >= -0.11) {
      // Released cleanly right as tail reaches the dot -> award hold points & brief lane breather!
      dot.pulses.splice(idx, 1);
      dot.spawnTimer = Math.max(dot.spawnTimer, 0.85);
      const { completedAll } = this.awardPoints(dot, 2);
      return { completedHold: true, failedHold: false, completedAll };
    }
    // Released too early -> fail hold and subtract 1 point!
    pulse.holding = false;
    pulse.missed = true;
    this.penalizeDot(dot);
    return { completedHold: false, failedHold: true, completedAll: false };
  }

  // Backward-compatible alias for single-tap callers
  handleLaneInput(laneIndex) {
    return this.handleLaneDown(laneIndex);
  }

  /**
   * Frame-rate independent real-time update.
   * Returns { finishedChannel: bool } once the 3-dot merge into Center Dot finishes!
   */
  update(realDt, availableTargets = null) {
    const dt = Math.min(Math.max(realDt, 0.001), 0.05);

    if (this.target && Array.isArray(availableTargets)) {
      const stillExists = availableTargets.find((t) => t.id === this.target.id);
      if (!stillExists && this.phase === 'guiding') {
        this.target = null;
        this.phase = 'idle';
      } else if (stillExists) {
        this.target.x = stillExists.x;
        this.target.y = stillExists.y;
      }
    }

    const targetDark = this.isChanneling() ? 1.0 : 0.0;
    const darkAlpha = 1.0 - Math.exp(-8.0 * dt);
    this.darkness += (targetDark - this.darkness) * darkAlpha;
    if (targetDark === 0 && this.darkness < 0.004) this.darkness = 0.0;

    let finishedChannel = false;

    if (this.phase === 'rhythm') {
      const MISS_THRESHOLD = 0.19;
      const scale = this.computeScalingFactor();
      const intervalMult = 1.0 / (1.0 + scale * 0.55);
      const speedMult = 1.0 + scale * 0.45;

      for (const dot of this.dots) {
        dot.hitFlash = Math.max(0, dot.hitFlash - dt * 3.6);
        dot.missFlash = Math.max(0, dot.missFlash - dt * 3.0);

        const targetFill = dot.required > 0 ? dot.points / dot.required : 0;
        const fillAlpha = 1.0 - Math.exp(-10.0 * dt);
        dot.fillSmooth += (targetFill - dot.fillSmooth) * fillAlpha;

        for (let r = dot.ripples.length - 1; r >= 0; r--) {
          dot.ripples[r].r += dt * 46.0;
          dot.ripples[r].alpha -= dt * 2.6;
          if (dot.ripples[r].alpha <= 0) dot.ripples.splice(r, 1);
        }

        if (dot.completed) continue;

        // Phase 1.4 Single-Lane Exclusivity: NEVER spawn any pulse while a Hold pulse is active on this lane!
        const hasActiveHold = dot.pulses.some((p) => p.kind === 'hold');
        if (!hasActiveHold) {
          dot.spawnTimer -= dt;
          if (dot.spawnTimer <= 0 && dot.pulses.length < 2) {
            // Calmer baseline spawn rate with subtle gradual escalation
            dot.spawnTimer = randRange(1.38, 2.28) * intervalMult;
            const spawnHold = dot.pulses.length === 0 && Math.random() < 0.34;
            if (spawnHold) {
              dot.pulses.push({
                kind: 'hold',
                y: -1.0,
                speed: randRange(0.56, 0.72) * speedMult,
                tailLen: randRange(0.36, 0.56),
                holding: false,
                holdProgress: 0.0,
                missed: false,
              });
            } else {
              dot.pulses.push({
                kind: 'tap',
                y: -1.0,
                speed: randRange(0.62, 0.84) * speedMult,
                tailLen: 0.0,
                holding: false,
                holdProgress: 0.0,
                missed: false,
              });
            }
          }
        }

        for (let i = dot.pulses.length - 1; i >= 0; i--) {
          const p = dot.pulses[i];
          p.y += p.speed * dt;

          if (p.kind === 'hold') {
            const tailY = p.y - p.tailLen;
            if (p.holding) {
              p.holdProgress = Math.max(0, Math.min(1, p.y / Math.max(0.01, p.tailLen)));
              dot.hitFlash = Math.max(dot.hitFlash, 0.45);
              if (tailY >= 0.0) {
                // Held cleanly through the entire bar -> complete hold (+2 points + "ding") & brief breather!
                dot.pulses.splice(i, 1);
                dot.spawnTimer = Math.max(dot.spawnTimer, 0.85);
                this.awardPoints(dot, 2);
                if (this.phase !== 'rhythm') break;
                continue;
              }
            } else if (!p.missed && p.y > MISS_THRESHOLD) {
              p.missed = true;
              this.penalizeDot(dot);
            }
            if (tailY > 0.58) {
              dot.pulses.splice(i, 1);
            }
          } else {
            if (!p.missed && p.y > MISS_THRESHOLD) {
              p.missed = true;
              this.penalizeDot(dot);
            }
            if (p.y > 0.60) {
              dot.pulses.splice(i, 1);
            }
          }
        }
        if (this.phase !== 'rhythm') break;
      }
    } else if (this.phase === 'merging') {
      for (const dot of this.dots) {
        dot.fillSmooth += (1.0 - dot.fillSmooth) * (1.0 - Math.exp(-14.0 * dt));
        dot.hitFlash = Math.max(0, dot.hitFlash - dt * 2.5);
      }
      this.mergeProgress = Math.min(1.0, this.mergeProgress + dt * 1.72);
      if (this.mergeProgress >= 1.0) {
        // Re-randomize 3-dot layout ONLY after successful completion!
        this.navOrigin = { x: this.dotLayout[1].x, y: this.dotLayout[1].y };
        this.dotLayout = this.rollBoundedDotLayout();
        this.phase = 'guiding';
        this.navFlyProgress = 0.0;
        finishedChannel = true;
      }
    } else if (this.phase === 'guiding') {
      this.navFlyProgress = Math.min(1.0, this.navFlyProgress + dt * 1.9);
    }

    return { finishedChannel };
  }

  /**
   * Snapshot for renderer.js — NEVER leaks numeric hit targets or point counts!
   */
  getRenderData(keybinds = null) {
    return {
      phase: this.phase,
      darkness: this.darkness,
      mergeProgress: this.mergeProgress,
      navFlyProgress: this.navFlyProgress,
      navOrigin: this.navOrigin,
      target: this.target,
      layout: this.dotLayout,
      dots: this.dots.map((d, idx) => ({
        index: d.index,
        x: this.dotLayout[idx].x,
        y: this.dotLayout[idx].y,
        keyLabel: keybinds
          ? keybinds.getPrimaryLabel(d.actionId)
          : (d.index === 0 ? 'LT' : d.index === 1 ? 'DN' : 'RT'),
        fillRatio: Math.max(0, Math.min(1, d.fillSmooth)),
        completed: d.completed,
        hitFlash: d.hitFlash,
        missFlash: d.missFlash,
        ripples: d.ripples,
        pulses: d.pulses.map((p) => ({
          kind: p.kind,
          y: p.y,
          tailLen: p.tailLen,
          holding: !!p.holding,
          holdProgress: p.holdProgress || 0,
          missed: !!p.missed,
        })),
      })),
    };
  }
}
