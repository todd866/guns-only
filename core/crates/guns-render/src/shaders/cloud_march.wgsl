// Clouds between the eye and the far distance, for one in four pixels of the cloud layer. Nothing
// solid is known here: every surface later asks the layer how much of the cloud stands before it.
// RICH is put in front of this source, and is true on a Mac.
// Repeats every way, as the noise does.
@group(1) @binding(0) var endless: sampler;
@group(1) @binding(1) var hull: texture_3d<f32>;
@group(1) @binding(2) var room: texture_3d<f32>;
@group(1) @binding(3) var noise: texture_3d<f32>;
@group(1) @binding(4) var cirrus: texture_2d<f32>;

// Beyond this the haze has them.
const FARTHEST = 140000.0;
// Strides through clear air are cheap, and a level sight line needs many. Looks inside a cloud are
// dear, and few are needed before nothing shows through.
const CLEAR_STEPS = select(120, 180, RICH);
const LIT_STEPS = select(46, 60, RICH);
// A ray that has taken this many strides starts to lengthen them, so that it always arrives: a
// coarser far cloud is hardly seen, and a missing one is.
const HURRY = select(50.0, 90.0, RICH);
// The jet's own cockpit is never misted from the inside.
const NEAREST = 4.0;
// Cloud nearer than this is mist around the jet, and moves across the picture unlike anything else.
const MIST = 250.0;
// Clear sky is followed from picture to picture as if this far off.
const SKY_AWAY = 200000.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

struct Seen {
  // Light toward the eye and the share of what lies behind that still shows.
  light: vec3f,
  through: f32,
  // Where cloud first shows, and its average distance, in metres.
  near: f32,
  mean: f32,
  // Distance of whatever shows most, by which the picture before is lined up with this one.
  follow: f32,
}

fn nothing() -> Seen { return Seen(vec3f(0.0), 1.0, FARTHEST, FARTHEST, SKY_AWAY); }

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

// Where a ray is inside the layer from `low` to `high` metres: start and end, never behind the eye,
// and empty when it misses.
fn inside_layer(low: f32, high: f32, climb: f32) -> vec2f {
  const MISSED = vec2f(0.0, -1.0);
  let h = frame.eye.w;
  let to_low = crossings(low - h, climb);
  let to_high = crossings(high - h, climb);
  if (h < low) {
    let blocked = to_ground(eye_height(), climb) >= 0.0;
    return select(vec2f(to_low.y, to_high.y), MISSED, blocked);
  }
  // From above, a ray that does not dip into the layer has both crossings behind the eye.
  if (h > high && to_high.x < 0.0) { return MISSED; }
  // Going down and not curving away first, it leaves through the bottom.
  let end = select(to_high.y, to_low.x, climb < 0.0 && to_low.x >= 0.0);
  return vec2f(select(0.0, to_high.x, h > high), end);
}

// Noise that differs between neighbours and between pictures, evenly spread.
fn stagger(pixel: vec2f) -> f32 {
  return fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715))) + clouds.eye.w * 0.61803399);
}

// Share of the fine noise that is drawn, and used in shading, `t` metres away. It fades to its own
// average, so no ring of changed clouds moves with the jet.
fn fine_share(t: f32) -> f32 { return 1.0 - smoothstep(6500.0, 9000.0, t); }
fn fine_shading(t: f32) -> f32 { return select(0.0, 1.0 - smoothstep(2800.0, 4000.0, t), RICH); }

struct Matter {
  // How much cloud there is, 0..1.
  thick: f32,
  // How far that is from the average for here, -1..1.
  uneven: f32,
  // Below 0 in the creases between billows, above on their heads.
  proud: f32,
  // How dark the underside is here: 0 well above the base, up to 1 in the hollows of it.
  under: f32,
}

