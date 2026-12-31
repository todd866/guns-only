// A hangar drawn simply, for several eyes at once. Goes with hall.rs. There is no sky, no land and no cloud here: what
// light there is was put into the colours when the hangar was made, and the rest is a sum of three terms for each corner.

struct Eye {
  // Hangar metres from the eye to the screen.
  view_proj: mat4x4f,
  // The eye's right, up and ahead; and right.w is the eye's own number and one more.
  right: vec4f,
  up: vec4f,
  forward: vec4f,
  // Where the eye is in the hangar.
  at: vec4f,
}

@group(0) @binding(0) var<uniform> eye: Eye;

// Tubes under the roof: a little warmer than the day.
const LAMPS: vec3f = vec3f(1.16, 1.13, 1.06);
// How many times its own colour a tube or the daylight through a door shows.
const GLOW: f32 = 2.6;

// Light indoors, as a share of the tubes: from above, from the big doors ahead, and from the small door on the right.
fn indoor(n: vec3f) -> f32 {
  let roof = max(n.y, 0.0);
  let under = min(n.y, 0.0);
  let doors = max(dot(n, normalize(vec3f(0.0, 0.22, 1.0))), 0.0);
  let side = max(dot(n, normalize(vec3f(0.9, 0.3, -0.2))), 0.0);
  return 0.50 + 0.34 * roof + 0.26 * doors + 0.10 * side + 0.10 * under;
}

fn turned(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// ---- What stands there for good: the hangar's own faces and the boxes put into it.

struct Lit {
  @builtin(position) clip: vec4f,
  @location(0) light: vec3f,
}

// `stuff` 7 is a tube or the daylight: it shows by itself. `solid` is how much of it there is.
fn shade(albedo: vec3f, open: f32, n: vec3f, stuff: u32, solid: f32) -> vec3f {
  return select(albedo * open * indoor(n), albedo * GLOW, stuff == 7u) * LAMPS * solid;
}

// Its colour is the square root of its light, so that eight bits go further.
@vertex fn vs_room(@location(0) at: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f) -> Lit {
  return Lit(eye.view_proj * vec4f(at - eye.at.xyz, 1.0), shade(color.rgb * color.rgb, color.a, normalize(normal.xyz), u32(normal.w * 127.0 + 0.5), 1.0));
}

@fragment fn fs_lit(in: Lit) -> @location(0) vec4f { return vec4f(in.light, 1.0); }

// ---- A box that moves: a limb, a gun, something to pick up.

struct One {
  // Where its middle is, in the hangar; and an eye that does not see it, as its number and one more. 0 is everybody.
  @location(0) at: vec4f,
  @location(1) turn: vec4f,
  // Half of it each way; and how many times its own colour it shows, when it shines by itself.
  @location(2) half: vec4f,
  // Its colour, and how much of it there is: 1 altogether.
  @location(3) tint: vec4f,
}

@vertex fn vs_box(@location(4) corner: vec3f, @location(5) face: vec3f, one: One) -> Lit {
  let n = turned(one.turn, face);
  var clip = eye.view_proj * vec4f(one.at.xyz + turned(one.turn, corner * one.half.xyz) - eye.at.xyz, 1.0);
  // Somebody else's gun, or the body of whoever looks: out of the picture altogether.
  if (one.at.w > 0.5 && u32(one.at.w + 0.5) == u32(eye.right.w)) {
    clip = vec4f(4.0, 4.0, 4.0, 1.0);
  }
  return Lit(clip, shade(one.tint.rgb, 1.0, n, select(6u, 7u, one.half.w > 0.0), one.tint.a));
}

// ---- Flat things: a shadow on the floor, a mark where something hit, the line of a shot, a spark.

struct Flat {
  // Its middle in the hangar, and its size in metres.
  @location(0) at: vec4f,
  // The way it faces; and what it is: 0 a disc, 1 something that turns to face the eye, 2 a line.
  @location(1) way: vec4f,
  // The line's other end, then its half width.
  @location(2) side: vec4f,
  // Its colour, then how strong it is.
  @location(3) tint: vec4f,
}

struct FlatV {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) @interpolate(flat) kind: u32,
  @location(2) @interpolate(flat) tint: vec4f,
}

const CORNERS: array<vec2f, 6> = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
const LINE_ENDS: array<vec2f, 6> = array<vec2f, 6>(vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, 1.0));

@vertex fn vs_flat(@builtin(vertex_index) i: u32, f: Flat) -> FlatV {
  let kind = u32(f.way.w + 0.5);
  var p = vec3f(0.0);
  var uv = vec2f(0.0);
  if (kind == 2u) {
    // A line that turns to face whoever sees it, so that it is never seen end on.
    let q = LINE_ENDS[i];
    let along = f.side.xyz - f.at.xyz;
    var across = cross(along, f.at.xyz + along * q.x - eye.at.xyz);
    if (dot(across, across) < 1e-9 * max(dot(along, along), 1e-9)) {
      across = cross(along, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(along.y) > 0.9 * length(along)));
    }
    p = f.at.xyz + along * q.x + normalize(across) * q.y * f.side.w;
    uv = vec2f(q.x, q.y);
  } else {
    // A disc on a surface, or something that faces the eye.
    let q = CORNERS[i];
    let n = normalize(select(f.way.xyz, f.at.xyz - eye.at.xyz, kind == 1u));
    let along = select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let r = normalize(cross(n, along));
    let u = cross(n, r);
    p = f.at.xyz + (r * q.x + u * q.y) * f.at.w;
    uv = q;
  }
  return FlatV(eye.view_proj * vec4f(p - eye.at.xyz, 1.0), uv, kind, f.tint);
}

// What lies under it keeps this much of its light: a shadow or a mark takes the rest away.
@fragment fn fs_dark(in: FlatV) -> @location(0) vec4f {
  let cover = (1.0 - smoothstep(0.45, 1.0, length(in.uv))) * in.tint.a;
  return vec4f(vec3f(1.0) - in.tint.rgb * cover, 1.0);
}

// What is added: a spark, a flash, the line of a shot.
@fragment fn fs_bright(in: FlatV) -> @location(0) vec4f {
  var fall = 0.0;
  if (in.kind == 2u) {
    let across = 1.0 - abs(in.uv.y);
    fall = across * across * (1.0 - in.uv.x * in.uv.x);
  } else {
    let near = 1.0 - smoothstep(0.0, 1.0, length(in.uv));
    fall = near * near;
  }
  return vec4f(in.tint.rgb * fall * in.tint.a, 0.0);
}
