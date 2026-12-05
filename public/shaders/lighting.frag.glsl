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
uniform float u_time;

#define MAX_LIGHTS 20
uniform int u_lightCount;
uniform vec4 u_lightPosRad[MAX_LIGHTS];   // xy = world pos, z = radius, w = intensity
uniform vec3 u_lightColor[MAX_LIGHTS];

float sampleOccluder(vec2 worldPos) {
  vec2 uv = clamp(worldPos / u_worldSize, vec2(0.0005), vec2(0.9995));
  return texture(u_occluder, uv).r;
}

// 2D Raycasted Shadow march toward point light source through 128x128 tile occluder mask
float computePointShadow(vec2 worldPos, vec2 lightPos, float dist) {
  if (dist < 10.0) return 1.0;
  vec2 dir = (lightPos - worldPos) / dist;
  float selfOcc = sampleOccluder(worldPos);
  float startT = selfOcc > 0.5 ? 14.0 : 5.0;
  if (startT >= dist) return 1.0;

  const int STEPS = 28;
  float stepLen = (dist - startT) / float(STEPS);
  float occluded = 0.0;

  for (int s = 0; s < STEPS; s++) {
    float t = startT + (float(s) + 0.5) * stepLen;
    vec2 p = worldPos + dir * t;
    float occ = sampleOccluder(p);
    if (occ > 0.5) {
      occluded += 1.0;
      if (occluded >= 2.0) {
        return 0.16; // Soft moonlit shadow bounce
      }
    }
  }
  return mix(1.0, 0.28, clamp(occluded * 0.5, 0.0, 1.0));
}

// Short directional moonlight / sunrise shadow cast by forest trees & buildings
float computeDirectionalShadow(vec2 worldPos, vec2 lightDir) {
  if (sampleOccluder(worldPos) > 0.5) return 1.0;
  float shadow = 0.0;
  for (int s = 1; s <= 7; s++) {
    vec2 p = worldPos + lightDir * (float(s) * 5.0);
    if (sampleOccluder(p) > 0.5) {
      shadow += 1.0 - float(s) * 0.10;
    }
  }
  return mix(1.0, 0.52, clamp(shadow * 0.42, 0.0, 1.0));
}

void main() {
  // u_scene is already right-side-up in sceneFbo (v_uv directly)
  vec4 base = texture(u_scene, v_uv);

  // Convert OpenGL bottom-left v_uv to top-down world coordinates
  vec2 screenTopDown = vec2(v_uv.x, 1.0 - v_uv.y);
  vec2 worldPos = u_camPos + screenTopDown * u_viewSize;

  // Dynamic Night-to-Dawn Ambient:
  // Readable moonlit indigo at night (00:00-04:30, never pitch black!) -> violet pre-dawn -> golden sunrise (06:00)
  vec3 midnightAmb = vec3(0.24, 0.30, 0.46);
  vec3 preDawnAmb  = vec3(0.46, 0.38, 0.56);
  vec3 sunriseAmb  = vec3(1.04, 0.88, 0.66);

  vec3 ambient = u_dawnProgress < 0.55
    ? mix(midnightAmb, preDawnAmb, u_dawnProgress / 0.55)
    : mix(preDawnAmb, sunriseAmb, (u_dawnProgress - 0.55) / 0.45);

  // Directional moonlight -> sunrise angle shifts smoothly across the forest floor
  vec2 skyDir = normalize(mix(vec2(-0.55, -0.83), vec2(0.76, -0.65), u_dawnProgress));
  float dirShadow = computeDirectionalShadow(worldPos, skyDir);
  float dapple = 0.94 + 0.06 * sin(worldPos.x * 0.022 + worldPos.y * 0.014 + u_time * 0.45);

  vec3 lightAccum = ambient * mix(0.68, 1.0, dirShadow) * dapple;

  // Accumulate dynamic point lights (Stone/Wisteria Lanterns, slashes, Hinokami fire)
  // Note: Tanjiro emits ZERO default light at night!
  for (int i = 0; i < MAX_LIGHTS; i++) {
    if (i >= u_lightCount) break;
    vec2 lPos = u_lightPosRad[i].xy;
    float lRad = u_lightPosRad[i].z;
    float lInt = u_lightPosRad[i].w;
    float dist = length(worldPos - lPos);
    if (dist < lRad) {
      float normD = dist / lRad;
      float atten = (1.0 - normD) * (1.0 - normD);
      float shadow = computePointShadow(worldPos, lPos, dist);
      // Lantern light gently softens in full daylight while staying luminous at night
      float dayDamp = mix(1.0, 0.42, u_dawnProgress);
      lightAccum += u_lightColor[i] * (atten * lInt * shadow * dayDamp);
    }
  }

  vec3 lit = base.rgb * clamp(lightAccum, vec3(0.10), vec3(2.2));
  outColor = vec4(lit, 1.0);
}
