// The land's maps and what every shader of the landscape shares. Comes after light.wgsl.

struct Land {
  // Snow line, metres; how far autumn has come, 0..1; mist per metre; its depth over the valley floor.
  season: vec4f,
  // Centre of the paint map relative to the eye, one over its width, and how high the sun throws.
  paint: vec4f,
  // Runway threshold relative to the eye: east and north. Then sine and cosine of its heading.
  runway: vec4f,
  // Corner of the grass relative to the eye, metres to a cell, cells to a side.
  grass: vec4f,
  // The grass corner's cell, counted from the middle of the map, and the eye's place on the ground.
  grass_cell: vec4f,
  // x: one over the greatest distance at which trees are drawn. y and z: where the full model and the
  // simple one have given way to the next. w: how many points of `wash` there are.
  trees: vec4f,
  // Under a helicopter, relative to the eye: east, north, and how hard it blows, 0..1. w: how loud it is for
  // canvas and flags, 0..1.
  rotor: vec4f,
  // x: metres in one step of a height. y: 1 on a northern map. z: blades of ice to a side of the square of them.
  // w: how much of December it is, 0..1.
  look: vec4f,
  // The line under a jet that has just gone over very low, newest first: east and north from the eye,
  // seconds since, and strength.
  wash: array<vec4f, 8>,
}
@group(1) @binding(0) var<uniform> land: Land;
@group(1) @binding(1) var spread: sampler;    // stops at the edge, sharp at a slant
@group(1) @binding(2) var repeats: sampler;   // repeats, sharp at a slant
@group(1) @binding(3) var blended: sampler;   // stops at the edge, no smaller copies
@group(1) @binding(4) var near_heights: texture_2d<u32>;
@group(1) @binding(5) var far_heights: texture_2d<u32>;
// Climb east and north, greenness, brightness.
@group(1) @binding(6) var near_land: texture_2d<f32>;
// Shares of forest, old field, water, gravel.
@group(1) @binding(7) var near_cover: texture_2d<f32>;
// Climb east and north, shares of forest and old field.
@group(1) @binding(8) var far_land: texture_2d<f32>;
// Soft clouds, brush strokes.
@group(1) @binding(9) var strokes: texture_2d<f32>;
// Round tops: height, which one, climb east and north.
@group(1) @binding(10) var tops: texture_2d<f32>;
// Around the eye: shade of trees and houses, worn earth, mown grass.
@group(1) @binding(11) var paint: texture_2d<f32>;

// Shares of glacier, mud bare at low tide, town and bog, every 60 m. Only northern maps have any.
@group(1) @binding(13) var kinds: texture_2d<f32>;

fn undone(c: vec2f) -> vec2f {
  let v = c * 2.0 - 1.0;
  return v * abs(v) * 2.0;
}

// Where a place on the Knik glacier lies along its flow and across it, metres. It comes down from the east and
// spreads, so the lines of its cracks are arcs about a point far up it. Other ice borrows the same lines.
const ICE_FROM = vec2f(56000.0, 7600.0);
fn on_ice(place: vec2f) -> vec2f {
  let from_ = place - ICE_FROM;
  return vec2f(length(from_), atan2(from_.y, -from_.x) * 16000.0);
}
// Metres between blades of broken ice.
const BLADES_APART = 6.2;

fn toward(c: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * k * sqrt(k));
}

// Bluer than snow measures, as the eye sees it in the shade of a hill.
const SNOW = vec3f(0.70, 0.80, 0.95);

// Snow on something that is not the ground: most on what faces up. `kept` is how much of it stays there.
fn snowed(albedo: vec3f, up: f32, kept: f32) -> vec3f {
  if (land.look.w <= 0.0) { return albedo; }
  return mix(albedo, SNOW * 0.92, land.look.w * kept * smoothstep(0.15, 0.75, up));
}

