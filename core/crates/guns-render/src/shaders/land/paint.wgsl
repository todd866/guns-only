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
  let round_ends = select(0.0, size.x, kind >= LANE);
  let x = mix(-round_ends, far + round_ends, corner.x);
  let q = start + dir * x + side * corner.y * size.x;
  return V(on_map(q), vec2f(x, corner.y * size.x), kind, vec4f(size.x, far, size.yz));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let half = in.shape.x;
  let far = max(in.shape.y, 1e-9);
  switch (in.kind) {
    case ROUND_TREE: {
      // The crown's shade, and a thin one for the stem.
      let c = vec2f((in.at.x / far - 0.62) / 0.40, in.at.y / half);
      let stem = step(abs(in.at.y), half * 0.09) * step(in.at.x, far * 0.4);
      return vec4f(max(smoothstep(1.0, 0.75, length(c)), stem) * in.shape.z, 0.0, 0.0, 0.0);
    }
    case POINTED_TREE: {
      let t = in.at.x / far;
      return vec4f(smoothstep(0.0, 0.15, (1.0 - t) - abs(in.at.y) / half) * smoothstep(0.0, 0.08, t) * in.shape.z, 0.0, 0.0, 0.0);
    }
    case LANE: {
      let d = length(vec2f(max(max(-in.at.x, in.at.x - far), 0.0), in.at.y));
      return vec4f(0.0, smoothstep(1.0, 0.45, d / half), 0.0, 0.0);
    }
    case LAWN: {
      let d = length(vec2f(max(max(-in.at.x, in.at.x - far), 0.0), in.at.y));
      return vec4f(0.0, 0.0, smoothstep(1.0, 0.6, d / half), 0.0);
    }
    case KEPT, PAVED: { return vec4f(0.0, 0.0, 0.0, 1.0); }
    default: { return vec4f(0.85, 0.0, 0.0, 1.0); }
  }
}
