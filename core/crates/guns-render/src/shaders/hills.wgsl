// The hills: what they hide from the sun, and how much sky a place on the ground sees. "Place" is east
// and north in metres from the middle of the map; p is relative to the eye. Goes before light.wgsl.

// Height the hills' shade reaches, kilometres to the hill, share of sky in view, valley floor.
@group(0) @binding(12) var near_shade: texture_2d<f32>;
// The same first two, then share of water.
@group(0) @binding(13) var far_shade: texture_2d<f32>;

const NEAR_HALF = 61440.0;
const FAR_HALF = 245760.0;

fn place_of(p: vec3f) -> vec2f { return p.xz + frame.eye.xz; }

// How far the curve of the earth has carried a point down. Nothing within 12 km, where the picture
// and the simulation have to agree.
fn fallen(p: vec2f) -> f32 {
  let d = max(length(p) - 12000.0, 0.0);
  return d * d / 12742000.0;
}

struct Outlook { shade: vec2f, sky: f32, floor: f32 }

fn outlook(place: vec2f) -> Outlook {
  if (all(abs(place) < vec2f(NEAR_HALF - 100.0))) {
    // Heights and shade belong to grid points, so half a texel along.
    let s = textureSampleLevel(near_shade, smooth_clamp, (place + NEAR_HALF) / (2.0 * NEAR_HALF) + 0.5 / 2048.0, 0.0);
    // Hardware filtering of half-float heights can round a high pass
    // to whole metres, cutting sawteeth across the sunlit snow. Gather
    // the four nodes at their shared corner and blend in f32. At low
    // elevations the sampler is already accurate to a few centimetres.
    if (s.x <= 96.) { return Outlook(s.xy, s.z, s.w); }
    let grid = (place + NEAR_HALF) * (2048. / (2. * NEAR_HALF));
    let nodes = textureGather(0, near_shade, smooth_clamp, (floor(grid) + 1.) / 2048.);
    let f = fract(grid);
    let rows = mix(nodes.wx, nodes.zy, f.x);
    let h = mix(rows.x, rows.y, f.y);
    return Outlook(vec2f(mix(s.x, h, smoothstep(96.,128.,s.x)), s.y), s.z, s.w);
  }
  let s = textureSampleLevel(far_shade, smooth_clamp, (place + FAR_HALF) / (2.0 * FAR_HALF) + 0.5 / 1024.0, 0.0);
  return Outlook(s.xy, 0.92, 300.0);
}

// Share of the sun that the hills let past to a height above sea level. The farther the hill, the
// softer the edge of its shade.
fn past_hills(o: Outlook, height: f32) -> f32 {
  let soft = 3.0 + o.shade.y * 5.0;
  return smoothstep(-soft, soft, height + 2.0 - o.shade.x);
}
