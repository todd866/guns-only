// The land: a grid of points lifted to the height of the ground, and what grows on it.

// 2 near the eye, 1 out to 9 km, 0 beyond. Each tier leaves out what would be too small to see, and
// its own detail has faded away by the distance at which the next takes over (patches.rs).
override TIER: i32 = 2;

struct V {
  @builtin(position) clip: vec4f,
  // Relative to the eye, after the fall of the earth's curve.
  @location(0) p: vec3f,
  @location(1) height: f32,
}

fn height_at(level: i32, node: vec2i) -> f32 {
  if (level < 4) {
    return f32(textureLoad(near_heights, clamp(node, vec2i(0), vec2i((4096 >> u32(level)) - 1)), level).r) * HEIGHT_STEP;
  }
  let l = level - 4;
  return f32(textureLoad(far_heights, clamp(node, vec2i(0), vec2i((1024 >> u32(l)) - 1)), l).r) * HEIGHT_STEP;
}

// Where the next coarser level puts this point: on one of its own, or halfway along one of its edges.
fn coarser_height(level: i32, node: vec2i) -> f32 {
  let odd = node & vec2i(1);
  // The far grid counts from its own corner, 384 points before the near one.
  let first = select(0, 384, level == 3);
  let a = (node + vec2i(-odd.x, odd.y)) / 2 + first;
  if (all(odd == vec2i(0))) { return height_at(level + 1, a); }
  let b = (node + vec2i(odd.x, -odd.y)) / 2 + first;
  return 0.5 * (height_at(level + 1, a) + height_at(level + 1, b));
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) corner: vec4f, @location(1) node: vec4f) -> V {
  var i = vec2i(i32(vi % 33u), i32(vi / 33u));
  var hem = 0.0;
  if (vi >= 1089u) {
    let k = i32(vi - 1089u);
    let j = k % 33;
    switch (k / 33) {
      case 0: { i = vec2i(j, 0); }
      case 1: { i = vec2i(j, 32); }
      case 2: { i = vec2i(0, j); }
      default: { i = vec2i(32, j); }
    }
    hem = 0.6;
  }
  let level = i32(corner.w);
  let at = corner.xy + vec2f(i) * corner.z;
  let here = vec2i(node.xy) + i;
  var h = height_at(level, here);
  let away = length(vec3f(at.x, h - frame.eye.y, at.y));
  let settled = clamp((away - node.z) / (node.w - node.z), 0.0, 1.0);
  if (settled > 0.0) { h = mix(h, coarser_height(level, here), settled); }
  h -= hem * corner.z;
  let p = vec3f(at.x, h - fallen(at) - frame.eye.y, at.y);
  return V(frame.view_proj * vec4f(p, 1.0), p, h);
}

struct Maps { climb: vec2f, forest: f32, field: f32, water: f32, gravel: f32, green: f32, bright: f32 }

