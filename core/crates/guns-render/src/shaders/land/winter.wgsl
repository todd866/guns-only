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
