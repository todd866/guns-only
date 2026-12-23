// Roads, railways, taxiways, car parks and aprons: thin sheets on the ground. See made.rs.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // Metres across to the right of the middle, and along.
  @location(1) at: vec2f,
  @location(2) @interpolate(flat) look: u32,
  @location(3) @interpolate(flat) half_width: f32,
  // Share of its drawn width that a road too thin to draw really fills. Then 1 where paint is allowed.
  @location(4) fill: f32,
  @location(5) climb: vec2f,
}

const TWO_WAY = 0u; const ONE_WAY = 1u; const STREET = 2u; const TAXIWAY = 3u; const GRAVEL = 4u; const TRACK = 5u;
const RAIL = 6u; const CAR_PARK = 7u; const APRON = 8u; const DRIVE = 9u; const GRAVEL_STRIP = 10u; const GRASS_STRIP = 11u; const LINE = 12u; const HOLD = 13u;

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4i, @location(1) side: vec2f, @location(2) kept: vec2u, @location(3) origin: vec4f) -> V {
  var p = vec3f(at.xyz) / 16.0 + origin.xyz;
  let half_width = f32(kept.x) * 0.25;
  let away = length(p);
  let pixel = away * 2.0 * frame.lens.y * frame.size.w;
  let drawn = select(max(half_width, 0.75 * pixel), 0.0, half_width == 0.0);
  let across = side * 127.0 / 63.0 * drawn;
  p = vec3f(p.x + across.x, p.y - fallen(p.xz), p.z + across.y);
  var clip = frame.view_proj * vec4f(p, 1.0);
  // A hair nearer than it is, and more where the land under it is drawn more coarsely.
  clip.z *= 1.0 + 0.0012 + 0.006 * smoothstep(1500.0, 9000.0, away);
  let hand = select(-1.0, 1.0, (i & 1u) == 1u);
  let climb = undone(textureSampleLevel(near_land, blended, place_of(p) / (2.0 * NEAR_HALF) + 0.5, 0.0).xy);
  return V(clip, p, vec2f(hand * drawn, f32(at.w) * 0.25), kept.y, half_width, select(half_width / max(drawn, 1e-3), 1.0, half_width == 0.0), climb);
}

