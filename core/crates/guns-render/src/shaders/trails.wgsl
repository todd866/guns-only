// Trails of ice behind aircraft high up: ribbons that face the eye, a round of cloud across each.
// Goes after frame and light.

// Keep in step with Row in trails.rs.
struct Point {
  at: vec3f,
  age: f32,
  thick: f32,
  pad0: f32,
  pad1: f32,
  pad2: f32,
}
@group(1) @binding(0) var<storage, read> points: array<Point>;

struct Ribbon {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // -1..1 from one edge to the other, and metres of cloud looked through at the middle.
  @location(1) across: f32,
  @location(2) thick: f32,
  @location(3) age: f32,
  @location(4) @interpolate(flat) sun: vec3f,
  @location(5) @interpolate(flat) sky: vec3f,
}

// Half its width, metres: four jets of exhaust that have run together, and then spread.
fn half_width(age: f32) -> f32 { return 1.6 + 2.6 * sqrt(age); }

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Ribbon {
  var out: Ribbon;
  let a = points[i];
  let b = points[i + 1u];
  out.clip = vec4f(0.0, 0.0, -1.0, 1.0);
  if (a.thick <= 0.0) { return out; }
  let first = k < 2u;
  let here = select(b.at, a.at, first);
  let age = select(b.age, a.age, first);
  let along = normalize(b.at - a.at);
  var side = cross(along, normalize(here));
  side = side / max(length(side), 0.05);
  let edge = f32(k & 1u) * 2.0 - 1.0;
  // Never thinner than a pixel or so. It is fainter instead.
  let true_half = half_width(age);
  let pixel = length(here) * 2.0 * frame.lens.y * frame.size.w;
  let half = max(true_half, 0.9 * pixel);
  let p = here + side * (edge * half);
  if (dot(a.at, frame.forward.xyz) < 1.0 && dot(b.at, frame.forward.xyz) < 1.0) { return out; }
  out.clip = frame.view_proj * vec4f(p, 1.0);
  out.p = p;
  out.across = edge;
  // Clear air first: the exhaust has to cool before it freezes. At the far end it has blown away.
  let fades = smoothstep(0.12, 0.5, age) * (1.0 - smoothstep(38.0, 62.0, age));
  out.thick = select(b.thick, a.thick, first) * fades * true_half / half;
  out.age = age;
  out.sun = sun_light(a.at);
  out.sky = sky_light(vec3f(0.0, 1.0, 0.0)) * 0.55 + sky_light(vec3f(0.0, -1.0, 0.0)) * 0.45;
  return out;
}

@fragment fn fs(in: Ribbon) -> @location(0) vec4f {
  let round = 1.0 - in.across * in.across;
  // Lumps where the two vortices roll it up, a little further apart as it ages.
  let lump = 0.86 + 0.14 * sin(in.age * 9.0) * smoothstep(1.0, 6.0, in.age);
  let cover = in.thick * 0.92 * round * lump / (1.0 + 0.018 * in.age);
  if (cover < 0.003) { discard; }
  let ahead = max(dot(normalize(in.p), frame.sun.xyz), 0.0);
  let color = in.sun * (0.62 + 0.9 * pow(ahead, 8.0)) + in.sky * 0.75;
  return vec4f(through_air(color, in.p) * cover, cover);
}
