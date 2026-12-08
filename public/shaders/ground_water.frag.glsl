#version 300 es
precision highp float;

// Phase 2.3 & 2.5: Dedicated Frustum-Culled WebGL2 Clear Reflective Water & Outdoor Ground-Only Wet Shader
// Runs strictly in PASS 0A (ground level) BEFORE blood decals, characters, trees, fire, and building roofs!
// Masks out all building footprints (G > 0.5) so wet sheen & rain puddles NEVER appear indoors or on roofs/sprites.

in vec2 v_uv;
out vec4 outColor;

uniform sampler2D u_ground;
uniform sampler2D u_tileMap; // R = tile_id/255, G = 1 if inside building footprint, B = 1 if outdoor walkable ground
uniform vec2 u_camPos;
uniform vec2 u_viewSize;
uniform vec2 u_worldSize;
uniform float u_dawnProgress;
uniform float u_weatherRain;
uniform float u_time;
uniform float u_lightningAmt;
uniform vec3 u_lightningColor;

float hash21(vec2 p) {
  p = fract(p * vec2(127.1, 311.7));
  p += dot(p, p + 34.5);
  return fract(p.x * p.y);
}

float valueNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
    mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}

float fbm2(vec2 p) {
  return valueNoise(p) * 0.65 + valueNoise(p * 2.13 + vec2(7.3, 11.9)) * 0.35;
}

