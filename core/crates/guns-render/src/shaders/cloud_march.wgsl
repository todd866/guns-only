// Clouds between the eye and the far distance, for one in four pixels of the cloud layer. Nothing
// solid is known here: every surface later asks the layer how much of the cloud stands before it.
// Repeats every way, as the noise does.
@group(1) @binding(0) var endless: sampler;
@group(1) @binding(1) var hull: texture_3d<f32>;
@group(1) @binding(2) var room: texture_3d<f32>;
@group(1) @binding(3) var noise: texture_3d<f32>;
@group(1) @binding(4) var cirrus: texture_2d<f32>;

// Beyond this the haze has them.
const FARTHEST = 140000.0;
const STEPS = 72;
// The jet's own cockpit is never misted from the inside.
const NEAREST = 4.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

struct Seen {
  // Light toward the eye and the share of what lies behind that still shows.
  light: vec3f,
  through: f32,
  // Where cloud first shows, and its average distance, in metres.
  near: f32,
  mean: f32,
}

// Distances at which a ray crosses the height `up` metres above the eye, nearer first, on a round
// world. Both are -1 when it never does.
fn crossings(up: f32, climb: f32) -> vec2f {
  let bend = max((1.0 - climb * climb) / (2000.0 * PLANET), 1e-12);
  let q = climb * climb + 4.0 * bend * up;
  if (q < 0.0) { return vec2f(-1.0); }
  // One root comes from the usual formula without cancelling digits, the other from their product.
  let k = -0.5 * (climb + select(-sqrt(q), sqrt(q), climb >= 0.0));
  let roots = vec2f(k / bend, -up / k);
  return vec2f(min(roots.x, roots.y), max(roots.x, roots.y));
}

// Where a ray is inside the layer from `low` to `high` metres: start and end, empty when it misses.
fn inside_layer(low: f32, high: f32, climb: f32) -> vec2f {
  let h = frame.eye.w;
  let to_low = crossings(low - h, climb);
  let to_high = crossings(high - h, climb);
  if (h < low) {
    let blocked = to_ground(eye_height(), climb) >= 0.0;
    return select(vec2f(to_low.y, to_high.y), vec2f(0.0, -1.0), blocked);
  }
  let end = select(to_high.y, to_low.x, to_low.x > 0.0);
  return vec2f(select(0.0, to_high.x, h > high), end);
}

// Noise that differs between neighbours and between pictures, evenly spread.
fn stagger(pixel: vec2f) -> f32 {
  return fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715))) + clouds.eye.w * 0.61803399);
}

// How much cloud there is at q, 0..1, once billows have been carved out of the hull. `away` is the
// distance to the hull, negative inside. `size` is the smallest feature worth drawing, in metres.
fn density(q: vec3f, away: f32, size: f32, fine: bool) -> f32 {
  let up = q.z - CLOUD_BASE;
  let lod = log2(max(size / 9.6, 1.0));
  let n = textureSampleLevel(noise, endless, q / 1228.8, lod);
  // Tops boil in round heads. Skirts and bases are older air, torn and thin.
  let young = smoothstep(80.0, 700.0, up);
  var carved = mix(150.0 * (1.0 - n.g), 118.0 * (1.0 - n.r) + 34.0 * (1.0 - n.a), 0.35 + 0.65 * young);
  if (fine) {
    let f = textureSampleLevel(noise, endless, q / 175.542857, max(log2(max(size / 1.37, 1.0)), 0.0));
    carved += mix(26.0 * (1.0 - f.g), 17.0 * (1.0 - f.r) + 6.0 * (1.0 - f.a), 0.35 + 0.65 * young);
  }
  let depth = -away - carved;
  let edge = mix(70.0, 28.0, young);
  // The base is flat, a little ragged, and fades in over a wingspan or two.
  let base = smoothstep(0.0, 70.0, up + 30.0 * n.b);
  return clamp(depth / edge, 0.0, 1.0) * base;
}

fn hull_at(q: vec3f) -> f32 {
  return textureSampleLevel(hull, tiled, field_uvw(q), 0.0).r * 2.0 * CLOUD_REACH - CLOUD_REACH;
}

