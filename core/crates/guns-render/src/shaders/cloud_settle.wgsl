// Builds the cloud layer from this picture's one pixel in four and the layer of the picture before,
// moved to where its clouds are now.
@group(0) @binding(2) var<uniform> clouds: Clouds;
@group(1) @binding(0) var fresh_layer: texture_2d<f32>;
@group(1) @binding(1) var fresh_reach: texture_2d<f32>;
@group(1) @binding(2) var last_layer: texture_2d<f32>;
@group(1) @binding(3) var last_reach: texture_2d<f32>;
@group(1) @binding(4) var smooth_clamp: sampler;

struct Settled {
  @location(0) layer: vec4f,
  @location(1) reach: vec4f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

@fragment fn fs(in: FullScreen) -> Settled {
  let pixel = floor(in.clip.xy);
  let uv = in.clip.xy * clouds.size.zw;
  let size = vec2f(textureDimensions(fresh_layer));
  // Where this pixel falls among the ones traced this time.
  let at = (pixel - clouds.turn_of.xy) * 0.5 + 0.5;
  let middle = vec2i(floor(at));
  var low = vec4f(1e9);
  var high = vec4f(-1e9);
  var sum = vec4f(0.0);
  var squares = vec4f(0.0);
  for (var i = 0; i < 9; i++) {
    let p = clamp(middle + vec2i(i % 3, i / 3) - 1, vec2i(0), vec2i(size) - 1);
    let c = textureLoad(fresh_layer, p, 0);
    sum += c;
    squares += c * c;
    low = min(low, c);
    high = max(high, c);
  }
  let near_uv = at / size;
  let fresh = textureSampleLevel(fresh_layer, smooth_clamp, near_uv, 0.0);
  var reach = textureSampleLevel(fresh_reach, smooth_clamp, near_uv, 0.0);
  // The shafts are traced with a pattern that four by four neighbours cancel, and are soft anyway.
  // Whatever is nearest around here moves fastest, and its outline must be followed as it moves.
  // Clear sky is followed as if far off.
  var away = 200000.0;
  reach.z = 0.0;
  for (var i = 0; i < 4; i++) {
    let corner = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
    let r = textureSampleLevel(fresh_reach, smooth_clamp, near_uv + corner / size, 0.0);
    reach.z += 0.25 * r.z;
    if (r.w > 0.02) { away = min(away, r.y / r.w * 1000.0); }
  }
  if (clouds.turn_of.z == 0.0) { return Settled(fresh, reach); }

  // Follow the cloud back to where it stood in the last picture.
  let ray = normalize(view_ray(vec2f(uv.x, 1.0 - uv.y) * 2.0 - 1.0));
  let clip = clouds.last_view_proj * vec4f(ray * away + clouds.moved.xyz, 1.0);
  let last_uv = vec2f(clip.x, -clip.y) / max(clip.w, 1e-3) * 0.5 + 0.5;
  let gone = clip.w <= 0.0 || any(last_uv != clamp(last_uv, vec2f(0.0), vec2f(1.0)));
  if (gone) { return Settled(fresh, reach); }

  // The past may not differ from the present by more than the present differs from itself.
  let mean = sum / 9.0;
  let spread = sqrt(max(squares / 9.0 - mean * mean, vec4f(0.0))) * 1.25;
  let past = clamp(textureSampleLevel(last_layer, smooth_clamp, last_uv, 0.0), max(low, mean - spread), min(high, mean + spread));
  let past_reach = textureSampleLevel(last_reach, smooth_clamp, last_uv, 0.0);
  // Trust the present most in the very pixel that was traced.
  let own = all(abs(at - 0.5 - vec2f(middle)) < vec2f(0.1));
  let trust = select(0.06, 0.4, own);
  return Settled(mix(past, fresh, trust), mix(past_reach, reach, vec4f(trust, trust, 0.1, trust)));
}
