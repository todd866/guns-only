// Navigation lights: a small bright lamp, and around it a glow that belongs to the dark. Goes after
// frame, light and near_air.

// Keep in step with LampUniforms in jets/lamp.rs.
struct Lamp {
  // Relative to the eye, and the radius it seems to have, or 0 for an ordinary small one.
  at: vec4f,
  color: vec4f,
}
@group(1) @binding(0) var<storage, read> lamps: array<Lamp>;

struct Glow {
  @builtin(position) clip: vec4f,
  // Metres from the lamp.
  @location(0) from_middle: vec2f,
  @location(1) @interpolate(flat) color: vec3f,
  // Radius of the lamp and of its glow, metres, and how strong each is.
  @location(2) @interpolate(flat) look: vec4f,
}

const LAMP = 0.028;

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Glow {
  let at = lamps[i].at.xyz;
  let away = max(dot(at, frame.forward.xyz), 0.01);
  let pixel = 2.0 * away * frame.lens.y * frame.size.w;
  // The glow is light scattered in the eye, which daylight drowns.
  let daylight = dot(sky_light(vec3f(0.0, 1.0, 0.0)), vec3f(0.3, 0.6, 0.1));
  let dark = smoothstep(0.30, 0.02, daylight);
  let glow = max(mix(0.10, 0.28, dark), 3.0 * lamps[i].at.w);
  // Neither gets smaller than about a pixel. They get fainter instead, so they never blink.
  let radius = max(LAMP, lamps[i].at.w);
  let lamp_seen = max(radius, 0.8 * pixel);
  let glow_seen = max(glow, 2.0 * pixel);
  let thin = vec2f(radius / lamp_seen, glow / glow_seen);
  let strength = thin * thin * vec2f(3.0, mix(0.05, 0.40, dark));

  let corner = (vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0) * max(glow_seen, 2.2 * lamp_seen);
  // Brought forward a little, so that the wing the lamp sits in does not cut the glow in half.
  let p = at * (1.0 - min(0.15 / length(at), 0.5));
  let clip = frame.view_proj * vec4f(p + frame.right.xyz * corner.x + frame.up.xyz * corner.y, 1.0);
  return Glow(clip, corner, lamps[i].color.rgb * past_near_air(at), vec4f(lamp_seen, glow_seen, strength));
}

@fragment fn fs(in: Glow) -> @location(0) vec4f {
  let r = dot(in.from_middle, in.from_middle);
  let fall = max(1.0 - r / (in.look.y * in.look.y), 0.0);
  let lamp = exp(-r / (in.look.x * in.look.x));
  // The middle of a bright lamp looks white whatever its colour.
  let hot = mix(in.color, vec3f(max(in.color.r, max(in.color.g, in.color.b))), 0.35 * lamp);
  return vec4f(hot * lamp * in.look.z + in.color * fall * fall * fall * in.look.w, 0.0);
}
