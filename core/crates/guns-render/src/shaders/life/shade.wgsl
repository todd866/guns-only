// The shadow something throws on the ground: that of one or two boxes the size of its parts, traced for
// each pixel, so that it is sharp at the wheels and soft at its far end.

struct V {
  @builtin(position) clip: vec4f,
  // On the ground, in the thing's own axes.
  @location(0) at: vec3f,
  @location(1) @interpolate(flat) sun: vec3f,
  @location(2) @interpolate(flat) one: vec4f,
  @location(3) @interpolate(flat) one_more: vec4f,
  @location(4) @interpolate(flat) two: vec4f,
  @location(5) @interpolate(flat) two_more: vec4f,
  // What is left of the light in full shade.
  @location(6) @interpolate(flat) left: vec3f,
}

fn turned(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
fn unturned(q: vec4f, v: vec3f) -> vec3f { return v - 2.0 * cross(q.xyz, q.w * v - cross(q.xyz, v)); }

@vertex fn vs(
  @builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) turn: vec4f,
  @location(2) one: vec4f, @location(3) one_more: vec4f, @location(4) two: vec4f, @location(5) two_more: vec4f,
) -> V {
  let sun = unturned(turn, frame.sun.xyz);
  let size = at.w;
  let tall = max(one.w + one.y, two.w + two.y);
  let rise = max(sun.y, 0.06);
  // From the side away from the sun to where the shadow of the top ends.
  let way = select(vec2f(0.0, 1.0), -sun.xz / max(length(sun.xz), 1e-4), length(sun.xz) > 1e-4);
  let round = max(length(one.xz), length(two.xz) + abs(two_more.x)) + 0.25;
  let far = min(tall * length(sun.xz) / rise, 14.0 * tall);
  let q = vec2f(f32(i & 1u), f32(i >> 1u) * 2.0 - 1.0);
  let middle = vec2f(0.0, one_more.x);
  let g = middle + way * (q.x * (far + 2.0 * round) - round) + vec2f(-way.y, way.x) * q.y * round;
  let local = vec3f(g.x, 0.02, g.y);
  let p = at.xyz + turned(turn, local * size);
  // A hair nearer than the ground it lies on.
  var clip = frame.view_proj * vec4f(p, 1.0);
  clip.z *= 1.0 + 0.0009 + 0.00002 * length(p);
  let up = turned(turn, vec3f(0.0, 1.0, 0.0));
  let sky = sky_light(up);
  let lit = sun_light(at.xyz + vec3f(0.0, 0.3, 0.0)) * max(dot(up, frame.sun.xyz), 0.0);
  let clear = air_between(p).through;
  let left = mix(vec3f(1.0), sky / max(sky + lit, vec3f(1e-4)), clear);
  return V(clip, local, sun, one, one_more, two, two_more, left);
}

// How much of the sun a box hides from g. `more`: how far forward its middle is, how solid it is, and whether it is a pole.
fn hidden(g: vec3f, sun: vec3f, box: vec4f, more: vec4f) -> f32 {
  let to = vec3f(0.0, box.w, more.x) - g;
  let s = select(sun, vec3f(1e-4), abs(sun) < vec3f(1e-4));
  let a = (to - box.xyz) / s;
  let b = (to + box.xyz) / s;
  let enter = max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z));
  let leave = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z));
  // A pole would be lost in an edge as soft as a car's, so its own is about what the sun makes it.
  let soft = 0.10 + select(0.05, 0.010, more.z > 0.0) * max(leave, 0.0);
  return smoothstep(-0.3 * soft, soft, leave - max(enter, 0.0)) * more.y;
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let a = hidden(in.at, in.sun, in.one, in.one_more);
  let b = hidden(in.at, in.sun, in.two, in.two_more);
  return vec4f(mix(vec3f(1.0), in.left, max(a, b)), 1.0);
}
