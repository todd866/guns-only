// The land: a grid of points lifted to the height of the ground, and what grows on it.

// 2 near the eye, 1 out to 9 km, 0 beyond. Each tier leaves out what would be too small to see, and
// its own detail has faded away by the distance at which the next takes over (patches.rs).
override TIER: i32 = 2;
// Leaves out what only some places have: the tide and its ice, glaciers, mountains' snow and rock, ski runs, landing bars,
// a trail and a car park. Code that never runs still takes its share of the card's registers, and a tenth of a street's
// time. Only for patches that hold none of it: see `plain` in patches.rs.
override PLAIN: bool = false;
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
fn soft_at(uv: vec2f, metres: f32, wide: f32) -> half2 { return half2(textureSampleLevel(strokes, repeats, uv, log2(max(wide * (512.0 / metres), 1.0))).rg); }
fn rounds_at(uv: vec2f, metres: f32, wide: f32) -> half4 { return half4(textureSampleLevel(tops, repeats, uv, log2(max(wide * (512.0 / metres), 1.0)))); }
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
      let mid_scale = between(0.05, 0.24, wide);
      let tussock = rounds(place / 61.0);
      let tuft = rounds(vec2f(place.y, -place.x) / 19.0 + 0.3);
      let streak = soft(vec2f(place.x * 0.6 + place.y * 0.8, place.y * 0.6 - place.x * 0.8) / 57.0);
      let rough = soft(vec2f(place.y * 0.9 + place.x * 0.44, place.x * 0.9 - place.y * 0.44) / 21.0);
      // Gone before they are five dots apart: closer together they make a net of dots.
      let furrow = half(sin(across * (6.2832 / 3.4))) * farmed * between(0.68, 0.34, wide) * near;
      albedo *= mix(1.0, 0.72 + 0.50 * streak.g, near * between(3.0, 0.8, wide));
      albedo *= mix(1.0, 0.66 + 0.48 * rough.r + 0.16 * tussock.r * mid_scale, grain)
        * mix(1.0, 0.76 + 0.42 * tuft.r, grain * between(0.5, 0.15, wide) * mid_scale);
      albedo = mix(albedo, albedo * mix(half3(0.72, 0.84, 0.64), half3(1.30, 1.17, 1.02), smoothstep(half(0.25), half(0.75), rough.g)), grain * 0.55);
      albedo *= 1.0 + 0.05 * furrow;
      bump += (slope(tussock) * 0.20 * rough.r * 1.6 + slope(tuft) * 0.30 * between(0.5, 0.15, wide)) * grain * mid_scale;
      bump += half2(half(cos(turn)), half(sin(turn))) * furrow * 0.05;
      if (wide < 0.18) {
        let close = between(0.16, 0.014, wide) * near;
        let fine_close = between(0.06, 0.008, wide) * near;
        let stems = soft_at(vec2f(place.x * 0.8 + place.y * 0.6, (place.y * 0.8 - place.x * 0.6) * 2.5) / 2.8, 2.8, wide).g * 0.55
          + soft_at(vec2f(place.y * 0.94 - place.x * 0.34, (place.x * 0.94 + place.y * 0.34) * 2.1) / 1.15, 1.15, wide).g * 0.45;
        let grit = rounds_at(place / 2.6, 2.6, wide);
        albedo *= mix(1.0, 0.62 + 0.72 * stems, close * (1.0 - gravel));
        albedo *= mix(1.0, 0.70 + 0.56 * grit.r, close * gravel + fine_close * 0.45);
        bump += slope(grit) * (0.24 * gravel + 0.18 * (1.0 - gravel)) * close;
      }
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
  if (PACIFIC) {
    // At road level the tree shadows already fall on the litter.
    let litter = half3(0.082, 0.060, 0.036) * (0.60 + 0.80 * small.r);
    let moss = mix(litter, half3(0.068, 0.104, 0.034) * (0.65 + 0.75 * small.g), smoothstep(half(0.36), half(0.60), patchy.r * 0.6 + small.g * 0.4));
    wood = mix(moss, half3(0.048, 0.095, 0.053) * (0.7 + 0.6 * which), between(300.0, 1300.0, away));
  }
  albedo = mix(albedo, wood, forest);
  // A strip of mud and stones along the water, where the trees have not reached.
  // It is measured by the share of water alone, so that it follows the shore up a steep bank.
  let bank = between(0.16, 0.36, m.water) * (1.0 - water) * between(14.0, 4.0, wide);
  let stones = draped(place, height, m.climb, side, 31.0, wide);
  albedo = mix(albedo, half3(0.200, 0.165, 0.115) * (0.60 + 0.45 * small.g + 0.40 * stones.r), bank * 0.85);

  var snow = between(-60.0, 90.0, height - land.season.x + (f32(mid_patch.r) - 0.5) * 320.0 + (f32(patchy.r) - 0.5) * 170.0 - f32(steep) * 170.0 + m.climb.y * 160.0);
  var paving = half(0.0);
  if (PACIFIC) {
    let zone = coast_zone(place);
    let hills = smoothstep(3.35, 4.0, zone);
    let desert = smoothstep(4.1, 4.9, zone);
    let fold = smoothstep(0.35, 0.75, m.green + 0.32 * m.climb.y + 0.18 * f32(patchy.g));
    let straw = mix(half3(0.42, 0.34, 0.19), half3(0.145, 0.19, 0.072), half(fold));
    let wash = smoothstep(0.42, 0.54, f32(mid_patch.r + 0.15 * (patchy.r - 0.5))) *
               smoothstep(0.62, 0.54, f32(mid_patch.r)) * smoothstep(0.36, 0.06, length(m.climb));
    let varnish = smoothstep(0.24, 0.65, length(m.climb) + 0.15 * f32(small.g - 0.5));
    let grit = draped(place, height, m.climb, side, 12.0, wide);
    let gravelly = mix(half3(0.30, 0.21, 0.145), half3(0.48, 0.37, 0.25), half(wash));
    let desert_rock = mix(gravelly, half3(0.135, 0.080, 0.058), half(varnish)) * (0.65 + 0.45 * grit.r + 0.25 * small.r);
    albedo = mix(albedo, straw * (0.74 + 0.48 * small.g), half(hills) * (1.0 - rocky) * (1.0 - forest));
    // Scrub: olive cushions with the ground between them, which run together with distance.
    let bushy = half(m.field) * between(0.30, 0.62, m.field + 0.5 * (f32(small.r) - 0.5) + 0.35 * (f32(patchy.r) - 0.5));
    let cushions = mix(half3(0.052, 0.062, 0.028), half3(0.112, 0.112, 0.056), small.g * 0.6 + patchy.g * 0.4);
    albedo = mix(albedo, cushions * (0.85 + 0.30 * which), half(hills) * bushy * 0.86 * (1.0 - rocky) * (1.0 - forest));
    albedo = mix(albedo, half3(0.050, 0.062, 0.027) * (0.65 + 0.70 * which), half(hills) * forest * between(300.0, 1300.0, away));
    albedo = mix(albedo, desert_rock, half(desert));
    let shore = smoothstep(14.0, 3.0, height) * smoothstep(0.5, 0.12, length(m.climb));
    let bed = mix(half3(0.23, 0.168, 0.112), half3(0.52, 0.43, 0.29), between(0.3, 2.4, height));
    // The dunes stand behind the shore, up to seventy metres above it.
    let blown_sand = smoothstep(95.0, 72.0, height) * smoothstep(0.85, 0.62, length(m.climb)) * (1.0 - hills);
    // Towns: lawns of the climate round the houses, and paving where the blocks are full.
    let s = 1.0 / (2.0 * NEAR_HALF);
    let town = half(clamp(textureSampleGrad(kinds, spread, place * s + 0.5, dx * s, dy * s).z / max(m.gravel, 0.05), 0.0, 1.0)) * between(0.25, 0.65, m.gravel);
    let sand = half(max(shore, blown_sand)) * gravel * (1.0 - town);
    albedo = mix(albedo, bed * (0.82 + 0.28 * grit.g), sand);
    // Dunes: the steep side is smooth and a shade darker, and the hollows are damp, with moss and low plants.
    let dune = sand * half(smoothstep(1.2, 1.8, zone) * (1.0 - shore));
    let slip = between(0.20, 0.36, length(m.climb));
    let hollow = between(16.0, 7.0, height + 9.0 * (f32(patchy.r) - 0.5)) * (1.0 - slip);
    albedo *= mix(half3(1.0), half3(0.86, 0.81, 0.74), slip * dune);
    albedo = mix(albedo, mix(half3(0.155, 0.150, 0.070), half3(0.27, 0.225, 0.135), small.g), hollow * dune * 0.72);
    if (town > 0.0) {
      paving = town * between(0.30, 0.52, m.green + 0.22 * (f32(patchy.g) - 0.5));
      let watered = mix(half3(0.058, 0.104, 0.030), half3(0.098, 0.128, 0.046), patchy.r);
      var lawn = mix(watered, mix(half3(0.120, 0.132, 0.052), half3(0.225, 0.190, 0.100), patchy.r), half(hills));
      lawn = mix(lawn, half3(0.370, 0.285, 0.195) * (0.85 + 0.25 * patchy.g), half(desert));
      let concrete = mix(half3(0.205, 0.202, 0.194), half3(0.285, 0.278, 0.262), patchy.r * 0.6 + small.g * 0.4);
      albedo = mix(albedo, mix(lawn * (0.72 + 0.50 * small.g), concrete * (0.86 + 0.24 * grit.g), paving / max(town, 0.01)), town);
    }
    // Where the rain falls the open grass is deep green.
    let rain = half(smoothstep(1.0, 2.0, zone) * (1.0 - hills)) * (1.0 - forest) * (1.0 - rocky) * (1.0 - gravel);
    albedo *= mix(half3(1.0), half3(0.66, 0.82, 0.80), rain);
    // Under the redwoods lie brown needles, with low green plants in patches.
    let duff = half(smoothstep(2.3, 2.8, zone) * (1.0 - hills)) * between(0.20, 0.55, m.forest) * between(900.0, 250.0, away) * (1.0 - rocky);
    let needles = mix(half3(0.105, 0.056, 0.030), half3(0.165, 0.098, 0.055), small.g);
    let ferny = between(0.52, 0.68, f32(small.r) * 0.55 + f32(patchy.r) * 0.45);
    albedo = mix(albedo, mix(needles, half3(0.046, 0.066, 0.024) * (0.7 + 0.6 * which), ferny * 0.85), duff * 0.95);
    snow = between(-100.0, 100.0, height - 1400.0 + (f32(mid_patch.r) - 0.5) * 240.0)
         * half(1.0 - smoothstep(3.0, 3.8, zone));
  }
  albedo = mix(albedo, half3(0.80, 0.83, 0.88), snow * (1.0 - forest * 0.75));

  bump += forest * (slope(crown) * 0.75 * between(9.0, 2.0, wide) + slope(group) * 0.55 * (1.0 - single) + slope(clumps) * 0.45);
  let leafy = mix(half(0.55), half(0.40), forest) * (1.0 - rocky) * (1.0 - snow) * (1.0 - paving);
  return Surface(albedo, m.climb + vec2f(bump), leafy, water, forest, half3(0.020, 0.038, 0.034), half(0.0), half(0.0));
}

