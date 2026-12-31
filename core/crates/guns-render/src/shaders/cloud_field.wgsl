// Where a point is among the clouds. Keep Clouds in step with clouds.rs, and the numbers with
// cloud_field.rs.
struct Clouds {
  // The eye in the field's own axes, which are turned to the wind: metres along, metres across.
  // z: visible share of the cumulus and their shadows. w: counts pictures, for noise that differs from one to the next.
  eye: vec4f,
  // xy: cosine and sine of that turn. z: cover of high cirrus. w: height of the tallest top.
  turn: vec4f,
  // Pixels in the cloud layer, then the inverse.
  size: vec4f,
  // The eye now less the eye in the last picture, in world axes, with the clouds' drift taken off.
  moved: vec4f,
  // Eye-relative positions of the last picture to its clip space.
  last_view_proj: mat4x4f,
  // xy: which of each four pixels is traced this time. z: 1 when there is a last picture to use.
  turn_of: vec4f,
  // A blanket of cloud over everything: its base and its tops, metres above the sea. z: 1 when there is one.
  blanket: vec4f,
}

const CLOUD_TILE = 49152.0;
const CLOUD_FLOOR = 1440.0;
const CLOUD_CEILING = 5280.0;
const CLOUD_BASE = 1500.0;
// Distances in the hull run from minus this to this.
const CLOUD_REACH = 320.0;
// Light lost per metre in the heart of a cloud.
const CLOUD_LOSS = 0.05;

// Light lost per metre in the blanket: a wing tip is still seen from the seat, and nothing beyond it for long.
const BLANKET_LOSS = 0.022;

// World east and north, turned into the field's axes.
fn to_field(turn: vec4f, v: vec2f) -> vec2f {
  return vec2f(v.x * turn.x + v.y * turn.y, v.y * turn.x - v.x * turn.y);
}

// Texture coordinates of a point given as metres along, across and up.
fn field_uvw(q: vec3f) -> vec3f {
  return vec3f(q.xy / CLOUD_TILE, (q.z - CLOUD_FLOOR) / (CLOUD_CEILING - CLOUD_FLOOR));
}

// The shade table keeps 1 / (1 + depth / 8), which has room both for thin edges and for deep cores.
fn shade_depth(kept: f32) -> f32 { return 8.0 / max(kept, 0.004) - 8.0; }
