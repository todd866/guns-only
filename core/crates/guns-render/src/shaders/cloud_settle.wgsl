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
  // As traced, but w holds the share hidden: what light.wgsl divides the distances by.
  @location(1) reach: vec4f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

@fragment fn fs(in: FullScreen) -> Settled {
  let pixel = floor(in.clip.xy);
  let uv = in.clip.xy * clouds.size.zw;
  let size = vec2f(textureDimensions(fresh_layer));
  // Where this pixel falls among the ones traced this time.
  let at = (pixel - clouds.turn_of.xy) * 0.5 + 0.5;
  let middle = floor(at);
  var low = vec4f(1e9);
  var high = vec4f(-1e9);
  var sum = vec4f(0.0);
  var squares = vec4f(0.0);
  // The traced pixels blended by a round bump two of them wide, which leaves no stairs.
  var soft = vec4f(0.0);
  for (var i = 0; i < 9; i++) {
    let p = middle + vec2f(f32(i % 3), f32(i / 3)) - 1.0;
    let c = textureLoad(fresh_layer, vec2i(clamp(p, vec2f(0.0), size - 1.0)), 0);
    sum += c;
    squares += c * c;
    low = min(low, c);
    high = max(high, c);
    let x = abs(p + 0.5 - at);
    let bump = select(0.5 * (1.5 - x) * (1.5 - x), 0.75 - x * x, x < vec2f(0.5));
    soft += c * max(bump.x, 0.0) * max(bump.y, 0.0);
  }
  let near_uv = at / size;
  let fresh = textureSampleLevel(fresh_layer, smooth_clamp, near_uv, 0.0);
  var reach = textureSampleLevel(fresh_reach, smooth_clamp, near_uv, 0.0);
  // The shafts are traced with a pattern that four by four neighbours cancel, and are soft anyway.
  // Whatever is nearest around here moves fastest, and its outline must be followed as it moves.
  var follow = 0.0;
  reach.z = 0.0;
  for (var i = 0; i < 4; i++) {
    let corner = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
    let r = textureSampleLevel(fresh_reach, smooth_clamp, near_uv + corner / size, 0.0);
    reach.z += 0.25 * r.z;
    follow = max(follow, r.w);
  }
  reach.w = 1.0 - fresh.a;
  if (clouds.turn_of.z == 0.0) { return Settled(soft, reach); }

  // Follow the cloud back to where it stood in the last picture.
  let ray = normalize(view_ray(vec2f(uv.x, 1.0 - uv.y) * 2.0 - 1.0));
  let clip = clouds.last_view_proj * vec4f(ray * (1000.0 / follow) + clouds.moved.xyz, 1.0);
  let last_uv = vec2f(clip.x, -clip.y) / max(clip.w, 1e-3) * 0.5 + 0.5;
  let gone = clip.w <= 0.0 || any(last_uv != clamp(last_uv, vec2f(0.0), vec2f(1.0)));
  if (gone) { return Settled(soft, reach); }

  // The past may not differ from the present by more than the present differs from itself.
  let mean = sum / 9.0;
  let spread = sqrt(max(squares / 9.0 - mean * mean, vec4f(0.0))) * 1.25;
  let kept = textureSampleLevel(last_layer, smooth_clamp, last_uv, 0.0);
  let past = clamp(kept, max(low, mean - spread), min(high, mean + spread));
  let past_reach = textureSampleLevel(last_reach, smooth_clamp, last_uv, 0.0);
  // Where the past had to be bent far to fit, it is about something else: lean on a smooth blend of
  // what was traced just now until there is a past worth having.
  let bent = smoothstep(0.03, 0.25, length(kept - past) / (0.15 + length(mean.rgb)));
  // Trust the present most in the very pixel that was traced.
  let own = all(abs(at - 0.5 - middle) < vec2f(0.1));
  let trust = mix(select(0.06, 0.4, own), 0.5, bent);
  return Settled(mix(past, mix(fresh, soft, bent), trust), mix(past_reach, reach, vec4f(trust, trust, 0.1, trust)));
}
