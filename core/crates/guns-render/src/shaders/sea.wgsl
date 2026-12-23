// The open sea. Goes after frame, light and on_ground.

// Keep in step with SeaUniforms in sea.rs.
struct Sea {
  eye: vec4f,
  wash: vec4f,
  ship: vec4f,
}
@group(1) @binding(0) var<uniform> sea: Sea;

override RINGS: u32;
override ROUND: u32;
override RICH: bool = false;

struct Water {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
}

const FULL_TURN = 6.2831853;

@vertex fn vs(@builtin(vertex_index) k: u32) -> Water {
  let corner = k % 6u;
  let cell = k / 6u;
  let out = corner == 1u || corner == 2u || corner == 4u;
  let on = corner == 2u || corner == 4u || corner == 5u;
  let ring = cell / ROUND + select(0u, 1u, out);
  let a = f32((cell % ROUND + select(0u, 1u, on)) % ROUND) / f32(ROUND) * FULL_TURN;
  // From nothing below the eye to beyond the horizon, each ring a third wider than the last.
  let r = select(3.0 * pow(1.31, f32(ring) - 1.0), 0.0, ring == 0u);
  let flat_ = vec2f(cos(a), sin(a)) * r;
  let p = vec3f(flat_.x, -sea.eye.z - fallen(flat_), flat_.y);
  return Water(frame.view_proj * vec4f(p, 1.0), p);
}

// Waves: how many fit into 4096 m east and north, so that the pattern repeats there, and steepness.
const WAVES = array<vec3f, 9>(
  vec3f(58.0, 41.0, 0.050), vec3f(121.0, 22.0, 0.050), vec3f(96.0, 167.0, 0.055), vec3f(301.0, 88.0, 0.055), vec3f(255.0, -190.0, 0.050),
  vec3f(520.0, 361.0, 0.060), vec3f(902.0, -240.0, 0.055), vec3f(707.0, 1220.0, 0.055), vec3f(2203.0, 610.0, 0.060),
);

// A number for each square of a grid, 0..1. Whole-number arithmetic: far out, sines lose their digits.
fn cell(c: vec2i) -> f32 {
  var h = (u32(c.x) * 0x9E3779B1u) ^ (u32(c.y) * 0x85EBCA77u);
  h = (h ^ (h >> 15u)) * 0xC2B2AE3Du;
  return f32((h ^ (h >> 13u)) & 0xFFFFu) / 65535.0;
}

