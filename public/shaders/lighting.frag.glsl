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
  vec2 uv = clamp(worldPos / u_worldSize, vec2(0.001), vec2(0.999));
  return texture(u_occluder, uv).r;
}

// 2D Raycasted Shadow march toward light source through tile occluder mask
float computeShadow(vec2 worldPos, vec2 lightPos, float dist) {
  if (dist < 10.0) return 1.0;
  vec2 dir = (lightPos - worldPos) / dist;
  // Slightly offset start so wall front edges catch light cleanly
  float selfOcc = sampleOccluder(worldPos);
  float startT = selfOcc > 0.5 ? 14.0 : 5.0;
  if (startT >= dist) return 1.0;

  const int STEPS = 26;
  float stepLen = (dist - startT) / float(STEPS);
  float occluded = 0.0;

  for (int s = 0; s < STEPS; s++) {
    float t = startT + (float(s) + 0.5) * stepLen;
    vec2 p = worldPos + dir * t;
    float occ = sampleOccluder(p);
    if (occ > 0.5) {
      occluded += 1.0;
      if (occluded >= 2.0) {
        return 0.16; // Soft atmospheric shadow bounce
      }
    }
  }
  return mix(1.0, 0.28, clamp(occluded * 0.5, 0.0, 1.0));
}

void main() {
  // v_uv.y = 0 at bottom in WebGL; flip to match 2D canvas top-down coordinates
  vec2 screenUV = vec2(v_uv.x, 1.0 - v_uv.y);
  vec4 base = texture(u_scene, screenUV);

  vec2 worldPos = u_camPos + screenUV * u_viewSize;

  // Dynamic Night-to-Dawn Moonlight Ambient
  vec3 midnightAmb = vec3(0.19, 0.24, 0.39);
  vec3 preDawnAmb  = vec3(0.36, 0.30, 0.48);
  vec3 sunriseAmb  = vec3(0.98, 0.84, 0.64);

  vec3 ambient = u_dawnProgress < 0.65
    ? mix(midnightAmb, preDawnAmb, u_dawnProgress / 0.65)
    : mix(preDawnAmb, sunriseAmb, (u_dawnProgress - 0.65) / 0.35);

  // Subtle moonlight shafts sweeping gently across forest floor
  float moonWave = 0.94 + 0.06 * sin(worldPos.x * 0.025 + worldPos.y * 0.015 + u_time * 0.6);
  vec3 lightAccum = ambient * moonWave;

  // Accumulate dynamic point lights with 2D raycasted shadows
  for (int i = 0; i < MAX_LIGHTS; i++) {
    if (i >= u_lightCount) break;
    vec2 lPos = u_lightPosRad[i].xy;
    float lRad = u_lightPosRad[i].z;
    float lInt = u_lightPosRad[i].w;
    float dist = length(worldPos - lPos);
    if (dist < lRad) {
      float normD = dist / lRad;
      float atten = (1.0 - normD) * (1.0 - normD);
      float shadow = computeShadow(worldPos, lPos, dist);
      lightAccum += u_lightColor[i] * (atten * lInt * shadow);
    }
  }

  vec3 lit = base.rgb * clamp(lightAccum, vec3(0.08), vec3(2.2));
  outColor = vec4(lit, 1.0);
}
