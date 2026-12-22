// Runway, taxiway and apron, worked out in runway coordinates: x across, to the right of the landing
// direction, and z along from the threshold, metres. Keep the rectangles in step with places.rs.

const RUNWAY_LENGTH = 2800.0;

fn on_runway(p: vec3f) -> vec2f {
  let d = p.xz - land.runway.xy;
  return vec2f(d.x * land.runway.w - d.y * land.runway.z, d.x * land.runway.z + d.y * land.runway.w);
}

fn band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }
fn slab(at: vec2f, middle: vec2f, half: vec2f, soft: vec2f) -> f32 {
  return band(at.x, middle.x, half.x, soft.x) * band(at.y, middle.y, half.y, soft.y);
}

// Colour, and in a how much of the pixel is paved.
fn pavement(at: vec2f, soft: vec2f, place: vec2f) -> vec4f {
  if (at.x < -30.0 || at.x > 262.0 || at.y < -10.0 || at.y > RUNWAY_LENGTH + 10.0) { return vec4f(0.0); }
  let stain = textureSampleLevel(strokes, repeats, place / 37.0, log2(max(soft.x * 14.0, 1.0))).rg;
  let patchy = textureSampleLevel(strokes, repeats, place / 260.0, log2(max(soft.x * 2.0, 1.0))).r;
  let ax = abs(at.x);
  let runway = slab(at, vec2f(0.0, 0.5 * RUNWAY_LENGTH), vec2f(22.5, 0.5 * RUNWAY_LENGTH), soft);
  let taxi = max(slab(at, vec2f(120.0, 1400.0), vec2f(9.0, 1400.0), soft),
    max(slab(at, vec2f(71.0, 12.0), vec2f(50.0, 11.0), soft), max(slab(at, vec2f(71.0, 720.0), vec2f(50.0, 9.0), soft), slab(at, vec2f(71.0, 2788.0), vec2f(50.0, 11.0), soft))));
  let stands = max(slab(at, vec2f(147.0, 1240.0), vec2f(20.0, 13.0), soft), max(slab(at, vec2f(147.0, 1330.0), vec2f(20.0, 13.0), soft), slab(at, vec2f(147.0, 1420.0), vec2f(20.0, 13.0), soft)));
  let apron = max(slab(at, vec2f(190.0, 720.0), vec2f(62.0, 240.0), soft), stands);

  var c = mix(vec3f(0.085, 0.085, 0.082), vec3f(0.125, 0.122, 0.112), stain.g * 0.6 + patchy * 0.4);
  // Concrete slabs with dark joints, 7.5 m apart.
  let joint = max(band(abs(fract(at.x / 7.5) - 0.5) * 7.5, 3.75, 0.06, soft.x), band(abs(fract(at.y / 7.5) - 0.5) * 7.5, 3.75, 0.06, soft.y));
  let slabs = floor(at / 7.5);
  let concrete = vec3f(0.27, 0.26, 0.235) * (0.86 + 0.2 * stain.r + 0.10 * chance(mixed(vec2i(slabs), 9u))) * (1.0 - 0.45 * joint);
  c = mix(c, concrete, max(taxi, apron) * (1.0 - runway));

  // Paint: edges, centre line 30 m on and 20 m off, threshold bars, aiming points, a yellow taxi line.
  let from_end = min(at.y, RUNWAY_LENGTH - at.y);
  var white = band(ax, 21.6, 0.45, soft.x);
  white = max(white, band(at.x, 0.0, 0.45, soft.x) * band(fract(at.y / 50.0) * 50.0, 15.0, 15.0, soft.y) * step(90.0, from_end));
  white = max(white, band(from_end, 21.0, 15.0, soft.y) * step(ax, 20.0) * step(3.0, ax) * band(fract(ax / 3.6) * 3.6, 1.8, 0.9, soft.x));
  white = max(white, band(from_end, 422.5, 22.5, soft.y) * band(ax, 13.0, 4.0, soft.x));
  white *= runway;
  c = mix(c, vec3f(0.62, 0.62, 0.58), white * (0.55 + 0.4 * stain.r));
  let rubber = 0.55 * smoothstep(9.0, 3.0, ax) * smoothstep(900.0, 450.0, from_end) * smoothstep(150.0, 400.0, from_end);
  c = mix(c, vec3f(0.045), rubber * runway * (1.0 - white));
  let yellow = max(band(at.x, 120.0, 0.12, soft.x), band(at.y, 720.0, 0.12, soft.y) * step(22.5, at.x) * step(at.x, 240.0)) * max(taxi, apron) * (1.0 - runway);
  c = mix(c, vec3f(0.55, 0.36, 0.05), yellow * 0.8);
  return vec4f(c, max(runway, max(taxi, apron)));
}
