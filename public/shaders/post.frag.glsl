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
uniform float u_focusedSense;
uniform vec2 u_playerUv;
// [SPRINT 3 - BAB 5]: 3-State Dynamic Weather shader weights (0=Clear, 1=Foggy, 2=Rain)
uniform float u_weatherFog;
uniform float u_weatherRain;
uniform float u_lightningAmt;
uniform vec3 u_lightningColor;

float sampleOcc(vec2 worldPos) {
  vec2 uv = clamp(worldPos / u_worldSize, vec2(0.0005), vec2(0.9995));
  return texture(u_occluder, uv).r;
}

// Lightweight 2D procedural smooth value noise for drifting nighttime forest fog
float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float valueNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash21(i);
  float b = hash21(i + vec2(1.0, 0.0));
  float c = hash21(i + vec2(0.0, 1.0));
  float d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbmFog(vec2 p) {
  float v = valueNoise(p) * 0.62;
  v += valueNoise(p * 2.15 + vec2(13.7, 7.1)) * 0.38;
  return v;
}

// 4-Stop Post-06:00 Sunrise Grading Ramp:
// Dark Indigo Night -> Deep Burnt Orange -> Warm Amber Dawn -> Soft Natural Golden Morning
vec3 computeDawnGrade(float dp) {
  vec3 nightGrade  = vec3(0.88, 0.94, 1.08);
  vec3 orangeGrade = vec3(1.16, 0.78, 0.56);
  vec3 amberGrade  = vec3(1.12, 0.94, 0.74);
  vec3 goldGrade   = vec3(1.04, 0.99, 0.89);

  if (dp < 0.34) {
    return mix(nightGrade, orangeGrade, smoothstep(0.0, 0.34, dp));
  } else if (dp < 0.68) {
    return mix(orangeGrade, amberGrade, smoothstep(0.34, 0.68, dp));
  }
  return mix(amberGrade, goldGrade, smoothstep(0.68, 1.0, dp));
}

