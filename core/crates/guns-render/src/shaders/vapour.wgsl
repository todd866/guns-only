// Cloud that a hard pull tears out of damp air. A stack of slices that face the eye, farthest first.
// Goes after frame, light and near_air.

// Keep in step with VapourUniforms in jets/vapour.rs.
struct Vapour {
  // w: how thick the cloud over the wings is, 0..1.
  middle: vec4f,
  // w: the same for the ropes.
  x: vec4f,
  // w: how fast it streams, m/s.
  y: vec4f,
  // w: seconds.
  z: vec4f,
  body: mat3x4f,
  stream: vec4f,
}
@group(1) @binding(0) var<storage, read> vapours: array<Vapour>;

override SLICES: u32 = 14u;

const BOX_MIDDLE = vec3f(0.0, 1.0, -6.0);
const BOX_HALF = vec3f(7.4, 2.4, 10.0);
// Where the ropes begin: under the shoulders of the wing, and at its tips.
const SHOULDER = vec3f(2.18, 0.35, 2.4);
const TIP = vec3f(6.52, 0.16, -5.26);

struct Slice {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) @interpolate(flat) row: u32,
  @location(2) @interpolate(flat) sun: vec3f,
  @location(3) @interpolate(flat) sky: vec3f,
  // Metres between one slice and the next.
  @location(4) @interpolate(flat) apart: f32,
}

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Slice {
  let row = i / SLICES;
  let v = vapours[row];
  let half = vec3f(
    abs(dot(v.x.xyz, frame.right.xyz)) + abs(dot(v.y.xyz, frame.right.xyz)) + abs(dot(v.z.xyz, frame.right.xyz)),
    abs(dot(v.x.xyz, frame.up.xyz)) + abs(dot(v.y.xyz, frame.up.xyz)) + abs(dot(v.z.xyz, frame.up.xyz)),
    abs(dot(v.x.xyz, frame.forward.xyz)) + abs(dot(v.y.xyz, frame.forward.xyz)) + abs(dot(v.z.xyz, frame.forward.xyz)));
  let step = 2.0 * half.z / f32(SLICES);
  let along = half.z - (f32(i % SLICES) + 0.5) * step;
  let side = vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0;
  let p = v.middle.xyz + frame.forward.xyz * along + frame.right.xyz * (side.x * half.x) + frame.up.xyz * (side.y * half.y);
  var out: Slice;
  out.clip = frame.view_proj * vec4f(p, 1.0);
  if (dot(p, frame.forward.xyz) < 0.5) { out.clip = vec4f(0.0, 0.0, -1.0, 1.0); }
  out.p = p;
  out.row = row;
  out.sun = sun_light(v.middle.xyz);
  out.sky = sky_light(vec3f(0.0, 1.0, 0.0)) * 0.6 + sky_light(vec3f(0.0, -1.0, 0.0)) * 0.4;
  out.apart = step;
  return out;
}

fn mist_hash(p: vec3f) -> f32 {
  var q = fract(p * 0.1031);
  q += dot(q, q.zyx + 31.32);
  return fract((q.x + q.y) * q.z);
}

fn mist(p: vec3f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let a = mix(mix(mist_hash(i), mist_hash(i + vec3f(1.0, 0.0, 0.0)), u.x), mix(mist_hash(i + vec3f(0.0, 1.0, 0.0)), mist_hash(i + vec3f(1.0, 1.0, 0.0)), u.x), u.y);
  let b = mix(mix(mist_hash(i + vec3f(0.0, 0.0, 1.0)), mist_hash(i + vec3f(1.0, 0.0, 1.0)), u.x), mix(mist_hash(i + vec3f(0.0, 1.0, 1.0)), mist_hash(i + vec3f(1.0, 1.0, 1.0)), u.x), u.y);
  return mix(a, b, u.z);
}

// One rope: thin where it starts, wider and fainter downstream. It is thinner than the way from slice to slice, so it is
// spread along `ray` by that much and keeps what it stops in all: otherwise it is a row of dots. Nor is it ever thinner
// than a `pixel`, metres.
fn rope(q: vec3f, ray: vec3f, pixel: f32, start: vec3f, stream: vec3f, thin: f32, grows: f32, long: f32) -> f32 {
  let off = q - start;
  let along = dot(off, stream);
  if (along < 0.0) { return 0.0; }
  let away = off - stream * along;
  let past = ray - stream * dot(ray, stream);
  let apart = max(length(past), 0.001);
  let there = dot(away, past) / apart;
  let real = thin + grows * along;
  let wide = max(real, pixel * 0.8);
  let spread = sqrt(wide * wide + 0.8 * apart * apart);
  let nearest = max(dot(away, away) - there * there, 0.0);
  return exp(-nearest / (wide * wide) - there * there / (spread * spread)) * wide / spread * smoothstep(0.0, 0.5, along) * exp(-along / long) * thin / real * (real * real) / (wide * wide);
}

