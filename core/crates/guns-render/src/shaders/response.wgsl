// Scene light to display colour: exposure, glow, the pilot's eyesight, then film.
struct Finish {
  pilot: vec4f,
  since: f32,
  pad: f32,
  inverse_display: vec2f,
}
@group(0) @binding(1) var film_sampler: sampler;
@group(0) @binding(2) var scene: texture_2d<f32>;
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(4) var film: texture_3d<f32>;
@group(0) @binding(5) var<uniform> meter: vec4f;
@group(0) @binding(6) var<uniform> finish: Finish;

const GLOW = 0.075;
// Keep in step with film.rs.
const DARKEST = -10.0;
const BRIGHTEST = 6.0;

// The world and the close cockpit use the same exposure, pilot and film.
fn develop_light(incident: vec3f, uv: vec2f, ndc: vec2f) -> vec3f {
  var light = incident;
  light *= meter.z;
  light += textureSampleLevel(glow, film_sampler, uv, 0.0).rgb * GLOW;
  // Less red and more blue, by how much warmer than white the eye finds the snow: see meter.wgsl.
  light *= exp2(meter.w * vec3f(-0.50, 0.0, 0.40));
  light = eyesight(light, ndc, finish.pilot);
  let size = f32(textureDimensions(film).x);
  let at = (log2(max(light, vec3f(1e-5))) - DARKEST) / (BRIGHTEST - DARKEST);
  return textureSampleLevel(film, film_sampler, (clamp(at, vec3f(0.0), vec3f(1.0)) * (size - 1.0) + 0.5) / size, 0.0).rgb;
}
