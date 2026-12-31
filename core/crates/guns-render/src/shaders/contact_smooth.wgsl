// The mean of each square of four by four, leaving out what lies nearer or further off than the middle. See contact.wgsl.
@group(0) @binding(1) var found: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

@fragment fn smooth_out(in: FullScreen) -> @location(0) vec4f {
  let at = vec2i(in.clip.xy);
  let last = vec2i(textureDimensions(found)) - 1;
  let here = textureLoad(found, at, 0).rg;
  let slack = 0.10 + 0.035 * here.g;
  var sum = vec2f(here.r, 1.0) * 0.5;
  for (var y = -2; y < 2; y++) {
    for (var x = -2; x < 2; x++) {
      let there = textureLoad(found, clamp(at + vec2i(x, y), vec2i(0), last), 0).rg;
      sum += vec2f(there.r, 1.0) * saturate(1.0 - abs(there.g - here.g) / slack);
    }
  }
  return vec4f(sum.x / sum.y, 0.0, 0.0, 1.0);
}