// Henyey and Greenstein's lobe.
fn lobe(mu: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * mu;
  return (1.0 - g * g) / (4.0 * PI * k * sqrt(k));
}

fn march(d: vec3f, jitter: f32) -> Seen {
  var seen = Seen(vec3f(0.0), 1.0, FARTHEST, 0.0);
  let span = inside_layer(CLOUD_FLOOR, clouds.turn.w, d.y);
  let end = min(span.y, FARTHEST);
  var t = max(span.x, NEAREST);
  if (clouds.eye.z == 0.0 || t >= end) { return seen; }

  let along = vec3f(to_field(clouds.turn, d.xz), d.y);
  let toward = vec3f(to_field(clouds.turn, frame.sun.xz), frame.sun.y);
  let bend = (1.0 - d.y * d.y) / (2000.0 * PLANET);
  let mu = dot(d, frame.sun.xyz);
  // Light that has turned once, a few times, and so often that it has forgotten where it came from.
  let once = mix(lobe(mu, 0.88), lobe(mu, -0.25), 0.22);
  let few = mix(lobe(mu, 0.45), lobe(mu, -0.15), 0.35);
  let sky_above = sky_light(vec3f(0.0, 1.0, 0.0));
  let sky_below = sky_light(vec3f(0.0, -1.0, 0.0));
  var sun = vec3f(0.0);
  var entered = false;

  for (var i = 0; i < STEPS && t < end; i++) {
    let q = vec3f(clouds.eye.xy + along.xy * t, frame.eye.w + t * (d.y + t * bend));
    let uvw = field_uvw(q);
    let cell = vec3f(fract(uvw.xy), clamp(uvw.z, 0.0, 0.999)) * vec3f(128.0, 128.0, 16.0);
    let clear = textureLoad(room, vec3i(cell), 0).r * 255.0 * 32.0;
    let size = t * frame.lens.y * 2.0 * clouds.size.w;
    let stride = max(9.0, size * 2.2);
    if (clear > 0.0) { t += max(clear, stride); continue; }
    let away = hull_at(q);
    let above = max(away, CLOUD_BASE - 30.0 - q.z);
    if (above > 0.0) { t += max(above, stride * 0.6); continue; }
    if (!entered) {
      // Start each ray at a different depth, so that steps never line up into shells.
      entered = true;
      sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, q.z * 0.001, frame.sun.y);
      t += stride * jitter;
      continue;
    }
    let here = density(q, away, size, t < 9000.0);
    if (here <= 0.0) { t += stride; continue; }

    // Two looks toward the sun find the small billows, and the table knows what stands beyond them.
    let q1 = q + toward * 22.0;
    let q2 = q + toward * 70.0;
    let near_depth = 44.0 * density(q1, hull_at(q1), size * 2.0 + 10.0, false) + 62.0 * density(q2, hull_at(q2), size * 2.0 + 30.0, false);
    let kept = textureSampleLevel(cloud_shade, tiled, field_uvw(q + toward * 106.0), 0.0).rgb;
    let depth = CLOUD_LOSS * near_depth + shade_depth(kept.r);
    let many = 2.1 / (4.0 * PI) / (1.0 + depth / 8.0);
    var glow = PI * sun * (once * exp(-depth) + 0.55 * few * exp(-0.22 * depth) + many);
    let open = textureSampleLevel(cloud_shade, tiled, uvw, 0.0).gb;
    glow += 0.5 * (sky_above * open.x + sky_below * open.y);

    let taken = seen.through * (1.0 - exp(-CLOUD_LOSS * here * stride));
    if (seen.through > 0.97 && seen.through - taken <= 0.97) { seen.near = t; }
    seen.light += glow * taken;
    seen.mean += t * taken;
    seen.through -= taken;
    if (seen.through < 0.015) { seen.through = 0.0; break; }
    t += stride;
  }
  let hidden = 1.0 - seen.through;
  seen.mean = seen.mean / max(hidden, 1e-4);
  seen.near = min(seen.near, seen.mean);
  // The air between here and the cloud, and the haze that swallows the farthest of them.
  let b = air_between(d * seen.mean);
  let fade = smoothstep(FARTHEST, FARTHEST * 0.6, seen.mean);
  seen.light = (seen.light * b.through + b.light * hidden) * fade;
  seen.through = 1.0 - hidden * fade;
  return seen;
}