// The cloud at q, once billows have been carved out of the hull. `away` is the distance to the hull,
// negative inside. `size` is the smallest feature worth drawing, in metres. `worn` is 0 for a fresh
// crisp cloud and 1 for one that is falling apart. `fine` is the share of the fine noise to use.
fn matter(q: vec3f, away: f32, size: f32, worn: f32, fine: f32) -> Matter {
  let up = q.z - CLOUD_BASE;
  let n = textureSampleLevel(noise, endless, q / 1228.8, log2(max(size / 9.6, 1.0)));
  // Tops boil in round heads. Skirts, bases and old clouds are torn and thin.
  let round = smoothstep(80.0, 700.0, up) * (1.0 - 0.75 * worn);
  var carved = mix(118.0 * (1.0 - n.g), 125.0 * (1.0 - n.r) + 140.0 * (1.0 - n.a), 0.35 + 0.65 * round);
  // The average of what follows.
  var bits = 16.0;
  var wisps = 0.0;
  if (fine > 0.0) {
    let f = textureSampleLevel(noise, endless, q / 175.542857, log2(max(size / 1.37, 1.0)));
    bits = mix(bits, mix(34.0 * (1.0 - f.g), 34.0 * (1.0 - f.r) + 17.0 * (1.0 - f.a), round), fine);
    wisps = (f.g - 0.51) * fine;
  }
  // Air reaches its dew point higher in some places than others, so the base is hollowed between
  // hanging shreds, and its rim is torn deeper than the rest.
  let low = 1.0 - smoothstep(60.0, 380.0, up);
  let hollow = smoothstep(0.36, 0.68, n.b);
  let shred = 0.5 - n.g;
  let depth = 34.0 - away - carved * (1.0 + 0.5 * low) - bits * (1.0 + 1.5 * worn) - 45.0 * worn;
  let edge = mix(65.0, 14.0, round) + 90.0 * worn;
  // It fades in over a wingspan or two.
  let base = smoothstep(0.0, 70.0, up + 30.0 - 130.0 * hollow - 90.0 * shred - (bits - 16.0) * 1.5);
  let body = clamp(depth / edge, 0.0, 1.0) * base;
  // Even the heart of a cloud is lumpy.
  let uneven = clamp((n.b - 0.5) * 2.6 + wisps * 2.6, -1.0, 1.0);
  return Matter(body * (0.6 + 0.4 * uneven) * (1.0 - 0.45 * worn), uneven, (n.a - 0.7) * 2.2 + (n.r - 0.7) * 1.2 + (16.0 - bits) * 0.035, low * clamp(0.4 + 0.6 * hollow + 1.1 * shred, 0.0, 1.0));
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
  let span = inside_layer(CLOUD_FLOOR, clouds.turn.w, d.y);
  let end = min(span.y, FARTHEST);
  var t = max(span.x, NEAREST);
  if (clouds.eye.z == 0.0 || t >= end) { return nothing(); }

  let along = vec3f(to_field(clouds.turn, d.xz), d.y);
  let toward = vec3f(to_field(clouds.turn, frame.sun.xz), frame.sun.y);
  let bend = (1.0 - d.y * d.y) / (2000.0 * PLANET);
  let mu = dot(d, frame.sun.xyz);
  // Light that has turned once, a few times, and so often that it has forgotten where it came from.
  let once = mix(lobe(mu, 0.88), lobe(mu, -0.25), 0.22);
  let few = mix(lobe(mu, 0.45), lobe(mu, -0.15), 0.35);
  // Clouds that stand before the sun show their unlit side.
  let backlit = smoothstep(0.45, 0.95, mu);
  let sky_above = sky_light(vec3f(0.0, 1.0, 0.0));
  let sky_below = sky_light(vec3f(0.0, -1.0, 0.0));
  let pixel = frame.lens.y * 2.0 * clouds.size.w;
  var sun = vec3f(0.0);
  var entered = false;

  var light = vec3f(0.0);
  var through = 1.0;
  var near = FARTHEST;
  // Distances weighed by how much each stretch hides, for all of it and for the mist alone.
  var weighed = 0.0;
  var mist = 0.0;
  var mist_weighed = 0.0;
  var lit = 0;

  for (var i = 0; i < CLEAR_STEPS + LIT_STEPS && lit < LIT_STEPS && t < end; i++) {
    let q = vec3f(clouds.eye.xy + along.xy * t, frame.eye.w + t * (d.y + t * bend));
    let uvw = field_uvw(q);
    let size = t * pixel;
    let hurry = 1.0 + max(f32(i - lit) - HURRY, 0.0) * 0.08;
    // Close by, every ray must meet the same wisps, or thin mist shows as grain.
    let least = min(2.5 + t * 0.12, 9.0);
    let shortest = max(max(least, size * 1.6), t * 0.005) * hurry;
    let cell = vec3f(fract(uvw.xy), clamp(uvw.z, 0.0, 0.999)) * vec3f(256.0, 256.0, 32.0);
    let clear = textureLoad(room, vec3i(cell), 0).r * 255.0 * 32.0;
    if (clear > 0.0) { t += max(clear, shortest); continue; }
    let away = hull_at(q);
    let above = max(away * 0.75, CLOUD_BASE - 30.0 - q.z);
    if (above > 0.0) { t += max(above, shortest); continue; }
    let stride = max(least, size * 2.2) * (1.0 + f32(lit) * 0.05);
    if (!entered) {
      // Start each ray at a different depth, so that steps never line up into shells.
      entered = true;
      sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, q.z * 0.001, frame.sun.y);
      t += stride * jitter;
      continue;
    }
    // Around the eye: how deep this point lies toward the sun, sky and ground, and how worn it is.
    let around = textureSampleLevel(cloud_shade, tiled, uvw, 0.0);
    let here = matter(q, away, size, around.a, fine_share(t));
    if (here.thick <= 0.0) { t += max(stride, shortest); continue; }
    lit++;

    // Two looks toward the sun find the small billows, and the table knows what stands beyond them.
    let q1 = q + toward * 22.0;
    let q2 = q + toward * 70.0;
    let near_depth = 44.0 * matter(q1, hull_at(q1), size * 2.0, around.a, fine_shading(t)).thick
      + 62.0 * matter(q2, hull_at(q2), size * 2.0 + 30.0, around.a, 0.0).thick;
    let kept = textureSampleLevel(cloud_shade, tiled, field_uvw(q + toward * 106.0), 0.0).r;
    let depth = CLOUD_LOSS * near_depth + shade_depth(kept);
    // Inside a cloud light comes from all round, more from the sun's side, and thin places let more
    // of it by. From outside, against the sun, only the dark face shows.
    let within = exp(-t / 130.0);
    let many = 1.75 / (4.0 * PI) / (1.0 + depth / 8.0)
      * mix(1.0 - 0.6 * backlit, 2.1 + 0.7 * mu - 1.6 * here.uneven, within);
    // Light that has wandered that long has been mixed with the sky's and lost most of its colour.
    let mixed = mix(sun, vec3f(dot(sun, vec3f(0.2126, 0.7152, 0.0722))), 0.6 * within);
    var glow = PI * (sun * (once * exp(-depth) + 1.7 * few * exp(-(0.34 + 0.2 * backlit) * depth)) + mixed * many);
    glow += 0.4 * (sky_above * around.g + sky_below * around.b);

    // Creases see less of the sky, the sun and each other.
    glow *= 1.0 + 0.42 * clamp(here.proud, -1.0, 0.5) * (1.0 - within);
    // The more cloud stands above, the darker the underside, and its hollows most of all. What is lost
    // is the sun's warmth before the sky's blue.
    glow *= 1.0 - vec3f(0.86, 0.82, 0.74) * here.under * smoothstep(0.0, 0.6, 1.0 - around.g) * (1.0 - within);

    let taken = through * (1.0 - exp(-CLOUD_LOSS * here.thick * stride));
    if (through > 0.97 && through - taken <= 0.97) { near = t; }
    light += glow * taken;
    weighed += t * taken;
    if (t < MIST) { mist += taken; mist_weighed += t * taken; }
    through -= taken;
    if (through < 0.015) { through = 0.0; break; }
    t += stride;
  }
  let hidden = 1.0 - through;
  if (hidden < 1e-3) { return nothing(); }
  let mean = weighed / hidden;
  // Look past thin mist to the clouds beyond it, which have outlines to keep.
  let beyond = hidden - mist;
  var follow = SKY_AWAY;
  if (mist > 0.5) { follow = mist_weighed / mist; } else if (beyond > 0.02) { follow = (weighed - mist_weighed) / beyond; }
  // The air between here and the cloud, and the haze that swallows the farthest of them.
  let b = air_between(d * mean);
  let fade = 1.0 - smoothstep(FARTHEST * 0.6, FARTHEST, mean);
  return Seen((light * b.through + b.light * hidden) * fade, 1.0 - hidden * fade, min(near, mean), mean, follow);
}

