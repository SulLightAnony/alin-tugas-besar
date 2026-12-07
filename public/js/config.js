// Data-Driven Game Registry for Demon Slayer Counterfeit 2.0 (100% English)
// Mount Fujikasane Final Selection Forest — Stats, Breathing Arts & Support Hooks

export const STATS_META = [
  {
    idx: 0,
    key: 'olfactory',
    name: 'Olfactory Sense',
    sub: 'Scent, Stealth & Crit',
    accent: '#4fb6d6',
    desc: 'Widens scent-vector tracking radius, expands Stealth Red Thread corridor tolerance, and raises Critical Strike chance.',
    metrics: (pts) => [
      ['SCENT', `${220 + pts * 40}px`],
      ['THREAD', `${(20 + pts * 2.5).toFixed(1)}px`],
      ['CRIT', `${Math.min(65, 10 + pts * 4)}%`],
    ],
  },
  {
    idx: 1,
    key: 'swordsmanship',
    name: 'Swordsmanship',
    sub: 'Attack Power (ATK)',
    accent: '#d9535c',
    desc: 'Raises base ATK, Nichirin combo damage, Breathing skill ATK scaling, and posture break pressure.',
    metrics: (pts) => [
      ['ATK', `${12 + pts * 3}`],
      ['SLASH', `${24 + pts * 5} DMG`],
      ['FORMS', `x${(1 + pts * 0.11).toFixed(2)}`],
    ],
  },
  {
    idx: 2,
    key: 'concentration',
    name: 'Total Concentration',
    sub: 'Breathing SP & Cooldowns',
    accent: '#5bc09c',
    desc: 'Expands Max Breathing SP, accelerates Breathing SP recovery, and reduces active Breathing Art cooldowns.',
    metrics: (pts) => {
      const cdr = Math.round((1 - Math.max(0.65, 1 / (1 + pts * 0.055))) * 100);
      return [
        ['MAX SP', `${100 + pts * 15}`],
        ['SP REGEN', `${(5.5 + pts * 1.1).toFixed(1)}/s`],
        ['CDR', `-${cdr}%`],
      ];
    },
  },
  {
    idx: 3,
    key: 'agility',
    name: 'Footwork',
    sub: 'Agility (AGI)',
    accent: '#98c362',
    desc: 'Increases movement speed, combo cadence, Breathing Dash velocity, and dash invulnerability frames.',
    metrics: (pts) => [
      ['AGI', `${12 + pts * 3}`],
      ['MOVE', `${(98 + pts * 6.5).toFixed(0)}px/s`],
      ['IFRAME', `${(0.24 + pts * 0.015).toFixed(2)}s`],
    ],
  },
  {
    idx: 4,
    key: 'willpower',
    name: 'Steel Body',
    sub: 'Defense & HP (DEF)',
    accent: '#e09348',
    desc: 'Fortifies Max HP, increases Block DEF to curb posture loss, reduces direct damage, and boosts ULT gain.',
    metrics: (pts) => [
      ['MAX HP', `${100 + pts * 18}`],
      ['DEF', `${(10 + pts * 2.5).toFixed(1)}`],
      ['ULT', `x${(1 + pts * 0.12).toFixed(2)}`],
    ],
  },
];

// Per-Ultimate duration scaling ONLY (global Breath Endurance passive removed per Section 4.4)
export function getUltDuration(skillId, level = 1) {
  const lv = Math.max(1, Math.min(5, level));
  if (skillId === 7) return 5.0 + (lv - 1) * 1.4;
  if (skillId === 8) return 8.0 + (lv - 1) * 2.0;
  return 0;
}

