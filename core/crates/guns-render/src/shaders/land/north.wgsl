// What grows and lies on a northern map: birch and spruce, bog and tundra, silt, ice and grey rock.
// Used by ground.wgsl in place of its own `surface`.

// Where a share passes one half, unevenly. See `surface`.
fn cut(share: f32, uneven: half, k: half) -> half { return smoothstep(0.5 - k, 0.5 + k, half(share) + uneven * (1.0 - k)); }

// The middle of the front of the city's docks.
const DOCK = vec2f(-39628.0, -7480.0);

fn north(p: vec3f, place: vec2f, height: f32, dx: vec2f, dy: vec2f, wide: f32) -> Surface {
  var m = maps(place, dx, dy);
  let away = length(p);
  let steep = length(m.climb);
  let side = smoothstep(0.35, 0.8, steep);
  let near_map = max(abs(place.x), abs(place.y)) < NEAR_HALF - 100.0;
  // Outside the fine map the far one gives the share of ice where it once gave old fields.
  var kind = vec4f(m.field, 0.0, 0.0, 0.0);
  if (near_map) {
    let s = 1.0 / (2.0 * NEAR_HALF);
    kind = textureSampleGrad(kinds, spread, place * s + 0.5, dx * s, dy * s);
    // The survey takes meltwater and rubble on a glacier for holes in it.
    let hole = max(smoothstep(0.62, 0.80, textureSampleLevel(kinds, blended, place * s + 0.5, 3.0).r) - kind.x, 0.0);
    kind.x += hole;
    m.water = max(m.water - hole, 0.0);
    m.gravel = min(m.gravel + hole, 1.0);
  }
  // Where ships lie it is dredged, so that the tide never bares the bed.
  let berth = place - DOCK;
  let off = dot(berth, vec2f(-0.935, 0.355));
  if (abs(dot(berth, vec2f(0.355, 0.935))) < 480.0 && abs(off - 60.0) < 85.0) {
    m.water = 1.0;
    m.gravel = 0.0;
    kind = vec4f(0.0);
  }
  let farmed_share = select(0.0, m.field, near_map);

  let mid_patch = soft(place / 1900.0 + vec2f(0.37, 0.11));
  var patchy = half2(0.5, mid_patch.g);
  var small = half2(0.5);
  var stand = half4(0.35, 0.5, 0.5, 0.5);
  if (TIER >= 1) {
    patchy = mix(patchy, soft(vec2f(place.x * 0.83 + place.y * 0.56, place.y * 0.83 - place.x * 0.56) / 420.0), between(9000.0, 5500.0, away));
    let turned = vec2f(place.x * 0.31 - place.y * 0.95, place.y * 0.31 + place.x * 0.95);
    small = draped(turned, height, vec2f(m.climb.x * 0.31 - m.climb.y * 0.95, m.climb.y * 0.31 + m.climb.x * 0.95), side, 96.0, wide);
    stand = rounds(turned / 96.0 * 0.5);
  }
  let uneven = (patchy.r - 0.5) * 0.34 + (small.r - 0.5) * 0.26;
  let k = half(clamp(wide / 40.0, 0.10, 0.5));
  let kw = half(clamp(wide / 110.0, 0.02, 0.5));
  let forest = cut(m.forest, uneven, k);
  let level = 1.0 - between(0.06, 0.32, steep);
  let wet = half(m.water) - 0.45 * (1.0 - level) + (small.r - 0.5) * 0.16 * level * between(9.0, 2.0, wide);
  var water = smoothstep(0.5 - kw, 0.5 + kw, wet);
  // A river of silt spreads over its bed in many strands that part and join again. The survey sees only the widest,
  // so the rest are drawn along the way the valley runs.
  let gravel_bed = saturate(m.gravel - kind.x - kind.y - kind.z);
  var river = half(saturate((m.water + gravel_bed) * 3.0 - 1.2)) * level * half(smoothstep(3.0, 6.0, height)) * between(420.0, 300.0, height) * half(near_map);
  var bar = half(0.0);
  var damp = half(0.0);
  if (river > 0.0) {
    // A lake has no gravel about it, and ice and streets are not gravel, though they are as bare.
    let round_it = textureSampleLevel(near_cover, blended, place / (2.0 * NEAR_HALF) + 0.5, 3.0);
    let about = round_it.b;
    river *= half(smoothstep(0.03, 0.14, round_it.a - dot(textureSampleLevel(kinds, blended, place / (2.0 * NEAR_HALF) + 0.5, 2.5).rb, vec2f(1.5, 1.3))));
    let south = place.y > 21500.0 + 1200.0 * f32(mid_patch.r) && place.x < 14000.0;
    let ahead = select(vec2f(-0.87, 0.49), vec2f(-0.36, -0.93), south);
    let q = vec2f(dot(place, ahead), dot(place, vec2f(ahead.y, -ahead.x)));
    let wander = f32(mid_patch.r - 0.5) * 260.0;
    let broad = soft(vec2f(q.x / 5200.0, (q.y + wander) / 1150.0));
    var fine = half2(0.5);
    if (TIER >= 1) { fine = soft(vec2f(q.x / 1700.0, (q.y + wander * 0.4) / 330.0) + 0.37); }
    // Lines of equal height in a drawn-out cloud part and join just as the strands do.
    let line = half(0.030 + wide * 0.0016);
    let first = smoothstep(line, line * 0.45, abs(broad.r - 0.5));
    let second = smoothstep(line * 0.9, line * 0.35, abs(fine.r - 0.5)) * smoothstep(half(0.35), half(0.6), broad.g) * between(16.0, 5.0, wide);
    let runs = max(first, second) * half(smoothstep(0.015, 0.20, about) * 0.75 + 0.25 * smoothstep(0.42, 0.60, f32(broad.g)));
    bar = river * water * smoothstep(half(0.50), half(0.60), broad.g * 0.6 + fine.g * 0.4) * (1.0 - max(first, second)) * half(smoothstep(0.98, 0.70, about) * 0.6 + 0.4);
    damp = river * smoothstep(line * 4.5, line * 0.8, min(abs(broad.r - 0.5), abs(fine.r - 0.5) * 1.6));
    water = max(water * (1.0 - bar), river * runs * (1.0 - water));
  }
  // Bars that are landed on: see guns_world::bars.
  let landing = half3(bar_at(place));
  bar = max(bar, landing.x);
  water *= 1.0 - landing.x;
  let winter = half(land.look.w);
  // Still water freezes. The tide keeps the inlet open.
  let frozen = water * winter * (1.0 - half(smoothstep(0.35, 0.60, m.green)) * (1.0 - half(smoothstep(0.25, 0.50, m.bright))) * between(12.0, 4.0, height));
  water -= frozen;
  let bare = max(cut(m.gravel, uneven * 0.6, k), bar);
  let field = half(smoothstep(0.42, 0.58, farmed_share));
  let green = half(m.green);
  let bright = half(m.bright);
  let autumn = half(land.season.y);
  let up = height + (f32(mid_patch.r) - 0.5) * 260.0 + (f32(patchy.r) - 0.5) * 90.0;

  // Open ground: dry grass low down; then willow and dwarf birch turning; then red and ochre tundra, thinner and
  // greyer with height.
  let fleck = mix(patchy.g, stand.g, between(6.0, 2.0, wide) * 0.5);
  var open = mix(half3(0.270, 0.225, 0.110), half3(0.125, 0.155, 0.060), smoothstep(half(0.22), half(0.75), green + (mid_patch.r - 0.5) * 0.5 + (1.0 - autumn) * 0.6));
  var heath = mix(half3(0.235, 0.165, 0.055), mix(half3(0.205, 0.070, 0.034), half3(0.125, 0.125, 0.052), smoothstep(half(0.40), half(0.62), mid_patch.g)), smoothstep(half(0.38), half(0.60), fleck));
  heath = mix(mix(half3(0.098, 0.128, 0.046), half3(0.150, 0.158, 0.075), fleck), heath, autumn);
  open = mix(open, heath, between(430.0, 700.0, up));
  open = mix(open, half3(0.185, 0.150, 0.105), between(900.0, 1250.0, up) * 0.75);
  // Bog: rust and straw round dark pools.
  let bog = cut(kind.w, uneven, k) * between(500.0, 350.0, height);
  let moss = mix(mix(half3(0.150, 0.125, 0.052), half3(0.205, 0.120, 0.052), autumn), mix(half3(0.175, 0.180, 0.080), half3(0.265, 0.205, 0.090), autumn), smoothstep(half(0.35), half(0.65), patchy.r * 0.6 + small.g * 0.4));
  let pool = smoothstep(half(0.30), half(0.22), small.r * 0.6 + patchy.r * 0.4) * between(14.0, 5.0, wide);
  open = mix(open, mix(moss, half3(0.030, 0.030, 0.026), pool), bog);
  open *= 0.78 + 0.44 * patchy.g;
  var albedo = open;
  var bump = half2(0.0);
  let bare_of_trees = (1.0 - forest) * (1.0 - water);

  if (field > 0.0) {
    var crop = half3(field_color(m.green, m.bright)) * (0.88 + 0.24 * mid_patch.r);
    if (TIER >= 1) {
      // The way it was mown runs along or across the section lines, which run north and across.
      let lot = floor(place / 402.0);
      let along = chance(mixed(vec2i(lot), 611u)) < 0.6;
      let across = select(place.x, place.y, along);
      let swath = half(chance(mixed(vec2i(i32(floor(across / 9.0)), i32(lot.x * 31.0 + lot.y)), 612u)) - 0.5);
      crop *= 1.0 + swath * 0.22 * between(5.0, 1.5, wide);
      if (TIER >= 2) {
        let stalks = half(sin(across * 2.1)) * between(1.2, 0.4, wide);
        crop *= 1.0 + 0.10 * stalks;
      }
    }
    albedo = mix(albedo, crop, field);
  }

  if (TIER >= 1) {
    // Alder and willow, where the ground is too far off for real bushes.
    let brush = smoothstep(half(0.47), half(0.70), stand.r * 0.55 + mid_patch.r * 0.30 + patchy.r * 0.30) * between(0.8, 3.5, wide) * between(780.0, 520.0, up) * (1.0 - field) * (1.0 - bog * 0.5);
    albedo = mix(albedo, mix(half3(0.070, 0.088, 0.034), mix(half3(0.095, 0.120, 0.040), half3(0.265, 0.180, 0.038), autumn), step(half(0.55), stand.g)), brush * 0.6);
    if (TIER >= 2) {
      let near = between(1100.0, 650.0, away) * bare_of_trees;
      let grain = near * between(0.9, 0.2, wide);
      let tussock = rounds(place / 61.0);
      let tuft = rounds(vec2f(place.y, -place.x) / 19.0 + 0.3);
      let rough = soft(vec2f(place.y * 0.9 + place.x * 0.44, place.x * 0.9 - place.y * 0.44) / 21.0);
      let calm = 1.0 - field * 0.7;
      albedo *= mix(1.0, 0.62 + 0.52 * rough.r + 0.20 * tussock.r, grain * calm) * mix(1.0, 0.70 + 0.5 * tuft.r, grain * between(0.5, 0.15, wide));
      albedo = mix(albedo, albedo * mix(half3(0.72, 0.84, 0.64), half3(1.30, 1.17, 1.02), smoothstep(half(0.25), half(0.75), rough.g)), grain * 0.55 * calm);
      // From a man's height the round tussocks would pass for cobbles, and it is stems and dead leaves that show.
      let close = between(0.10, 0.012, wide);
      let stems = soft(vec2f(place.x * 0.8 + place.y * 0.6, (place.y * 0.8 - place.x * 0.6) * 2.7) / 3.1).r * 0.6 + soft(vec2f(place.y * 0.95 - place.x * 0.3, (place.x * 0.95 + place.y * 0.3) * 2.2) / 1.3).g * 0.4;
      albedo *= mix(1.0, 0.42 + 1.16 * stems, close * grain);
      bump += (slope(tussock) * 0.32 * rough.r * (1.0 - 0.80 * close) + slope(tuft) * 0.35 * between(0.5, 0.15, wide) * (1.0 - 0.65 * close)) * grain * calm;
    }
  }

  // Ground with nothing on it: river gravel and scree, tidal mud, ice, and towns.
  var sheen = landing.x * landing.y * 0.30;
  if (bare > 0.0) {
    // Cobbles and sand, sorted by old floods into long tongues.
    let bend = f32(mid_patch.r) * 90.0;
    let tongue = soft(vec2f(place.x * 0.94 - place.y * 0.34 + bend, (place.y * 0.94 + place.x * 0.34 + bend) * 0.6) / 410.0 + 0.17);
    var ground = mix(half3(0.172, 0.168, 0.160), half3(0.255, 0.246, 0.228), smoothstep(half(0.25), half(0.75), tongue.g * 0.35 + patchy.r * 0.45 + small.g * 0.2)) * (0.82 + 0.34 * small.r);
    if (TIER >= 2) {
      let stones = rounds(place / 27.0);
      ground *= mix(1.0, 0.62 + 0.75 * stones.r, between(1.1, 0.3, wide) * between(1100.0, 650.0, away));
    }
    // Where a strand ran last week it is darker.
    ground *= 1.0 - 0.48 * damp * (1.0 - landing.x);
    if (landing.x > 0.0) {
      // Fine and pale where it is firm, larger stones at the edges, and dark smooth silt where it is not.
      let cobbles = half4(textureSampleLevel(tops, repeats, place / 11.0, log2(max(wide * 46.0, 1.0))));
      var fit = half3(0.265, 0.258, 0.242) * (0.90 + 0.16 * small.r) * mix(half(1.0), 0.50 + 0.95 * cobbles.r, landing.z * between(0.5, 0.05, wide));
      fit = mix(fit, half3(0.125, 0.118, 0.106) * (0.92 + 0.14 * small.g), landing.y);
      ground = mix(ground, fit, landing.x);
    }
    let whole = max(m.gravel, 0.05);
    let ice = cut(f32(kind.x) / whole, uneven * 0.7, k);
    let mud = cut(f32(kind.y) / whole, uneven, k);
    let town = half(clamp(kind.z / whole, 0.0, 1.0)) * (1.0 - ice) * (1.0 - mud);
    // Lawns and trees, drives and yards: the roads and the houses are drawn on top.
    let plot = half(textureSample(tops, repeats, vec2f(place.x * 0.97 + place.y * 0.24, place.y * 0.97 - place.x * 0.24) / 1330.0).g);
    let paved = smoothstep(half(0.50), half(0.78), small.r * 0.42 + plot * 0.33 + (1.0 - green) * 0.40);
    var yard = mix(mix(half3(0.110, 0.125, 0.050), half3(0.190, 0.165, 0.082), patchy.r), half3(0.150, 0.138, 0.118), paved);
    yard = mix(yard, mix(half3(0.075, 0.100, 0.036), half3(0.230, 0.160, 0.035), autumn), smoothstep(half(0.58), half(0.75), stand.r * 0.5 + patchy.r * 0.5) * (1.0 - paved) * 0.7);
    ground = mix(ground, yard * (0.78 + 0.44 * patchy.g), town);
    if (mud > 0.0) {
      // Channels wind across it, and what is lowest is wettest.
      let vein = abs(patchy.r - 0.5 + (small.r - 0.5) * 0.35);
      let run = smoothstep(half(0.055), half(0.015), vein) * between(40.0, 10.0, wide);
      sheen = max(sheen, mud * max(run * 0.9, smoothstep(half(0.55), half(0.30), mid_patch.r) * 0.45));
      ground = mix(ground, half3(0.168, 0.152, 0.132) * (0.82 + 0.30 * small.g + 0.20 * patchy.g), mud);
    }
    if (ice > 0.0) {
      // Dirty bands are what the photograph saw. Cracks open across the flow, most where the ice bends.
      let clean = smoothstep(half(0.20), half(0.60), bright + (patchy.r - 0.5) * 0.25);
      let blue = smoothstep(half(0.35), half(0.85), green * 0.6 + mid_patch.r * 0.5);
      var white = mix(half3(0.205, 0.198, 0.190), mix(half3(0.53, 0.65, 0.74), half3(0.32, 0.56, 0.72), blue), clean);
      let flow = on_ice(place);
      // Rock that fell on it higher up is carried down in long dark lines.
      let load = soft(vec2f(flow.y / 5200.0, flow.x / 60000.0) + 0.13).g;
      let moraine = smoothstep(half(0.71), half(0.76), load + (patchy.r - 0.5) * 0.06) * between(700.0, 450.0, height);
      if (TIER >= 1) {
        let broken = smoothstep(half(0.30), half(0.56), mid_patch.g * 0.7 + patchy.g * 0.3 + half(clamp(steep, 0.0, 0.4))) * between(1100.0, 800.0, height);
        // Cracks lie across the flow, one behind another, each as long as a street.
        let cracks = soft(vec2f(flow.x / 330.0, flow.y / 1500.0));
        let fine = soft(vec2f(flow.x / 61.0, flow.y / 290.0) + 0.41);
        let blend = between(5.0, 1.6, wide);
        let crest = mix(cracks.r, fine.r, blend * 0.5);
        let split = min(abs(cracks.r - 0.5), abs(fine.r - 0.5) * 1.6);
        let gap = smoothstep(half(0.060), half(0.018), split) * broken;
        white *= 0.90 + 0.20 * small.g;
        // Old dust along the backs of the ridges.
        white = mix(white, half3(0.36, 0.37, 0.37), smoothstep(half(0.56), half(0.72), fine.g) * broken * 0.40 * blend);
        // Deep in a crack only blue is left of the light.
        let deep = mix(half3(0.075, 0.245, 0.385), half3(0.190, 0.420, 0.560), between(3.0, 14.0, wide));
        white = mix(white, deep, gap * mix(half(0.45), half(0.92), between(16.0, 4.0, wide)));
        bump += half2(normalize(place - ICE_FROM)) * (crest - 0.5) * broken * ice * 2.4 * between(12.0, 3.0, wide);
      }
      white = mix(white, half3(0.150, 0.142, 0.132) * (0.8 + 0.4 * small.r), moraine * 0.85);
      ground = mix(ground, white, ice);
    }
    albedo = mix(albedo, ground, bare);
  }

  // Grey rock, in bands that stand on end.
  let rocky = smoothstep(half(0.60), half(0.92), half(steep) + (patchy.r - 0.5) * 0.35 + between(1000.0, 1700.0, height) * 0.25) * (1.0 - forest * 0.85) * (1.0 - bare * half(kind.x));
  if (rocky > 0.0) {
    let layer = half(textureSampleLevel(strokes, repeats, vec2f((place.x * 0.55 + place.y * 0.83) / 2100.0, height / 900.0), 1.0).g);
    let rock = mix(half3(0.155, 0.152, 0.150), half3(0.225, 0.205, 0.180), smoothstep(half(0.35), half(0.65), layer)) * (0.62 + 0.72 * small.r);
    albedo = mix(albedo, rock, rocky);
  }

  // Woods: gold birch and near-black spruce.
  let clumps = rounds(vec2f(place.y, -place.x) / 2300.0 + vec2f(0.21, 0.63));
  var crown = half4(0.5);
  var group = clumps;
  if (TIER >= 1) {
    crown = rounds(place / 400.0);
    group = rounds(vec2f(place.x * 0.6 - place.y * 0.8, place.y * 0.6 + place.x * 0.8) / 900.0);
  }
  let single = between(6.0, 1.7, wide);
  let which = mix(mix(clumps.g, group.g, between(26.0, 9.0, wide)), crown.g, single);
  let spruce = smoothstep(half(0.30), half(0.70), green + (patchy.r - 0.5) * 0.45 + (which - 0.5) * mix(half(0.30), half(1.1), single));
  let turned_leaf = clamp(mid_patch.r * 0.7 + (which - 0.5) * 0.8 + 0.18, half(0.0), half(1.0));
  var leaf = mix(half3(0.105, 0.135, 0.040), half3(0.330, 0.215, 0.030), smoothstep(half(0.22), half(0.55), turned_leaf) * autumn);
  leaf = mix(leaf, half3(0.300, 0.140, 0.028), smoothstep(half(0.72), half(0.95), turned_leaf) * autumn * 0.7);
  let needle = half3(0.026, 0.042, 0.027) * (0.8 + 0.6 * which);
  var wood = mix(leaf, needle, spruce) * (0.75 + 0.5 * patchy.r);
  wood *= mix(0.66 + 0.52 * group.r, half(1.0), single);
  if (TIER >= 2) { wood = mix(mix(half3(0.052, 0.047, 0.024), wood * 0.40, 0.25 + 0.75 * spruce) * (0.6 + 0.8 * small.r), wood, between(500.0, 1700.0, away) * 0.75); }
  albedo = mix(albedo, wood, forest);

  let bank = between(0.16, 0.36, m.water) * (1.0 - water) * between(14.0, 4.0, wide);
  albedo = mix(albedo, half3(0.190, 0.178, 0.160) * (0.60 + 0.45 * small.g + 0.40 * patchy.g), bank * 0.85);

  // The first snow of autumn lies thin: it fills the hollows and leaves the ribs.
  let cold = height - land.season.x + (f32(mid_patch.r) - 0.5) * 300.0 + (f32(patchy.r) - 0.5) * 190.0 + (f32(small.r) - 0.5) * 120.0 + m.climb.y * 190.0;
  let snow = between(-70.0, 260.0, cold - steep * 230.0) * (1.0 - water);
  albedo = mix(albedo, half3(0.80, 0.83, 0.88), snow * (1.0 - forest * 0.75));

  if (winter > 0.0) {
    // The wind takes it off the ribs and lays it in the hollows, in long drifts that lie across the wind.
    let along = vec2f(place.x * 0.80 + place.y * 0.60, place.y * 0.80 - place.x * 0.60);
    var drift = half2(0.5);
    var ripple = half4(0.5);
    if (TIER >= 1) { drift = soft(along / vec2f(38.0, 130.0)); }
    if (TIER >= 2) { ripple = rounds(along / vec2f(9.0, 31.0)); }
    let lies = between(1.05, 0.50, steep + (f32(small.r) - 0.5) * 0.55 + (f32(patchy.r) - 0.5) * 0.45);
    let deep = max(lies, frozen * smoothstep(half(0.30), half(0.52), drift.r * 0.6 + patchy.g * 0.4));
    // Bare ice between the drifts on a lake: dark, and cracked white.
    let crack = smoothstep(half(0.030), half(0.010), abs(small.g - 0.5)) * between(4.0, 0.8, wide);
    albedo = mix(albedo, mix(half3(0.115, 0.165, 0.195), half3(0.50, 0.57, 0.62), crack * 0.7), frozen);
    let white = half3(SNOW) * (0.90 + 0.12 * drift.g) * (0.97 + 0.06 * ripple.r);
    // A wood keeps its dark: snow on the ground under it, and a dusting on the crowns.
    let under = mix(half(0.62), half(0.30), between(250.0, 1400.0, away));
    albedo = mix(albedo, white, winter * deep * mix(half(1.0), under, forest));
    let near = between(900.0, 300.0, away) * deep * winter * (1.0 - forest);
    bump = mix(bump, half2(0.0), deep * winter * 0.75);
    bump += (half2(drift.r - 0.5, drift.g - 0.5) * 0.42 + slope(ripple) * 0.16 * between(0.6, 0.1, wide)) * near;
  }
  // Ice that has broken off a glacier lies in the water before it.
  if (near_map && water > 0.5 && height > 3.0) {
    let ice_about = textureSampleLevel(kinds, blended, place / (2.0 * NEAR_HALF) + 0.5, 4.0).r;
    if (ice_about > 0.02) {
      let thick = half(smoothstep(0.02, 0.35, ice_about));
      let far = log2(max(wide * 0.57, 1.0));
      let large = half4(textureSampleLevel(tops, repeats, place / 900.0 + 0.2, far));
      let brash = half4(textureSampleLevel(tops, repeats, place / 230.0, far + 2.0));
      let bergs = smoothstep(half(0.45), half(0.60), large.r) * step(half(0.93) - thick * 0.30, large.g) * between(900.0, 1500.0, away);
      let bits = smoothstep(half(0.44), half(0.58), brash.r + (small.r - 0.5) * 0.2) * step(half(1.02) - thick * 0.36 - (patchy.r - 0.5) * 0.9, brash.g) * between(9.0, 3.0, wide) * between(330.0, 800.0, away);
      let floats = max(bergs, bits * 0.9);
      albedo = mix(albedo, mix(half3(0.24, 0.50, 0.63), half3(0.70, 0.78, 0.83), saturate((max(brash.r, large.r * bergs) - 0.42) * 3.2) * (0.6 + 0.4 * brash.g)), floats);
      bump = mix(bump, slope(large) * 0.8 + slope(brash) * 0.5, floats);
      water *= 1.0 - floats;
    }
  }
  bump += forest * (slope(crown) * 0.75 * between(8.0, 1.7, wide) + slope(group) * 0.55 * (1.0 - single) + slope(clumps) * 0.45);
  let leafy = mix(half(0.55), half(0.40), forest) * (1.0 - rocky) * (1.0 - snow) * (1.0 - bare) * (1.0 - winter * 0.8);
  // Silt from the glaciers: grey-brown in the inlet, turquoise in the lakes, and the deep sea clear.
  let silt = green * mix(half3(0.160, 0.160, 0.152), half3(0.085, 0.225, 0.250), smoothstep(half(0.10), half(0.75), bright));
  var depths = mix(half3(0.012, 0.024, 0.026) + silt, half3(0.205, 0.215, 0.205), river * 0.9);
  var slick = half(0.0);
  var scum = half(0.0);
  // The inlet and its two arms: thirty feet of tide run through them twice a day, brown with rock flour. It runs
  // along the arms, one to the north-east and one to the south-east, in lanes that slide past each other.
  let tidal = water * half(smoothstep(0.35, 0.60, m.green)) * (1.0 - half(smoothstep(0.25, 0.50, m.bright))) * between(12.0, 4.0, height);
  if (tidal > 0.0) {
    let way = mix(0.70, 2.02, smoothstep(-14000.0, -27000.0, place.y));
    let ahead = vec2f(sin(way), cos(way));
    let run = vec2f(dot(place, ahead), dot(place, vec2f(ahead.y, -ahead.x)));
    let drift = frame.sun.w * 2.2;
    let bend = f32(mid_patch.r - 0.5) * 420.0 + f32(patchy.r - 0.5) * 60.0;
    let lanes = soft(vec2f((run.x - drift) / 9000.0, (run.y + bend) / 1700.0));
    var eddy = half2(0.5);
    if (TIER >= 1) { eddy = soft(vec2f((run.x - drift * 1.3) / 1500.0, (run.y + bend * 0.6) / 260.0) + 0.31); }
    let lane = lanes.r * 0.62 + eddy.r * 0.38;
    // Thick water beside thinner, and paler over the shoals.
    depths *= mix(half3(0.74, 0.78, 0.84), half3(1.26, 1.20, 1.12), smoothstep(half(0.32), half(0.68), lane)) * tidal + (1.0 - tidal);
    let shoal = between(0.99, 0.72, m.water) * tidal;
    depths = mix(depths, half3(0.200, 0.182, 0.155), shoal * 0.75);
    slick = smoothstep(half(0.46), half(0.70), lanes.g * 0.5 + eddy.g * 0.5) * tidal;
    // Foam and sticks gather along the seams.
    let seam = abs(lane - 0.5);
    scum = smoothstep(half(0.012), half(0.002), seam) * smoothstep(half(0.45), half(0.70), small.g) * between(7.0, 1.5, wide) * tidal * 0.7;
  }
  return Surface(albedo, m.climb + vec2f(bump), leafy, max(water, sheen * (1.0 - water) * 0.55), forest, depths, slick, scum);
}