// The blanket: rolling tops, a torn base and a clear room in the middle, thick and thin by turns so that
// something goes past whoever flies through it.
struct Wool { thick: f32, over: f32 }

fn wool(q: vec3f, size: f32) -> Wool {
  let low = clouds.blanket.x;
  let high = clouds.blanket.y;
  let broad = textureSampleLevel(noise, endless, vec3f(q.xy / 4915.2, 0.31), 0.0);
  let n = textureSampleLevel(noise, endless, q / 1228.8, log2(max(size / 9.6, 1.0)));
  let top = high - 330.0 * (1.0 - broad.b) - 330.0 * (1.0 - n.r) * smoothstep(0.35, 0.65, broad.r) - 90.0 * (1.0 - n.a);
  let over = top - q.z;
  if (over <= 0.0) { return Wool(0.0, over); }
  let under = q.z - low - 170.0 * (0.6 - n.g) - 120.0 * (broad.g - 0.5);
  // Two layers, with a clear room between them that takes a climbing jet five or six seconds.
  let middle = mix(low, high, 0.56) + 200.0 * (broad.r - 0.6);
  let gap = smoothstep(105.0, 185.0, abs(q.z - middle) + 90.0 * (n.r - 0.6) + 50.0 * (n.b - 0.5));
  var lumps = n.b * 0.62 + n.g * 0.38;
  if (size < 6.0) {
    let f = textureSampleLevel(noise, endless, q / 175.542857, log2(max(size / 1.37, 1.0)));
    lumps += 1.5 * (f.g - 0.51) + 0.4 * (f.r - 0.7);
  }
  let body = smoothstep(0.0, 55.0, over) * smoothstep(0.0, 90.0, under) * gap;
  return Wool(body * mix(0.02, 1.9, smoothstep(0.40, 0.66, lumps)), over);
}

