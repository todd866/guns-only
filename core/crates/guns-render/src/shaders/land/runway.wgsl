// Paved runways, each one flat sheet: worked out across and along it, so that paint is sharp from any height.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // Metres right of the middle, and along from the first threshold.
  @location(1) at: vec2f,
  @location(2) @interpolate(flat) size: vec3f,   // length, half width, closed
  @location(3) @interpolate(flat) first: vec3u,
  @location(4) @interpolate(flat) second: vec3u,
  @location(5) @interpolate(flat) short: vec2f,
}

const SHOULDER = 7.0;
// The earth curves under a long runway seen from far off, so it is drawn in pieces.
const PIECES = 8u;

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) lie: vec4f, @location(2) names: vec4u, @location(3) others: vec4u, @location(4) short: vec2f) -> V {
  var corners = array(vec2f(-1.0, 0.0), vec2f(-1.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 0.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0));
  let c = corners[i % 6u];
  let along = (f32(i / 6u) + c.y) / f32(PIECES) * at.w;
  let across = c.x * (lie.z + SHOULDER);
  var p = at.xyz + vec3f(lie.x * along + lie.y * across, 0.0, lie.y * along - lie.x * across);
  p.y -= fallen(p.xz);
  var clip = frame.view_proj * vec4f(p, 1.0);
  clip.z *= 1.0 + 0.0016 + 0.006 * smoothstep(1500.0, 9000.0, length(p));
  return V(clip, p, vec2f(across, along), vec3f(at.w, lie.z, lie.w), names.xyz, others.xyz, short);
}

fn band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }
fn thin(v: f32, half: f32, soft: f32) -> f32 { return band(v, 0.0, half, soft) * min(1.0, 2.0 * half / soft); }

// Figures 18 m tall and 6 m wide out of seven bars, as they are painted. q is metres from the middle of the
// figure, x right and y up, as the pilot landing over it sees it.
fn figure(which: u32, q: vec2f, soft: vec2f) -> f32 {
  if (which > 11u) { return 0.0; }
  var bars = array(119u, 36u, 93u, 109u, 46u, 107u, 123u, 37u, 127u, 111u, 82u, 0u);
  if (which == 1u) { return band(q.x, 0.0, 0.75, soft.x) * band(q.y, 0.0, 9.0, soft.y); }
  if (which == 11u) {
    // R: a stem, a bowl and a leg.
    let stem = band(q.x, -2.25, 0.75, soft.x) * band(q.y, 0.0, 9.0, soft.y);
    let bowl = max(max(band(q.y, 8.25, 0.75, soft.y), band(q.y, 0.75, 0.75, soft.y)) * band(q.x, 0.0, 3.0, soft.x), band(q.x, 2.25, 0.75, soft.x) * band(q.y, 4.5, 4.5, soft.y));
    let leg = band(q.x, 0.4 - q.y * 0.26, 0.8, soft.x) * band(q.y, -4.5, 4.5, soft.y);
    return max(max(stem, bowl), leg);
  }
  let b = bars[which];
  var on = 0.0;
  let level = band(q.x, 0.0, 3.0, soft.x);
  if ((b & 1u) != 0u) { on = max(on, level * band(q.y, 8.25, 0.75, soft.y)); }
  if ((b & 8u) != 0u) { on = max(on, level * band(q.y, 0.0, 0.75, soft.y)); }
  if ((b & 64u) != 0u) { on = max(on, level * band(q.y, -8.25, 0.75, soft.y)); }
  let upper = band(q.y, 4.5, 4.5, soft.y);
  let lower = band(q.y, -4.5, 4.5, soft.y);
  if ((b & 2u) != 0u) { on = max(on, upper * band(q.x, -2.25, 0.75, soft.x)); }
  if ((b & 4u) != 0u) { on = max(on, upper * band(q.x, 2.25, 0.75, soft.x)); }
  if ((b & 16u) != 0u) { on = max(on, lower * band(q.x, -2.25, 0.75, soft.x)); }
  if ((b & 32u) != 0u) { on = max(on, lower * band(q.x, 2.25, 0.75, soft.x)); }
  return on;
}

