#version 300 es
precision highp float;

in vec2 v_local;
in float v_variant;
in float v_alpha;

out vec4 outColor;

// Quantized pixel-art procedural directional blood splatter (4 organic variants)
float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

void main() {
  if (v_alpha <= 0.01) discard;

  // Snap local coordinates to a crisp 10x10 pixel-art decal grid
  vec2 p = floor(v_local * 6.0 + 0.5) / 6.0;
  float seed = floor(v_variant + 0.5) * 19.7;

  // Main directional splatter core + forward streak + satellite droplets
  vec2 c0 = vec2(-0.12, 0.0);
  vec2 c1 = vec2(0.32, (mod(v_variant, 2.0) - 0.5) * 0.25);
  vec2 c2 = vec2(0.62, (mod(v_variant + 1.0, 3.0) - 1.0) * 0.22);
  vec2 c3 = vec2(-0.45, (mod(v_variant, 3.0) - 1.0) * 0.30);

  float d0 = length((p - c0) * vec2(1.05, 1.35));
  float d1 = length((p - c1) * vec2(1.35, 1.85));
  float d2 = length((p - c2) * vec2(2.6, 2.6));
  float d3 = length((p - c3) * vec2(2.4, 2.4));

  float jitter = (hash21(p * 12.0 + seed) - 0.5) * 0.22;
  float mask = 0.0;
  if (d0 + jitter < 0.54 || d1 + jitter < 0.36 || d2 < 0.28 || d3 < 0.25) {
    mask = 1.0;
  }

  if (mask < 0.5) discard;

  // Rich oxidized deep crimson core with darker outer pixel rim
  float core = 1.0 - smoothstep(0.0, 0.52, d0);
  vec3 deepBlood = vec3(0.34, 0.04, 0.07);
  vec3 darkPool  = vec3(0.52, 0.07, 0.11);
  vec3 col = mix(deepBlood, darkPool, core);

  outColor = vec4(col, v_alpha * 0.88);
}