fn blanket(d: vec3f, jitter: f32) -> Seen {
  const STEPS = select(56, 84, RICH);
  if (clouds.blanket.z == 0.0) { return nothing(); }
  let span = inside_layer(clouds.blanket.x - 140.0, clouds.blanket.y, d.y);
  let end = min(span.y, FARTHEST);
  var t = max(span.x, NEAREST);
  if (t >= end) { return nothing(); }
  let along = vec3f(to_field(clouds.turn, d.xz), d.y);
  let toward = vec3f(to_field(clouds.turn, frame.sun.xz), frame.sun.y);
  let bend = (1.0 - d.y * d.y) / (2000.0 * PLANET);
  let mu = dot(d, frame.sun.xyz);
  let once = mix(lobe(mu, 0.88), lobe(mu, -0.25), 0.22);
  let few = mix(lobe(mu, 0.45), lobe(mu, -0.15), 0.35);
  let sky_above = open_sky_light(vec3f(0.0, 1.0, 0.0));
  let pixel = frame.lens.y * 2.0 * clouds.size.w;
  let sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, clouds.blanket.y * 0.001, frame.sun.y);
  let grey = vec3f(dot(sun, vec3f(0.2126, 0.7152, 0.0722)));
  var light = vec3f(0.0);
  var through = 1.0;
  var near = FARTHEST;
  var weighed = 0.0;
  var first = true;
  for (var i = 0; i < STEPS && t < end; i++) {
    let q = vec3f(clouds.eye.xy + along.xy * t, frame.eye.w + t * (d.y + t * bend));
    let size = t * pixel;
    // Close by, short steps, or what is near enough to go past shows as grain.
    let stride = max(5.0 + t * 0.05, size * 2.0) * (1.0 + 0.02 * f32(i));
    if (first) { first = false; t += stride * jitter; continue; }
    let here = wool(q, size);
    if (here.thick <= 0.004) { t += max(stride, -here.over * 0.8); continue; }
    // Toward the sun: the heads near by, and then as much as lies over it.
    let q1 = q + toward * 55.0;
    let near_depth = 80.0 * wool(q1, size * 2.0 + 20.0).thick;
    let over = max(here.over, 0.0) * 0.6;
    let depth = BLANKET_LOSS * (near_depth + max(over - 40.0, 0.0) / max(frame.sun.y, 0.12));
    let sky = 1.0 / (1.0 + BLANKET_LOSS * over * 0.30);
    let within = exp(-t / 200.0);
    let many = 1.75 / (4.0 * PI) / (1.0 + depth / 8.0) * mix(1.0, 1.7 + 0.5 * mu, within);
    let glow = PI * (sun * (once * exp(-depth) + 1.7 * few * exp(-0.34 * depth)) + mix(sun, grey, 0.4 + 0.6 * (1.0 - sky)) * many) + 0.75 * sky_above * sky;
    let taken = through * (1.0 - exp(-BLANKET_LOSS * here.thick * stride));
    if (through > 0.97 && through - taken <= 0.97) { near = t; }
    // From the inside the thick of it is dark beside the thin, which is how anything is seen to go past.
    light += glow * taken * mix(1.0, 1.05 - 0.42 * here.thick, within);
    weighed += t * taken;
    through -= taken;
    if (through < 0.015) { through = 0.0; break; }
    t += stride;
  }
  let hidden = 1.0 - through;
  if (hidden < 1e-3) { return nothing(); }
  let mean = weighed / hidden;
  let b = air_between(d * mean);
  let fade = 1.0 - smoothstep(FARTHEST * 0.6, FARTHEST, mean);
  return Seen((light * b.through + b.light * hidden) * fade, 1.0 - hidden * fade, min(near, mean), mean, select(mean, SKY_AWAY, hidden < 0.05));
}