void main() {
  // Smooth cinematic camera zoom-in (1.0 -> 1.22x during Execution, Struggle & Stealth Thread!)
  float zoom = max(1.0, u_camZoom);
  vec2 zUV = clamp((v_uv - 0.5) / zoom + 0.5, vec2(0.0), vec2(1.0));

  // u_litScene is rendered right-side-up in litFbo
  vec3 base = texture(u_litScene, zUV).rgb;

  // u_emissive comes from top-down 2D canvas, so flip Y
  vec2 screenTopDown = vec2(zUV.x, 1.0 - zUV.y);
  vec2 worldPos = u_camPos + screenTopDown * u_viewSize;
  vec4 emCenter = texture(u_emissive, screenTopDown);

  // Crisp 2-ring Emissive Bloom (16 taps — razor-fast at 960x540 60 FPS!)
  vec3 bloom = emCenter.rgb * emCenter.a * 1.15;
  float weights[2] = float[2](0.44, 0.24);
  float radii[2]   = float[2](2.0, 4.8);

  for (int r = 0; r < 2; r++) {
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

  // Phase 2.6: Soft-screen emissive bloom prevents bright glows from painting opaque washed-out discs over sprites!
  vec3 color = base + bloom * mix(vec3(0.76), vec3(0.32), clamp(base, 0.0, 1.0));

  // Multi-Layered Drifting Forest Fog / Mist (Section 3.4 & [SPRINT 3 - BAB 5] Foggy Weather)
  // Weather == 1 (Foggy) noticeably thickens layered fog and reduces radial visibility distance around Tanjiro!
  float fogLayerA = fbmFog(worldPos * 0.0095 + vec2(u_time * 0.09, u_time * 0.03));
  float fogLayerB = fbmFog(worldPos * 0.0190 + vec2(-u_time * 0.06, u_time * 0.045));
  float fogDensity = smoothstep(0.32, 0.86, fogLayerA * 0.62 + fogLayerB * 0.38);
  vec2 dPlayerFog = (screenTopDown - u_playerUv) * vec2(u_viewSize.x / u_viewSize.y, 1.0);
  float distFromPlayer = length(dPlayerFog);
  float weatherFogBoost = u_weatherFog * (0.28 + 0.44 * smoothstep(0.14, 0.56, distFromPlayer) * (0.55 + 0.45 * fogDensity));
  float fogAmount = clamp(fogDensity * mix(0.26, 0.04, u_dawnProgress) + weatherFogBoost, 0.0, 0.84);
  vec3 baseFogColor = mix(
    vec3(0.11, 0.15, 0.24),
    mix(vec3(0.58, 0.28, 0.15), vec3(0.88, 0.78, 0.62), smoothstep(0.32, 1.0, u_dawnProgress)),
    smoothstep(0.0, 0.45, u_dawnProgress)
  );
  vec3 thickFogColor = mix(vec3(0.24, 0.29, 0.38), vec3(0.74, 0.78, 0.84), u_dawnProgress);
  vec3 fogColor = mix(baseFogColor, thickFogColor, clamp(u_weatherFog * 0.75, 0.0, 0.75));
  if (u_lightningAmt > 0.005) {
    fogColor += u_lightningColor * (u_lightningAmt * (0.34 + fogDensity * 0.28));
  }
  color = mix(color, fogColor, fogAmount);

  // Volumetric 2D Diagonal Sunbeams (God Rays) & Subtle Moonlight Shafts
  // Phase 2.5: Daytime Rain disables sun rays completely!
  vec2 beamDir = normalize(mix(vec2(0.45, 0.89), vec2(-0.68, 0.73), u_dawnProgress));
  vec2 perpDir = vec2(-beamDir.y, beamDir.x);
  float stripeCoord = dot(worldPos * 1.12, perpDir);

  float shaftA = smoothstep(0.40, 0.92, sin(stripeCoord * 0.038 + u_time * 0.14) * 0.5 + 0.5);
  float shaftB = smoothstep(0.50, 0.96, sin(stripeCoord * 0.071 - 1.3 + u_time * 0.09) * 0.5 + 0.5);
  float shafts = clamp(shaftA * 0.65 + shaftB * 0.55, 0.0, 1.0);

  float gap = 1.0;
  gap -= sampleOcc(worldPos - beamDir * 24.0) * 0.35;
  gap -= sampleOcc(worldPos - beamDir * 52.0) * 0.35;
  gap = clamp(gap, 0.15, 1.0);

  float skyFade = mix(1.0, 0.40, screenTopDown.y);
  float moonShaftAmt = (1.0 - u_dawnProgress) * (1.0 - u_weatherRain * 0.85) * 0.045;
  float sunShaftAmt  = smoothstep(0.10, 0.95, u_dawnProgress) * (1.0 - u_weatherRain) * 0.22;
  vec3 sunShaftCol = mix(
    vec3(0.95, 0.40, 0.16), // Deep burnt-orange early dawn shafts
    vec3(1.00, 0.84, 0.54), // Soft natural golden morning shafts
    smoothstep(0.25, 0.95, u_dawnProgress)
  );

  color += vec3(0.50, 0.68, 0.96) * (shafts * gap * skyFade * moonShaftAmt);
  color += sunShaftCol * (shafts * gap * skyFade * sunShaftAmt);
  if (u_lightningAmt > 0.005) {
    // High-sky sheet glow through tree canopy gaps & storm mist (White -> Electric Blue -> Deep Violet!)
    float stormGap = mix(0.52, 1.0, gap);
    float skySheet = (0.32 + 0.68 * skyFade) * (0.65 + 0.35 * fogDensity);
    color += u_lightningColor * (u_lightningAmt * stormGap * skySheet * 0.28);
  }

  // Dramatic 4-Stop Post-06:00 Sunrise Color Grading -> Cool Overcast Gray during Daytime Rain (Phase 2.5!)
  float dayRain = u_dawnProgress * u_weatherRain;
  vec3 clearGrade = computeDawnGrade(u_dawnProgress);
  vec3 rainGrade = mix(vec3(0.84, 0.90, 1.04), vec3(0.84, 0.88, 0.94), u_dawnProgress);
  color *= mix(clearGrade, rainGrade, u_weatherRain * 0.92);

  // Suppress warm yellow/orange horizon wash when raining during daytime; shift to cool overcast storm tone!
  float dryDayFactor = 1.0 - u_weatherRain;
  float orangePeak = sin(clamp(u_dawnProgress / 0.85, 0.0, 1.0) * 3.14159265) * dryDayFactor;
  color += vec3(0.18, 0.07, 0.02) * orangePeak * (1.0 - screenTopDown.y * 0.55);
  float morningWash = smoothstep(0.58, 1.0, u_dawnProgress) * dryDayFactor;
  color += vec3(0.11, 0.08, 0.03) * morningWash * (1.0 - screenTopDown.y * 0.50);
  if (dayRain > 0.01) {
    float lumaRain = dot(color, vec3(0.299, 0.587, 0.114));
    vec3 overcastGray = vec3(lumaRain * 0.84, lumaRain * 0.88, lumaRain * 0.94);
    color = mix(color, overcastGray, clamp(dayRain * 0.52, 0.0, 0.55));
  }

  // Cinematic Color Grading during Execution, Struggle & Stealth Thread:
  // - Daytime / Dawn (u_dawnProgress > 0.25): dramatic desaturated dimming + extra vignette framing.
  // - Nighttime: NO extra dimming or dark vignette (keeps scene crisp, legible, with sharp contrast & crimson highlights!).
  float dayWeight = smoothstep(0.18, 0.68, u_dawnProgress);
  if (u_cinematicGrade > 0.01) {
    float luma = dot(color, vec3(0.299, 0.587, 0.114));
    float contrastLuma = clamp((luma - 0.5) * 1.32 + 0.5, 0.0, 1.0);
    float redPop = clamp((color.r - max(color.g, color.b)) * 1.8, 0.0, 1.0);
    // Daytime dimmed monochrome-crimson grade
    vec3 cineDay = mix(vec3(contrastLuma * 0.88, contrastLuma * 0.86, contrastLuma * 0.90), color, 0.24);
    cineDay += vec3(redPop * 0.55, 0.0, redPop * 0.04);
    // Nighttime crisp non-dimming contrast + crimson highlight grade
    vec3 cineNight = mix(vec3(max(luma * 1.04, contrastLuma * 1.02)), color * 1.05, 0.58);
    cineNight += vec3(redPop * 0.48, 0.02, redPop * 0.05);
    vec3 cine = mix(cineNight, cineDay, dayWeight);
    float blendAmt = clamp(u_cinematicGrade * mix(0.62, 0.86, dayWeight), 0.0, 0.88);
    color = mix(color, cine, blendAmt);
  }

  // Strong Black Outer Vignette at Night -> smoothly opens up during Post-06:00 Sunrise (Section 3.4)
  // Nighttime Execution adds ZERO extra dark vignette so combat stays clearly visible!
  vec2 centered = v_uv * 2.0 - 1.0;
  float vigDist = dot(centered * vec2(1.06, 1.12), centered * vec2(1.06, 1.12));
  float outerDark = smoothstep(0.28, 1.44, vigDist);
  float extraExecVig = u_cinematicGrade * 0.18 * dayWeight;
  float vigMask = mix(1.0, 0.03, outerDark * clamp(mix(0.95, 0.22, u_dawnProgress) + extraExecVig, 0.0, 1.0));
  color *= vigMask;

  // Crisp Execution / Dawn Victory flash
  color = mix(color, vec3(0.96, 0.98, 1.0), clamp(u_hitFlash * 0.44, 0.0, 0.48));

  // Phase 1.4: Pure Darkness Mask during Focused Sense (T) — ZERO circular ground patch underneath Tanjiro!
  // World ground/environment fades to pure pitch-black (#000000), leaving ONLY emissive light sources/decorations,
  // while Tanjiro's exact character sprite composites cleanly above with zero visible ground tiles underneath him.
  if (u_focusedSense > 0.005) {
    vec3 senseScene = bloom * 1.18;
    color = mix(color, senseScene, clamp(u_focusedSense, 0.0, 1.0));
  }

  // Soft filmic tone curve (prevents golden morning or firelight clipping/overexposure)
  color = color / (color + vec3(0.20)) * 1.14;
  outColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
