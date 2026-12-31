// The shadows of low jets on whatever lies beneath them. Call jet_shadow(p) with a position relative
// to the eye and multiply sunlight by the answer: 1 in the sun, 0 in full shadow.
// The group number is filled in by ground_shadow_wgsl.

struct LowJet {
  // Relative to the eye, to the square the outline is drawn in, 0..1, and in z metres past the sunward face of the jet.
  square: mat3x4f,
  // x outline texels to a metre, y how dark the shadow is, 0 when there is no jet.
  look: vec4f,
}
@group(GROUP) @binding(0) var<uniform> low_jets: array<LowJet, 4>;
@group(GROUP) @binding(1) var low_outlines: texture_2d<f32>;
@group(GROUP) @binding(2) var low_smooth: sampler;

// Width of the sun, radians: how fast the edge of a shadow blurs with distance.
const SUN_WIDTH = 0.0093;

fn jet_shadow(p: vec3f) -> f32 {
  var lit = 1.0;
  for (var i = 0; i < 4; i++) {
    let dark = low_jets[i].look.y;
    if (dark <= 0.0) { continue; }
    let q = vec4f(p, 1.0) * low_jets[i].square;
    if (q.z <= 0.0 || any(abs(q.xy - 0.5) > vec2f(0.5))) { continue; }
    // Once the blur outgrows the last mip, spread its darkness over the
    // larger area instead of pulling the four samples into separate shadows.
    // The four taps together cover two mip texels across the solar disc.
    let blur = max(0.5 * q.z * SUN_WIDTH * low_jets[i].look.x, 1.5);
    let width = min(blur, exp2(f32(textureNumLevels(low_outlines) - 1u)));
    let level = log2(width);
    let share = width / blur;
    // Four filtered reads half a blur apart hide the squares of the smaller copies.
    let size = vec2f(textureDimensions(low_outlines));
    let apart = 0.5 * width / size;
    let covered = textureSampleLevel(low_outlines, low_smooth, q.xy + apart * vec2f(-0.5, -1.0), level)
      + textureSampleLevel(low_outlines, low_smooth, q.xy + apart * vec2f(1.0, -0.5), level)
      + textureSampleLevel(low_outlines, low_smooth, q.xy + apart * vec2f(0.5, 1.0), level)
      + textureSampleLevel(low_outlines, low_smooth, q.xy + apart * vec2f(-1.0, 0.5), level);
    lit *= 1.0 - covered[i] * 0.25 * dark * share * share;
  }
  return lit;
}
