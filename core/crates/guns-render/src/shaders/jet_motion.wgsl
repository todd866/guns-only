// Where each part of a jet, or of the cockpit, was on the screen one picture ago. Parts that move on
// the jet itself are taken to have moved with it. Goes after frame.

// Keep in step with Moved in jets/motion.rs.
struct Moved {
  // Body to clip space: as this picture was drawn, the same without its shift, and in the last one.
  drawn: mat4x4f,
  now: mat4x4f,
  then: mat4x4f,
  first_part: u32,
  // How far to swell the body, so that a jet smaller than a pixel still marks the pixels it colours.
  swell: f32,
}
@group(1) @binding(0) var<storage, read> moved: array<Moved>;
@group(1) @binding(1) var<storage, read> parts: array<mat3x4f>;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) now: vec3f,
  @location(1) then: vec3f,
}

@vertex fn vs(@location(0) pos: vec3f, @location(1) owner: vec4u, @builtin(instance_index) i: u32) -> V {
  let m = moved[i];
  let body = vec4f((vec4f(pos, 1.0) * parts[m.first_part + owner.x]) * m.swell, 1.0);
  var clip = m.drawn * body;
  // The same surface drawn by another shader may land a hair behind itself.
  clip.z *= 1.0005;
  return V(clip, (m.now * body).xyw, (m.then * body).xyw);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  if (in.then.z <= 0.0) { return vec4f(0.0); }
  return vec4f((in.then.xy / in.then.z - in.now.xy / in.now.z) * vec2f(0.5, -0.5) * frame.size.xy, 0.0, 0.0);
}