// The paint of one end. q is across, right as landed, and metres past that end's threshold.
fn end_paint(q: vec2f, half: f32, length: f32, name: vec3u, soft: vec2f) -> f32 {
  let ax = abs(q.x);
  // Threshold bars: more of them on a wider runway.
  var white = band(q.y, 29.0, 22.5, soft.y) * step(1.4, ax) * step(ax, half - 2.0) * band(fract((ax - 1.4) / 3.5) * 3.5, 0.875, 0.875, soft.x);
  let small = select(1.0, 0.62, half < 14.0);
  let y = (q.y - 74.0) / small;
  if (abs(y) < 12.0) {
    let one = name.x > 9u;
    let k = vec2f(q.x / small, y);
    let s = soft / small;
    white = max(white, select(max(figure(name.x, k + vec2f(4.2, 0.0), s), figure(name.y, k - vec2f(4.2, 0.0), s)), figure(name.y, k, s), one));
  }
  if (name.z < 12u) { white = max(white, figure(name.z, vec2f(q.x, q.y - 46.0 - 58.0), soft)); }
  if (length > 1500.0) {
    let aim = 310.0;
    white = max(white, band(q.y, aim + 22.5, 22.5, soft.y) * band(ax, half * 0.42 + 1.0, 3.0 + half * 0.05, soft.x));
    for (var k = 1; k <= 6; k++) {
      if (k == 2) { continue; }
      let bars = select(select(1.0, 2.0, k < 5), 3.0, k == 1);
      let inside = (ax - (half * 0.42 - 2.0)) / 3.0;
      white = max(white, band(q.y, f32(k) * 152.4 + 11.0, 11.0, soft.y) * step(0.0, inside) * step(inside, bars) * band(fract(inside) * 3.0, 0.9, 0.9, soft.x));
    }
  }
  return white;
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let place = place_of(in.p);
  let soft = max(vec2f(length(vec2f(dpdx(in.at.x), dpdy(in.at.x))), length(vec2f(dpdx(in.at.y), dpdy(in.at.y)))), vec2f(0.03));
  let across = max(fwidth(in.p.xz), vec2f(0.03));
  let wide = max(length(dpdx(in.p.xz)), length(dpdy(in.p.xz)));
  let stain = textureSampleLevel(strokes, repeats, vec2f(in.at.x / 9.0, in.at.y / 110.0), log2(max(wide * 12.0, 1.0))).rg;
  let patchy = textureSampleLevel(strokes, repeats, place / 260.0, log2(max(wide * 2.0, 1.0))).r;
  let length = in.size.x;
  let half = in.size.y;
  let closed = in.size.z > 0.5;
  let ax = abs(in.at.x);
  var c = mix(vec3f(0.078, 0.078, 0.077), vec3f(0.128, 0.125, 0.117), stain.g * 0.5 + patchy * 0.5);
  if (closed) { c = mix(c, vec3f(0.165, 0.160, 0.145), 0.6); }
  // Old joints, sealed with tar.
  c *= 1.0 - 0.25 * smoothstep(5.0, 1.5, soft.x) * max(thin(fract(in.at.x / 7.6) * 7.6 - 3.8, 0.05, soft.x), thin(fract(in.at.y / 30.0) * 30.0 - 15.0, 0.06, soft.y));
  let on_runway = band(ax, 0.0, half, soft.x);
  let ends = vec2f(in.at.y - in.short.x, length - in.short.y - in.at.y);
  let from_end = min(ends.x, ends.y);
  var white = 0.0;
  if (!closed) {
    white = band(ax, half - 0.9, 0.45, soft.x);
    white = max(white, thin(in.at.x, 0.45, soft.x) * band(fract(in.at.y / 61.0) * 61.0, 18.3, 18.3, soft.y) * step(100.0, from_end));
    if (ends.x < 1100.0) { white = max(white, end_paint(vec2f(in.at.x, ends.x), half, length, in.first, soft)); }
    if (ends.y < 1100.0) { white = max(white, end_paint(vec2f(-in.at.x, ends.y), half, length, in.second, soft)); }
    // Before a threshold that stands back from the end: a bar, and no paint but arrows.
    if (from_end < 0.0) { white = max(band(from_end, -1.5, 1.5, soft.y), thin(in.at.x, 0.45, soft.x) * step(fract(-from_end / 61.0), 0.6)); }
    let rubber = 0.60 * smoothstep(10.0, 3.0, ax) * smoothstep(950.0, 450.0, from_end) * smoothstep(120.0, 330.0, from_end);
    c = mix(c, vec3f(0.040), rubber * (0.6 + 0.4 * stain.r));
    white *= 1.0 - rubber * 0.5;
  }
  c = mix(c, vec3f(0.62, 0.62, 0.58), white * on_runway * (0.62 + 0.35 * stain.r));
  if (closed) {
    // A yellow cross at each end and every 300 m, 18 m long.
    let y = abs(fract((in.at.y - 45.0) / 300.0 + 0.5) - 0.5) * 300.0;
    let q = vec2f(ax, y);
    let cross = band((q.x - q.y) * 0.7071, 0.0, 1.5, max(soft.x, soft.y)) * step(max(q.x, q.y), 9.0);
    c = mix(c, vec3f(0.60, 0.40, 0.05), cross);
  }
  // Shoulders, older and paler.
  c = mix(vec3f(0.150, 0.145, 0.132) * (0.8 + 0.4 * patchy), c, on_runway);
  let a = band(ax, 0.0, half + SHOULDER - 0.6, max(soft.x, 0.8)) * step(0.0, in.at.y) * step(in.at.y, length);

  // Wind across the paving. Two different scales break up the ends of each tongue
  // of snow. The long rubber stains belong to the asphalt alone.
  var bank = 0.;
  if (land.look.w > 0.) {
    let wind = vec2f(in.at.x+0.32*in.at.y,in.at.y-0.32*in.at.x);
    let coarse = textureSampleLevel(strokes,repeats,wind/vec2f(48.,19.),log2(max(wide*18.,1.))).rg;
    let fine = textureSampleLevel(strokes,repeats,(wind.yx+coarse)/vec2f(7.,23.),log2(max(wide*44.,1.))).rg;
    let drift = smoothstep(0.52,0.72,0.56*coarse.g+0.32*fine.r+0.12*patchy);
    var cover = mix(0.95,0.09+0.42*drift,on_runway);
    if (closed) {
      // The plough follows both lanes through the run-out. Its low ridge is outside
      // the wall, leaving the full lane on the flat, firm runway sheet.
      let race = smoothstep(425.,490.,in.at.y)*(1.-smoothstep(1110.,1210.,in.at.y));
      let edge = ax-11.85+(coarse.r-0.5)*1.3+(fine.g-0.5)*0.45;
      let beyond = smoothstep(-0.74,0.53,edge);
      bank = race*land.look.w*(1.-smoothstep(0.,0.72+0.38*fine.r,abs(edge)));
      c *= 1.-0.49*race*land.look.w*(1.-beyond);
      cover = mix(cover,mix(0.015+0.16*drift,0.94,beyond),race);
      cover = max(cover,bank);
    }
    c = mix(c,SNOW*(0.84+0.12*fine.g),land.look.w*cover);
  }

  var up = vec3f(0.0, 1.0, 0.0);
  var direct = frame.sun.y;
  if (HAS_RC && closed) {
    let lane = rc_pavement((frame.eye.xz - RC_START) + in.p.xz, soft, across, wide, stain, patchy, vec4f(c, white));
    c = lane.rgb;
    white = lane.paint;
    up = normalize(vec3f(lane.slope.x,1.,lane.slope.y));
    direct = max(dot(frame.sun.xyz,up),0.);
  }
  if (bank > 0.) {
    up = normalize(vec3f(-sign(in.at.x)*bank*0.52,1.,0.));
    direct = max(0.,dot(frame.sun.xyz,up));
    c *= 1.-0.18*bank;
  }
  let o = outlook(place);
  let height = in.p.y + frame.eye.y + fallen(in.p.xz);
  let lit = past_hills(o, height) * jet_shadow(in.p);
  let sun = open_sun_light(in.p);
  var color = c * (sun * lit * direct + sky_light(up) * o.sky);
  // The runway covers the ground mesh. Receive both drivers' dipped beams
  // here too, with the same return from reflective paint as the approach road.
  color += c * (1.0 + 0.75 * white * on_runway) * headlamps(in.p);
  if (closed) { color += c * strip_light(in.p,up); }
  color = misty(color, in.p, place, height, o, sun, lit);
  return vec4f(through_air(color, in.p), a);
}