const volcano = array<f32,64>(
  0.0451, 0.0484, 0.0538, 0.1014, 0.1571, 0.1888, 0.2438, 0.2583,
  0.2814, 0.2237, 0.1827, 0.1387, 0.0932, 0.0863, 0.0838, 0.0802,
  0.0758, 0.0705, 0.0643, 0.0575, 0.0502, 0.0425, 0.0344, 0.0264,
  0.0202, 0.0181, 0.0113, 0.0032, 0.0092, 0.0187, 0.0164, 0.0162,
  0.0247, 0.0481, 0.0609, 0.0667, 0.0722, 0.0843, 0.0924, 0.0967,
  0.0985, 0.1010, 0.1040, 0.1086, 0.1131, 0.1147, 0.1146, 0.1130,
  0.1085, 0.1005, 0.0892, 0.0763, 0.0626, 0.0572, 0.0546, 0.0509,
  0.0452, 0.0293, 0.0277, 0.0277, 0.0261, 0.0318, 0.0344, 0.0395,
);

const snow_country = array<f32,64>(
  0.1505, 0.1345, 0.0807, 0.0588, 0.0732, 0.1000, 0.1517, 0.1985,
  0.2372, 0.2619, 0.2907, 0.3221, 0.3527, 0.3828, 0.4094, 0.4294,
  0.4425, 0.4523, 0.4592, 0.4620, 0.4584, 0.4501, 0.4372, 0.4142,
  0.3879, 0.3505, 0.3077, 0.2697, 0.2316, 0.1801, 0.1248, 0.0716,
  0.0530, 0.0566, 0.0602, 0.0629, 0.0646, 0.0647, 0.0674, 0.0710,
  0.0671, 0.0718, 0.0966, 0.1363, 0.1755, 0.2162, 0.2429, 0.2578,
  0.2580, 0.2284, 0.2140, 0.2145, 0.2166, 0.2402, 0.2362, 0.2103,
  0.2037, 0.1670, 0.1446, 0.1105, 0.1210, 0.1794, 0.1751, 0.1608,
);

