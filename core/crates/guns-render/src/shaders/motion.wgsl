// Where each pixel's subject was one picture ago, for a scaler that gathers several pictures. This is
// for everything that stands still in the world; jets are drawn over it by jet_motion.wgsl.

// Keep in step with Before in upscale.rs.
struct Before {
  // Eye-relative places of the last picture to its clip space, without its shift.
  view_proj: mat4x4f,
  // The eye now less the eye then.
  moved: vec4f,
}
@group(1) @binding(0) var<uniform> before: Before;
@group(1) @binding(1) var depth: texture_depth_2d;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let at = in.ndc - frame.shift.xy;
  let ray = view_ray(at);
  let d = textureLoad(depth, vec2i(in.clip.xy), 0);
  // How far along the view axis. The sky is as good as endlessly far.
  var away = 1e7;
  if (d > 0.0) { away = frame.lens.z / d; }
  // Where cloud hides most of what is behind it, it is the cloud that is seen to move.
  let kept = textureSampleLevel(cloud_reach, smooth_clamp, at * vec2f(0.5, -0.5) + 0.5, 0.0);
  if (kept.w > 0.5) { away = min(away, kept.y / kept.w * 1000.0 / length(ray)); }
  let clip = before.view_proj * vec4f(ray * away + before.moved.xyz, 1.0);
  if (clip.w <= 0.0) { return vec4f(0.0); }
  return vec4f((clip.xy / clip.w - at) * vec2f(0.5, -0.5) * frame.size.xy, 0.0, 0.0);
}
