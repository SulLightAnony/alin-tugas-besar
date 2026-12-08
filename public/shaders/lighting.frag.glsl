#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 outColor;

uniform sampler2D u_scene;
uniform sampler2D u_occluder;
uniform vec2 u_camPos;
uniform vec2 u_viewSize;
uniform vec2 u_worldSize;
uniform float u_dawnProgress;
uniform float u_weatherRain;
uniform float u_time;
uniform float u_lightningAmt;
uniform vec3 u_lightningColor;

#define MAX_LIGHTS 20
uniform int u_lightCount;
uniform vec4 u_lightPosRad[MAX_LIGHTS];   // xy = world pos, z = radius, w = intensity
uniform vec3 u_lightColor[MAX_LIGHTS];

float sampleOccluder(vec2 worldPos) {
  vec2 uv = clamp(worldPos / u_worldSize, vec2(0.0005), vec2(0.9995));
  return texture(u_occluder, uv).r;
}

// Fast 2D Raycasted Shadow march toward point light source through 192x192 tile occluder mask (60 FPS)
float computePointShadow(vec2 worldPos, vec2 lightPos, float dist) {
  if (dist < 10.0) return 1.0;
  vec2 dir = (lightPos - worldPos) / dist;
  float selfOcc = sampleOccluder(worldPos);
  float startT = selfOcc > 0.5 ? 14.0 : 5.0;
  if (startT >= dist) return 1.0;

  const int STEPS = 18;
  float stepLen = (dist - startT) / float(STEPS);
  float occluded = 0.0;

  for (int s = 0; s < STEPS; s++) {
    float t = startT + (float(s) + 0.5) * stepLen;
    vec2 p = worldPos + dir * t;
    float occ = sampleOccluder(p);
    if (occ > 0.5) {
      occluded += 1.0;
      if (occluded >= 2.0) {
        return 0.10; // Deep moody forest shadow occlusion
      }
    }
  }
  return mix(1.0, 0.20, clamp(occluded * 0.5, 0.0, 1.0));
}

// Short directional moonlight / sunrise shadow cast by forest trees & buildings
float computeDirectionalShadow(vec2 worldPos, vec2 lightDir) {
  if (sampleOccluder(worldPos) > 0.5) return 1.0;
  float shadow = 0.0;
  for (int s = 1; s <= 6; s++) {
    vec2 p = worldPos + lightDir * (float(s) * 5.5);
    if (sampleOccluder(p) > 0.5) {
      shadow += 1.0 - float(s) * 0.12;
    }
  }
  return mix(1.0, 0.42, clamp(shadow * 0.46, 0.0, 1.0));
}

// Dramatic 4-Stop Post-06:00 Sunrise Ambient Ramp (Section 3.4):
// 0.00: Darker Indigo Night -> 0.34: Deep Burnt Orange -> 0.68: Warm Amber Dawn -> 1.00: Soft Natural Golden Morning
vec3 computeAmbientRamp(float dp) {
  vec3 nightIndigo   = vec3(0.10, 0.13, 0.22);
  vec3 burntOrange   = vec3(0.56, 0.24, 0.12);
  vec3 warmAmber     = vec3(0.86, 0.56, 0.30);
  vec3 softGoldMorn  = vec3(0.95, 0.86, 0.69);

  if (dp < 0.34) {
    return mix(nightIndigo, burntOrange, smoothstep(0.0, 0.34, dp));
  } else if (dp < 0.68) {
    return mix(burntOrange, warmAmber, smoothstep(0.34, 0.68, dp));
  }
  return mix(warmAmber, softGoldMorn, smoothstep(0.68, 1.0, dp));
}

void main() {
  // u_scene is already right-side-up in sceneFbo (v_uv directly)
  vec4 base = texture(u_scene, v_uv);

  // Convert OpenGL bottom-left v_uv to top-down world coordinates
  vec2 screenTopDown = vec2(v_uv.x, 1.0 - v_uv.y);
  vec2 worldPos = u_camPos + screenTopDown * u_viewSize;

  // Darker Night -> Burnt Orange -> Warm Amber -> Soft Golden Morning ambient
  // Phase 2.5: Daytime Rain shifts ambient to darker cool overcast slate-gray!
  vec3 clearAmbient = computeAmbientRamp(u_dawnProgress);
  vec3 overcastRainAmbient = mix(vec3(0.08, 0.11, 0.18), vec3(0.46, 0.50, 0.56), u_dawnProgress);
  vec3 ambient = mix(clearAmbient, overcastRainAmbient, clamp(u_weatherRain * (0.25 + 0.75 * u_dawnProgress), 0.0, 1.0));

  // Directional moonlight -> sunrise angle shifts smoothly across the forest floor
  vec2 skyDir = normalize(mix(vec2(-0.55, -0.83), vec2(0.76, -0.65), u_dawnProgress));
  float dirShadow = computeDirectionalShadow(worldPos, skyDir);
  float dapple = 0.93 + 0.07 * sin(worldPos.x * 0.022 + worldPos.y * 0.014 + u_time * 0.42);

  vec3 lightAccum = ambient * mix(0.58, 1.0, dirShadow) * dapple;

  // Rain lightning flash illumination: casts crisp sky-angled forest shadows through trees & buildings!
  if (u_lightningAmt > 0.005) {
    vec2 stormDir = normalize(vec2(-0.38, -0.92));
    float stormShadow = computeDirectionalShadow(worldPos, stormDir);
    float skySlope = 1.0 - screenTopDown.y * 0.28;
    vec3 stormLight = u_lightningColor * (u_lightningAmt * mix(0.28, 1.12, stormShadow) * skySlope);
    lightAccum += stormLight;
  }

  // Accumulate dynamic point lights (Stone/Wisteria Lanterns, Hinokami fire, slashes, brief yellow Parry Flashes)
  // Note: Tanjiro emits ZERO default light at night!
  for (int i = 0; i < MAX_LIGHTS; i++) {
    if (i >= u_lightCount) break;
    vec2 lPos = u_lightPosRad[i].xy;
    float lRad = u_lightPosRad[i].z;
    float lInt = u_lightPosRad[i].w;
    vec2 delta = worldPos - lPos;
    float distSq = dot(delta, delta);
    if (distSq < lRad * lRad) {
      float dist = sqrt(distSq);
      float normD = dist / lRad;
      float atten = (1.0 - normD) * (1.0 - normD);
      float shadow = computePointShadow(worldPos, lPos, dist);
      // Lantern light stays dramatic in darker night and softens naturally in morning daylight
      float dayDamp = mix(1.08, 0.36, u_dawnProgress);
      lightAccum += u_lightColor[i] * (atten * lInt * shadow * dayDamp);
    }
  }

  // Phase 2.6: Soft highlight shoulder compression so lantern lights illuminate Tanjiro/demons warmly
  // without ever blowing out or washing out character sprites!
  vec3 softLight = max(lightAccum, vec3(0.05));
  vec3 excess = max(softLight - vec3(0.92), vec3(0.0));
  vec3 balancedLight = min(softLight, vec3(0.92)) + excess / (vec3(1.0) + excess * 1.15);
  vec3 lit = base.rgb * clamp(balancedLight, vec3(0.05), vec3(1.32));
  outColor = vec4(lit, 1.0);
}