export const SKILLS_META = [
  {
    id: 1,
    branch: 'root',
    type: 'active',
    form: 'First Form',
    name: 'Water Surface Slash',
    short: 'Surface Slash',
    sunName: 'Hinokami Kagura: Clear Blue Sky',
    sunShort: 'Clear Blue Sky',
    sunDesc: 'Full 360-degree fiery solar crescent (3.15x DMG, 4.2 Posture Break, Burn DoT, +40% ATK_skill).',
    sp: 18,
    cd: 13.4,
    prereq: null,
    color: '#4fb6d6',
    desc: 'Deliver a wide 138-degree horizontal water cleave along your aim vector dealing 2.25x damage with heavy knockback.',
  },
  {
    id: 2,
    branch: 'flow',
    type: 'active',
    form: 'Second Form',
    name: 'Water Wheel',
    short: 'Water Wheel',
    sunName: 'Hinokami Kagura: Raging Sun',
    sunShort: 'Raging Sun',
    sunDesc: 'Blazing twin-arc forward dash slash with i-frames, solar fire particles, and Burn DoT (+40% ATK_skill).',
    sp: 22,
    cd: 14.8,
    prereq: 1,
    color: '#4fb6d6',
    desc: 'Spin forward along the normalized aim vector with active i-frames, slicing every demon caught in your path.',
  },
  {
    id: 3,
    branch: 'flow',
    type: 'active',
    form: 'Third Form',
    name: 'Flowing Dance',
    short: 'Flowing Dance',
    sunName: 'Hinokami Kagura: Burning Bones, Summer Sun',
    sunShort: 'Burning Bones',
    sunDesc: 'Detonates a 360-degree flame vortex on cast and leaves scorching trails that ignite brushed demons for 6.8s.',
    sp: 28,
    cd: 18.5,
    prereq: 2,
    color: '#5bc09c',
    desc: 'Gain +32% movement speed for 6.2s and launch piercing water crescents from every Nichirin blade swing.',
  },
  {
    id: 7,
    branch: 'flow',
    type: 'ultimate',
    form: 'Tenth Form ULT',
    name: 'Constant Flux',
    short: 'Constant Flux',
    sp: 0,
    cd: 10.0,
    prereq: 3,
    color: '#3ba7c9',
    desc: 'Requires 100% ULT. Auto-locking omni-directional Water Dragon dash-slash assault: Tanjiro rapidly dashes back-and-forth slicing the locked demon with escalating high damage until it falls, then chains to the next target until duration expires. Upgrading this node increases Constant Flux duration (+1.4s/Lv) and damage.',
  },
  {
    id: 4,
    branch: 'burst',
    type: 'active',
    form: 'Fourth Form',
    name: 'Striking Tide',
    short: 'Striking Tide',
    sunName: 'Hinokami Kagura: Fire Wheel',
    sunShort: 'Fire Wheel',
    sunDesc: 'Chain 3 wide-arc (160-210 deg) scorching solar spiral strikes inflicting heavy posture pressure and Burn DoT.',
    sp: 24,
    cd: 15.2,
    prereq: 1,
    color: '#4fb6d6',
    desc: 'Chain 3 cascading directional water arcs toward your aim vector, widening reach with each sequential wave.',
  },
  {
    id: 5,
    branch: 'burst',
    type: 'active',
    form: 'Sixth Form',
    name: 'Whirlpool',
    short: 'Whirlpool',
    sunName: 'Hinokami Kagura: Solar Heat Haze',
    sunShort: 'Solar Heat Haze',
    sunDesc: 'Draws demons inward with a blazing flame cyclone before triggering an explosive 3.45x solar shockwave and Burn DoT.',
    sp: 30,
    cd: 17.2,
    prereq: 4,
    color: '#5b93d6',
    desc: 'Generate a 360-degree vortex pulling demons inward along radial unit vectors before blasting them outward.',
  },
  {
    id: 6,
    branch: 'burst',
    type: 'active',
    form: 'Eighth Form',
    name: 'Waterfall Basin',
    short: 'Waterfall Basin',
    sunName: 'Hinokami Kagura: Beneficent Radiance',
    sunShort: 'Beneficent Rad.',
    sunDesc: 'Crushes an expanded 78px radius with an overhead solar slam dealing 4.2x damage, 5.8 Posture Shatter, and Burn DoT.',
    sp: 34,
    cd: 17.8,
    prereq: 5,
    color: '#477ec7',
    desc: 'Crash a 3.1x damage water torrent ahead of Tanjiro, slowing demons by 50% for 3.2s and shattering posture.',
  },
  {
    id: 8,
    branch: 'burst',
    type: 'ultimate',
    form: 'Hinokami ULT',
    name: 'Hinokami Kagura: Dance',
    short: 'Hinokami Dance',
    sp: 0,
    cd: 10.0,
    prereq: 6,
    color: '#e07a38',
    desc: 'Requires 100% ULT. Ignite blade in Sun Breathing firelight, empowering normal/heavy strikes and morphing equipped Active Skills (1, 2) into blazing Sun Breathing variants (+40% ATK_skill, Burn DoT), ending in a 360-degree Solar Burst. Upgrading this node increases Hinokami Kagura duration (+2.0s/Lv) and damage.',
  },
];

export const SUPPORT_CORPS_PLACEHOLDERS = [
  {
    id: 'nezuko',
    name: 'Nezuko Kamado',
    art: 'Blood Demon Art: Exploding Blood',
    status: 'Locked (Story Arc)',
    accent: '#d96b8c',
    energy: '100 Energy',
    cooldown: '22.0s',
    rank: 'Support LV 1 (0 / 100 EXP)',
    desc: 'Emerges from her cedar box to detonate pink demon flames, scorching nearby demons and restoring Tanjiro HP.',
  },
  {
    id: 'zenitsu',
    name: 'Zenitsu Agatsuma',
    art: 'Thunderclap and Flash',
    status: 'Locked (Story Arc)',
    accent: '#d6ae49',
    energy: '100 Energy',
    cooldown: '18.0s',
    rank: 'Support LV 1 (0 / 100 EXP)',
    desc: 'Bolts across a straight line vector through clustered demons, inflicting critical lightning stun.',
  },
  {
    id: 'inosuke',
    name: 'Inosuke Hashibira',
    art: 'Beast Breathing: Crazy Cutting',
    status: 'Locked (Story Arc)',
    accent: '#5b93d6',
    energy: '100 Energy',
    cooldown: '20.0s',
    rank: 'Support LV 1 (0 / 100 EXP)',
    desc: 'Charges into the fray with twin serrated blades, taunting surrounding demons away from Tanjiro.',
  },
];

export function getSkillById(id) {
  return SKILLS_META.find((s) => s.id === id) || null;
}

export function getSkillLevel(skillsState, skillId) {
  const levels = (skillsState && skillsState.levels) || {};
  const raw = levels[skillId] ?? levels[String(skillId)];
  if (skillId === 9) return Math.max(0, Math.min(5, Number(raw || 0)));
  if (raw !== undefined && raw !== null) return Math.max(1, Math.min(5, Number(raw)));
  const unlocked = (skillsState && skillsState.unlocked) || [];
  return unlocked.includes(skillId) ? 1 : 0;
}

export function getSkillSpCost(skill, level = 1) {
  if (!skill || skill.type !== 'active') return 0;
  const lv = Math.max(1, Math.min(5, level));
  return Math.round(Math.max(10, skill.sp - (lv - 1) * 1.5));
}

export function getSkillCd(skill, level = 1) {
  if (!skill || skill.type !== 'active') return 0;
  const lv = Math.max(1, Math.min(5, level));
  const mult = Math.max(0.72, 1 - (lv - 1) * 0.07);
  return Math.max(1.2, skill.cd * mult);
}
