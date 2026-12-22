// The land: a grid of points lifted to the height of the ground, and what grows on it.

// 2 near the eye, 1 out to 9 km, 0 beyond. Each tier leaves out what would be too small to see, and
// its own detail has faded away by the distance at which the next takes over (patches.rs).
override TIER: i32 = 2;
// Which country it is: see north.wgsl.
override NORTHERN: bool = false;

struct V {
  @builtin(position) clip: vec4f,
  // Relative to the eye, after the fall of the earth's curve.
  @location(0) p: vec3f,
  @location(1) height: f32,
}

fn height_at(level: i32, node: vec2i) -> f32 {
  if (level < 4) {
    return f32(textureLoad(near_heights, clamp(node, vec2i(0), vec2i((4096 >> u32(level)) - 1)), level).r) * land.look.x;
  }
  let l = level - 4;
  return f32(textureLoad(far_heights, clamp(node, vec2i(0), vec2i((1024 >> u32(l)) - 1)), l).r) * land.look.x;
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
    let water = textureSampleLevel(far_shade, smooth_clamp, uv, 0.0).z;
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

struct Surface { albedo: half3, climb: vec2f, leafy: half, water: half, canopy: half, depths: half3, slick: half, scum: half }

// Colours and shares are worked out in 16 bits where the card has them, which Apple's do at twice the
// rate. Places, heights and sizes need all 32.
fn soft(uv: vec2f) -> half2 { return half2(textureSample(strokes, repeats, uv).rg); }
fn rounds(uv: vec2f) -> half4 { return half4(textureSample(tops, repeats, uv)); }
fn slope(c: half4) -> half2 { return c.ba * 2.0 - 1.0; }
fn between(a: f32, b: f32, x: f32) -> half { return half(smoothstep(a, b, x)); }

// A pattern laid on level ground from above, and on steep ground from the side it faces, where from
// above it would be drawn out into streaks. `side` is how steep it is, 0..1.
fn draped(place: vec2f, height: f32, climb: vec2f, side: f32, metres: f32, wide: f32) -> half2 {
  let above = soft(place / metres);
  if (side <= 0.0) { return above; }
  let along = select(place.x, place.y, abs(climb.x) > abs(climb.y));
  let level = log2(max(wide / metres * 512.0, 1.0));
  let beside = half2(textureSampleLevel(strokes, repeats, vec2f(along, height) / metres, level).rg);
  return mix(above, beside, half(side));
}

fn surface(p: vec3f, place: vec2f, height: f32, dx: vec2f, dy: vec2f, wide: f32) -> Surface {
  let m = maps(place, dx, dy);
  let away = length(p);
  let green = half(m.green);
  let bright = half(m.bright);
  let side = smoothstep(0.35, 0.8, length(m.climb));
  let mid_patch = soft(place / 1900.0 + vec2f(0.37, 0.11));
  var wide_patch = half(0.5);
  var patchy = half2(0.5, mid_patch.g);
  var small = half2(0.5);
  var stand = half4(0.35, 0.5, 0.5, 0.5);   // bushes, when seen from above
  if (TIER >= 1) {
    let share = between(9000.0, 5500.0, away);
    wide_patch = mix(0.5, soft(place / 9200.0).r, share);
    patchy = mix(patchy, soft(vec2f(place.x * 0.83 + place.y * 0.56, place.y * 0.83 - place.x * 0.56) / 420.0), share);
    let turned = vec2f(place.x * 0.31 - place.y * 0.95, place.y * 0.31 + place.x * 0.95);
    small = draped(turned, height, vec2f(m.climb.x * 0.31 - m.climb.y * 0.95, m.climb.y * 0.31 + m.climb.x * 0.95), side, 96.0, wide);
    stand = rounds(turned / 96.0 * 0.5);
  }

  // Shares are smooth curves 30 m apart. Cutting them at one half, a little unevenly, gives crisp
  // woodland edges at any height. The cut is never softer than half, or a trace of a share would
  // colour the whole map.
  let uneven = (patchy.r - 0.5) * 0.34 + (small.r - 0.5) * 0.26;
  let k = half(clamp(wide / 40.0, 0.10, 0.5));
  let forest = smoothstep(0.5 - k, 0.5 + k, half(m.forest) + uneven * (1.0 - k));
  let field = smoothstep(0.5 - k, 0.5 + k, half(m.field) + uneven * 0.5 * (1.0 - k));
  let kw = half(clamp(wide / 110.0, 0.02, 0.5));
  // Water lies level. The survey's shares are blurred over 60 m, so without this a river would climb
  // its banks, and any unevenness would draw spikes up the slope. Where the share changes slowly, seen
  // from afar, unevenness would tear the edge to feathers, so there it goes too.
  let level = 1.0 - between(0.06, 0.32, length(m.climb));
  let wet = half(m.water) - 0.45 * (1.0 - level) + (small.r - 0.5) * 0.16 * level * between(9.0, 2.0, wide);
  let water = smoothstep(0.5 - kw, 0.5 + kw, wet);
  let gravel = smoothstep(0.5 - k, 0.5 + k, half(m.gravel) + uneven * 0.6 * (1.0 - k));
  let steep = half(length(m.climb));

  // Open ground: old fields in different stages of going wild, and meadow between them.
  let open = half3(field_color(m.green, m.bright)) * (0.86 + 0.28 * wide_patch) * (0.80 + 0.40 * mix(patchy.g, mid_patch.g, half(0.4)));
  var meadow = mix(half3(0.150, 0.172, 0.076), half3(0.300, 0.255, 0.115), smoothstep(half(0.35), half(0.75), mid_patch.r + (0.5 - green) * 0.6));
  meadow *= 0.80 + 0.40 * patchy.g;
  let high = between(1250.0, 1550.0, height + (f32(mid_patch.r) - 0.5) * 220.0);
  meadow = mix(meadow, half3(0.285, 0.205, 0.095) * (0.8 + 0.4 * patchy.g), high);
  var albedo = mix(meadow, open, field);
  albedo = mix(albedo, half3(0.37, 0.33, 0.26) * (0.75 + 0.5 * small.r), gravel);
  let bare_of_trees = (1.0 - forest) * (1.0 - water);
  var bump = half2(0.0);

  if (TIER >= 1) {
    // Bushes and young birch, where the ground is too far off for real ones.
    let scrub = smoothstep(half(0.50), half(0.75), stand.r * 0.55 + mid_patch.r * 0.35 + patchy.r * 0.25) * (1.0 - high) * between(0.8, 3.5, wide);
    albedo = mix(albedo, mix(half3(0.085, 0.110, 0.040), half3(0.33, 0.21, 0.055), step(half(0.62), stand.g)), scrub * 0.45);

    // Strips and lanes. A strip is a slightly different colour from its neighbour; a lane is two bare
    // ruts with grass between them.
    let lot = parcel(place);
    let turn = chance(lot.field) * 3.1416;
    let across = place.x * cos(turn) + place.y * sin(turn);
    let strip_width = 38.0 + 60.0 * chance(lot.field >> 5u);
    let strip = floor(across / strip_width);
    let tone = half(chance(mixed(vec2i(i32(strip), i32(lot.field & 0xffffu)), 405u)) - 0.5);
    let farmed = field * (1.0 - gravel) * smoothstep(half(0.35), half(0.18), steep);
    albedo *= 1.0 + tone * 0.30 * farmed * between(0.5, 0.1, wide / strip_width);
    albedo = mix(albedo, albedo * half3(0.90, 1.05, 0.85), farmed * step(half(0.25), tone));
    if (has_lane(lot.border)) {
      let edge = max(wide, 0.12);
      let ruts = clamp((0.42 - abs(lot.away - 0.95)) / edge + 0.5, 0.0, 1.0) * min(1.0, 1.0 / edge);
      let verge = clamp((2.6 - lot.away) / max(edge, 0.8) + 0.5, 0.0, 1.0) * min(1.0, 5.2 / edge);
      let lane = half(max(ruts * 0.9, verge * 0.45)) * bare_of_trees * smoothstep(half(0.45), half(0.3), steep) * between(12.0, 5.0, wide);
      albedo = mix(albedo, half3(0.31, 0.24, 0.155) * (0.8 + 0.4 * small.g), lane);
    }
    if (TIER >= 2) {
      // Tussocks and trodden streaks. The colour runs across them in patches of its own: a colour to
      // each tussock would look like cobbles.
      let near = between(1100.0, 650.0, away) * bare_of_trees;
      let grain = near * between(0.9, 0.2, wide);
      let tussock = rounds(place / 61.0);
      let tuft = rounds(vec2f(place.y, -place.x) / 19.0 + 0.3);
      let streak = soft(vec2f(place.x * 0.6 + place.y * 0.8, place.y * 0.6 - place.x * 0.8) / 57.0);
      let rough = soft(vec2f(place.y * 0.9 + place.x * 0.44, place.x * 0.9 - place.y * 0.44) / 21.0);
      let furrow = half(sin(across * (6.2832 / 3.4))) * farmed * between(1.4, 0.5, wide) * near;
      albedo *= mix(1.0, 0.72 + 0.50 * streak.g, near * between(3.0, 0.8, wide));
      albedo *= mix(1.0, 0.62 + 0.52 * rough.r + 0.20 * tussock.r, grain) * mix(1.0, 0.70 + 0.5 * tuft.r, grain * between(0.5, 0.15, wide));
      albedo = mix(albedo, albedo * mix(half3(0.72, 0.84, 0.64), half3(1.30, 1.17, 1.02), smoothstep(half(0.25), half(0.75), rough.g)), grain * 0.55);
      albedo *= 1.0 + 0.05 * furrow;
      bump += slope(tussock) * 0.20 * grain * rough.r * 1.6 + slope(tuft) * 0.35 * grain * between(0.5, 0.15, wide);
      bump += half2(half(cos(turn)), half(sin(turn))) * furrow * 0.05;
    }
  }

  // Bare rock on steep open slopes, in bands.
  let rocky = smoothstep(half(0.55), half(0.85), steep + (patchy.r - 0.5) * 0.35) * (1.0 - forest * 0.85);
  if (rocky > 0.0) {
    let layer = half(textureSampleLevel(strokes, repeats, vec2f(height / 170.0, (place.x + place.y) / 5200.0), 1.0).g);
    albedo = mix(albedo, mix(half3(0.36, 0.30, 0.225), half3(0.27, 0.150, 0.100), smoothstep(half(0.35), half(0.65), layer)) * (0.75 + 0.5 * small.r), rocky);
  }

  // Forest: conifers higher up and where the survey saw them, broadleaf in every autumn colour.
  // Single crowns average away with distance. Groups of them take over, so that a far wood is still
  // mottled and lit from one side.
  let clumps = rounds(vec2f(place.y, -place.x) / 2300.0 + vec2f(0.21, 0.63));
  var crown = half4(0.5);
  var group = clumps;
  if (TIER >= 1) {
    crown = rounds(place / 512.0);
    group = rounds(vec2f(place.x * 0.6 - place.y * 0.8, place.y * 0.6 + place.x * 0.8) / 1100.0);
  }
  let single = between(7.0, 2.0, wide);
  let which = mix(mix(clumps.g, group.g, between(26.0, 9.0, wide)), crown.g, single);
  let by_height = between(780.0, 1080.0, height + (f32(mid_patch.r) - 0.5) * 420.0);
  let conifer = clamp(mix(by_height, smoothstep(half(0.35), half(0.65), green), half(0.75)) + (patchy.r - 0.5) * 0.5 + (which - 0.5) * 0.35 * (1.0 - single), half(0.0), half(1.0));
  let turned_leaf = clamp(mid_patch.r * 0.9 + (which - 0.5) * 0.9 + (wide_patch - 0.5) * 0.8, half(0.0), half(1.0));
  let autumn = half(land.season.y);
  var leaf = mix(half3(0.085, 0.115, 0.038), half3(0.250, 0.165, 0.042), smoothstep(half(0.35), half(0.62), turned_leaf) * autumn);
  leaf = mix(leaf, half3(0.195, 0.095, 0.040), smoothstep(half(0.70), half(0.97), turned_leaf) * autumn);
  let needle = half3(0.036, 0.064, 0.042) * (0.85 + 0.5 * which);
  var wood = mix(leaf, needle, conifer) * (0.75 + 0.5 * patchy.r);
  // Gaps between groups are dark.
  wood *= mix(0.66 + 0.52 * group.r, half(1.0), single);
  // Under real trees one looks down between the crowns at shaded leaf litter.
  if (TIER >= 2) { wood = mix(mix(half3(0.040, 0.034, 0.018), wood * 0.45, 0.5 + 0.5 * conifer) * (0.6 + 0.8 * small.r), wood, between(350.0, 1500.0, away) * 0.75); }
  albedo = mix(albedo, wood, forest);
  // A strip of mud and stones along the water, where the trees have not reached.
  // It is measured by the share of water alone, so that it follows the shore up a steep bank.
  let bank = between(0.16, 0.36, m.water) * (1.0 - water) * between(14.0, 4.0, wide);
  let stones = draped(place, height, m.climb, side, 31.0, wide);
  albedo = mix(albedo, half3(0.200, 0.165, 0.115) * (0.60 + 0.45 * small.g + 0.40 * stones.r), bank * 0.85);

  let snow = between(-60.0, 90.0, height - land.season.x + (f32(mid_patch.r) - 0.5) * 320.0 + (f32(patchy.r) - 0.5) * 170.0 - f32(steep) * 170.0 + m.climb.y * 160.0);
  albedo = mix(albedo, half3(0.80, 0.83, 0.88), snow * (1.0 - forest * 0.75));

  bump += forest * (slope(crown) * 0.75 * between(9.0, 2.0, wide) + slope(group) * 0.55 * (1.0 - single) + slope(clumps) * 0.45);
  let leafy = mix(half(0.55), half(0.40), forest) * (1.0 - rocky) * (1.0 - snow);
  return Surface(albedo, m.climb + vec2f(bump), leafy, water, forest, half3(0.020, 0.038, 0.034), half(0.0), half(0.0));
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
  var made: Surface;
  if (NORTHERN) { made = north(in.p, place, in.height, dx, dy, wide); } else { made = surface(in.p, place, in.height, dx, dy, wide); }
  var albedo = vec3f(made.albedo);
  let canopy_share = f32(made.canopy);
  let water = f32(made.water);
  let leafy = f32(made.leafy);
  // A northern map's runways lie on the ground, with its roads: see made.wgsl.
  var paved = vec4f(0.0);
  if (!NORTHERN) {
    let turned = mat2x2f(land.runway.w, land.runway.z, -land.runway.z, land.runway.w);
    let across = max(abs(turned * dx), abs(turned * dy));
    paved = pavement(on_runway(in.p), max(across, vec2f(0.05)), place);
  }
  var shade = 1.0;
  if (TIER >= 2) {
    let uv = (in.p.xz - land.paint.xy) * land.paint.z;
    let there = textureSampleGrad(paint, spread, uv + 0.5, dx * land.paint.z, dy * land.paint.z);
    let inside = smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
    let ragged = textureSample(strokes, repeats, place / 23.0).r;
    albedo = mix(albedo, vec3f(0.150, 0.165, 0.072) * (0.8 + 0.4 * ragged), there.b * inside * 0.8 * (1.0 - canopy_share));
    albedo = mix(albedo, vec3f(0.30, 0.235, 0.155) * (0.75 + 0.5 * ragged), smoothstep(0.25, 0.75, there.g + (ragged - 0.5) * 0.35) * inside);
    shade = 1.0 - there.r * inside * (1.0 - canopy_share * 0.6);
  }
  albedo = mix(albedo, paved.rgb, paved.a);
  let smooth_ground = 1.0 - paved.a;
  let n = normalize(vec3f(-made.climb.x * smooth_ground, 1.0, -made.climb.y * smooth_ground));

  let o = outlook(place);
  let lit = past_hills(o, in.height) * shade * jet_shadow(in.p);
  let sun = open_sun_light(in.p);
  let wrap = 0.33 * leafy * smooth_ground;
  let facing = max(0.0, (dot(n, frame.sun.xyz) + wrap) / ((1.0 + wrap) * (1.0 + wrap)));
  // Light comes through leaves and grass when looking toward the sun, and a canopy shows its own
  // shadows then; with the sun behind, it shows none.
  let toward_sun = dot(v, frame.sun.xyz);
  let through = pow(clamp(toward_sun * 0.5 + 0.5, 0.0, 1.0), 6.0) * leafy * 0.55 * smooth_ground;
  let hidden = mix(1.0, mix(1.18, 0.62, smoothstep(-0.9, 0.9, toward_sun)), canopy_share);
  let open = o.sky * mix(1.0, 0.72, canopy_share) * mix(0.75, 1.0, shade);
  var color = albedo * (sun * lit * (facing * hidden + through) + sky_light(n) * open);

  if (water > 0.001) {
    let moving = frame.sun.w;
    var up = vec3f(0.0, 1.0, 0.0);
    if (TIER >= 1) {
      let r = ripples(place / 210.0 + moving * 0.004) * 0.035 + ripples(place.yx / 47.0 - moving * 0.01) * 0.03;
      // Where the tide runs smooth it holds the sky like glass, and beside that it is all chop.
      let chop = 1.0 - 0.85 * f32(made.slick);
      up = normalize(vec3f(r.x * chop, 1.0, r.y * chop));
      let push = blown(in.p.xz);
      if (any(push != vec2f(0.0)) && wide < 0.8) {
        let out = length(in.p.xz - land.rotor.xy);
        up = normalize(up + vec3f(push.x, 0.0, push.y) * (sin(out * 2.6 - moving * 17.0 + r.x * 60.0) + 0.6 * sin(out * 4.9 - moving * 26.0)) * 0.16 * smoothstep(0.8, 0.2, wide));
      }
    }
    let bounced = reflect(v, up);
    let glancing = 0.02 + 0.98 * pow(1.0 - max(-dot(up, v), 0.0), 5.0);
    let sky = sky_mirror(normalize(vec3f(bounced.x, max(bounced.y, 0.02), bounced.z)), 0.0);
    // Ripples too small to draw spread the sun's glint with distance.
    let h = normalize(frame.sun.xyz - v);
    let rough = (0.055 + clamp(away / 60000.0, 0.0, 0.10)) * (1.0 - 0.45 * f32(made.slick));
    let nh = max(dot(vec3f(0.0, 0.6, 0.0) + up * 0.4, h), 0.0);
    let d = nh * nh * (rough * rough - 1.0) + 1.0;
    let glint = rough * rough / (d * d) * 0.25 * (0.02 + 0.98 * pow(1.0 - max(-dot(h, v), 0.0), 5.0)) / max(-v.y, 0.12);
    let body = vec3f(made.depths) * (sun * lit * max(frame.sun.y, 0.0) + sky_light(vec3f(0.0, 1.0, 0.0)));
    let scum = 0.55 * f32(made.scum) * (sun * lit * max(frame.sun.y, 0.0) + sky_light(vec3f(0.0, 1.0, 0.0)));
    color = mix(color, scum + body * (1.0 - glancing) + sky * glancing * mix(0.55, 1.0, o.sky) + sun * lit * glint, water);
  }
  color = misty(color, in.p, place, in.height, o, sun, lit);
  return vec4f(through_air(color, in.p), 1.0);
}
