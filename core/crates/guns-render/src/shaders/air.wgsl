// The air, and what it does to light on the way through. Heights and distances here are kilometres
// over a round planet that touches sea level under the eye. Keep Air in step with atmosphere.rs.

struct Air {
  // Sunlight above the air, as the brightness of a white card facing it. w: the sun's angular radius.
  sun: vec4f,
  // Air molecules: rgb scattering per km at sea level, w how fast they thin with height, per km.
  molecules: vec4f,
  // Haze: x scattering and y total loss per km at sea level, z how fast it thins, per km, w how
  // strongly it throws light forward, 0..1.
  haze: vec4f,
  // rgb absorption per km in the heart of the ozone layer.
  ozone: vec4f,
  // rgb: how much faster than green each colour is lost, around the height of the eye.
  loss: vec4f,
  // rgb colour of the ground seen as a whole. w: share of the sky under cumulus.
  ground: vec4f,
}
@group(0) @binding(1) var<uniform> air: Air;

const PI = 3.14159265;
const PLANET = 6360.0;
const AIR_TOP = 90.0;
// How far the aerial perspective volume reaches.
const AIR_REACH = 128.0;

struct Medium { molecules: vec3f, haze: f32, loss: vec3f }

fn medium(h: f32) -> Medium {
  let molecules = air.molecules.rgb * exp(-h * air.molecules.w);
  let haze = exp(-h * air.haze.z);
  let ozone = air.ozone.rgb * max(0.0, 1.0 - abs(h - 25.0) / 15.0);
  return Medium(molecules, air.haze.x * haze, molecules + air.haze.y * haze + ozone);
}

// The formulas below are arranged so that the planet's radius cancels before it is squared: a
// metre of height is lost otherwise.

// Height at distance t along a ray that leaves height h with cosine mu from straight up.
fn height_along(h: f32, mu: f32, t: f32) -> f32 {
  let r = PLANET + h;
  let x = t * (2.0 * r * mu + t);
  return h + x / (r + sqrt(r * r + x));
}

fn to_space(h: f32, mu: f32) -> f32 {
  let b = (PLANET + h) * mu;
  return max(0.0, sqrt(max(0.0, b * b + (AIR_TOP - h) * (2.0 * PLANET + AIR_TOP + h))) - b);
}

// Distance to the ground, or -1 when the ray misses it.
fn to_ground(h: f32, mu: f32) -> f32 {
  let b = (PLANET + h) * mu;
  let q = b * b - h * (2.0 * PLANET + h);
  return select(-1.0, -b - sqrt(max(q, 0.0)), q >= 0.0 && mu < 0.0);
}

// Sine of the angle by which the horizon sits below level.
fn horizon_dip(h: f32) -> f32 {
  return sqrt(h * (2.0 * PLANET + h)) / (PLANET + h);
}

// Maps 0..1 onto the centres of the first and last of n texels.
fn to_texels(x: f32, n: f32) -> f32 { return (x * (n - 1.0) + 0.5) / n; }
fn from_texels(u: f32, n: f32) -> f32 { return clamp((u * n - 0.5) / (n - 1.0), 0.0, 1.0); }

// --- Transmittance: what is left of a beam that comes in from space. After Bruneton.

const TRANSMITTANCE_SIZE = vec2f(256.0, 64.0);

fn transmittance_uv(h: f32, mu: f32) -> vec2f {
  let span = sqrt(AIR_TOP * (2.0 * PLANET + AIR_TOP));
  let rho = sqrt(max(0.0, h * (2.0 * PLANET + h)));
  let near = AIR_TOP - h;
  let x = clamp((to_space(h, mu) - near) / (rho + span - near), 0.0, 1.0);
  return vec2f(to_texels(x, TRANSMITTANCE_SIZE.x), to_texels(rho / span, TRANSMITTANCE_SIZE.y));
}

// Share of the sun's light that reaches height h, whose sun stands at cosine mu from straight up.
// The disc slides behind the horizon rather than switching off.
fn sun_through_air(table: texture_2d<f32>, smooth_clamp: sampler, h: f32, mu: f32) -> vec3f {
  let up = mu + horizon_dip(h);
  let disc = smoothstep(-air.sun.w, air.sun.w, up);
  return textureSampleLevel(table, smooth_clamp, transmittance_uv(h, mu), 0.0).rgb * disc;
}

// --- The view of the sky: half a turn away from the sun across, zenith to nadir down, with most
// rows spent close to the horizon.

const SKY_VIEW_SIZE = vec2f(192.0, 108.0);

fn sky_view_uv(d: vec3f, h: f32) -> vec2f {
  let horizon = acos(clamp(-horizon_dip(h), -1.0, 1.0));
  let angle = acos(clamp(d.y, -1.0, 1.0));
  let above = 0.5 - 0.5 * sqrt(max(0.0, 1.0 - angle / horizon));
  let below = 0.5 + 0.5 * sqrt(max(0.0, (angle - horizon) / (PI - horizon)));
  // Each half keeps clear of the other's texels, so the horizon stays a clean line.
  let half_rows = SKY_VIEW_SIZE.y * 0.5;
  let v = select(0.5 + 0.5 * to_texels(below * 2.0 - 1.0, half_rows), 0.5 * to_texels(above * 2.0, half_rows), angle < horizon);
  let flat_d = d.xz / max(length(d.xz), 1e-5);
  let flat_sun = frame.sun.xz / max(length(frame.sun.xz), 1e-5);
  let u = sqrt(clamp(0.5 - 0.5 * dot(flat_d, flat_sun), 0.0, 1.0));
  return vec2f(to_texels(u, SKY_VIEW_SIZE.x), v);
}

// --- How the two kinds of particle throw light, by the cosine of the angle it turns through.

fn molecule_phase(mu: f32) -> f32 { return 3.0 / (16.0 * PI) * (1.0 + mu * mu); }

fn haze_phase(mu: f32) -> f32 {
  let g = air.haze.w;
  let k = 1.0 + g * g - 2.0 * g * mu;
  return 3.0 / (8.0 * PI) * (1.0 - g * g) * (1.0 + mu * mu) / ((2.0 + g * g) * k * sqrt(k));
}

// Eye height for the tables, kept inside the air.
fn eye_height() -> f32 { return clamp(frame.eye.w * 0.001, 0.001, AIR_TOP - 1.0); }