fn speckle(p: vec2f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let c = vec2i(i);
  let h = vec4f(cell(c), cell(c + vec2i(1, 0)), cell(c + vec2i(0, 1)), cell(c + vec2i(1, 1)));
  return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

// The same, giving way to its average where a pixel covers more than half a square of it.
fn soft_speckle(p: vec2f, squares: f32) -> f32 {
  let kept = smoothstep(1.0, 0.35, squares);
  if (kept <= 0.0) { return 0.5; }
  return mix(0.5, speckle(p), kept);
}

// Broken foam, torn by turned layers of ever smaller specks. `coarse` is the long side of a pixel, metres.
fn lace(p: vec2f, coarse: f32) -> f32 {
  let a = soft_speckle(p * 0.8, coarse * 0.8);
  let b = soft_speckle(vec2f(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 2.3 + 3.0, coarse * 2.3);
  let c = soft_speckle(vec2f(p.x * 0.3 + p.y * 0.95, -p.x * 0.95 + p.y * 0.3) * 6.1, coarse * 6.1);
  let blur = 0.10 * saturate(coarse * 3.0);
  return smoothstep(0.42 - blur, 0.72 + blur, a * 0.45 + b * 0.33 + c * 0.22);
}

@fragment fn fs(in: Water) -> @location(0) vec4f {
  let away = length(in.p);
  let v = in.p / away;
  let place = sea.eye.xy + in.p.xz;
  let t = sea.eye.w;
  let dx = dpdx(in.p.xz);
  let dy = dpdy(in.p.xz);
  let coarse = max(length(dx), length(dy));
  let wide = max(sqrt(length(dx) * length(dy)), 0.35 * coarse);

  // Add up the waves large enough to be seen. The rest only make the surface look rougher.
  var slope = vec2f(0.0);
  var height = 0.0;
  var hidden = 0.0006;
  let waves = WAVES;
  // Crests are never long and straight: each set of waves is let slip a little from place to place.
  let slip = 7.0 * speckle(place * 0.011) + 5.0 * speckle(place * 0.027 + 5.0);
  for (var i = 0; i < 9; i++) {
    let w = waves[i];
    let k = w.xy * (FULL_TURN / 4096.0);
    let long = FULL_TURN / length(k);
    let seen = smoothstep(2.2, 6.0, long / wide);
    hidden += (1.0 - seen) * w.z * w.z * 0.5;
    if (seen > 0.0) {
      let phase = dot(k, place) - sqrt(9.81 * length(k)) * t + slip * (0.5 + 0.23 * f32(i));
      // Sharper at the top than a sine.
      let s = sin(phase);
      let c = cos(phase);
      slope += normalize(k) * (w.z * c * (1.0 + 0.6 * s) * seen);
      height += w.z * long * 0.16 * (s + 0.3 * s * s) * seen;
    }
  }
  let near = smoothstep(0.30, 0.08, coarse);
  if (RICH && near > 0.0) {
    // Cat's paws: patches of fine ripple.
    let q = place * 2.7 + vec2f(-t * 1.1, t * 0.7);
    let e = 0.35;
    let here = speckle(q);
    let ripple = vec2f(speckle(q + vec2f(e, 0.0)) - here, speckle(q + vec2f(0.0, e)) - here);
    slope += ripple * 0.35 * near;
  }

  var foam = 0.0;
  // Under a rotor: a smooth middle, rings racing outward, and spray torn off where they are steepest.
  let out_ = in.p.xz - sea.wash.xy;
  let r = length(out_);
  let blow = saturate(sea.wash.z / 12.0);
  // Beaten full of small bubbles, which send the light back up.
  let stirred = blow * smoothstep(34.0, 4.0, r);
  if (blow > 0.0 && r < 46.0) {
    let belt = smoothstep(2.0, 9.0, r) * smoothstep(46.0, 16.0, r) * blow;
    let round = out_ / max(r, 0.5);
    // Round and outward, so that everything can run outward without being stretched.
    let turn = atan2(out_.y, out_.x);
    let ragged = soft_speckle(vec2f(turn * 13.0, r * 0.9 - t * 5.0), coarse * 0.9);
    let ring = sin(r * 2.6 - t * 17.0 + ragged * 5.0) + 0.6 * sin(r * 4.9 - t * 26.0 - ragged * 3.0);
    slope = slope * (1.0 - 0.5 * belt) + round * ring * 0.15 * belt * smoothstep(0.9, 0.25, coarse);
    hidden += 0.010 * belt;
    let streaks = soft_speckle(vec2f(turn * 14.0 + 3.0, r * 0.22 - t * 1.6), coarse * 14.0 / max(r, 4.0));
    foam += belt * (0.10 + 0.75 * smoothstep(0.45, 0.95, streaks * (0.5 + 0.7 * lace(vec2f(turn * 16.0, r * 1.1 - t * 6.0), coarse * 1.3))));
  }
  // The ship's wake: churned water behind, and a line of foam along each side of it.
  let speed = length(sea.ship.zw);
  if (speed > 0.5) {
    let ahead = sea.ship.zw / speed;
    let rel = in.p.xz - sea.ship.xy;
    let along = dot(rel, ahead);
    let side = abs(dot(rel, vec2f(ahead.y, -ahead.x)));
    let behind = -59.0 - along;
    let lump = 0.5 * speckle(place * 0.35) + 0.6 * lace(place * 0.7, coarse * 0.7);
    let run = saturate(speed / 6.0);
    if (behind > 0.0) {
      let width = 5.5 + 0.035 * behind;
      let old = exp(-behind / 260.0);
      foam += run * old * smoothstep(width, width * 0.55, side) * smoothstep(0.30, 0.75, lump + 0.35 * old);
      slope *= 1.0 - 0.5 * old * smoothstep(width, width * 0.5, side);
    }
    // Bow wave, spreading backward from the stem.
    let back = 57.0 - along;
    let edge = min(0.4 + 0.30 * back, 7.4 + 0.06 * back) + 0.17 * max(back - 40.0, 0.0);
    foam += run * step(0.0, back) * exp(-back / 130.0) * smoothstep(2.6, 0.2, abs(side - edge)) * smoothstep(0.35, 0.8, lump + 0.15);
  }
  // A few white horses.
  let gust = smoothstep(0.55, 0.9, speckle(place * 0.045 - t * 0.04));
  let cap = gust * smoothstep(0.75, 1.15, height * 1.1 + 0.35 * speckle(place * 0.33 - t * 0.2));
  foam += 0.8 * cap * lace(place, coarse) * smoothstep(1.6, 0.3, wide);
  foam = saturate(foam);

  let n = normalize(vec3f(-slope.x, 1.0, -slope.y));
  let sun = sun_light(in.p) * jet_shadow(in.p);
  let nv = max(-dot(n, v), 0.02);
  // Seen at a slant, the faces that turn toward the eye hide those that turn away.
  let glancing = 0.02 + 0.98 * pow(1.0 - nv, 5.0) / (1.0 + 22.0 * sqrt(hidden));
  let bounced = reflect(v, n);
  let sky = sky_mirror(normalize(vec3f(bounced.x, max(bounced.y, 0.03) + 0.6 * sqrt(hidden), bounced.z)), min(8.0 * hidden, 0.3));
  let h = normalize(frame.sun.xyz - v);
  let nh = max(dot(n, h), 0.0);
  let rough = 0.0016 + hidden * 2.0;
  let d = nh * nh * (rough - 1.0) + 1.0;
  let glint = min(rough / (d * d) * 0.25 * (0.02 + 0.98 * pow(1.0 - max(-dot(h, v), 0.0), 5.0)) / max(nv, 0.12), 30.0);
  // Light that has been down into the water, greener through the top of a wave.
  let deep = vec3f(0.008, 0.030, 0.036) + vec3f(0.004, 0.028, 0.022) * saturate(height * 1.2 + 0.2) + vec3f(0.010, 0.055, 0.060) * stirred;
  var color = deep * (sun * max(frame.sun.y, 0.0) * 1.3 + sky_light(vec3f(0.0, 1.0, 0.0))) * (1.0 - glancing) + sky * glancing + sun * glint;
  let white = vec3f(0.66, 0.70, 0.71) * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n));
  color = mix(color, white, foam * 0.85);
  return vec4f(through_air(color, in.p), 1.0);
}
