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

// Rare bright facets fixed to the snow. Filter the grain before the
// threshold and lose the glints entirely before a fleck spans one pixel.
fn frost(place: vec2f, wide: f32) -> f32 {
  if (wide >= 0.021) { return 0.; }
  let grain = textureSampleLevel(tops, repeats, place / 3.1, log2(max(1., wide * 165.))).g;
  return smoothstep(0.76, 0.91, grain) * (1. - smoothstep(0.006, 0.021, wide))
    * smoothstep(0., 0.09, frame.sun.y) * (1. - smoothstep(0.22, 0.55, frame.sun.y));
}
