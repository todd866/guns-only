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

@fragment fn fs(in: Corner) -> @location(0) vec4f {
  return vec4f(textureSampleLevel(picture, smooth_clamp, in.uv, 0.0).rgb, 1.0);
}
