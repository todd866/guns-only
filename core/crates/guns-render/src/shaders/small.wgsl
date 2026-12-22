// Puts the little pictures of far jets on the screen. Goes after frame.

// Keep in step with SmallUniforms in jets/small.rs.
struct Small {
  // Screen pixel under the top left corner, then the corner in the sheet of little pictures.
  corner: vec4f,
  // x depth to draw at, y how strongly, z how far to spread into neighbours, w side in screen pixels.
  look: vec4f,
}
@group(1) @binding(0) var<storage, read> smalls: array<Small>;
@group(1) @binding(1) var sheet: texture_2d<f32>;
@group(1) @binding(2) var smooth_sampler: sampler;

struct Card {
  @builtin(position) clip: vec4f,
  @location(0) @interpolate(flat) small: u32,
}

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Card {
  let s = smalls[i];
  let pixel = s.corner.xy + vec2f(f32(k & 1u), f32(k >> 1u)) * s.look.w;
  let ndc = pixel * frame.size.zw * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
  return Card(vec4f(ndc, s.look.x, 1.0), i);
}

const FINE = 4.0;

// Each screen pixel lies over FINE by FINE fine ones. Four filtered reads average those exactly.
// The outer ring of twelve takes in half of each neighbour, for jets so small that they would
// otherwise blink as they pass from one pixel to the next.
@fragment fn fs(in: Card) -> @location(0) vec4f {
  let s = smalls[in.small];
  let texel = 1.0 / vec2f(textureDimensions(sheet));
  let middle = (s.corner.zw + (floor(in.clip.xy) - s.corner.xy + 0.5) * FINE) * texel;
  let outer = 0.125 * s.look.z;
  let weight = array<f32, 4>(outer, 0.5 - outer, 0.5 - outer, outer);
  var sum = vec4f(0.0);
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      let at = middle + (vec2f(f32(x), f32(y)) - 1.5) * 2.0 * texel;
      sum += textureSampleLevel(sheet, smooth_sampler, at, 0.0) * weight[x] * weight[y];
    }
  }
  return sum * s.look.y;
}