// The nearer of two clouds in front of the farther.
fn layered(a: Seen, b: Seen) -> Seen {
  let through = a.through * b.through;
  let hidden_a = 1.0 - a.through;
  let hidden_b = a.through * (1.0 - b.through);
  let mean = (a.mean * hidden_a + b.mean * hidden_b) / max(hidden_a + hidden_b, 1e-4);
  return Seen(a.light + b.light * a.through, through, min(a.near, b.near), mean, min(a.follow, b.follow));
}

struct Traced {
  // Light, and the share of the background that shows through.
  @location(0) layer: vec4f,
  // xy: near and average distance in kilometres, each times the share hidden so that they blend
  // rightly. z: share of the haze's light that is missing. w: one over the distance to follow, in
  // kilometres, so that nearer things win where the two meet.
  @location(1) reach: vec4f,
}

@fragment fn fs(in: FullScreen) -> Traced {
  let pixel = floor(in.clip.xy) * 2.0 + clouds.turn_of.xy + 0.5;
  let uv = pixel * clouds.size.zw;
  let d = normalize(view_ray(vec2f(uv.x, 1.0 - uv.y) * 2.0 - 1.0));
  var low = march(d, stagger(floor(in.clip.xy)));
  if (clouds.blanket.z > 0.0) { low = layered(blanket(d, stagger(floor(in.clip.xy))), low); }
  let high = high_cloud(d);
  var seen: Seen;
  if (frame.eye.w < ICE_LOW) { seen = layered(low, high); } else { seen = layered(high, low); }
  let distances = vec2f(seen.near, seen.mean) * 0.001 * (1.0 - seen.through);
  return Traced(vec4f(seen.light, seen.through), vec4f(distances, missing_light(d, in.clip.xy), 1000.0 / seen.follow));
}
