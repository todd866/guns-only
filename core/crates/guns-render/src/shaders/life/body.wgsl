// Vehicles, birds, animals and people, lit as everything else on the land is.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  @location(2) color: vec4f,
  @location(3) sun: vec3f,
  @location(4) @interpolate(flat) stuff: u32,
  @location(5) @interpolate(flat) lamps: f32,
}

const PAINT = 0u;
const GLASS = 2u;
const LAMP = 3u;
const TAIL_LAMP = 4u;
const FEATHER = 5u;
const INSIDE = 6u;
const TUBE = 7u;

@vertex fn vs(@location(0) corner: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f, @location(3) pivot: vec3f, @location(4) joint: vec4u, one: One) -> V {
  let placed = posed(corner, normal.xyz, pivot, joint, one, 0.0);
  var p = placed.p;
  p.y -= fallen(p.xz);
  let own = color.rgb * color.rgb * mix(vec3f(1.0), one.tint.rgb * one.tint.rgb, f32(joint.y) / 255.0);
  var clip = frame.view_proj * vec4f(p, 1.0);
  // What lies on the ground is a hair nearer than the ground.
  if (joint.x == 11u) { clip.z *= 1.0 + 0.0012 + 0.00003 * length(p); }
  return V(clip, p, placed.n, vec4f(own, color.a), sun_light(p), u32(normal.w * 127.0 + 0.5), one.pose.w);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let v = normalize(in.p);
  var n = normalize(in.n);
  if (dot(n, v) > 0.0 && in.stuff == FEATHER) { n = -n; }
  let albedo = in.color.rgb;
  if (in.stuff >= INSIDE) {
    // Under a roof neither the sun nor the sky is seen, and what light there is comes from all round.
    // Tubes are a little warmer than the day.
    let lamps = dot(sky_light(vec3f(0.0, 1.0, 0.0)), vec3f(0.30, 0.50, 0.20)) * vec3f(1.04, 1.0, 0.92);
    let light = select(albedo * lamps * in.color.a * (0.88 + 0.12 * n.y), albedo * 6.0 * max(lamps.g, 0.15), in.stuff == TUBE);
    return vec4f(through_air(light, in.p), 1.0);
  }
  let facing = dot(n, frame.sun.xyz);
  let sky = sky_light(n) * in.color.a;
  var color = albedo * (in.sun * max(facing, 0.0) * mix(0.5, 1.0, in.color.a) + sky);
  if (in.stuff == FEATHER) {
    // Sunlight glows through a wing.
    color += albedo * in.sun * max(-facing, 0.0) * 0.45;
  } else if (in.stuff != 1u) {
    let glass = in.stuff == GLASS;
    let rough = select(0.22, 0.07, glass);
    let mirror = 0.045 + 0.955 * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
    let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
    let r2 = rough * rough;
    let k = h * h * (r2 - 1.0) + 1.0;
    // A bend in the metal too fine for the model always catches the sun somewhere.
    let glint = min(r2 / (k * k) * 0.25 / max(-dot(n, v), 0.15), 60.0) * max(facing, 0.0);
    color = color * (1.0 - mirror) + (sky_mirror(reflect(v, n), rough) * in.color.a + in.sun * glint) * mirror;
    if (in.stuff == LAMP) { color += vec3f(9.0, 8.4, 7.0) * in.lamps * max(-dot(n, v), 0.0); }
    if (in.stuff == TAIL_LAMP) { color += vec3f(2.6, 0.08, 0.05) * in.lamps; }
  }
  return vec4f(through_air(color, in.p), 1.0);
}
