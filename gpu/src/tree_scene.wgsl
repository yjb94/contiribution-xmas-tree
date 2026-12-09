struct View {
  matrix: mat4x4f,
  // x: progress to flat, y: the flat view's inset per side and z: its corner radius, both as shares of a block's side, w: 1 when the target encodes sRGB
  look: vec4f,
  // The night at the top of the canvas and at its bottom; w of the top: the canvas's height in pixels.
  sky_top: vec4f,
  sky_bottom: vec4f,
  // clip units per cell across, up and toward the eye
  cell: vec4f,
  // x and y: the distance from the eye where blocks start to fade into the night and where they are gone
  fog: vec4f,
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

// The night at a fragment's height on the canvas, between the ends in sRGB as the page's gradient behind
// the canvas is, so the two meet without a seam.
fn night(at: vec4f) -> vec3f {
  return mix(view.sky_top.rgb, view.sky_bottom.rgb, clamp(at.y / view.sky_top.w, 0.0, 1.0));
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
// The light comes from the upper left and a little behind, as it does for the leaves' shades: the top and
// left faces catch it nearly alike, the front only the night's light, the right the least of those in view
// (+x, -x, +y, -y, +z, -z). The flat view shows the front face at full colour.
const SHADES = array<f32, 6>(0.38, 0.9, 1.0, 0.3, 0.5, 0.38);
// The night's light, #b8c2ff, that the faces out of the light take on, scaled to keep their brightness.
const NIGHT_LIGHT = vec3f(0.722, 0.761, 1.0) / 0.770;

struct Instance {
  @location(0) centre: vec3f,
  @location(1) size: f32,
  @location(2) below: f32,
  @location(3) spin: f32,
  // how far it takes on the calendar's flat look: a block inset and rounded as a day's square, a ball flattened into a disc
  @location(4) boxed: f32,
  // a: 0 for snow, 1 for anything else
  @location(5) rgb: vec4f,
  // a block tipped, after its spin, by y radians about the level axis x radians round from across: a grain of snow tumbling
  @location(6) tilt: vec2f,
  // a block's depth as a share of its side, before it turns: a calendar square is a thin tile
  @location(7) thick: f32,
}

// Turned about the vertical by `spin`, then tipped about a level axis (Rodrigues).
fn turning(spin: f32, tilt: vec2f) -> mat3x3f {
  let s = sin(spin);
  let c = cos(spin);
  let yaw = mat3x3f(vec3f(c, 0.0, -s), vec3f(0.0, 1.0, 0.0), vec3f(s, 0.0, c));
  let a = vec3f(cos(tilt.x), 0.0, sin(tilt.x));
  let k = mat3x3f(vec3f(0.0, a.z, 0.0), vec3f(-a.z, 0.0, a.x), vec3f(0.0, -a.x, 0.0));
  let tip = mat3x3f(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), vec3f(0.0, 0.0, 1.0)) + k * sin(tilt.y) + (k * k) * (1.0 - cos(tilt.y));
  return tip * yaw;
}

// The light on a face turned toward `normal`: each face's shade where it faces along an axis, between them by how far it
// does.
fn light(normal: vec3f) -> f32 {
  let n2 = normal * normal;
  return n2.x * select(SHADES[1], SHADES[0], normal.x > 0.0)
    + n2.y * select(SHADES[3], SHADES[2], normal.y > 0.0)
    + n2.z * select(SHADES[5], SHADES[4], normal.z > 0.0);
}

// A block's face, bluer the further it is out of the light, wholly the night's at half the top's.
fn shade(normal: vec3f) -> vec3f {
  let s = light(normal);
  return s * mix(vec3f(1.0), NIGHT_LIGHT, clamp((1.0 - s) * 2.0, 0.0, 1.0));
}

// Snow scatters the light: its faces keep the blocks' order but stay within SNOW_DARKEST of the top, untinted, so it
// reads white from every side.
const SNOW_DARKEST = 0.78;
fn snow_shade(normal: vec3f) -> vec3f {
  return vec3f(mix(SNOW_DARKEST, 1.0, (light(normal) - SHADES[3]) / (1.0 - SHADES[3])));
}

struct Block {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) face: vec2f,
  // x: 1 on the front face, y: half its side, z: its corner radius
  @location(2) @interpolate(flat) front: vec3f,
  @location(3) fog: f32,
}

@vertex
fn block_vs(@builtin(vertex_index) i: u32, b: Instance) -> Block {
  let face = i / 6u;
  let corner = CORNERS[i % 6u];
  let progress = view.look.x;
  let side = b.size * (1.0 - 2.0 * view.look.y * b.boxed);
  var offset = (NORMALS[face] * 0.5 + US[face] * corner.x + VS[face] * corner.y) * vec3f(side, side, b.size * b.thick);
  // The trunk reaches down to the 3D view's ground, and back up as the view turns flat.
  if (offset.y < 0.0) {
    offset.y -= b.below * (1.0 - progress);
  }
  let turn = turning(b.spin, b.tilt);
  var out: Block;
  out.at = view.matrix * vec4f(b.centre + turn * offset, 1.0);
  let normal = turn * NORMALS[face];
  let lit = select(snow_shade(normal), shade(normal), b.rgb.a > 0.5);
  out.color = b.rgb.rgb * mix(lit, vec3f(1.0), progress);
  out.face = corner * side;
  out.front = vec3f(select(0.0, 1.0, face == 4u), side / 2.0, view.look.z * b.boxed * b.size);
  out.fog = clamp((out.at.w - view.fog.x) / (view.fog.y - view.fog.x), 0.0, 1.0);
  return out;
}