// 1 on a line `half` metres to each side of `middle`.
fn stripe(v: f32, middle: f32, half: f32, soft: f32) -> f32 {
  return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0) * min(1.0, 2.0 * half / soft);
}
fn dash(v: f32, long: f32, every: f32, soft: f32) -> f32 {
  let near = clamp((long * 0.5 - abs(fract(v / every) * every - long * 0.5)) / soft + 0.5, 0.0, 1.0);
  return mix(near, long / every, clamp(soft / every, 0.0, 1.0));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let look = in.look & 127u;
  let painted = (in.look & 128u) == 0u;
  let place = place_of(in.p);
  let sx = max(length(vec2f(dpdx(in.at.x), dpdy(in.at.x))), 0.02);
  let sy = max(length(vec2f(dpdx(in.at.y), dpdy(in.at.y))), 0.02);
  let wide = max(length(dpdx(in.p.xz)), length(dpdy(in.p.xz)));
  let grain = textureSampleLevel(strokes, repeats, place / 23.0, log2(max(wide * 22.0, 1.0))).rg;
  let patchy = textureSampleLevel(strokes, repeats, place.yx / 190.0, log2(max(wide * 2.7, 1.0))).rg;
  let x = in.at.x;
  let ax = abs(x);
  let w = in.half_width;
  var c = vec3f(0.0);
  var a = 1.0;
  switch (look) {
    case TWO_WAY, ONE_WAY, STREET, DRIVE: {
      c = mix(vec3f(0.092, 0.088, 0.082), vec3f(0.155, 0.147, 0.134), patchy.r * 0.55 + grain.g * 0.45);
      if (look == STREET || look == DRIVE) { c = c * 1.12 + 0.012; }
      // Tyres darken the middle of each lane.
      let lanes = max(round((2.0 * w - 2.0) / 3.65), 1.0);
      let shoulder = clamp((2.0 * w - lanes * 3.65) * 0.5, 0.25, 2.4);
      let lane = (x + w - shoulder) / 3.65;
      if (look != DRIVE) { c *= 1.0 - 0.14 * smoothstep(0.5, 0.0, abs(fract(lane) - 0.5) * 2.0) * smoothstep(3.0, 0.8, sx); }
      if (painted && sx < 4.0 && (look == TWO_WAY || look == ONE_WAY)) {
        var white = stripe(ax, w - shoulder + 0.1, 0.08, sx);
        let nearest = round(lane);
        let inner = nearest > 0.5 && nearest < lanes - 0.5;
        let middle = look == TWO_WAY && abs(nearest * 2.0 - lanes) < 0.6;
        if (inner && !middle) { white = max(white, stripe((lane - nearest) * 3.65, 0.0, 0.07, sx) * dash(in.at.y, 3.0, 12.0, sy)); }
        c = mix(c, vec3f(0.58, 0.57, 0.53), white * 0.85);
        var yellow = 0.0;
        if (look == TWO_WAY) { yellow = max(stripe(x, -0.14, 0.06, sx), stripe(x, 0.14, 0.06, sx)); }
        else { yellow = stripe(x, -(w - shoulder + 0.1), 0.08, sx); }
        c = mix(c, vec3f(0.52, 0.34, 0.05), yellow * 0.85);
      }
      if (look == STREET) {
        // Kerb and footway.
        c = mix(c, vec3f(0.235, 0.228, 0.212), clamp((ax - (w - 1.3)) / max(sx, 0.1) + 0.5, 0.0, 1.0) * 0.8);
      }
      a = clamp((w - ax) / max(sx, 0.15) + 0.5, 0.0, 1.0);
    }
    case TAXIWAY, APRON: {
      let joint = max(stripe(fract(place.x / 7.5) * 7.5, 3.75, 0.05, wide), stripe(fract(place.y / 7.5) * 7.5, 3.75, 0.05, wide));
      let slab = chance(mixed(vec2i(floor(place / 7.5)), 9u));
      c = vec3f(0.265, 0.256, 0.235) * (0.80 + 0.22 * grain.r + 0.12 * patchy.g + 0.10 * slab) * (1.0 - 0.40 * joint * smoothstep(3.5, 1.2, wide));
      if (look == TAXIWAY) {
        // Edge stripes, and the paved shoulder beyond them darker.
        var yellow = stripe(x, 0.0, 0.10, sx);
        if (painted) {
          c = mix(c, vec3f(0.115, 0.113, 0.108), clamp((ax - (w - 3.2)) / max(sx, 0.1) + 0.5, 0.0, 1.0));
          yellow = max(yellow, max(stripe(ax, w - 3.4, 0.08, sx), stripe(ax, w - 3.1, 0.08, sx)));
        }
        // Black beside it, so that it shows on pale concrete.
        c = mix(c, vec3f(0.035), stripe(x, 0.0, 0.26, sx) * 0.7 * smoothstep(1.0, 0.3, sx));
        c = mix(c, vec3f(0.60, 0.40, 0.05), yellow * 0.88);
        a = clamp((w - ax) / max(sx, 0.2) + 0.5, 0.0, 1.0);
      } else {
        // Oil where aircraft stand.
        c *= 1.0 - 0.35 * smoothstep(0.62, 0.80, patchy.r);
      }
    }
    case LINE: {
      let yellow = stripe(x, 0.0, 0.10, sx) * 0.88;
      let black = stripe(x, 0.0, 0.26, sx) * 0.7 * smoothstep(1.0, 0.3, sx);
      a = max(yellow, black);
      c = mix(vec3f(0.035), vec3f(0.60, 0.40, 0.05), yellow / max(a, 0.01));
    }
    case HOLD: {
      // Solid on the side one waits on.
      let broken = dash(in.at.y, 0.9, 1.8, sy);
      let yellow = max(max(stripe(x, -0.68, 0.15, sx), stripe(x, -0.23, 0.15, sx)), max(stripe(x, 0.23, 0.15, sx), stripe(x, 0.68, 0.15, sx)) * broken);
      c = mix(vec3f(0.030), vec3f(0.62, 0.42, 0.05), yellow);
      a = 0.92 * clamp((w - ax) / max(sx, 0.05) + 0.5, 0.0, 1.0);
    }
    case GRAVEL, GRAVEL_STRIP: {
      let rut = smoothstep(0.55, 0.0, abs(ax - select(w * 0.45, 2.2, look == GRAVEL_STRIP)));
      c = mix(vec3f(0.225, 0.205, 0.172), vec3f(0.330, 0.305, 0.262), grain.r * 0.5 + patchy.r * 0.5) * (1.0 + 0.10 * rut);
      a = clamp((w - ax - (grain.g - 0.4) * 1.5) / max(sx, 0.7) + 0.5, 0.0, 1.0);
    }
    case TRACK: {
      let rut = stripe(ax, 0.85, 0.42, max(sx, 0.25));
      let worn = clamp((w - ax - (grain.g - 0.4) * 1.2) / max(sx, 0.9) + 0.5, 0.0, 1.0);
      c = mix(vec3f(0.185, 0.150, 0.108), vec3f(0.270, 0.225, 0.160), grain.r * 0.6 + patchy.g * 0.4);
      a = worn * mix(0.55, 1.0, rut) * mix(1.0, 0.8, clamp(sx * 0.5, 0.0, 1.0));
    }
    case RAIL: {
      let bed = clamp((w - 0.2 - ax - (grain.g - 0.5) * 0.5) / max(sx, 0.35) + 0.5, 0.0, 1.0);
      c = vec3f(0.165, 0.150, 0.138) * (0.7 + 0.6 * grain.r);
      let tie = stripe(fract(in.at.y / 0.6) * 0.6, 0.3, 0.12, sy) * stripe(ax, 0.0, 1.3, sx);
      c = mix(c, vec3f(0.085, 0.066, 0.052), tie * 0.8);
      c = mix(c, vec3f(0.36, 0.33, 0.31), stripe(ax, 0.75, 0.045, sx));
      a = bed;
    }
    case CAR_PARK: {
      c = mix(vec3f(0.098, 0.094, 0.088), vec3f(0.170, 0.161, 0.146), patchy.r * 0.6 + grain.g * 0.4);
      // Rows of cars, each a few pixels, and bays between.
      let q = vec2f(place.x * 0.999 - place.y * 0.012, place.y * 0.999 + place.x * 0.012);
      let row = fract(q.y / 17.5) * 17.5;
      let bay = floor(q.x / 2.75);
      let line = floor(q.y / 17.5);
      let rows = clamp(1.0 - abs(abs(row - 8.75) - 2.7) + 1.6, 0.0, 1.0);
      let which = chance(mixed(vec2i(vec2f(bay, line * 2.0 + step(8.75, row))), 77u));
      let far = smoothstep(4.0, 1.2, wide);
      // Close to, paint on the ground does not pass for a car.
      let real = smoothstep(0.16, 0.42, wide);
      let body = stripe(fract(q.x / 2.75) * 2.75, 1.375, 0.92, wide) * stripe(abs(row - 8.75), 2.7, 2.25, wide);
      let car = body * step(which, 0.45);
      let coat = fract(which * 37.0);
      var paint_color = mix(vec3f(0.05, 0.055, 0.065), vec3f(0.62, 0.62, 0.60), step(0.45, coat));
      if (coat > 0.93) { paint_color = vec3f(0.22, 0.045, 0.035); }
      if (coat < 0.16) { paint_color = vec3f(0.055, 0.10, 0.20); }
      c = mix(c, vec3f(0.50, 0.49, 0.46), stripe(fract(q.x / 2.75) * 2.75, 0.0, 0.06, wide) * rows * 0.7);
      c = mix(c, mix(vec3f(0.19, 0.19, 0.19), paint_color, far), car * mix(0.5, 1.0, far) * real);
    }
    default: {
      c = mix(vec3f(0.098, 0.128, 0.046), vec3f(0.215, 0.200, 0.092), patchy.r * 0.6 + grain.g * 0.4);
      a = clamp((w - ax) / max(sx, 2.0) + 0.5, 0.0, 1.0) * 0.8;
    }
  }
  a *= in.fill;

  if (land.look.w > 0.0) {
    // Ploughed, and packed by whatever drives on it: bare in the wheel tracks, white between them and at the edges.
    let driven = smoothstep(0.62, 0.30, grain.r * 0.5 + patchy.g * 0.5) * smoothstep(w, w * 0.55, ax);
    let kept = select(0.94 - 0.50 * driven, 0.96, look == TRACK || look == GRASS_STRIP || look == GRAVEL_STRIP);
    c = mix(c, SNOW * (0.80 + 0.14 * grain.g), land.look.w * kept);
  }
  let n = normalize(vec3f(-in.climb.x, 1.0, -in.climb.y));
  let o = outlook(place);
  let height = in.p.y + frame.eye.y + fallen(in.p.xz);
  let uv = (in.p.xz - land.paint.xy) * land.paint.z;
  let shade = 1.0 - textureSampleLevel(paint, blended, uv + 0.5, 0.0).r * smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
  let lit = past_hills(o, height) * shade * jet_shadow(in.p);
  let sun = open_sun_light(in.p);
  // The first snow does not lie on a road that is driven on.
  var color = c * (sun * lit * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * o.sky * mix(0.75, 1.0, shade));
  color = misty(color, in.p, place, height, o, sun, lit);
  return vec4f(through_air(color, in.p), a);
}
