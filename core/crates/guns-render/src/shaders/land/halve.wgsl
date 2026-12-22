// Half-size copy of a map, for reading it at a distance.
@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var blended: sampler;

struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y));
}

@fragment fn fs(in: V) -> @location(0) vec4f { return textureSampleLevel(larger, blended, in.uv, 0.0); }