@fragment
fn block_fs(in: Block) -> @location(0) vec4f {
  if (in.front.x > 0.5 && rounded(in.face, in.front.y, in.front.z) > 0.0) {
    discard;
  }
  return vec4f(encoded(mix(in.color, night(in.at), in.fog)), 1.0);
}

struct Ball {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) spot: vec2f,
  @location(2) @interpolate(flat) radius: f32,
  @location(3) @interpolate(flat) boxed: f32,
}

// A quad facing the eye, shaded as a sphere; as it takes on the calendar's flat look it becomes a disc of its colour.
@vertex
fn ball_vs(@builtin(vertex_index) i: u32, b: Instance) -> Ball {
  let corner = CORNERS[i];
  var out: Ball;
  out.spot = corner * b.size;
  out.at = view.matrix * vec4f(b.centre, 1.0) + vec4f(out.spot * view.cell.xy, 0.0, 0.0);
  out.color = b.rgb.rgb;
  out.radius = b.size / 2.0;
  out.boxed = b.boxed;
  return out;
}

struct Shaded {
  @location(0) color: vec4f,
  @builtin(frag_depth) depth: f32,
}

@fragment
fn ball_fs(in: Ball) -> Shaded {
  if (length(in.spot) > in.radius) {
    discard;
  }
  let rise = sqrt(max(in.radius * in.radius - dot(in.spot, in.spot), 0.0));
  let normal = normalize(vec3f(in.spot, rise + 0.0001));
  let light = normalize(vec3f(-0.35, 0.55, 0.75));
  let diffuse = max(dot(normal, light), 0.0);
  let shine = pow(max(dot(reflect(-light, normal), vec3f(0.0, 0.0, 1.0)), 0.0), 24.0);
  let round = in.color * (0.42 + 0.7 * diffuse) + vec3f(0.85 * shine);
  var out: Shaded;
  out.color = vec4f(encoded(mix(round, in.color, in.boxed)), 1.0);
  out.depth = in.at.z - view.cell.z * mix(rise, in.radius, in.boxed);
  return out;
}

struct Light {
  @builtin(position) at: vec4f,
  @location(0) color: vec3f,
  @location(1) spot: vec2f,
  @location(2) @interpolate(flat) radius: f32,
}

// A quad facing the eye round a light, `across` times as wide as the light.
fn light_quad(i: u32, b: Instance, across: f32) -> Light {
  let corner = CORNERS[i];
  var out: Light;
  out.spot = corner * b.size * across;
  out.at = view.matrix * vec4f(b.centre, 1.0) + vec4f(out.spot * view.cell.xy, 0.0, 0.0);
  out.color = b.rgb.rgb;
  out.radius = b.size * across / 2.0;
  return out;
}

@vertex
fn bulb_vs(@builtin(vertex_index) i: u32, b: Instance) -> Light {
  return light_quad(i, b, 1.0);
}

// A bulb lights itself, so no face's shade falls on it: a disc of its colour, whiter at its heart.
const HEART = 0.45;
@fragment
fn bulb_fs(in: Light) -> Shaded {
  let d = length(in.spot);
  if (d > in.radius) {
    discard;
  }
  var out: Shaded;
  out.color = vec4f(encoded(mix(in.color, vec3f(1.0), select(0.0, 0.5, d < HEART * in.radius))), 1.0);
  out.depth = in.at.z - view.cell.z * sqrt(max(in.radius * in.radius - d * d, 0.0));
  return out;
}

// Its glow is a disc GLOW times as wide that adds the bulb's light to what lies behind it, in two flat steps
// rather than a blur, as the cells would draw it. The light it adds is the bulb's colour squared, deeper and warmer
// than the bulb, so on the blue night it stays lamplight rather than greying.
const GLOW = 3.0;
@vertex
fn glow_vs(@builtin(vertex_index) i: u32, b: Instance) -> Light {
  return light_quad(i, b, GLOW);
}

@fragment
fn glow_fs(in: Light) -> @location(0) vec4f {
  let d = length(in.spot) / in.radius;
  if (d > 1.0) {
    discard;
  }
  return vec4f(encoded(in.color * in.color * select(0.14, 0.32, d < 0.6)), 1.0);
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
  let light = normalize(vec3f(-0.3, 0.8, 0.5));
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

@fragment
fn sky_fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
  return vec4f(encoded(night(at)), 1.0);
}
