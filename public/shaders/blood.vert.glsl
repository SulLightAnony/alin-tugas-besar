#version 300 es
precision highp float;

// Per-instance attributes from fixed-capacity 1024-slot blood decal ring buffer
layout(location = 0) in vec4 a_posDir;  // xy = world pos, zw = normalized slash dir
layout(location = 1) in vec4 a_meta;    // x = scale (px), y = variant (0..3), z = alpha (0..1), w = unused

uniform vec2 u_camPos;
uniform vec2 u_viewSize;

out vec2 v_local;
out float v_variant;
out float v_alpha;

const vec2 QUAD[4] = vec2[4](
  vec2(-1.0, -1.0),
  vec2( 1.0, -1.0),
  vec2(-1.0,  1.0),
  vec2( 1.0,  1.0)
);

void main() {
  vec2 q = QUAD[gl_VertexID];
  v_local = q;
  v_variant = a_meta.y;
  v_alpha = a_meta.z;

  // Align blood splatter along the final slash direction vector (a_posDir.zw)
  vec2 fwd = a_posDir.zw;
  float len = length(fwd);
  fwd = len > 0.001 ? fwd / len : vec2(1.0, 0.0);
  vec2 right = vec2(-fwd.y, fwd.x);

  // Slightly elongated along slash vector for crisp directional splatter
  float scale = a_meta.x;
  vec2 worldOffset = fwd * (q.x * scale * 0.65) + right * (q.y * scale * 0.44);
  vec2 worldPos = a_posDir.xy + worldOffset;

  // Convert top-down world pixel coordinates to OpenGL NDC (-1..1, +Y up)
  vec2 screenUV = (worldPos - u_camPos) / u_viewSize;
  vec2 ndc = vec2(screenUV.x * 2.0 - 1.0, 1.0 - screenUV.y * 2.0);
  gl_Position = vec4(ndc, 0.0, 1.0);
}
