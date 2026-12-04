#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 outColor;

uniform sampler2D u_litScene;
uniform sampler2D u_emissive;
uniform vec2 u_texelSize;
uniform float u_dawnProgress;
uniform float u_hitFlash;
uniform float u_damageVignette;

void main() {
  // u_litScene is rendered right-side-up in FBO (v_uv directly)
  vec3 base = texture(u_litScene, v_uv).rgb;

  // u_emissive comes from top-down 2D canvas, so flip Y
  vec2 emUV = vec2(v_uv.x, 1.0 - v_uv.y);
  vec4 emCenter = texture(u_emissive, emUV);

  // Crisp multi-ring Emissive Bloom for Water Breathing, Hinokami fire, EXP orbs & Opening Threads
  vec3 bloom = emCenter.rgb * emCenter.a * 1.15;
  float weights[3] = float[3](0.42, 0.24, 0.12);
  float radii[3]   = float[3](1.5, 3.2, 5.5);

  for (int r = 0; r < 3; r++) {
    vec2 off = u_texelSize * radii[r];
    vec3 ringSum = vec3(0.0);
    ringSum += texture(u_emissive, emUV + vec2( off.x,  0.0)).rgb;
    ringSum += texture(u_emissive, emUV + vec2(-off.x,  0.0)).rgb;
    ringSum += texture(u_emissive, emUV + vec2( 0.0,  off.y)).rgb;
    ringSum += texture(u_emissive, emUV + vec2( 0.0, -off.y)).rgb;
    ringSum += texture(u_emissive, emUV + vec2( off.x,  off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, emUV + vec2(-off.x,  off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, emUV + vec2( off.x, -off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, emUV + vec2(-off.x, -off.y) * 0.7).rgb;
    bloom += (ringSum / 8.0) * weights[r];
  }

  vec3 color = base + bloom * 0.85;

  // Dynamic Night-to-Dawn Color Grading
  // Midnight cool indigo -> Pre-dawn subtle magenta -> Golden sunrise glow
  vec3 midnightGrade = vec3(0.92, 0.96, 1.08);
  vec3 preDawnGrade  = vec3(1.02, 0.94, 1.06);
  vec3 dawnGrade     = vec3(1.14, 1.04, 0.88);
  vec3 grade = u_dawnProgress < 0.65
    ? mix(midnightGrade, preDawnGrade, u_dawnProgress / 0.65)
    : mix(preDawnGrade, dawnGrade, (u_dawnProgress - 0.65) / 0.35);
  color *= grade;

  // Golden horizon wash as sunrise arrives (>80% progress)
  float sunriseWash = smoothstep(0.78, 1.0, u_dawnProgress);
  color += vec3(0.28, 0.16, 0.04) * sunriseWash * (1.0 - v_uv.y * 0.55);

  // Atmospheric vignette (stronger at midnight, gentler at sunrise)
  vec2 centered = v_uv * 2.0 - 1.0;
  float vigDist = dot(centered, centered);
  float vigStrength = mix(0.46, 0.18, u_dawnProgress);
  color *= 1.0 - vigDist * vigStrength;

  // Damage crimson vignette pulse
  if (u_damageVignette > 0.01) {
    float dmgEdge = smoothstep(0.35, 1.35, vigDist) * u_damageVignette;
    color = mix(color, vec3(0.85, 0.08, 0.14), clamp(dmgEdge * 0.72, 0.0, 0.75));
  }

  // Crisp Opening Thread / Dawn Victory flash
  color = mix(color, vec3(0.96, 0.99, 1.0), clamp(u_hitFlash * 0.55, 0.0, 0.6));

  // Gentle ACES-like filmic clamp so bright bloom never clips harshly
  color = color / (color + vec3(0.18)) * 1.15;
  outColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
