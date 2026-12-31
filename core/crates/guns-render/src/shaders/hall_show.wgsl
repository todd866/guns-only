// The hangar as it was drawn, small, put onto the display at its full size. Goes with hall.rs.

@group(0) @binding(0) var seen: texture_2d<f32>;
// Not called `smooth`: that word is kept for later use by the language itself.
@group(0) @binding(1) var linear: sampler;
// The display's size in pixels, then its inverse.
@group(0) @binding(2) var<uniform> screen: vec4f;

// One triangle over everything. Where a pixel is in the picture is taken from the pixel itself and not from anything carried
// across the triangle: on a software driver, what the corners of so large a triangle handed on came out at half.
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs_show(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
  let at = pixel.xy * screen.zw;
  return vec4f(min(textureSample(seen, linear, at).rgb, vec3f(1.0)), 1.0);
}
