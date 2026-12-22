// Draws aircraft as the sun sees them, for the shadow map and for shadows on the ground.
// Uses the declarations of jet.wgsl.

@vertex fn vs_depth(@location(0) pos: vec3f, @location(1) owner: vec4u, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
  let body = vec4f(pos, 1.0) * parts[jets[i].first_part + owner.x];
  return vec4f(vec4f(body, 1.0) * jets[i].sun_view, 1.0);
}
