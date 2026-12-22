// Thin ice cloud, high above the rest: a flat picture of it, thickened by the slant of the ray.
const ICE_LOW = 9800.0;
const ICE_HIGH = 10500.0;
// The eye is wrapped to the tile of the cumulus, so this and every finer repeat of it must fit that
// tile a whole number of times. A test holds them to it.
const ICE_TILE = 49152.0;
const ICE_FINER = 2.0;
const ICE_FINEST = 6.0;

fn high_cloud(d: vec3f) -> Seen {
  let span = inside_layer(ICE_LOW, ICE_HIGH, d.y);
  let end = min(span.y, span.x + 30000.0);
  if (clouds.turn.z <= 0.0 || end <= span.x || span.x > FARTHEST) { return nothing(); }
  let t = (span.x + end) * 0.5;
  let at = (clouds.eye.xy + to_field(clouds.turn, d.xz) * t) / ICE_TILE;
  // A slanting ray crosses many strands, and sees their average.
  let seen_size = max(t * frame.lens.y * 2.0 * clouds.size.w / max(abs(d.y), 0.05), (end - span.x) * 0.02);
  let lod = log2(max(seen_size / 96.0, 1.0));
  let veil = textureSampleLevel(cirrus, endless, at, lod).b;
  let broad = textureSampleLevel(cirrus, endless, at * ICE_FINER + 0.19, lod + 1.0).rgb;
  let narrow = textureSampleLevel(cirrus, endless, at * ICE_FINEST + 0.37, lod + 2.585).rgb;
  // Veils thin out over kilometres. Only the strands within them have edges.
  let there = smoothstep(0.85 - clouds.turn.z * 0.75, 1.35 - clouds.turn.z * 0.75, veil * 0.65 + broad.b * 0.22 + narrow.b * 0.13);
  let strands = smoothstep(0.36, 1.05, broad.r * 0.55 + broad.g * 0.25 + narrow.r * 0.2 + narrow.g * 0.12);
  let depth = 0.7 * there * (0.06 + strands) * min((end - span.x) / (ICE_HIGH - ICE_LOW), 5.0);
  let hidden = 1.0 - exp(-depth);
  if (hidden < 1e-3) { return nothing(); }

  let mu = dot(d, frame.sun.xyz);
  // Ice throws light onward even more than water does, with a faint ring 22 degrees out. It is
  // held back near the sun: a white sheet there would hide everything in front of it.
  let ring = 0.03 * exp(-pow((acos(clamp(mu, -1.0, 1.0)) - 0.384) / 0.022, 2.0));
  let onward = min(0.5 * lobe(mu, 0.8), 0.32);
  let sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, ICE_LOW * 0.001, frame.sun.y);
  let glow = PI * sun * (onward + 0.5 * lobe(mu, 0.2) + ring) + 0.5 * (sky_light(vec3f(0.0, 1.0, 0.0)) + sky_light(vec3f(0.0, -1.0, 0.0)));
  let b = air_between(d * t);
  let fade = 1.0 - smoothstep(FARTHEST * 0.6, FARTHEST, t);
  return Seen((glow * b.through + b.light) * hidden * fade, 1.0 - hidden * fade, max(span.x, NEAREST), t, t);
}
