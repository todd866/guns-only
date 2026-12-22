// Navigation lights: a small soft glow around each lamp. Goes after frame and light.

// Keep in step with LampUniforms in jets/lamp.rs.
struct Lamp {
  // Relative to the eye, and the radius of the glow in metres.
  at: vec4f,
  color: vec4f,
}
@group(1) @binding(0) var<storage, read> lamps: array<Lamp>;

struct Glow {
  @builtin(position) clip: vec4f,
  @location(0) from_middle: vec2f,
  @location(1) color: vec3f,
  // How much of a sharp middle to draw: none once it would fall between pixels.
  @location(2) sharp: f32,
}

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Glow {
  let lamp = lamps[i];
  let away = max(dot(lamp.at.xyz, frame.forward.xyz), 0.01);
  // A distant glow stays at least two pixels wide and gets fainter instead of smaller.
  let least = 2.0 * away * frame.lens.y * frame.size.w;
  let size = max(lamp.at.w, least);
  let corner = vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0;
  // Brought forward a little, so that the wing the lamp sits in does not cut the glow in half.
  let p = lamp.at.xyz * (1.0 - min(0.3 / length(lamp.at.xyz), 0.5));
  let at = p + (frame.right.xyz * corner.x + frame.up.xyz * corner.y) * size;
  let shrunk = lamp.at.w / size;
  return Glow(frame.view_proj * vec4f(at, 1.0), corner, lamp.color.rgb * shrunk * shrunk, smoothstep(3.0, 10.0, size / least * 2.0));
}

@fragment fn fs(in: Glow) -> @location(0) vec4f {
  let r = dot(in.from_middle, in.from_middle);
  let fall = max(1.0 - r, 0.0);
  return vec4f(in.color * (fall * fall * fall * 0.35 + exp(-60.0 * r) * 3.0 * in.sharp), 0.0);
}