fn ripples(uv: vec2f) -> vec2f { return textureSample(tops, repeats, uv).ba * 2.0 - 1.0; }

// A vehicle aisle through the portal bends towards the parked row. The
// smaller trail crosses the aisle from the cars to the foot of the stairs.
fn ski_lot(p: vec2f, wide: f32, snow: vec3f) -> vec3f {
  let grain = textureSampleLevel(strokes,repeats,p/23.,log2(max(wide*22.,1.))).rg;
  let fine = textureSampleLevel(strokes,repeats,p/2.4,log2(max(wide*180.,1.))).rg;
  let ragged = 0.74*grain.x+0.26*fine.g;
  let edge = 1.-smoothstep(20.,23.,max(abs(p.x),abs(p.y+9.))+ragged);
  let bend = length(vec2f(max(p.x+9.,0.),min(p.y+10.,0.)))-9.;
  let across = abs(bend+0.55*(grain.y-0.5));
  let lane = 1.-smoothstep(2.5,3.8,across+ragged);
  let wheel = abs(across-1.65);
  let tracks = tyre_path(wheel,grain.r)*(1.-smoothstep(0.15,0.65,wide));
  let packed = packed_snow(grain.g,ragged,1.);
  let road = packed*(0.78+0.27*ragged-tracks*(0.31+0.21*fine.r));
  let tread = vec2f(5.1,-42.4);
  let walk = p-tread;
  let axis = normalize(vec2f(-18.,13.));
  let along = clamp(dot(walk,axis),0.,22.);
  let spur = vec2f(0.6,42.);
  let to_truck = walk-spur*clamp(dot(walk,spur)/dot(spur,spur),0.,1.);
  let dist = min(length(walk-along*axis),length(to_truck));
  let path = 1.-smoothstep(0.55,1.4,dist+0.69*(fine.x-0.5)+0.65*(ragged-0.5));
  let prints = chance(mixed(vec2i(floor(walk*vec2f(4.,3.))),734u));
  let feet = 0.65+0.24*fine.y+0.25*(prints-0.5)*(1.-smoothstep(0.05,0.27,wide));
  let lot = mix(snow,road,edge*lane);
  return mix(snow,mix(lot,packed*feet,path),winter_at(p+vec2f(2054.,-39128.))*(1.-smoothstep(0.4,1.6,wide)));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let away = length(in.p);
  let v = in.p / away;
  let place = place_of(in.p);
  let dx = dpdx(in.p.xz);
  let dy = dpdy(in.p.xz);
  // The footprint of a pixel is long and thin at a slant; judge detail by its middling size.
  let wide = sqrt(max(length(dx), length(dy)) * max(min(length(dx), length(dy)), 1e-4));
  var made: Surface;
  if (PACIFIC) {
    let cold = coast_cold(place);
    if (cold >= 1.0) {
      made = north(in.p, place, in.height, dx, dy, wide);
    } else {
      made = surface(in.p, place, in.height, dx, dy, wide);
      if (cold > 0.0) {
        let frost = north(in.p, place, in.height, dx, dy, wide);
        // The northern ground takes over first, bare, and then its snow: see `winter` there.
        let t = half(smoothstep(0.0, 0.40, cold));
        made = Surface(mix(made.albedo, frost.albedo, t), mix(made.climb, frost.climb, f32(t)),
          mix(made.leafy, frost.leafy, t), mix(made.water, frost.water, t), mix(made.canopy, frost.canopy, t),
          mix(made.depths, frost.depths, t), mix(made.slick, frost.slick, t), mix(made.scum, frost.scum, t));
      }
    }
  } else if (NORTHERN) { made = north(in.p, place, in.height, dx, dy, wide); } else { made = surface(in.p, place, in.height, dx, dy, wide); }
  var albedo = vec3f(made.albedo);
  let canopy_share = f32(made.canopy);
  let water = f32(made.water);
  let leafy = f32(made.leafy);
  // A northern map's runways lie on the ground, with its roads: see made.wgsl.
  var paved = vec4f(0.0);
  if (!NORTHERN && !PACIFIC) {
    let turned = mat2x2f(land.runway.w, land.runway.z, -land.runway.z, land.runway.w);
    let across = max(abs(turned * dx), abs(turned * dy));
    paved = pavement(on_runway(in.p), max(across, vec2f(0.05)), place);
  }
  var shade = 1.0;
  var dirt_bump = vec2f(0.0);
  if (TIER >= 2) {
    let uv = (in.p.xz - land.paint.xy) * land.paint.z;
    var there = textureSampleGrad(paint, spread, uv + 0.5, dx * land.paint.z, dy * land.paint.z);
    let inside = smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
    let ragged = textureSample(strokes, repeats, place / 23.0).r;
    var micro = 1.0;
    if (wide < 0.18 && (there.g > 0.02 || there.b > 0.02)) {
      let close = smoothstep(0.18, 0.015, wide);
      let grit = textureSampleLevel(tops, repeats, place / 2.2, log2(max(wide * (512.0 / 2.2), 1.0)));
      let thatch = textureSampleLevel(strokes, repeats, place.yx / 1.9, log2(max(wide * (512.0 / 1.9), 1.0))).g;
      micro = mix(1.0, 0.68 + 0.42 * grit.r + 0.22 * thatch, close);
      dirt_bump = (grit.ba * 2.0 - 1.0) * 0.22 * close * smoothstep(0.20, 0.65, there.g) * inside;
    }
    // Snow lies on yards and verges as it does on the ground round them.
    let buried = 1.0 - 0.90 * winter_at(place);
    let earth = select(vec3f(0.30, 0.235, 0.155), vec3f(0.165, 0.145, 0.112), NORTHERN);
    albedo = mix(albedo, vec3f(0.150, 0.165, 0.072) * (0.8 + 0.4 * ragged) * micro, there.b * inside * 0.8 * (1.0 - canopy_share) * buried);
    albedo = mix(albedo, earth * (0.75 + 0.5 * ragged) * micro, smoothstep(0.25, 0.75, there.g + (ragged - 0.5) * 0.35) * inside * buried);
    dirt_bump *= buried;
    if (RICH && SOFT_SHADE && NORTHERN && winter_at(place) > 0. && away < 110.) {
      let filtered = winter_shade(uv + 0.5, away, there.r);
      there.r = mix(there.r, filtered, 1. - smoothstep(85., 110., away));
    }
    if (PACIFIC) { there.r *= 0.70; }
    shade = 1.0 - there.r * inside * (1.0 - canopy_share * 0.6 * smoothstep(120.0, 500.0, away));
  }
  if (!PLAIN && NORTHERN && all(abs(place+vec2f(44120.,19540.))<vec2f(175.,181.)) && wide<3.) {
    let q = trail_offset(place);
    let trail = bluff_track(place,wide,albedo,q);
    let fade = 1.-smoothstep(0.6,3.,wide);
    albedo = mix(albedo,trail.rgb,fade);
    dirt_bump += q/max(length(q),0.01)*trail.a*fade;
  }
  let lot = place-vec2f(2054.,-39128.);
  if (!PLAIN && NORTHERN && all(abs(lot+vec2f(0.,15.))<vec2f(25.,31.)) && wide<1.6) {
    albedo = ski_lot(lot,wide,albedo);
  }
  albedo = mix(albedo, paved.rgb, paved.a);
  let smooth_ground = 1.0 - paved.a;
  let n = normalize(vec3f(-(made.climb.x + dirt_bump.x) * smooth_ground, 1.0, -(made.climb.y + dirt_bump.y) * smooth_ground));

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
  // A low sun throws a tree's shadow far out from under it, to where the whole sky is open.
  let open = o.sky * mix(1.0, 0.72, canopy_share) * mix(mix(0.56, 0.86, frame.white.z), 1.0, shade);
  var color = albedo * (sun * lit * (facing * hidden + through) + sky_light(n) * open);

  if (PACIFIC) {
    color += albedo * sky_light(vec3f(0.0, 1.0, 0.0)) * (0.7 * canopy_share);
  }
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
    var sky = sky_mirror(normalize(vec3f(bounced.x, max(bounced.y, 0.02), bounced.z)), 0.0);
    // The survey's skyline as seen from each pool, sampled clockwise
    // from north. Interpolate the horizon angle between bearings.
    if (PACIFIC && TIER >= 1 && (distance(place, vec2f(1140.0, 1680.0)) < 300.0 ||
        distance(place, vec2f(-39060.0, 43710.0)) < 300.0)) {
      let bearing = fract(atan2(bounced.x, bounced.z) / 6.2831853) * 64.0;
      let first = u32(bearing);
      let second = (first + 1u) % 64u;
      let snow = place.y > 20000.0;
      let ridge = mix(select(volcano[first], snow_country[first], snow),
                      select(volcano[second], snow_country[second], snow), fract(bearing));
      // The woods on the far shore stand before the hills, and the snow above them has the sun on it.
      let shore = 0.075 + 0.02 * sin(bearing * 9.0) + 0.012 * sin(bearing * 23.0);
      let trees = smoothstep(-0.02, 0.02, shore - bounced.y);
      let silhouette = max(trees, smoothstep(-0.02, 0.02, ridge - bounced.y));
      let hill = vec3f(0.60, 0.64, 0.70) * (sky_light(vec3f(0.0, 1.0, 0.0)) + vec3f(sun) * 0.45);
      sky = mix(sky, mix(hill, vec3f(0.030, 0.055, 0.030) * (sky_light(vec3f(0.0, 1.0, 0.0)) + vec3f(sun) * 0.4), trees), silhouette * 0.9);
    }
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
  color += albedo * (headlamps(in.p) + brake_spill(in.p));
  color = misty(color, in.p, place, in.height, o, sun, lit);
  return vec4f(through_air(color, in.p), 1.0);
}