// Thin ice cloud, high above the rest: one look at a flat picture of it, thickened by the slant of
// the ray.
const ICE_LOW = 9000.0;
const ICE_HIGH = 9700.0;
const ICE_TILE = 24576.0;

fn high_cloud(d: vec3f) -> Seen {
  let span = inside_layer(ICE_LOW, ICE_HIGH, d.y);
  let end = min(span.y, span.x + 30000.0);
  if (clouds.turn.z <= 0.0 || end <= span.x || span.x > FARTHEST) { return Seen(vec3f(0.0), 1.0, FARTHEST, FARTHEST); }
  let t = (max(span.x, 0.0) + end) * 0.5;
  let at = (clouds.eye.xy + to_field(clouds.turn, d.xz) * t) / ICE_TILE;
  // A slanting ray crosses many strands, and sees their average.
  let seen_size = max(t * frame.lens.y * 2.0 * clouds.size.w / max(abs(d.y), 0.05), (end - span.x) * 0.08);
  let lod = log2(max(seen_size / 48.0, 1.0));
  let broad = textureSampleLevel(cirrus, endless, at, lod).rgb;
  let narrow = textureSampleLevel(cirrus, endless, at.yx * vec2f(-2.0, 2.0) + at * 1.0, lod + 1.0).rgb;
  let there = smoothstep(0.82 - clouds.turn.z * 0.7, 1.12 - clouds.turn.z * 0.7, broad.b);
  let strands = smoothstep(0.34, 0.95, broad.r * 0.75 + broad.g * 0.4) * (0.65 + 0.7 * narrow.r);
  let depth = 0.55 * there * (0.12 + strands) * min((end - max(span.x, 0.0)) / (ICE_HIGH - ICE_LOW), 7.0);
  let hidden = 1.0 - exp(-depth);

  let mu = dot(d, frame.sun.xyz);
  // Ice throws light onward even more than water does, with a faint ring 22 degrees out.
  let ring = 0.03 * exp(-pow((acos(clamp(mu, -1.0, 1.0)) - 0.384) / 0.022, 2.0));
  let sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, ICE_LOW * 0.001, frame.sun.y);
  let glow = PI * sun * (0.5 * lobe(mu, 0.86) + 0.5 * lobe(mu, 0.2) + ring) + 0.5 * (sky_light(vec3f(0.0, 1.0, 0.0)) + sky_light(vec3f(0.0, -1.0, 0.0)));
  let b = air_between(d * t);
  let fade = smoothstep(FARTHEST, FARTHEST * 0.6, t);
  return Seen((glow * b.through + b.light) * hidden * fade, 1.0 - hidden * fade, span.x, t);
}

// The nearer of two clouds in front of the farther.
fn layered(a: Seen, b: Seen) -> Seen {
  let through = a.through * b.through;
  let hidden_a = 1.0 - a.through;
  let hidden_b = a.through * (1.0 - b.through);
  let mean = (a.mean * hidden_a + b.mean * hidden_b) / max(hidden_a + hidden_b, 1e-4);
  return Seen(a.light + b.light * a.through, through, select(b.near, a.near, hidden_a > 0.03), mean);
}

struct Traced {
  // Light, and the share of the background that shows through.
  @location(0) layer: vec4f,
  // Near and average distance in kilometres, each times the share hidden so that they blend rightly.
  @location(1) reach: vec4f,
}

@fragment fn fs(in: FullScreen) -> Traced {
  let pixel = floor(in.clip.xy) * 2.0 + clouds.turn_of.xy + 0.5;
  let uv = pixel * clouds.size.zw;
  let d = normalize(view_ray(vec2f(uv.x, 1.0 - uv.y) * 2.0 - 1.0));
  let low = march(d, stagger(in.clip.xy));
  let high = high_cloud(d);
  var seen: Seen;
  if (frame.eye.w < ICE_LOW) { seen = layered(low, high); } else { seen = layered(high, low); }
  let hidden = 1.0 - seen.through;
  return Traced(vec4f(seen.light, seen.through), vec4f(vec2f(seen.near, seen.mean) * 0.001 * hidden, 0.0, 0.0));
}
