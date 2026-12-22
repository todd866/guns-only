// Scene light to display colour.
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var smooth_clamp: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// Filmic curve fitted by Krzysztof Narkowicz to the ACES reference.
fn film(x: vec3f) -> vec3f {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
}

// Triangular noise of one display step, so a clear sky does not band on a large panel.
fn dither(p: vec2f) -> f32 {
  let a = fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
  let b = fract(52.9829189 * fract(dot(p + 17.3, vec2f(0.06711056, 0.00583715))));
  return (a + b - 1.0) / 255.0;
}

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let uv = shimmered(in.ndc) * vec2f(0.5, -0.5) + 0.5;
  let c = film(textureSampleLevel(scene, smooth_clamp, uv, 0.0).rgb * frame.lens.w);
  return vec4f(c + dither(in.clip.xy), 1.0);
}
