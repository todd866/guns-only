// The land's maps and what every shader of the landscape shares. Comes after light.wgsl.

struct Land {
  // Snow line, metres; how far autumn has come, 0..1; mist per metre; its depth over the valley floor.
  season: vec4f,
  // Centre of the paint map relative to the eye, one over its width, and the square of how near a parked car is no longer
  // two boxes: see parked.rs.
  paint: vec4f,
  // Runway threshold relative to the eye: east and north. Then sine and cosine of its heading.
  runway: vec4f,
  // Corner of the mid grass square relative to the eye, metres to a cell, cells to a side.
  grass: vec4f,
  // The grass corner's cell, counted from the middle of the map, inner grid width and eye height above ground.
  grass_cell: vec4f,
  // Corner of the dense near grass/scrub/stone square relative to the eye, cell size, cells to a side.
  grass_near: vec4f,
  // Inward normals in the horizontal plane for this pane, or zero looking down.
  grass_planes: vec4f,
  // x: one over the greatest distance at which trees are drawn. y and z: where the full model and the
  // simple one have given way to the next. w: how many points of `wash` there are.
  trees: vec4f,
  // Under a helicopter, relative to the eye: east, north, and how hard it blows, 0..1. w: how loud it is for
  // canvas and flags, 0..1.
  rotor: vec4f,
  // x: metres in one step of a height. y: 1 on a northern map. z: cells to a side of the squares of broken ice.
  // w: how much of December it is, 0..1.
  look: vec4f,
  // The line under a jet that has just gone over very low, newest first: east and north from the eye,
  // seconds since, and strength.
  // Broken panels from both drivers. Zero tilt vectors terminate the list.
  panels: array<vec4f,64>,
  wash: array<vec4f, 8>,
  // Contact relative to the eye and load, then retreat in xz, inverse
  // squared length and the radius of grass pressed by the tyre.
  tyres: array<array<vec4f,2>,8>,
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

fn toward(c: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * k * sqrt(k));
}

// A little bluer than snow measures, as the eye sees it in the shade of a hill.
const SNOW = vec3f(0.80, 0.86, 0.94);

// Snow on something that is not the ground: most on what faces up. `kept` is how much of it stays there.
override PACIFIC: bool = false;

// The high tint nibble holds three steps per zone. Mip 6 spans 1.92 km.
fn coast_zone(place: vec2f) -> f32 {
  return 5.0 * textureSampleLevel(near_land, blended, place / (2.0 * NEAR_HALF) + 0.5, 6.0).w;
}

fn coast_cold(place: vec2f) -> f32 {
  return 1.0 - smoothstep(1.0, 2.0, coast_zone(place));
}

fn winter_at(place: vec2f) -> f32 {
  if (PACIFIC) { return land.look.w * coast_cold(place); }
  return land.look.w;
}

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

// Tundra shrub beds thin out towards the snow line.
// The ground and the individual plants use the same places and threshold.
fn heath_uv(place: vec2f) -> vec2f {
  return vec2f(place.x*0.31 - place.y*0.95, place.y*0.31 + place.x*0.95) / 96.;
}

// Use the broader terrain stain, not the 96 m rock grain, for
// windbreaks and gaps. The field and ground sample the same sheet.
fn heath_region(place: vec2f) -> vec2f {
  return vec2f(place.x*0.83 + place.y*0.56, place.y*0.83 - place.x*0.56) / 420.;
}

// Ground and blades share the same broad colour boundaries through the season.
fn sedge_color(bed: vec2f, grain: f32) -> vec3f {
  let light = smoothstep(0.32,0.68,0.60*bed.y+0.40*grain);
  let green = mix(vec3f(0.058,0.089,0.026),vec3f(0.181,0.196,0.062),light);
  let straw = mix(vec3f(0.090,0.085,0.027),vec3f(0.32,0.198,0.064),light);
  let rust = smoothstep(0.51,0.72,bed.x+0.16*(grain-0.5));
  return mix(green,mix(straw,vec3f(0.185,0.054,0.019),rust),land.season.y);
}

