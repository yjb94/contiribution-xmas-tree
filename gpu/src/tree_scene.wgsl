struct View {
  matrix: mat4x4f,
  // x: progress to flat, y: the flat view's inset per side and z: its corner radius, both in cells, w: 1 when the target encodes sRGB
  look: vec4f,
  sky: vec4f,
  // columns, rows, then the target's width and height in pixels
  grid: vec4f,
  // clip units per cell across, up and toward the eye, then 1 once the box grid shows behind the tree
  cell: vec4f,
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

struct Instance {
  @location(0) centre: vec3f,
  @location(1) size: f32,
  @location(2) below: f32,
  @location(3) spin: f32,
  @location(4) rgb: vec4f,
}

struct Block {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) face: vec2f,
  @location(2) @interpolate(flat) front: vec2f,
}

@vertex
fn block_vs(@builtin(vertex_index) i: u32, b: Instance) -> Block {
  let face = i / 6u;
  let corner = CORNERS[i % 6u];
  let progress = view.look.x;
  let side = b.size * (1.0 - 2.0 * view.look.y * progress);
  var offset = (NORMALS[face] * 0.5 + US[face] * corner.x + VS[face] * corner.y) * vec3f(side, side, b.size);
  // The trunk reaches down to the 3D view's ground, and back up as the view turns flat.
  if (offset.y < 0.0) {
    offset.y -= b.below * (1.0 - progress);
  }
  var out: Block;
  out.at = view.matrix * vec4f(b.centre + offset, 1.0);
  out.color = b.rgb.rgb * mix(SHADES[face], 1.0, progress);
  out.face = corner * side;
  out.front = vec2f(select(0.0, 1.0, face == 4u), side / 2.0);
  return out;
}

@fragment
fn block_fs(in: Block) -> @location(0) vec4f {
  if (in.front.x > 0.5 && rounded(in.face, in.front.y, view.look.z * view.look.x) > 0.0) {
    discard;
  }
  return vec4f(encoded(in.color), 1.0);
}

struct Ball {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) spot: vec2f,
  @location(2) @interpolate(flat) radius: f32,
}

// A quad facing the eye, shaded as a sphere; it squares off into its cell's box as the view turns flat.
@vertex
fn ball_vs(@builtin(vertex_index) i: u32, b: Instance) -> Ball {
  let corner = CORNERS[i];
  var out: Ball;
  out.spot = corner * b.size;
  out.at = view.matrix * vec4f(b.centre, 1.0) + vec4f(out.spot * view.cell.xy, 0.0, 0.0);
  out.color = b.rgb.rgb;
  out.radius = b.size / 2.0;
  return out;
}

struct Shaded {
  @location(0) color: vec4f,
  @builtin(frag_depth) depth: f32,
}

@fragment
fn ball_fs(in: Ball) -> Shaded {
  let progress = view.look.x;
  let half = mix(in.radius, min(in.radius, 0.5 - view.look.y), progress);
  if (rounded(in.spot, half, mix(in.radius, view.look.z, progress)) > 0.0) {
    discard;
  }
  let rise = sqrt(max(in.radius * in.radius - dot(in.spot, in.spot), 0.0));
  let normal = normalize(vec3f(in.spot, rise + 0.0001));
  let light = normalize(vec3f(-0.35, 0.55, 0.75));
  let diffuse = max(dot(normal, light), 0.0);
  let shine = pow(max(dot(reflect(-light, normal), vec3f(0.0, 0.0, 1.0)), 0.0), 24.0);
  let round = in.color * (0.42 + 0.7 * diffuse) + vec3f(0.85 * shine);
  var out: Shaded;
  out.color = vec4f(encoded(mix(round, in.color, progress)), 1.0);
  out.depth = in.at.z - view.cell.z * mix(rise, in.radius, progress);
  return out;
}

struct Star {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
}

const STAR_DEPTH = 0.32;
const STAR_INNER = 0.45;

// Ten points round the rim, alternately a tip and a notch, the first tip straight up.
fn rim(k: u32) -> vec3f {
  let angle = 1.5707963 + f32(k) * 0.62831853;
  let r = select(STAR_INNER, 1.0, k % 2u == 0u);
  return vec3f(cos(angle) * r, sin(angle) * r, 0.0);
}

// Twenty facets: from the front apex and from the back one to each edge of the rim.
@vertex
fn star_vs(@builtin(vertex_index) i: u32, s: Instance) -> Star {
  let facet = i / 3u;
  let back = facet >= 10u;
  let k = facet % 10u;
  let apex = vec3f(0.0, 0.0, select(STAR_DEPTH, -STAR_DEPTH, back));
  let a = rim(select(k, (k + 1u) % 10u, back));
  let b = rim(select((k + 1u) % 10u, k, back));
  let corners = array<vec3f, 3>(apex, a, b);
  let sy = sin(s.spin);
  let cy = cos(s.spin);
  let turn = mat3x3f(vec3f(cy, 0.0, -sy), vec3f(0.0, 1.0, 0.0), vec3f(sy, 0.0, cy));
  let normal = turn * normalize(cross(a - apex, b - apex));
  let light = normalize(vec3f(0.3, 0.8, 0.5));
  var out: Star;
  out.at = view.matrix * vec4f(s.centre + turn * corners[i % 3u] * s.size, 1.0);
  out.color = s.rgb.rgb * (0.5 + 0.65 * max(dot(normal, light), 0.0)) + vec3f(0.12, 0.09, 0.0);
  return out;
}

@fragment
fn star_fs(in: Star) -> @location(0) vec4f {
  return vec4f(encoded(min(in.color, vec3f(1.0))), 1.0);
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
  return vec4f(encoded(mix(view.sky.rgb, flat, progress * view.cell.w)), 1.0);
}