// How much light a metre of it stops, in body axes: from a place as far as the next slice behind it, which is `ray` away.
fn thickness(q: vec3f, ray: vec3f, pixel: f32, v: Vapour) -> f32 {
  // The cloud lies thin over the wing. Look at it where the ray goes through, whichever slice that falls between.
  let rise = select(-1.0, 1.0, ray.y >= 0.0) * max(abs(ray.y), 0.2);
  let through = q + ray * clamp((0.75 - q.y) / rise, 0.0, 1.0);
  let m = vec3f(abs(through.x), through.yz);
  let stream = normalize(vec3f(0.0, v.stream.y, v.stream.z));
  let drift = through - stream * (v.z.w * v.y.w);
  let coarse = mist(drift * vec3f(1.1, 1.5, 0.7));
  let fine = mist(drift * vec3f(3.1, 4.0, 2.2) + 7.0);
  let ragged = coarse * 0.65 + fine * 0.35;
  var sum = 0.0;
  if (v.middle.w > 0.01) {
    // Behind the leading edge it lifts off the wing and grows; behind the trailing edge it is gone.
    // The wing of the F-15EX: WING and its height in tools/art/f15.py.
    let out = max(m.x - 1.9, 0.0);
    let edge = 1.06 - out;
    let skin = 0.40 - 0.03 * out;
    let back = edge - m.z;
    let chord = 5.81 - 0.9 * out;
    let s = back / max(chord, 0.6);
    let top = 0.22 + (0.55 + 0.85 * v.middle.w) * smoothstep(0.0, 0.7, s) + 0.12 * max(back - chord, 0.0);
    let bottom = 0.02 + max(back - chord, 0.0) * 0.18;
    let low = max(min(q.y, q.y + rise) - skin, bottom);
    let high = min(max(q.y, q.y + rise) - skin, top * 0.72);
    let h = clamp(0.5 * (low + high), 0.0, top);
    let across = smoothstep(1.7, 2.4, m.x) * smoothstep(6.7, 5.2, m.x);
    let spread = smoothstep(0.02, 0.22, s) * smoothstep(1.75, 0.75, s);
    // From below the wing hides what lies on it, though the way to the next slice goes through.
    let hidden = rise > 0.0 && q.y < skin && s > 0.0 && s < 1.0;
    let body = select(max(high - low, 0.0) / abs(rise), 0.0, hidden);
    let torn = smoothstep(0.60 - 0.30 * v.middle.w, 0.86 - 0.12 * v.middle.w, ragged + 0.12 * (1.0 - h / max(top, 0.1)) - 0.22 * smoothstep(0.8, 1.6, s));
    sum += 1.1 * (0.35 + 0.65 * v.middle.w) * across * spread * body * torn;
  }
  let left = select(1.0, -1.0, q.x < 0.0);
  let side = vec3f(q.x * left, q.yz);
  let turned = vec3f(ray.x * left, ray.yz);
  let twist = (0.45 + 1.1 * fine) * smoothstep(0.0, 6.0, q.z - (BOX_MIDDLE.z - BOX_HALF.z));
  // The jet itself hides the rope over its back from whoever is below.
  let above = select(5.0, 0.0, rise > 0.0 && q.y < 0.4 && q.z > -7.0);
  sum += v.x.w * twist * (above * rope(side, turned, pixel, SHOULDER, normalize(vec3f(0.04, stream.y * 0.55, stream.z)), 0.13, 0.022, 6.0)
    + 6.0 * rope(side, turned, pixel, TIP, stream, 0.05, 0.007, 9.0));
  return sum;
}

struct Drawn {
  @location(0) color: vec4f,
  @builtin(frag_depth) depth: f32,
}

@fragment fn fs(in: Slice) -> Drawn {
  let v = vapours[in.row];
  let pixel = length(fwidth(in.p)) * length(v.body[0].xyz);
  // Each pixel's stack starts at its own place, which hides where the slices meet the wing. It moves with
  // time, even within the opening of a shutter.
  let away = dot(in.p, frame.forward.xyz);
  let start = fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))) + fract(v.z.w * 2917.0));
  let p = in.p * (1.0 + (start - 0.5) * in.apart / away);
  let q = vec4f(p, 1.0) * v.body;
  let ray = vec4f(p * (in.apart / dot(p, frame.forward.xyz)), 0.0) * v.body;
  let inside = abs(q - BOX_MIDDLE) - BOX_HALF - abs(ray);
  if (max(inside.x, max(inside.y, inside.z)) > 0.0) { discard; }
  let here = thickness(q, ray, pixel, v);
  if (here < 0.004) { discard; }
  // What lies between it and the sun shades it.
  let sun = vec3f(dot(v.x.xyz, frame.sun.xyz) / BOX_HALF.x, dot(v.y.xyz, frame.sun.xyz) / BOX_HALF.y, dot(v.z.xyz, frame.sun.xyz) / BOX_HALF.z);
  let shade = exp(-0.8 * thickness(q + sun * 0.45, ray, pixel, v));
  // Fine drops throw most light onward, so it blazes against the sun.
  let ahead = max(dot(normalize(p), frame.sun.xyz), 0.0);
  let color = in.sun * (0.22 + 0.62 * shade) * (1.0 + 1.6 * pow(ahead, 6.0)) + in.sky * 0.85;
  let long = in.apart * length(p) / dot(p, frame.forward.xyz);
  let cover = 1.0 - exp(-here * long);
  return Drawn(vec4f(through_near_air(color, p) * cover, cover), frame.lens.z / dot(p, frame.forward.xyz));
}