void main() {
  // u_ground comes from top-down 2D canvas -> flip Y for sampling
  vec2 screenTopDown = vec2(v_uv.x, 1.0 - v_uv.y);
  vec2 worldPos = u_camPos + screenTopDown * u_viewSize;
  vec2 mapUv = clamp(worldPos / u_worldSize, vec2(0.0005), vec2(0.9995));

  vec4 tileInfo = texture(u_tileMap, mapUv);
  float tileId = floor(tileInfo.r * 255.0 + 0.5);
  float inBuilding = tileInfo.g;
  float isOutdoorGround = tileInfo.b;

  bool isRiver = abs(tileId - 6.0) < 0.5;
  bool isPuddle = abs(tileId - 8.0) < 0.5;

  // =========================================================================
  // 1. CLEAR REFLECTIVE WATER SHADER (Rivers Tile 6 & Outdoor Rain Puddles Tile 8)
  // =========================================================================
  if ((isRiver || isPuddle) && inBuilding < 0.5) {
    // Subtle organic water surface ripples & refraction offset revealing riverbed stones underneath!
    float waveA = sin(worldPos.x * 0.11 + worldPos.y * 0.07 - u_time * 2.1);
    float waveB = cos(worldPos.x * 0.07 - worldPos.y * 0.14 + u_time * 1.65);
    float ripple = (waveA + waveB) * 0.5;
    vec2 refractUv = clamp(screenTopDown + vec2(waveA * 0.0014, waveB * 0.0011), vec2(0.001), vec2(0.999));
    vec3 bedAndEntityReflect = texture(u_ground, refractUv).rgb;

    // Translucent clear water depth color:
    // Night: deep moonlit midnight-teal -> Daytime: rich deeper forest-river blue (cooler slate-blue in rain)
    vec3 nightWater = vec3(0.03, 0.10, 0.18);
    vec3 dayClearBlue = vec3(0.10, 0.36, 0.64);
    vec3 dayRainBlue = vec3(0.11, 0.23, 0.34);
    vec3 dayWater = mix(dayClearBlue, dayRainBlue, u_weatherRain * 0.80);
    vec3 depthTint = mix(nightWater, dayWater, u_dawnProgress);

    // Clear translucent blend so riverbed stones & inverted bank reflections stay visible beneath!
    float clarity = isRiver ? 0.56 : 0.46;
    vec3 waterCol = mix(bedAndEntityReflect, depthTint, clarity);

    // Dynamic Angle-Based Sky Reflections (shifts smoothly with camera/view angle!)
    vec2 viewAngleOffset = (screenTopDown - vec2(0.5)) * 42.0;
    vec2 reflCoord = worldPos * 0.014 + viewAngleOffset * 0.032 + vec2(u_camPos.x * 0.004, u_camPos.y * 0.004);

    // Drifting Clouds reflected in water
    float cloudRefl = smoothstep(0.46, 0.84, fbm2(reflCoord * 1.2 + vec2(u_time * 0.055, u_time * 0.018)));
    vec3 cloudCol = mix(
      vec3(0.16, 0.23, 0.38),
      mix(vec3(0.68, 0.78, 0.90), vec3(0.42, 0.48, 0.56), u_weatherRain),
      u_dawnProgress
    );
    waterCol = mix(waterCol, cloudCol, cloudRefl * (isRiver ? 0.24 : 0.18));

    // Nighttime Moon & Twinkling Star Reflections (strictly when dark)
    float nightAmt = (1.0 - u_dawnProgress) * (1.0 - u_weatherRain * 0.65);
    if (nightAmt > 0.02) {
      vec2 starCell = floor((worldPos + viewAngleOffset * 0.65) * 0.18);
      float starRnd = hash21(starCell);
      float twinkle = 0.55 + 0.45 * sin(u_time * 3.8 + starRnd * 40.0);
      float starMask = step(0.972, starRnd) * twinkle * smoothstep(-0.3, 0.6, ripple);
      waterCol += vec3(0.76, 0.88, 1.0) * (starMask * nightAmt * 0.72);

      // Soft lunar reflection shimmer band drifting with view angle
      vec2 moonCenter = vec2(0.72, 0.24) + (u_camPos * 0.00018);
      vec2 md = (screenTopDown - fract(moonCenter)) * vec2(1.4, 2.2);
      float moonGlow = exp(-dot(md, md) * 18.0) * (0.65 + 0.35 * sin(worldPos.y * 0.35 + u_time * 2.4));
      waterCol += vec3(0.68, 0.82, 1.0) * (moonGlow * nightAmt * 0.42);
    }

    // Daytime Clear Sunlight & Sky Fresnel Glints (suppressed when raining!)
    float sunGlintAmt = u_dawnProgress * (1.0 - u_weatherRain);
    if (sunGlintAmt > 0.02) {
      float spark = smoothstep(0.78, 0.97, valueNoise(worldPos * 0.22 + vec2(u_time * 1.1, -u_time * 0.85)));
      waterCol += vec3(0.88, 0.94, 0.98) * (spark * sunGlintAmt * 0.38);
      waterCol += vec3(0.14, 0.42, 0.68) * (0.08 * sunGlintAmt);
    }

    // Subtle surface specular wave highlights
    float crest = smoothstep(0.68, 0.96, ripple * 0.5 + 0.5);
    waterCol += mix(vec3(0.20, 0.34, 0.52), vec3(0.62, 0.78, 0.92), u_dawnProgress) * (crest * 0.12);

    // Storm lightning sky/cloud reflection shimmer across rivers & outdoor puddles
    if (u_lightningAmt > 0.005) {
      float flashGlint = (0.35 + 0.65 * crest) * (0.65 + 0.35 * cloudRefl);
      waterCol += u_lightningColor * (u_lightningAmt * flashGlint * (isRiver ? 0.58 : 0.66));
    }

    outColor = vec4(clamp(waterCol, 0.0, 1.0), 1.0);
    return;
  }

  // =========================================================================
  // 2. BASE GROUND + OUTDOOR GROUND-ONLY RAIN WET SHEEN & PUDDLES (Phase 2.5!)
  // =========================================================================
  vec4 base = texture(u_ground, screenTopDown);
  vec3 col = base.rgb;

  // Strictly outdoor walkable ground tiles ONLY (NEVER roofs, interiors, trees, characters, or fire!)
  if (u_weatherRain > 0.01 && isOutdoorGround > 0.5 && inBuilding < 0.5) {
    // Realistic wet ground darkening
    col *= mix(1.0, 0.80, u_weatherRain * 0.72);

    // Organic rain-formed reflective puddles & wet sheen on outdoor ground only
    float puddleField = fbm2(worldPos * 0.036 + vec2(4.2, 9.7));
    float puddleMask = smoothstep(0.56, 0.76, puddleField);
    float microRipple = smoothstep(0.55, 0.92, valueNoise(worldPos * 0.24 + vec2(u_time * 1.9, -u_time * 2.3)));

    // Subtle stormy sky reflection in outdoor rain puddles (shifts gently with camera angle)
    vec3 skyReflect = mix(vec3(0.18, 0.26, 0.40), vec3(0.46, 0.52, 0.60), u_dawnProgress);
    if (u_lightningAmt > 0.005) {
      skyReflect = mix(skyReflect, u_lightningColor * 1.15, clamp(u_lightningAmt * 0.72, 0.0, 0.85));
    }
    col = mix(col, skyReflect, puddleMask * 0.36 * u_weatherRain);
    col += skyReflect * (puddleMask * microRipple * 0.20 * u_weatherRain);
    if (u_lightningAmt > 0.005) {
      col += u_lightningColor * (u_lightningAmt * (0.06 + puddleMask * 0.26) * u_weatherRain);
    }
  }

  outColor = vec4(clamp(col, 0.0, 1.0), base.a);
}
