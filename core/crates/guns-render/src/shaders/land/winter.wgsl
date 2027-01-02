// Only ground, roads and plough banks opt in. Each effect can be cut independently.
override RICH: bool = false;
const DRIFTS = true;
const CRUMBS = true;
const ICE_TRACKS = true;
const SOFT_SHADE = true;

// The paint map has coverage but no caster depth. Tighten the near edge
// within one texel, then widen the filter as the ground recedes.
fn winter_shade(uv: vec2f, distance: f32, coverage: f32) -> f32 {
  let spread = smoothstep(12., 85., distance);
  let edge = mix(smoothstep(0.08, 0.92, coverage), coverage, spread);
  if (spread <= 0.) { return edge; }
  let offset = vec2f(0.95, 0.39) * spread / vec2f(textureDimensions(paint));
  let across = vec2f(-offset.y, offset.x);
  let around = textureSampleLevel(paint, blended, uv + offset, 0.).r
    + textureSampleLevel(paint, blended, uv - offset, 0.).r
    + textureSampleLevel(paint, blended, uv + across, 0.).r
    + textureSampleLevel(paint, blended, uv - across, 0.).r;
  return mix(edge, around * 0.25, 0.72 * spread);
}

// Rare bright crystals fixed to the snow: a point a centimetre wide on the top of a grain, and only on the few grains
// that face the right way from here, so they come and go as the eye moves. They are lost before one is smaller than a pixel.
fn frost(place: vec2f, wide: f32) -> f32 {
  if (wide >= 0.013) { return 0.; }
  let grain = textureSampleLevel(tops, repeats, place / 0.9, log2(max(1., wide * 569.))).rg;
  let way = place - frame.eye.xz;
  let turn = dot(way / max(length(way), 0.1), vec2f(3.1, 4.3));
  return smoothstep(0.66, 0.90, grain.r) * step(0.86, fract(grain.g * 43. + turn)) * (1. - smoothstep(0.004, 0.013, wide))
    * smoothstep(0., 0.09, frame.sun.y) * (1. - smoothstep(0.22, 0.55, frame.sun.y));
}

// What has crossed the snow since it fell: how deep it is pressed, and how its sides climb. Long wandering lines a
// dozen metres apart, a few of them a snowmobile's and the rest of boots; `often` is the share of lines that are there.
fn crossings(place: vec2f, wide: f32, often: f32) -> vec3f {
  var found = vec3f(0.);
  for (var way = 0; way < 2; way += 1) {
    let ahead = select(vec2f(0.961, 0.276), vec2f(-0.358, 0.934), way == 1);
    let aside = vec2f(-ahead.y, ahead.x);
    let along = dot(place, ahead);
    let across = (dot(place, aside) + 6.5 * sin(along / 27. + 1.9 * sin(along / 71.)) + 1.5 * sin(along / 9.3)) / 13.;
    let line = floor(across);
    let d = (across - line - 0.5) * 13.;
    if (abs(d) > 0.9) { continue; }
    let whose = mixed(vec2i(i32(line), way), 911u);
    // Nobody walks on for ever.
    let there = step(chance(whose), often) * smoothstep(-0.45, -0.25, sin(along / 57. + f32(whose >> 24u)));
    if (there <= 0.) { continue; }
    let blur = clamp(wide, 0.02, 0.4);
    var deep = 0.;
    var climb = vec2f(0.);
    if ((whose >> 8u) % 5u < 2u) {
      // A belt between two skis.
      let ski = abs(d) - 0.52;
      let groove = 1. - smoothstep(0.03, 0.07 + blur, abs(ski));
      let belt = 1. - smoothstep(0.17, 0.21 + blur, abs(d));
      deep = max(groove, belt * 0.62) * min(1., 0.12 / blur);
      climb.y = (clamp(ski / 0.07, -1., 1.) * groove * (1. - groove) * 2.6 * sign(d) + sign(d) * belt * (1. - belt) * 2.2);
    } else {
      // One boot before the other, never quite in line.
      let pace = floor(along / 0.72);
      let odd = mixed(vec2i(i32(pace), i32(line)), 37u + u32(way));
      let side = select(-0.12, 0.12, (i32(pace) & 1) == 0) + 0.07 * (chance(odd) - 0.5);
      let q = vec2f((along / 0.72 - pace - 0.5) * 0.72 + 0.10 * (chance(odd >> 3u) - 0.5), d - side);
      let r = q / (vec2f(0.20, 0.11) + blur * 0.3);
      let out = length(r);
      let print = 1. - smoothstep(0.55, 1.25, out);
      let band = (1. - smoothstep(0.10, 0.36 + blur, abs(d))) * 0.50;
      let apart = 1. - smoothstep(0.05, 0.16, wide);
      deep = mix(band, print, apart);
      climb = r / max(out, 0.1) * print * (1. - print) * 3.4 * apart;
    }
    found = vec3f(max(found.x, deep * there), found.yz + (ahead * climb.x + aside * climb.y) * there);
  }
  return found;
}
