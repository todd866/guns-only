// The glow around bright things: the sun, glints, flames and tracers. The picture is shrunk step by
// step, then each size is blurred into the next larger one.
@group(0) @binding(0) var smooth_clamp: sampler;
@group(0) @binding(1) var fine: texture_2d<f32>;
@group(0) @binding(2) var coarse: texture_2d<f32>;
@group(0) @binding(3) var out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var<uniform> meter: vec4f;

// Exposed light at which a glow begins, and where it is in full.
const BEGINS = 4.0;
const FULL = 14.0;

fn brightness(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }

// False for infinity and for what is not a number. Asked of the bits, because a card may assume
// there are none.
fn usable(b: f32) -> bool { return (bitcast<u32>(b) & 0x7f800000u) != 0x7f800000u; }

fn uv_of(id: vec3u) -> vec2f { return (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(out)); }

// Keep only what is too bright to look at, at a quarter of the size.
@compute @workgroup_size(8, 8) fn pick(@builtin(global_invocation_id) id: vec3u) {
  let uv = uv_of(id);
  let pixel = 1.0 / vec2f(textureDimensions(fine));
  var sum = vec4f(0.0);
  for (var i = 0; i < 4; i++) {
    let corner = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
    let c = textureSampleLevel(fine, smooth_clamp, uv + corner * pixel, 0.0).rgb * meter.z;
    let b = brightness(c);
    if (!usable(b)) { continue; }
    let glow = c * smoothstep(BEGINS, FULL, b);
    // One blinding pixel must not outvote its neighbours, or it flickers as it moves.
    sum += vec4f(glow, 1.0) / (1.0 + b * 0.05);
  }
  textureStore(out, id.xy, vec4f(sum.rgb / max(sum.w, 1e-3), 1.0));
}

// Halve the size with a filter wide enough not to shimmer.
@compute @workgroup_size(8, 8) fn shrink(@builtin(global_invocation_id) id: vec3u) {
  let uv = uv_of(id);
  let pixel = 1.0 / vec2f(textureDimensions(fine));
  var sum = textureSampleLevel(fine, smooth_clamp, uv, 0.0).rgb * 0.25;
  for (var i = 0; i < 4; i++) {
    let corner = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
    sum += textureSampleLevel(fine, smooth_clamp, uv + corner * pixel * 1.5, 0.0).rgb * 0.1875;
  }
  textureStore(out, id.xy, vec4f(sum, 1.0));
}

// Spread the smaller size over the larger, with a round nine-point tent so that no size shows its
// texels as squares.
@compute @workgroup_size(8, 8) fn spread(@builtin(global_invocation_id) id: vec3u) {
  let uv = uv_of(id);
  let pixel = 1.0 / vec2f(textureDimensions(coarse));
  var sum = vec3f(0.0);
  for (var i = 0; i < 9; i++) {
    let at = vec2f(f32(i % 3), f32(i / 3)) - 1.0;
    let weight = (2.0 - abs(at.x)) * (2.0 - abs(at.y)) / 16.0;
    sum += textureSampleLevel(coarse, smooth_clamp, uv + at * pixel, 0.0).rgb * weight;
  }
  let own = textureSampleLevel(fine, smooth_clamp, uv, 0.0).rgb;
  textureStore(out, id.xy, vec4f(mix(own, sum, 0.62), 1.0));
}
