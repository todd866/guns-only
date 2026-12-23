// Scene light to display colour: exposure, glow, the pilot's eyesight, then film.
struct Finish {
  pilot: vec4f,
  since: f32,
}
@group(0) @binding(1) var smooth_clamp: sampler;
@group(0) @binding(2) var scene: texture_2d<f32>;
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(4) var film: texture_3d<f32>;
@group(0) @binding(5) var<uniform> meter: vec4f;
@group(0) @binding(6) var<uniform> finish: Finish;

const GLOW = 0.075;
// Keep in step with film.rs.
const DARKEST = -10.0;
const BRIGHTEST = 6.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// Square root of display light, which is roughly even to the eye.
fn developed(in: FullScreen) -> vec3f {
  let uv = vec2f(in.ndc.x, -in.ndc.y) * 0.5 + 0.5;
  // Same size as the target, so no filtering is wanted, except where hot air bends the view.
  let bent = shimmered(in.ndc);
  var light = textureLoad(scene, vec2i(uv * vec2f(textureDimensions(scene))), 0).rgb;
  if (any(bent != in.ndc)) { light = textureSampleLevel(scene, smooth_clamp, bent * vec2f(0.5, -0.5) + 0.5, 0.0).rgb; }
  light *= meter.z;
  light += textureSampleLevel(glow, smooth_clamp, uv, 0.0).rgb * GLOW;
  light = eyesight(light, in.ndc, finish.pilot);
  let size = f32(textureDimensions(film).x);
  let at = (log2(max(light, vec3f(1e-5))) - DARKEST) / (BRIGHTEST - DARKEST);
  return textureSampleLevel(film, smooth_clamp, (clamp(at, vec3f(0.0), vec3f(1.0)) * (size - 1.0) + 0.5) / size, 0.0).rgb;
}

// To be enlarged by the next pass.
@fragment fn keep(in: FullScreen) -> @location(0) vec4f { return vec4f(developed(in), 1.0); }

// Straight to the display, when the scene is drawn at full size.
@fragment fn show(in: FullScreen) -> @location(0) vec4f { return displayed(developed(in), in.clip.xy); }
