// The paint map: shade, worn earth and mown grass around the eye, drawn from above when the eye has
// moved far enough. x is east and y is north; every mark keeps whichever is stronger, old or new.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) at: vec2f,
  @location(1) @interpolate(flat) kind: u32,
  @location(2) @interpolate(flat) shape: vec4f,
}

const ROUND_TREE = 0u;
const POINTED_TREE = 1u;
const HOUSE = 2u;
const LANE = 3u;
const LAWN = 4u;
const KEPT = 5u;
const PAVED = 6u;
const BUSH = 7u;
const WALK = 8u;
const FOOTING = 9u;
// How far from a wall its foot is still darker, in half widths of the map: 3 m.
const NEAR_WALL = 0.00366;

// The first row of a texture is its top, and the first row of the map is its south.
fn on_map(q: vec2f) -> vec4f { return vec4f(q.x, -q.y, 0.0, 1.0); }

// Both ends are in half widths of the map from its centre. `size` holds half widths.
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) ends: vec4f, @location(1) size: vec4f, @location(2) kind: u32) -> V {
  if (kind == PAVED) {
    var three = array(ends.xy, ends.zw, size.xy);
    return V(select(vec4f(2.0, 2.0, 0.0, 1.0), on_map(three[i % 3u]), i < 3u), vec2f(0.0), kind, size);
  }
  let start = ends.xy;
  let along = ends.zw - ends.xy;
  let far = length(along);
  let dir = select(vec2f(1.0, 0.0), along / max(far, 1e-9), far > 1e-9);
  let side = vec2f(-dir.y, dir.x);
  var corners = array(vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0));
  let corner = corners[i % 6u];
  if (kind == HOUSE) {
    // The footprint swept along its shadow: each side of the box throws one parallelogram, and the
    // footprint itself makes the fifth. size: half length, half depth, sine and cosine of the heading.
    if (i >= 30u) { return V(vec4f(2.0, 2.0, 0.0, 1.0), vec2f(0.0), kind, size); }
    let ahead = vec2f(size.z, size.w);
    let right = vec2f(size.w, -size.z);
    let face = i / 6u;
    var a = vec2f(corner.x * 2.0 - 1.0, corner.y);
    var swept = 0.0;
    if (face > 0u) {
      swept = corner.x;
      let k = corner.y;
      var rims = array(vec2f(k, 1.0), vec2f(k, -1.0), vec2f(1.0, k), vec2f(-1.0, k));
      a = rims[face - 1u];
    }
    let q = start + right * a.x * size.x + ahead * a.y * size.y + along * swept;
    return V(on_map(q), vec2f(0.0), kind, size);
  }
  if (i >= 6u) { return V(vec4f(2.0, 2.0, 0.0, 1.0), vec2f(0.0), kind, size); }
  if (kind == FOOTING) {
    let local = vec2f(corner.x * 2.0 - 1.0, corner.y) * (size.xy + NEAR_WALL);
    return V(on_map(start + vec2f(size.w, -size.z) * local.x + vec2f(size.z, size.w) * local.y), local, kind, size);
  }
  // Extend past both ends for trees and bushes too so their contact shadow wraps completely under the base.
  let round_ends = size.x * select(1.0, 1.15, kind == ROUND_TREE || kind == POINTED_TREE || kind == BUSH);
  let x = mix(-round_ends, far + round_ends, corner.x);
  let q = start + dir * x + side * corner.y * round_ends;
  return V(on_map(q), vec2f(x, corner.y * round_ends), kind, vec4f(size.x, far, size.yz));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let half = in.shape.x;
  let far = max(in.shape.y, 1e-9);
  switch (in.kind) {
    case ROUND_TREE: {
      let r_foot = length(in.at);
      // Base contact shadow right around the trunk and soft canopy occlusion underneath.
      let root_ao = smoothstep(half * 0.62, half * 0.08, r_foot) * 0.74;
      let canopy_ao = smoothstep(half * 1.15, half * 0.25, r_foot) * 0.38;
      // Trunk shadow wide enough to hold cleanly across texels and connect into the crown shadow.
      let stem_w = max(half * 0.16, 0.0014);
      let stem = smoothstep(stem_w, stem_w * 0.35, abs(in.at.y)) * smoothstep(-stem_w, 0.0, in.at.x) * smoothstep(far * 0.65, far * 0.35, in.at.x) * 0.75;
      let c = vec2f((in.at.x / far - 0.58) / 0.44, in.at.y / half);
      let crown = smoothstep(1.0, 0.65, length(c));
      let litter = smoothstep(half * 0.72, half * 0.12, r_foot) * 0.34;
      return vec4f(max(max(crown, stem), max(root_ao, canopy_ao)) * in.shape.z, litter, 0.0, 0.0);
    }
    case POINTED_TREE: {
      let r_foot = length(in.at);
      // Deep contact pool directly under the low spruce skirt, seamlessly joined to the pointed cast shadow.
      let skirt_ao = smoothstep(half * 1.05, half * 0.18, r_foot) * 0.88;
      let t = in.at.x / far;
      // Boughs stand out from the stem in whorls, longer and shorter, and the light comes through between them: the edge
      // of a spruce's shade is ragged, and the farther from its foot, the softer.
      let own = fract(in.shape.x * 9371.0 + in.shape.y * 5113.0) * 40.0;
      let whorl = t * 9.0 + own + sign(in.at.y) * 0.27;
      let uneven = fract(sin(floor(whorl) * 12.9898 + sign(in.at.y) * 4.1 + own) * 43758.547);
      let reach = (1.0 - t) * (0.60 + 0.30 * uneven + 0.22 * (1.0 - fract(whorl))) + 0.03;
      let edge = 0.14 + 0.20 * t;
      let cone = smoothstep(-0.5 * edge, edge, reach - abs(in.at.y) / half) * (1.0 - 0.34 * t)
               * smoothstep(-half * 0.5, 0.0, in.at.x) * smoothstep(1.04, 0.86, t);
      let duff = smoothstep(half * 0.88, half * 0.18, r_foot) * 0.36;
      return vec4f(max(cone, skirt_ao) * in.shape.z, duff, 0.0, 0.0);
    }
    case BUSH: {
      let r_foot = length(in.at);
      // Full base contact shadow covering both the sunward and leeward sides of the bush, plus short cast shade.
      let base_ao = smoothstep(half * 1.08, half * 0.16, r_foot) * 0.90;
      let c = vec2f((in.at.x / far - 0.42) / 0.62, in.at.y / max(half * 0.95, 1e-6));
      let thrown = smoothstep(1.0, 0.45, length(c)) * smoothstep(-half * 0.6, 0.0, in.at.x);
      let duff = smoothstep(half * 0.82, half * 0.15, r_foot) * 0.34;
      return vec4f(max(base_ao, thrown) * in.shape.z, duff, 0.0, 0.0);
    }
    case WALK: {
      // Worn gravel centre, mown edges, and the same mask that keeps
      // grass and stones off driveways. The map follows the terrain.
      let d = length(vec2f(max(max(-in.at.x,in.at.x-far),0.),in.at.y))/half;
      let gravel = 1.-smoothstep(0.37,0.79,d);
      return vec4f(0.,gravel,1.-smoothstep(0.73,1.,d),1.-smoothstep(0.51,0.92,d));
    }
    case LANE: {
      let d = length(vec2f(max(max(-in.at.x, in.at.x - far), 0.0), in.at.y));
      return vec4f(0.0, smoothstep(1.0, 0.45, d / half), 0.0, 0.0);
    }
    case LAWN: {
      let d = length(vec2f(max(max(-in.at.x, in.at.x - far), 0.0), in.at.y));
      return vec4f(0.0, 0.0, smoothstep(1.0, 0.6, d / half), 0.0);
    }
    case FOOTING: {
      let d = length(max(abs(in.at) - in.shape.xy, vec2f(0.0))) / NEAR_WALL;
      let open = 1.0 - saturate(d);
      return vec4f(0.62 * open * open, 0.0, 0.0, 0.0);
    }
    case KEPT, PAVED: { return vec4f(0.0, 0.0, 0.0, 1.0); }
    default: { return vec4f(0.85, 0.0, 0.0, 1.0); }
  }
}
