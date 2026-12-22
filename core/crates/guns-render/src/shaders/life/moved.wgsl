// Where each part of something alive was one picture ago. Goes after frame.wgsl and pose.wgsl.

struct Before {
  view_proj: mat4x4f,
  moved: vec4f,
}
@group(1) @binding(0) var<uniform> before: Before;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) now: vec3f,
  @location(1) then: vec3f,
}

@vertex fn vs(@location(0) corner: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f, @location(3) pivot: vec3f, @location(4) joint: vec4u, one: One) -> V {
  let here = posed(corner, normal.xyz, pivot, joint, one, 0.0).p;
  let there = posed(corner, normal.xyz, pivot, joint, one, 1.0).p;
  var clip = frame.view_proj * vec4f(here, 1.0);
  let now = vec3f(clip.xy - frame.shift.xy * clip.w, clip.w);
  let then = before.view_proj * vec4f(there + before.moved.xyz, 1.0);
  clip.z *= 1.0005;
  return V(clip, now, then.xyw);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  if (in.then.z <= 0.0) { return vec4f(0.0); }
  return vec4f((in.then.xy / in.then.z - in.now.xy / in.now.z) * vec2f(0.5, -0.5) * frame.size.xy, 0.0, 0.0);
}
