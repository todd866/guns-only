// The outlines of low jets as the sun sees them, one to each colour channel, for the shadows they
// throw on the ground. Uses the declarations of jet.wgsl.

struct Outline {
  @builtin(position) clip: vec4f,
  @location(0) @interpolate(flat) channel: u32,
}

@vertex fn vs_outline(@location(0) pos: vec3f, @location(1) owner: vec4u, @builtin(instance_index) i: u32) -> Outline {
  let body = vec4f(pos, 1.0) * parts[jets[i].first_part + owner.x];
  return Outline(vec4f(vec4f(body, 1.0) * jets[i].sun_view, 1.0), jets[i].channel);
}

@fragment fn fs_outline(in: Outline) -> @location(0) vec4f {
  return vec4f(vec4u(0u, 1u, 2u, 3u) == vec4u(in.channel));
}
