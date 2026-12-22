// The land's maps and what every shader of the landscape shares. Comes after light.wgsl.
// "Place" is east and north in metres from the middle of the map; p is relative to the eye.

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
// Height the hills' shade reaches, kilometres to the hill, share of sky in view, valley floor.
@group(1) @binding(9) var near_shade: texture_2d<f32>;
// The same first two, then share of water.
@group(1) @binding(10) var far_shade: texture_2d<f32>;
// Soft clouds, brush strokes.
@group(1) @binding(11) var strokes: texture_2d<f32>;
// Round tops: height, which one, climb east and north.
@group(1) @binding(12) var tops: texture_2d<f32>;
// Around the eye: shade of trees and houses, worn earth, mown grass.
@group(1) @binding(13) var paint: texture_2d<f32>;

const NEAR_HALF = 61440.0;
const FAR_HALF = 245760.0;
const HEIGHT_STEP = 0.05;

fn place_of(p: vec3f) -> vec2f { return p.xz + frame.eye.xz; }

// How far the curve of the earth has carried a point down. Nothing within 12 km, where the picture
// and the simulation have to agree.
fn fallen(p: vec2f) -> f32 {
  let d = max(length(p) - 12000.0, 0.0);
  return d * d / 12742000.0;
}

fn undone(c: vec2f) -> vec2f {
  let v = c * 2.0 - 1.0;
  return v * abs(v) * 2.0;
}

struct Outlook { shade: vec2f, sky: f32, floor: f32 }

fn outlook(place: vec2f) -> Outlook {
  if (all(abs(place) < vec2f(NEAR_HALF - 100.0))) {
    // Heights and shade belong to grid points, so half a texel along.
    let s = textureSampleLevel(near_shade, blended, (place + NEAR_HALF) / (2.0 * NEAR_HALF) + 0.5 / 2048.0, 0.0);
    return Outlook(s.xy, s.z, s.w);
  }
  let s = textureSampleLevel(far_shade, blended, (place + FAR_HALF) / (2.0 * FAR_HALF) + 0.5 / 1024.0, 0.0);
  return Outlook(s.xy, 0.92, 300.0);
}

// Share of the sun that the hills let past to a height above sea level. The farther the hill, the
// softer the edge of its shade.
fn past_hills(o: Outlook, height: f32) -> f32 {
  let soft = 3.0 + o.shade.y * 5.0;
  return smoothstep(-soft, soft, height + 2.0 - o.shade.x);
}

fn toward(c: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * k * sqrt(k));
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
  c = mix(c, vec3f(0.105, 0.185, 0.062), smoothstep(0.55, 0.85, green));
  c = mix(c, vec3f(0.215, 0.135, 0.085), smoothstep(0.42, 0.12, bright) * 0.75);
  return mix(c, vec3f(0.46, 0.39, 0.24), smoothstep(0.62, 0.95, bright) * 0.65);
}
