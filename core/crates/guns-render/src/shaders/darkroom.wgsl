// Copies a picture. How it is added to what is there is the pipeline's business.
@group(0) @binding(0) var smooth_clamp: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;

struct Corner {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Corner {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Corner(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}

// A photograph is never taller than it is wide: of a tall picture the middle is kept. See `kept`.
@fragment fn fs_middle(in: Corner) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(picture));
  let share = select(1.0, floor(size.x / 1.5 + 0.5) / size.y, size.x < size.y);
  let uv = vec2f(in.uv.x, 0.5 + (in.uv.y - 0.5) * share);
  return vec4f(textureSampleLevel(picture, smooth_clamp, uv, 0.0).rgb, 1.0);
}

@fragment fn fs(in: Corner) -> @location(0) vec4f {
  return vec4f(textureSampleLevel(picture, smooth_clamp, in.uv, 0.0).rgb, 1.0);
}