// Morning mist lying on the valley floors, between the eye and a lit surface.
fn misty(color: vec3f, p: vec3f, place: vec2f, height: f32, o: Outlook, sun: vec3f, lit: f32) -> vec3f {
  if (land.season.z <= 0.0) { return color; }
  let v = normalize(p);
  let billow = textureSampleLevel(strokes, repeats, place / 6100.0, 0.0).r * 0.7 + textureSampleLevel(strokes, repeats, place / 1300.0, 0.0).r * 0.3;
  let depth = max(0.0, o.floor + land.season.w * (0.35 + 1.3 * billow) - height);
  let share = 1.0 - exp(-land.season.z * depth * depth / (depth + 25.0) / max(abs(v.y), 0.10));
  let glow = sun * (toward(dot(v, frame.sun.xyz), 0.55) * 0.55 + 0.14) * mix(0.35, 1.0, lit);
  return mix(color, glow + sky_light(vec3f(0.0, 1.0, 0.0)) * 0.85, share);
}

// Light from a leafy or solid thing: `leafy` lets some sun wrap round and through it.
fn shown(albedo: vec3f, n: vec3f, v: vec3f, sun: vec3f, leafy: f32, open: f32) -> vec3f {
  let wrap = 0.35 * leafy;
  let facing = max(0.0, (dot(n, frame.sun.xyz) + wrap) / ((1.0 + wrap) * (1.0 + wrap)));
  let through = pow(clamp(dot(v, frame.sun.xyz) * 0.5 + 0.5, 0.0, 1.0), 6.0) * leafy * 0.6;
  return albedo * (sun * (facing + through) + sky_light(n) * open);
}

fn mixed(at: vec2i, seed: u32) -> u32 {
  var h = (bitcast<u32>(at.x) * 0x9E3779B1u) ^ (bitcast<u32>(at.y) * 0x85EBCA77u) ^ (seed * 0xC2B2AE3Du);
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
  h = (h ^ (h >> 12u)) * 0x297A2D39u;
  return h ^ (h >> 15u);
}
fn chance(h: u32) -> f32 { return f32(h & 0xffffffu) / 16777215.0; }

// What a field of old farmland looks like before any pattern: straw, sage, green, russet or pale.
fn field_color(green: f32, bright: f32) -> vec3f {
  var c = mix(vec3f(0.44, 0.335, 0.150), vec3f(0.235, 0.245, 0.125), smoothstep(0.30, 0.55, green));
  c = mix(c, vec3f(0.108, 0.160, 0.064), smoothstep(0.55, 0.85, green));
  c = mix(c, vec3f(0.215, 0.135, 0.085), smoothstep(0.42, 0.12, bright) * 0.75);
  return mix(c, vec3f(0.46, 0.39, 0.24), smoothstep(0.62, 0.95, bright) * 0.65);
}

// Which way the air under a helicopter pushes at a place, and how hard, 0..1. It comes down, turns and runs
// outward along the ground, hardest a little beyond the tips of the blades.
fn blown(at: vec2f) -> vec2f {
  let out_ = at - land.rotor.xy;
  let r = length(out_);
  if (land.rotor.z <= 0.0 || r > 45.0) { return vec2f(0.0); }
  return out_ / max(r, 1.0) * (land.rotor.z * smoothstep(1.0, 8.0, r) * smoothstep(45.0, 14.0, r));
}

// How far the wash of a low jet pushes something a metre tall at p, east and north, in metres.
fn washed(p: vec2f) -> vec2f {
  var push = vec2f(0.0);
  let count = i32(land.trees.w);
  for (var i = 0; i + 1 < count; i++) {
    let a = land.wash[i];
    let b = land.wash[i + 1];
    let way = a.xy - b.xy;
    let long = dot(way, way);
    let t = dot(p - b.xy, way) / max(long, 1.0);
    if (t < 0.0 || t >= 1.0 || long > 40000.0) { continue; }
    let off = p - (b.xy + way * t);
    let age = mix(b.z, a.z, t);
    let away = length(off);
    // It arrives as a blow, and what it bends swings back.
    let blow = mix(b.w, a.w, t) * exp(-away * away / 620.0) * smoothstep(0.04, 0.22, age - away * 0.012) * exp(-age * 0.9) * (1.0 + 0.45 * sin(age * 10.0 - away * 0.3));
    push += (off / max(away, 1.0) + normalize(way) * 0.55) * blow;
  }
  return push;
}