fn maps(place: vec2f, dx: vec2f, dy: vec2f) -> Maps {
  let to_edge = NEAR_HALF - max(abs(place.x), abs(place.y));
  // The two maps say the same thing at different sizes. Cross over gently at the edge of the fine one.
  let near = smoothstep(100.0, 1500.0, to_edge);
  var m = Maps(vec2f(0.0), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
  if (near > 0.0) {
    let s = 1.0 / (2.0 * NEAR_HALF);
    let uv = place * s + 0.5;
    let l = textureSampleGrad(near_land, spread, uv, dx * s, dy * s);
    let c = textureSampleGrad(near_cover, spread, uv, dx * s, dy * s) * (255.0 / 252.0);
    m = Maps(undone(l.xy), c.x, c.y, c.z, c.w, l.z, l.w);
  }
  if (near < 1.0) {
    let s = 1.0 / (2.0 * FAR_HALF);
    let uv = place * s + 0.5;
    let l = textureSampleGrad(far_land, spread, uv, dx * s, dy * s);
    let water = textureSampleLevel(far_shade, blended, uv, 0.0).z;
    m.climb = mix(undone(l.xy), m.climb, near);
    m.forest = mix(l.z, m.forest, near);
    m.field = mix(l.w, m.field, near);
    m.water = mix(water, m.water, near);
    m.gravel *= near;
    m.green = mix(0.5, m.green, near);
    m.bright = mix(0.5, m.bright, near);
  }
  return m;
}

struct Surface { albedo: vec3f, climb: vec2f, leafy: f32, water: f32, canopy: f32 }

fn soft(uv: vec2f) -> vec2f { return textureSample(strokes, repeats, uv).rg; }

fn surface(p: vec3f, place: vec2f, height: f32, dx: vec2f, dy: vec2f, wide: f32) -> Surface {
  let m = maps(place, dx, dy);
  let mid_patch = soft(place / 1900.0 + vec2f(0.37, 0.11));
  var wide_patch = 0.5;
  var patchy = vec2f(0.5, mid_patch.g);
  var small = vec2f(0.5);
  var stand = vec4f(0.35, 0.5, 0.5, 0.5);   // bushes, when seen from above
  if (TIER >= 1) {
    let share = smoothstep(9000.0, 5500.0, length(p));
    wide_patch = mix(0.5, soft(place / 9200.0).r, share);
    patchy = mix(patchy, soft(vec2f(place.x * 0.83 + place.y * 0.56, place.y * 0.83 - place.x * 0.56) / 420.0), share);
    let turned = vec2f(place.x * 0.31 - place.y * 0.95, place.y * 0.31 + place.x * 0.95);
    small = soft(turned / 96.0);
    stand = textureSample(tops, repeats, turned / 96.0 * 0.5);
  }

  // Shares are smooth curves 30 m apart. Cutting them at one half, a little unevenly, gives crisp
  // woodland edges at any height. The cut is never softer than half, or a trace of a share would
  // colour the whole map.
  let uneven = (patchy.r - 0.5) * 0.34 + (small.r - 0.5) * 0.26;
  let k = clamp(wide / 40.0, 0.10, 0.5);
  let forest = smoothstep(0.5 - k, 0.5 + k, m.forest + uneven * (1.0 - k));
  let field = smoothstep(0.5 - k, 0.5 + k, m.field + uneven * 0.5 * (1.0 - k));
  let kw = clamp(wide / 40.0, 0.05, 0.5);
  let water = smoothstep(0.5 - kw, 0.5 + kw, m.water + (small.r - 0.5) * 0.12 * (1.0 - kw));
  let gravel = smoothstep(0.5 - k, 0.5 + k, m.gravel + uneven * 0.6 * (1.0 - k));
  let steep = length(m.climb);

  // Open ground: old fields in different stages of going wild, and meadow between them.
  var open = field_color(m.green, m.bright) * (0.86 + 0.28 * wide_patch) * (0.80 + 0.40 * mix(patchy.g, mid_patch.g, 0.4));
  var meadow = mix(vec3f(0.150, 0.172, 0.076), vec3f(0.300, 0.255, 0.115), smoothstep(0.35, 0.75, mid_patch.r + (0.5 - m.green) * 0.6));
  meadow *= 0.80 + 0.40 * patchy.g;
  let high = smoothstep(1250.0, 1550.0, height + (mid_patch.r - 0.5) * 220.0);
  meadow = mix(meadow, vec3f(0.285, 0.205, 0.095) * (0.8 + 0.4 * patchy.g), high);
  var albedo = mix(meadow, open, field);
  albedo = mix(albedo, vec3f(0.37, 0.33, 0.26) * (0.75 + 0.5 * small.r), gravel);
  let bare_of_trees = (1.0 - forest) * (1.0 - water);
  var bump = vec2f(0.0);

  if (TIER >= 1) {
    // Bushes and young birch, where the ground is too far off for real ones.
    let scrub = smoothstep(0.50, 0.75, stand.r * 0.55 + mid_patch.r * 0.35 + patchy.r * 0.25) * (1.0 - high) * smoothstep(0.8, 3.5, wide);
    albedo = mix(albedo, mix(vec3f(0.085, 0.110, 0.040), vec3f(0.33, 0.21, 0.055), step(0.62, stand.g)), scrub * 0.45);

    // Strips and lanes. A strip is a slightly different colour from its neighbour; a lane is two bare
    // ruts with grass between them.
    let lot = parcel(place);
    let turn = chance(lot.field) * 3.1416;
    let across = place.x * cos(turn) + place.y * sin(turn);
    let strip_width = 38.0 + 60.0 * chance(lot.field >> 5u);
    let strip = floor(across / strip_width);
    let tone = chance(mixed(vec2i(i32(strip), i32(lot.field & 0xffffu)), 405u)) - 0.5;
    let farmed = field * (1.0 - gravel) * smoothstep(0.35, 0.18, steep);
    albedo *= 1.0 + tone * 0.30 * farmed * smoothstep(0.5, 0.1, wide / strip_width);
    albedo = mix(albedo, albedo * vec3f(0.90, 1.05, 0.85), farmed * step(0.25, tone));
    if (has_lane(lot.border)) {
      let edge = max(wide, 0.12);
      let ruts = clamp((0.42 - abs(lot.away - 0.95)) / edge + 0.5, 0.0, 1.0) * min(1.0, 1.0 / edge);
      let verge = clamp((2.6 - lot.away) / max(edge, 0.8) + 0.5, 0.0, 1.0) * min(1.0, 5.2 / edge);
      let lane = max(ruts * 0.9, verge * 0.45) * bare_of_trees * smoothstep(0.45, 0.3, steep) * smoothstep(12.0, 5.0, wide);
      albedo = mix(albedo, vec3f(0.31, 0.24, 0.155) * (0.8 + 0.4 * small.g), lane);
    }
    if (TIER >= 2) {
      // Tussocks and trodden streaks. Each tussock has its own colour and catches the light on one side.
      let near = smoothstep(1100.0, 650.0, length(p)) * bare_of_trees;
      let grain = near * smoothstep(0.9, 0.2, wide);
      let tussock = mix(textureSample(tops, repeats, place / 61.0), textureSample(tops, repeats, vec2f(place.x * 0.8 - place.y * 0.6, place.y * 0.8 + place.x * 0.6) / 97.0), smoothstep(0.4, 0.6, small.r));
      let tuft = textureSample(tops, repeats, vec2f(place.y, -place.x) / 19.0 + 0.3);
      let streak = soft(vec2f(place.x * 0.6 + place.y * 0.8, place.y * 0.6 - place.x * 0.8) / 57.0);
      let furrow = sin(across * (6.2832 / 3.4)) * farmed * smoothstep(1.4, 0.5, wide) * near;
      albedo *= mix(1.0, 0.72 + 0.50 * streak.g, near * smoothstep(3.0, 0.8, wide));
      albedo *= mix(1.0, 0.74 + 0.40 * tussock.r, grain) * mix(1.0, 0.70 + 0.5 * tuft.r, grain * smoothstep(0.5, 0.15, wide));
      albedo = mix(albedo, albedo * mix(vec3f(0.74, 0.84, 0.66), vec3f(1.28, 1.16, 1.02), tussock.g), grain * mix(0.25, 0.75, streak.g));
      albedo *= 1.0 + 0.05 * furrow;
      bump += (tussock.ba * 2.0 - 1.0) * 0.27 * grain * mix(0.4, 1.3, small.g) + (tuft.ba * 2.0 - 1.0) * 0.35 * grain * smoothstep(0.5, 0.15, wide);
      bump += vec2f(cos(turn), sin(turn)) * furrow * 0.05;
    }
  }

  // Bare rock on steep open slopes, in bands.
  let rocky = smoothstep(0.55, 0.85, steep + (patchy.r - 0.5) * 0.35) * (1.0 - forest * 0.85);
  if (rocky > 0.0) {
    let layer = textureSampleLevel(strokes, repeats, vec2f(height / 170.0, (place.x + place.y) / 5200.0), 1.0).g;
    albedo = mix(albedo, mix(vec3f(0.36, 0.30, 0.225), vec3f(0.27, 0.150, 0.100), smoothstep(0.35, 0.65, layer)) * (0.75 + 0.5 * small.r), rocky);
  }

  // Forest: conifers higher up and where the survey saw them, broadleaf in every autumn colour.
  var crown = vec4f(0.5, 0.5, 0.5, 0.5);
  if (TIER >= 1) { crown = textureSample(tops, repeats, place / 512.0); }
  let by_height = smoothstep(780.0, 1080.0, height + (mid_patch.r - 0.5) * 420.0);
  let conifer = clamp(mix(by_height, smoothstep(0.35, 0.65, m.green), 0.75) + (patchy.r - 0.5) * 0.5, 0.0, 1.0);
  let turned_leaf = clamp(mid_patch.r * 0.9 + (crown.g - 0.5) * 0.9 + (wide_patch - 0.5) * 0.8, 0.0, 1.0);
  var leaf = mix(vec3f(0.085, 0.115, 0.038), vec3f(0.250, 0.165, 0.042), smoothstep(0.35, 0.62, turned_leaf) * land.season.y);
  leaf = mix(leaf, vec3f(0.195, 0.095, 0.040), smoothstep(0.70, 0.97, turned_leaf) * land.season.y);
  let needle = vec3f(0.036, 0.064, 0.042) * (0.85 + 0.5 * crown.g);
  var wood = mix(leaf, needle, conifer) * (0.75 + 0.5 * patchy.r);
  // Under real trees one looks down between the crowns at shaded leaf litter.
  if (TIER >= 2) { wood = mix(mix(vec3f(0.040, 0.034, 0.018), wood * 0.45, 0.5 + 0.5 * conifer) * (0.6 + 0.8 * small.r), wood, smoothstep(350.0, 1500.0, length(p)) * 0.75); }
  albedo = mix(albedo, wood, forest);

  let snow = smoothstep(-60.0, 90.0, height - land.season.x + (mid_patch.r - 0.5) * 320.0 + (patchy.r - 0.5) * 170.0 - steep * 170.0 + m.climb.y * 160.0);
  albedo = mix(albedo, vec3f(0.80, 0.83, 0.88), snow * (1.0 - forest * 0.75));

  // Crowns catch the light one by one near by, and in clumps farther off.
  let clumps = textureSample(tops, repeats, vec2f(place.y, -place.x) / 2300.0 + vec2f(0.21, 0.63)).ba * 2.0 - 1.0;
  bump += forest * ((crown.ba * 2.0 - 1.0) * 0.75 * smoothstep(9.0, 2.0, wide) + clumps * 0.60);
  let leafy = mix(0.55, 0.40, forest) * (1.0 - rocky) * (1.0 - snow);
  return Surface(albedo, m.climb + bump, leafy, water, forest);
}

fn ripples(uv: vec2f) -> vec2f { return textureSample(tops, repeats, uv).ba * 2.0 - 1.0; }

@fragment fn fs(in: V) -> @location(0) vec4f {
  let away = length(in.p);
  let v = in.p / away;
  let place = place_of(in.p);
  let dx = dpdx(in.p.xz);
  let dy = dpdy(in.p.xz);
  // The footprint of a pixel is long and thin at a slant; judge detail by its middling size.
  let wide = sqrt(max(length(dx), length(dy)) * max(min(length(dx), length(dy)), 1e-4));
  var s = surface(in.p, place, in.height, dx, dy, wide);
  let runway_at = on_runway(in.p);
  let turned = mat2x2f(land.runway.w, land.runway.z, -land.runway.z, land.runway.w);
  let across = max(abs(turned * dx), abs(turned * dy));
  let paved = pavement(runway_at, max(across, vec2f(0.05)), place);
  var shade = 1.0;
  if (TIER >= 2) {
    let uv = (in.p.xz - land.paint.xy) * land.paint.z;
    let there = textureSampleGrad(paint, spread, uv + 0.5, dx * land.paint.z, dy * land.paint.z);
    let inside = smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
    let ragged = textureSample(strokes, repeats, place / 23.0).r;
    s.albedo = mix(s.albedo, vec3f(0.150, 0.165, 0.072) * (0.8 + 0.4 * ragged), there.b * inside * 0.8 * (1.0 - s.canopy));
    s.albedo = mix(s.albedo, vec3f(0.30, 0.235, 0.155) * (0.75 + 0.5 * ragged), smoothstep(0.25, 0.75, there.g + (ragged - 0.5) * 0.35) * inside);
    shade = 1.0 - there.r * inside * (1.0 - s.canopy * 0.6);
  }
  s.albedo = mix(s.albedo, paved.rgb, paved.a);
  let smooth_ground = 1.0 - paved.a;
  let n = normalize(vec3f(-s.climb.x * smooth_ground, 1.0, -s.climb.y * smooth_ground));

  let o = outlook(place);
  let lit = past_hills(o, in.height) * shade * jet_shadow(in.p);
  let sun = sun_light(in.p);
  let wrap = 0.33 * s.leafy * smooth_ground;
  let facing = max(0.0, (dot(n, frame.sun.xyz) + wrap) / ((1.0 + wrap) * (1.0 + wrap)));
  // Light comes through leaves and grass when looking toward the sun, and a canopy shows its own
  // shadows then; with the sun behind, it shows none.
  let toward_sun = dot(v, frame.sun.xyz);
  let through = pow(clamp(toward_sun * 0.5 + 0.5, 0.0, 1.0), 6.0) * s.leafy * 0.55 * smooth_ground;
  let canopy = mix(1.0, mix(1.18, 0.62, smoothstep(-0.9, 0.9, toward_sun)), s.canopy);
  let open = o.sky * mix(1.0, 0.72, s.canopy) * mix(0.75, 1.0, shade);
  var color = s.albedo * (sun * lit * (facing * canopy + through) + sky_light(n) * open);

  if (s.water > 0.001) {
    let moving = frame.sun.w;
    var up = vec3f(0.0, 1.0, 0.0);
    if (TIER >= 1) {
      let r = ripples(place / 210.0 + moving * 0.004) * 0.035 + ripples(place.yx / 47.0 - moving * 0.01) * 0.03;
      up = normalize(vec3f(r.x, 1.0, r.y));
    }
    let bounced = reflect(v, up);
    let glancing = 0.02 + 0.98 * pow(1.0 - max(-dot(up, v), 0.0), 5.0);
    let sky = sky_mirror(normalize(vec3f(bounced.x, max(bounced.y, 0.02), bounced.z)), 0.0);
    // Ripples too small to draw spread the sun's glint with distance.
    let h = normalize(frame.sun.xyz - v);
    let rough = 0.055 + clamp(away / 60000.0, 0.0, 0.10);
    let nh = max(dot(vec3f(0.0, 0.6, 0.0) + up * 0.4, h), 0.0);
    let d = nh * nh * (rough * rough - 1.0) + 1.0;
    let glint = rough * rough / (d * d) * 0.25 * (0.02 + 0.98 * pow(1.0 - max(-dot(h, v), 0.0), 5.0)) / max(-v.y, 0.12);
    let body = vec3f(0.020, 0.038, 0.034) * (sun * lit * max(frame.sun.y, 0.0) + sky_light(vec3f(0.0, 1.0, 0.0)));
    color = mix(color, body * (1.0 - glancing) + sky * glancing * mix(0.55, 1.0, o.sky) + sun * lit * glint, s.water);
  }
  color = misty(color, in.p, place, in.height, o, sun, lit);
  return vec4f(through_air(color, in.p), 1.0);
}