fn willow_color(flush: f32, variation: f32) -> vec3f {
  let turning = land.season.y*(0.52*smoothstep(0.23,0.74,flush) + 0.48*variation);
  let leaf = mix(vec3f(0.063,0.091,0.023),vec3f(0.185,0.046,0.016),turning);
  return mix(leaf,vec3f(0.274,0.141,0.029),smoothstep(0.62,0.96,turning));
}

fn heath_cover(sampled: vec2f, altitude: f32, steep: f32) -> f32 {
  // The narrow streaks make fingers of willow beside open scree.
  // Steeper rock faces carry only low growth.
  // Keep the two terrain channels distinct. Where the dry streaks cut
  // across a sheltered patch, leave sedge between the taller thickets.
  // Use the same clearing on the distant terrain and each rooted tuft.
  let bed = 0.39*sampled.x + 0.61*sampled.y;
  let clearing = smoothstep(0.025,0.21,sampled.x-sampled.y);
  let shelter = 1.-0.84*smoothstep(0.24,0.65,steep);
  return smoothstep(390.,740.,altitude) * (1.-smoothstep(955.,1220.,altitude))
    * smoothstep(0.414,0.625,bed) * shelter * (1.-0.86*clearing);
}

fn mixed(at: vec2i, seed: u32) -> u32 {
  var h = (bitcast<u32>(at.x) * 0x9E3779B1u) ^ (bitcast<u32>(at.y) * 0x85EBCA77u) ^ (seed * 0xC2B2AE3Du);
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
  h = (h ^ (h >> 12u)) * 0x297A2D39u;
  return h ^ (h >> 15u);
}
fn chance(h: u32) -> f32 { return f32(h & 0xffffffu) / 16777215.0; }

// The main spray and the dark litter under it must remain registered
// when the field advances a row or the camera turns in place.
fn heath_root(cell: vec2i, seed: u32, h: u32) -> vec2f {
  return vec2f(chance(h),chance(mixed(cell,seed+1u)));
}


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

// How far the evening has come on: 0 by day, 1 once the lamps are lit.
fn evening() -> f32 { return 1.0 - smoothstep(0.02, 0.16, frame.sun.y); }

// Town and mountain windows share the same coating and small changes of pane angle.
fn window_sky(n: vec3f, v: vec3f, sun: vec3f, coat: f32, at: vec2f, seed: i32, wide: f32) -> vec3f {
  let glancing = coat + (0.80 - coat) * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
  // No two panes hang quite true.
  let pane = floor(vec2f(at.x / 1.5, at.y / 3.7));
  let tilt = (chance(mixed(vec2i(pane) + seed, 712u)) - 0.5) * 0.05 * smoothstep(3.0, 0.8, wide);
  var back = reflect(v, normalize(n + vec3f(0.0, tilt, 0.0)));
  back.y = max(back.y, 0.015);
  return sky_mirror(back, 0.05) * glancing + sun * pow(max(dot(n, normalize(frame.sun.xyz - v)), 0.0), 400.0) * 1.5;
}

fn window_room(n: vec3f, furnishing: vec3f, lamp: vec3f, glow: f32) -> vec3f {
  return (vec3f(0.018, 0.022, 0.026)+furnishing) * sky_light(n) + lamp * glow;
}

// Keep wheel spacing and the colour of the compacted snow continuous
// where traffic leaves the road and crosses a ploughed surface.
fn tyre_path(wheel: f32, grain: f32) -> f32 {
  return 1.0 - smoothstep(0.08, 0.48, abs(wheel - 0.81 + (grain - 0.5) * 0.14));
}

fn packed_snow(grain: f32, ragged: f32, trodden: f32) -> vec3f {
  return mix(SNOW * (0.84 + 0.12 * grain), vec3f(0.44, 0.455, 0.475) * (0.86 + 0.28 * ragged), trodden * 0.62);
}
