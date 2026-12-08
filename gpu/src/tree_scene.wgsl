struct View {
  matrix: mat4x4f,
  // x: progress to flat, y: inset per side and z: corner radius, both in cells, w: 1 when the target encodes sRGB
  look: vec4f,
  sky: vec4f,
  // columns, rows, then the target's width and height in pixels
  grid: vec4f,
}
@group(0) @binding(0) var<uniform> view: View;

fn encoded(rgb: vec3f) -> vec3f {
  if (view.look.w < 0.5) {
    return rgb;
  }
  let low = rgb / 12.92;
  let high = pow((rgb + 0.055) / 1.055, vec3f(2.4));
  return select(high, low, rgb <= vec3f(0.04045));
}

// Distance from a point to a rounded square centred on the origin; negative inside.
fn rounded(p: vec2f, half: f32, radius: f32) -> f32 {
  let q = abs(p) - vec2f(half - radius);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

const NORMALS = array<vec3f, 6>(
  vec3f(1.0, 0.0, 0.0), vec3f(-1.0, 0.0, 0.0),
  vec3f(0.0, 1.0, 0.0), vec3f(0.0, -1.0, 0.0),
  vec3f(0.0, 0.0, 1.0), vec3f(0.0, 0.0, -1.0),
);
// Each face's u and v with u x v = normal, so its triangles wind counter-clockwise seen from outside.
const US = array<vec3f, 6>(
  vec3f(0.0, 1.0, 0.0), vec3f(0.0, 0.0, 1.0),
  vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0),
  vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0),
);
const VS = array<vec3f, 6>(
  vec3f(0.0, 0.0, 1.0), vec3f(0.0, 1.0, 0.0),
  vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0),
  vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0),
);
const CORNERS = array<vec2f, 6>(
  vec2f(-0.5, -0.5), vec2f(0.5, -0.5), vec2f(0.5, 0.5),
  vec2f(-0.5, -0.5), vec2f(0.5, 0.5), vec2f(-0.5, 0.5),
);
// Top, front and right faces catch the light; the flat view shows the front face at full colour.
const SHADES = array<f32, 6>(0.72, 0.6, 1.0, 0.5, 0.86, 0.6);

struct Block {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) face: vec2f,
  @location(2) @interpolate(flat) front: f32,
}

@vertex
fn block_vs(@builtin(vertex_index) i: u32, @location(0) centre: vec3f, @location(1) rgb: vec4f) -> Block {
  let face = i / 6u;
  let corner = CORNERS[i % 6u];
  let progress = view.look.x;
  let shrink = 1.0 - 2.0 * view.look.y * progress;
  let offset = (NORMALS[face] * 0.5 + US[face] * corner.x + VS[face] * corner.y) * vec3f(shrink, shrink, 1.0);
  var out: Block;
  out.at = view.matrix * vec4f(centre + offset, 1.0);
  out.color = rgb.rgb * mix(SHADES[face], 1.0, progress);
  out.face = corner * shrink;
  out.front = select(0.0, 1.0, face == 4u);
  return out;
}

@fragment
fn block_fs(in: Block) -> @location(0) vec4f {
  let progress = view.look.x;
  let half = 0.5 - view.look.y * progress;
  if (in.front > 0.5 && rounded(in.face, half, view.look.z * progress) > 0.0) {
    discard;
  }
  return vec4f(encoded(in.color), 1.0);
}

@vertex
fn sky_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 1.0, 1.0);
}

// The flat view's empty cells, as the box grid draws them: rounded sky squares on black.
@fragment
fn sky_fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let progress = view.look.x;
  let cell = at.xy / view.grid.zw * view.grid.xy;
  let inside = rounded(fract(cell) - 0.5, 0.5 - view.look.y, view.look.z) <= 0.0;
  let flat = select(vec3f(0.0), view.sky.rgb, inside);
  return vec4f(encoded(mix(view.sky.rgb, flat, progress)), 1.0);
}
