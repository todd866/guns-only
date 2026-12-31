// Fill the display from a smaller picture and win back the crispness that stretching costs, without
// ringing: each pixel is kept within the range of its neighbours. After AMD's CAS.
@group(0) @binding(1) var smooth_clamp: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;

const SHARPNESS = 0.16;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let uv = vec2f(in.ndc.x, -in.ndc.y) * 0.5 + 0.5;
  let pixel = frame.size.zw;
  // Supersampling. At 2x the four taps land exactly on source texel centres.
  // Average display light before dithering. Adaptive scales below native keep CAS.
  let span = fwidth(uv);
  if (SUPERSAMPLE && span.x > pixel.x * 1.001) {
    let d = span * 0.25;
    let a = textureSampleLevel(picture, smooth_clamp, uv - d, 0.0).rgb;
    let b = textureSampleLevel(picture, smooth_clamp, uv + d, 0.0).rgb;
    let c = textureSampleLevel(picture, smooth_clamp, uv + vec2f(d.x,-d.y), 0.0).rgb;
    let e = textureSampleLevel(picture, smooth_clamp, uv + vec2f(-d.x,d.y), 0.0).rgb;
    return displayed(sqrt(0.25*(a*a+b*b+c*c+e*e)), in.clip.xy);
  }
  let c = textureSampleLevel(picture, smooth_clamp, uv, 0.0).rgb;
  let n = textureSampleLevel(picture, smooth_clamp, uv + vec2f(0.0, -pixel.y), 0.0).rgb;
  let s = textureSampleLevel(picture, smooth_clamp, uv + vec2f(0.0, pixel.y), 0.0).rgb;
  let w = textureSampleLevel(picture, smooth_clamp, uv + vec2f(-pixel.x, 0.0), 0.0).rgb;
  let e = textureSampleLevel(picture, smooth_clamp, uv + vec2f(pixel.x, 0.0), 0.0).rgb;
  let low = min(c, min(min(n, s), min(w, e)));
  let high = max(c, max(max(n, s), max(w, e)));
  // Sharpen least where there is no room left to do it.
  let room = sqrt(clamp(min(low, 1.0 - high) / max(high, vec3f(1e-3)), vec3f(0.0), vec3f(1.0)));
  let k = -SHARPNESS * room;
  let sharp = (c + k * (n + s + w + e)) / (1.0 + 4.0 * k);
  return displayed(clamp(sharp, low, high), in.clip.xy);
}
