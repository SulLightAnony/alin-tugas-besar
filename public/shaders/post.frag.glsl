#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 outColor;

uniform sampler2D u_litScene;
uniform sampler2D u_emissive;
uniform sampler2D u_occluder;
uniform vec2 u_texelSize;
uniform vec2 u_camPos;
uniform vec2 u_viewSize;
uniform vec2 u_worldSize;
uniform float u_dawnProgress;
uniform float u_hitFlash;
uniform float u_cinematicGrade;
uniform float u_camZoom;
uniform float u_time;

float sampleOcc(vec2 worldPos) {
  vec2 uv = clamp(worldPos / u_worldSize, vec2(0.0005), vec2(0.9995));
  return texture(u_occluder, uv).r;
}

void main() {
  // Smooth cinematic camera zoom-in (1.0 -> 1.22x during Clean Decapitation & Neck-Cutting Struggle)
  float zoom = max(1.0, u_camZoom);
  vec2 zUV = clamp((v_uv - 0.5) / zoom + 0.5, vec2(0.0), vec2(1.0));

  // u_litScene is rendered right-side-up in litFbo
  vec3 base = texture(u_litScene, zUV).rgb;

  // u_emissive comes from top-down 2D canvas, so flip Y
  vec2 screenTopDown = vec2(zUV.x, 1.0 - zUV.y);
  vec2 worldPos = u_camPos + screenTopDown * u_viewSize;
  vec4 emCenter = texture(u_emissive, screenTopDown);

  // Crisp multi-ring Emissive Bloom
  vec3 bloom = emCenter.rgb * emCenter.a * 1.15;
  float weights[3] = float[3](0.40, 0.22, 0.11);
  float radii[3]   = float[3](1.5, 3.0, 5.2);

  for (int r = 0; r < 3; r++) {
    vec2 off = u_texelSize * radii[r];
    vec3 ringSum = vec3(0.0);
    ringSum += texture(u_emissive, screenTopDown + vec2( off.x,  0.0)).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2(-off.x,  0.0)).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2( 0.0,  off.y)).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2( 0.0, -off.y)).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2( off.x,  off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2(-off.x,  off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2( off.x, -off.y) * 0.7).rgb;
    ringSum += texture(u_emissive, screenTopDown + vec2(-off.x, -off.y) * 0.7).rgb;
    bloom += (ringSum / 8.0) * weights[r];
  }

  vec3 color = base + bloom * 0.85;

  // Volumetric 2D Diagonal Sunbeams (God Rays) & Subtle Moonlight Shafts
  vec2 beamDir = normalize(mix(vec2(0.45, 0.89), vec2(-0.68, 0.73), u_dawnProgress));
  vec2 perpDir = vec2(-beamDir.y, beamDir.x);
  float stripeCoord = dot(worldPos * 1.12, perpDir);

  float shaftA = smoothstep(0.38, 0.92, sin(stripeCoord * 0.038 + u_time * 0.14) * 0.5 + 0.5);
  float shaftB = smoothstep(0.48, 0.96, sin(stripeCoord * 0.071 - 1.3 + u_time * 0.09) * 0.5 + 0.5);
  float shafts = clamp(shaftA * 0.65 + shaftB * 0.55, 0.0, 1.0);

  float gap = 1.0;
  gap -= sampleOcc(worldPos - beamDir * 24.0) * 0.35;
  gap -= sampleOcc(worldPos - beamDir * 52.0) * 0.35;
  gap = clamp(gap, 0.15, 1.0);

  float skyFade = mix(1.0, 0.42, screenTopDown.y);
  float moonShaftAmt = (1.0 - u_dawnProgress) * 0.055;
  float sunShaftAmt  = smoothstep(0.18, 1.0, u_dawnProgress) * 0.28;

  color += vec3(0.58, 0.74, 0.98) * (shafts * gap * skyFade * moonShaftAmt);
  color += vec3(1.00, 0.82, 0.44) * (shafts * gap * skyFade * sunShaftAmt);

  // Dynamic Night-to-Dawn Color Grading
  vec3 midnightGrade = vec3(0.93, 0.97, 1.08);
  vec3 preDawnGrade  = vec3(1.03, 0.95, 1.06);
  vec3 dawnGrade     = vec3(1.13, 1.03, 0.86);
  vec3 grade = u_dawnProgress < 0.55
    ? mix(midnightGrade, preDawnGrade, u_dawnProgress / 0.55)
    : mix(preDawnGrade, dawnGrade, (u_dawnProgress - 0.55) / 0.45);
  color *= grade;

  float sunriseWash = smoothstep(0.55, 1.0, u_dawnProgress);
  color += vec3(0.26, 0.15, 0.04) * sunriseWash * (1.0 - screenTopDown.y * 0.55);

  // High-Contrast Desaturated / Crimson Cinematic Color Grading (ONLY during Decapitation & Struggle!)
  if (u_cinematicGrade > 0.01) {
    float luma = dot(color, vec3(0.299, 0.587, 0.114));
    float contrastLuma = clamp((luma - 0.5) * 1.32 + 0.5, 0.0, 1.0);
    float redPop = clamp((color.r - max(color.g, color.b)) * 1.8, 0.0, 1.0);
    vec3 cine = mix(vec3(contrastLuma * 0.88, contrastLuma * 0.86, contrastLuma * 0.90), color, 0.24);
    cine += vec3(redPop * 0.55, 0.0, redPop * 0.04);
    color = mix(color, cine, clamp(u_cinematicGrade * 0.86, 0.0, 0.88));
  }

  // Subtle atmospheric framing vignette (NO full-screen red damage flash!)
  vec2 centered = v_uv * 2.0 - 1.0;
  float vigDist = dot(centered, centered);
  float vigStrength = mix(0.36, 0.14, u_dawnProgress) + u_cinematicGrade * 0.20;
  color *= 1.0 - vigDist * vigStrength;

  // Crisp Execution / Dawn Victory flash
  color = mix(color, vec3(0.96, 0.99, 1.0), clamp(u_hitFlash * 0.48, 0.0, 0.52));

  // Filmic tone curve
  color = color / (color + vec3(0.18)) * 1.15;
  outColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
