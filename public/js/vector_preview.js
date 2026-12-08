// [SPRINT 2 - BAB 4]: Cartesian Vector Combination Preview SVG for Exit Bridge Seal Modal
// Adapted cleanly from materials/material-02/starter2/public/vector-preview.js (materials/ stays 100% read-only).

export const VECTOR_CATALOG = {
  A: { id: 'A', label: 'A (1, 2)', x: 1, y: 2 },
  B: { id: 'B', label: 'B (2, 4)', x: 2, y: 4 },
  C: { id: 'C', label: 'C (1, 1)', x: 1, y: 1 },
  D: { id: 'D', label: 'D (1, -1)', x: 1, y: -1 },
};

export function drawVectorPreview(plot, caption, a, b, c1, c2, dependent) {
  if (!plot) return;
  const target = { x: 4, y: 2 };
  const origin = { x: 0, y: 0 };
  const hasC1 = Number.isFinite(c1);
  const hasC2 = Number.isFinite(c2);
  const joint = a && b && hasC1 ? { x: c1 * a.x, y: c1 * a.y } : null;
  const end = joint && hasC2 ? { x: joint.x + c2 * b.x, y: joint.y + c2 * b.y } : null;
  const points = [target, joint, end].filter(Boolean);
  const overflow = points.some((p) => !Number.isFinite(p.x) || !Number.isFinite(p.y) || Math.abs(p.x) > 1e5 || Math.abs(p.y) > 1e5);
  const visible = overflow ? [target] : points;
  const scale = Math.min(
    22,
    ...visible.flatMap((p) => [
      Math.abs(p.x) > 1e-6 ? 146 / Math.abs(p.x) : 22,
      Math.abs(p.y) > 1e-6 ? 76 / Math.abs(p.y) : 22,
    ]),
  );
  const project = (p) => [170 + p.x * scale, 98 - p.y * scale];
  const layer = document.createDocumentFragment();

  function shape(tag, attributes) {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [key, value] of Object.entries(attributes)) {
      node.setAttribute(key, String(value));
    }
    layer.appendChild(node);
    return node;
  }

  function line(x1, y1, x2, y2, stroke, width, extra = {}) {
    shape('line', { x1, y1, x2, y2, stroke, 'stroke-width': width, ...extra });
  }

  function arrow(from, to, color, width) {
    const [x, y] = project(from);
    const [u, v] = project(to);
    const length = Math.hypot(u - x, v - y);
    if (length < 1) return;
    line(x, y, u, v, color, width);
    const head = Math.min(9, length * 0.5);
    const dx = ((u - x) / length) * head;
    const dy = ((v - y) / length) * head;
    shape('polygon', {
      points: `${u},${v} ${u - dx - dy / 2},${v - dy + dx / 2} ${u - dx + dy / 2},${v - dy - dx / 2}`,
      fill: color,
    });
  }

  // Subtle grid ticks & Cartesian axes
  line(0, 98, 340, 98, '#5a617a', 1);
  line(170, 0, 170, 196, '#5a617a', 1);

  // Dashed 1D span line when (v1, v2) are linearly dependent (det = 0)
  if (dependent && a) {
    const mag = Math.hypot(a.x, a.y) || 1;
    const extent = 400 / mag;
    line(
      170 - a.x * extent,
      98 + a.y * extent,
      170 + a.x * extent,
      98 - a.y * extent,
      '#c7a8ff',
      2,
      { 'stroke-dasharray': '5 4' },
    );
  }

  // Draw c1*v1 (cyan) and c2*v2 (jade green) head-to-tail vectors
  if (!overflow && joint) arrow(origin, joint, '#7dcfff', 4.5);
  if (!overflow && end) arrow(joint, end, '#6be3a8', 3.2);

  // Origin dot
  shape('circle', { cx: 170, cy: 98, r: 2.5, fill: '#ded6c8' });

  // Result endpoint circle
  if (!overflow && end) {
    const [cx, cy] = project(end);
    const hitTarget = Math.hypot(end.x - target.x, end.y - target.y) <= 0.01;
    shape('circle', {
      cx,
      cy,
      r: hitTarget ? 5.5 : 4,
      fill: 'none',
      stroke: hitTarget ? '#ffd166' : '#6be3a8',
      'stroke-width': 2,
    });
  }

  // Golden target flag at t = (4, 2)
  const [tx, ty] = project(target);
  line(tx, ty, tx, ty - 16, '#ffd166', 2);
  shape('path', { d: `M${tx} ${ty - 17} l13 4 -13 4 z`, fill: '#ffd166' });
  shape('circle', { cx: tx, cy: ty, r: 2.4, fill: '#ffd166' });

  plot.replaceChildren(layer);

  if (!caption) return;
  const fmt = (n) => String(Number(n.toPrecision(6)));
  let text = 'Select two columns [v₁ v₂] and enter coordinates (c₁, c₂) to reach target (4, 2).';
  if (overflow) {
    text = 'Values are too large to render on the plot.';
  } else if (end) {
    const hit = Math.hypot(end.x - target.x, end.y - target.y) <= 1e-4;
    text = `c₁·${a.id} + c₂·${b.id} = (${fmt(end.x)}, ${fmt(end.y)})${hit ? ' — Matches target (4, 2)!' : ' — Target is (4, 2).'}`;
  } else if (joint) {
    text = `First step c₁·${a.id} = (${fmt(joint.x)}, ${fmt(joint.y)}). Enter c₂ to complete the sum.`;
  }
  if (dependent && a && b) {
    text = `Dependent pair (${a.id}, ${b.id}): det(B) = 0. All combinations stay trapped on the dashed 1D line and can never reach (4, 2).`;
  }
  caption.textContent = text;
}
