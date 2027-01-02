// What grows and lies on a northern map: birch and spruce, bog and tundra, silt, ice and grey rock.
// Used by ground.wgsl in place of its own `surface`.

// Where a share passes one half, unevenly. See `surface`.
fn cut(share: f32, uneven: half, k: half) -> half { return smoothstep(0.5 - k, 0.5 + k, half(share) + uneven * (1.0 - k)); }

// The middle of the front of the city's docks.
const DOCK = vec2f(-39628.0, -7480.0);

struct IcePans { cover: f32, tone: f32, rim: f32, falls: vec2f }

fn ice_number(c: vec2f) -> vec3f {
  var v = vec3u(bitcast<u32>(i32(c.x)), bitcast<u32>(i32(c.y)), 7u) * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> vec3u(16u);
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return vec3f(v) * (1.0 / 4294967295.0);
}

// Floes of about one size: each is the ground nearest to its own middle, less a lead of water round it. `share` of
// them are there. Too far off to be told apart, they are an even shade.
fn ice_pans(at: vec2f, size: f32, share: f32, lead: f32, wide: f32) -> IcePans {
  let apart = f32(between(size * 0.40, size * 0.12, wide));
  let even = saturate(share) * (1.0 - min(2.0 * lead / size, 0.6));
  if (apart <= 0.0) { return IcePans(even, 0.5, 0.0, vec2f(0.0)); }
  let p = at / size;
  let corner = floor(p);
  var first = 9.0;
  var second = 9.0;
  var number = 0.0;
  var out = vec2f(0.0);
  for (var i = 0; i < 9; i++) {
    let c = corner + vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
    let n = ice_number(c);
    let d = p - c - 0.13 - n.xy * 0.74;
    let far = dot(d, d);
    if (far < first) { second = first; first = far; number = n.z; out = d; } else { second = min(second, far); }
  }
  let middle = sqrt(first);
  // Metres in from the water.
  let inward = (sqrt(second) - middle) * 0.5 * size - lead * 0.5;
  let soft_edge = max(wide * 0.7, 0.25);
  let here = smoothstep(-soft_edge, soft_edge, inward) * step(number, share);
  let band = 0.5 + size * 0.022;
  let rim = smoothstep(band * 2.0, band * 0.6, inward) * f32(between(band * 2.2, band * 0.6, wide));
  // Steep at the water, and a little down again behind the rim.
  let slant = smoothstep(band, 0.0, inward) * 0.9 - smoothstep(band * 2.6, band * 1.4, inward) * smoothstep(band * 0.8, band * 1.3, inward) * 0.35;
  return IcePans(mix(even, here, apart), mix(0.5, fract(number * 57.0), apart), rim * apart,
    out * (-slant * apart * f32(between(band * 2.2, band * 0.6, wide)) / max(middle, 0.001)));
}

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
    if (!PLAIN) {
      // The survey takes meltwater and rubble on a glacier for holes in it.
      let hole = max(smoothstep(0.62, 0.80, textureSampleLevel(kinds, blended, place * s + 0.5, 3.0).r) - kind.x, 0.0);
      kind.x += hole;
      m.water = max(m.water - hole, 0.0);
      m.gravel = min(m.gravel + hole, 1.0);
    }
  }
  // Where ships lie it is dredged, so that the tide never bares the bed.
  let berth = place - DOCK;
  let off = dot(berth, vec2f(-0.935, 0.355));
  if (!PLAIN && !PACIFIC && abs(dot(berth, vec2f(0.355, 0.935))) < 480.0 && abs(off - 60.0) < 85.0) {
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
    patchy = mix(patchy, soft(heath_region(place)), between(9000.0, 5500.0, away));
    let turned = heath_uv(place)*96.;
    small = draped(turned, height, vec2f(m.climb.x * 0.31 - m.climb.y * 0.95, m.climb.y * 0.31 + m.climb.x * 0.95), side, 96.0, wide);
    stand = rounds(turned / 96.0 * 0.5);
  }
  let uneven = (patchy.r - 0.5) * 0.34 + (small.r - 0.5) * 0.26;
  let k = half(clamp(wide / 40.0, 0.10, 0.5));
  let kw = half(clamp(wide / 110.0, 0.02, 0.5));
  // At driving distances the survey boundary runs through gaps between
  // individual trees. Feather the litter into the meadow across that band.
  let floor_view = between(420., 140., away) * (1. - half(winter_at(place)));
  let forest = cut(m.forest, uneven, k + floor_view * 0.19);
  let level = 1.0 - between(0.06, 0.32, steep);
  let wet = half(m.water) - 0.45 * (1.0 - level) + (small.r - 0.5) * 0.16 * level * between(9.0, 2.0, wide);
  var water = smoothstep(0.5 - kw, 0.5 + kw, wet);
  // A river of silt spreads over its bed in many strands that part and join again. The survey sees only the widest,
  // so the rest are drawn along the way the valley runs.
  let gravel_bed = saturate(m.gravel - kind.x - kind.y - kind.z);
  var river = half(saturate((m.water + gravel_bed) * 3.0 - 1.2)) * level * half(smoothstep(3.0, 6.0, height)) * between(420.0, 300.0, height) * half(near_map);
  var bar = half(0.0);
  var damp = half(0.0);
  if (!PACIFIC && river > 0.0) {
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
  var landing = half3(0.0);
  if (!PLAIN && !PACIFIC) { landing = half3(bar_at(place)); }
  bar = max(bar, landing.x);
  water *= 1.0 - landing.x;
  var winter = half(winter_at(place));
  if (PACIFIC) {
    // Where the snow ends it lies in patches.
    let rim = clamp(0.62 + 0.55 * (f32(patchy.r) - 0.5) + 0.45 * (f32(small.r) - 0.5), 0.40, 0.88);
    winter = half(land.look.w * smoothstep(rim - 0.09, rim + 0.09, coast_cold(place)));
  }
  // Still water freezes. The tide keeps the inlet open.
  // The sea, which the tide keeps open. A lake freezes, and so does the sea in the far north.
  var salt = half(smoothstep(0.35, 0.60, m.green)) * (1.0 - half(smoothstep(0.25, 0.50, m.bright))) * between(12.0, 4.0, height);
  // The tints of the coast map give the climate instead.
  if (PACIFIC) { salt = between(6.0, 2.0, height) * half(smoothstep(0.25, 0.75, coast_zone(place) + 0.5 * (f32(mid_patch.r) - 0.5))); }
  let frozen = water * winter * (1.0 - salt);
  water -= frozen;
  let lies = between(1.05, 0.50, steep + (f32(small.r) - 0.5) * 0.55 + (f32(patchy.r) - 0.5) * 0.45);
  // A wood keeps its dark: snow on the ground under it, and a dusting on the crowns.
  let under = mix(half(0.62), half(0.30), between(250.0, 1400.0, away));
  // How much of open ground's own colour is left to see between the trees and the snow. The drifts only add to that
  // cover, so where this is nothing none of it need be worked out: most of the country in December.
  let seen = (1.0 - forest) * (1.0 - winter * lies * mix(half(1.0), under, forest));
  let detail = smoothstep(half(0.0), half(0.04), seen);
  let bare = max(cut(m.gravel, uneven * 0.6, k), bar);
  let field = half(smoothstep(0.42, 0.58, farmed_share));
  let green = half(m.green);
  let bright = half(m.bright);
  let autumn = half(land.season.y);
  let up = height + (f32(mid_patch.r) - 0.5) * 260.0 + (f32(patchy.r) - 0.5) * 90.0;

  var albedo = half3(0.0);
  var bump = half2(0.0);
  var sheen = half(0.0);
  // All four lanes must contribute to derivatives even when only one
  // exposes grass or gravel at a snow or forest edge. Keep samples lazy.
  let domes = place / 61.0;
  let sprays = vec2f(place.y, -place.x) / 19.0 + 0.3;
  let weave = vec2f(place.y * 0.9 + place.x * 0.44, place.x * 0.9 - place.y * 0.44) / 21.0;
  let dome_dx = dpdx(domes); let dome_dy = dpdy(domes);
  let spray_dx = dpdx(sprays); let spray_dy = dpdy(sprays);
  let weave_dx = dpdx(weave); let weave_dy = dpdy(weave);
  let stone_uv = place / 27.0;
  let stone_dx = dpdx(stone_uv); let stone_dy = dpdy(stone_uv);
  let plot_uv = vec2f(place.x * 0.97 + place.y * 0.24, place.y * 0.97 - place.x * 0.24) / 1330.0;
  let plot_dx = dpdx(plot_uv); let plot_dy = dpdy(plot_uv);
  let bend = f32(mid_patch.r) * 90.0;
  let tongue_uv = vec2f(place.x * 0.94 - place.y * 0.34 + bend, (place.y * 0.94 + place.x * 0.34 + bend) * 0.6) / 410.0 + 0.17;
  let tongue_dx = dpdx(tongue_uv); let tongue_dy = dpdy(tongue_uv);
  if (seen > 0.0) {
    // Open ground: dry grass low down; then willow and dwarf birch turning; then red and ochre tundra, thinner and
    // greyer with height.
    let fleck = mix(patchy.g, stand.g, between(6.0, 2.0, wide) * 0.5);
    var open = mix(half3(0.270, 0.225, 0.110), half3(0.125, 0.155, 0.060), smoothstep(half(0.22), half(0.75), green + (mid_patch.r - 0.5) * 0.5 + (1.0 - autumn) * 0.6));
    var heath = mix(half3(0.235, 0.165, 0.055), mix(half3(0.205, 0.070, 0.034), half3(0.125, 0.125, 0.052), smoothstep(half(0.40), half(0.62), mid_patch.g)), smoothstep(half(0.38), half(0.60), fleck));
    heath = mix(mix(half3(0.098, 0.128, 0.046), half3(0.150, 0.158, 0.075), fleck), heath, autumn);
    open = mix(open, heath, between(430.0, 700.0, up));
    open = mix(open, half3(0.185, 0.150, 0.105), between(900.0, 1250.0, up) * 0.75);
    if (TIER >= 1) {
      let mat = between(370.,740.,height)*(1.-between(980.,1280.,height))
        *(1.-between(0.22,0.62,steep))*between(1500.,750.,away);
      let tuft = smoothstep(half(0.32),half(0.69),stand.r*0.55+small.g*0.45);
      open = mix(open,half3(sedge_color(vec2f(patchy),f32(tuft)))*(0.64+0.64*tuft),mat*0.64);
    }
    // Bog: rust and straw round dark pools.
    let bog = cut(kind.w, uneven, k) * between(500.0, 350.0, height);
    let moss = mix(mix(half3(0.150, 0.125, 0.052), half3(0.205, 0.120, 0.052), autumn), mix(half3(0.175, 0.180, 0.080), half3(0.265, 0.205, 0.090), autumn), smoothstep(half(0.35), half(0.65), patchy.r * 0.6 + small.g * 0.4));
    let pool = smoothstep(half(0.30), half(0.22), small.r * 0.6 + patchy.r * 0.4) * between(14.0, 5.0, wide);
    open = mix(open, mix(moss, half3(0.030, 0.030, 0.026), pool), bog);
    open *= 0.78 + 0.44 * patchy.g;
    albedo = open;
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
      if (TIER >= 2 && detail > 0.0 && away < 1100.0 && bare_of_trees > 0.0 && bare < 1.0) {
        let near = between(1100.0, 650.0, away) * bare_of_trees;
        let grain = near * between(0.9, 0.2, wide);
        // Tussock domes read well from 100 m up, but turn into cobblestone bubbles within ~20 m of a car or walker.
        let mid_scale = between(0.05, 0.24, wide);
        let tussock = half4(textureSampleGrad(tops, repeats, domes, dome_dx, dome_dy));
        let tuft = half4(textureSampleGrad(tops, repeats, sprays, spray_dx, spray_dy));
        let rough = half2(textureSampleGrad(strokes, repeats, weave, weave_dx, weave_dy).rg);
        // Mown residential lawns and farmland do not have wild tundra tussock mounds.
        let urban_lawn = half(smoothstep(0.08, 0.38, kind.z));
        let calm = (1.0 - field * 0.7) * (1.0 - urban_lawn * 0.90);
        let veg_only = (1.0 - bare) * detail;
        albedo *= mix(1.0, 0.66 + 0.48 * rough.r + 0.16 * tussock.r * mid_scale, grain * calm * veg_only)
          * mix(1.0, 0.76 + 0.42 * tuft.r, grain * between(0.5, 0.15, wide) * mid_scale * veg_only * (1.0 - urban_lawn * 0.85));
        albedo = mix(albedo, albedo * mix(half3(0.74, 0.85, 0.66), half3(1.26, 1.15, 1.00), smoothstep(half(0.25), half(0.75), rough.g)), grain * 0.50 * calm * veg_only);
        bump += (slope(tussock) * 0.28 * rough.r + slope(tuft) * 0.30 * between(0.5, 0.15, wide)) * grain * calm * mid_scale * veg_only;
        // Resolve the shrub beds before the individual sprays come into
        // view. Keep the low, dark litter between them, flecked with straw.
        let grove = half(heath_cover(vec2f(patchy),height,steep)) * near * calm * veg_only;
        let crown = smoothstep(half(0.30),half(0.70),tussock.r*0.46 + rough.g*0.34 + tuft.r*0.20);
        let leaf = half3(willow_color(f32(patchy.r),f32(crown)));
        albedo = mix(albedo,leaf*(0.50+0.83*crown),grove*0.65);
        bump += (slope(tussock)*0.30 + slope(tuft)*0.17) * grove * between(0.47,0.06,wide);
        // Darken the soil under the larger sprays. Fade at cell edges so
        // two neighbouring roots never make a straight seam. This uses
        // the same world cell as grass.wgsl, without another texture read.
        if (grove > 0. && away < 105.) {
          let grid = place/land.grass.z;
          let cell = vec2i(floor(grid));
          let bed = fract(grid);
          let d = (bed-heath_root(cell,501u,mixed(cell,501u)))*land.grass.z;
          let shelter = 1.-smoothstep(0.025,0.49,dot(d,d));
          let border = min(bed,1.-bed);
          let fade = smoothstep(0.,0.095,min(border.x,border.y)) * (1.-smoothstep(52.,105.,away));
          albedo *= 1.-0.66*grove*half(shelter*fade);
        }
        // Ground the lowland grass in the same world cells as the two
        // grass draws. Resolve just the subcell under this pixel, never a
        // search through neighbouring tufts. Fade at the edge of each tile.
        if (away < 17. && height < 740. && wide < 0.07) {
          let grid = place/land.grass.z;
          let cell = vec2i(floor(grid));
          let bed = fract(grid);
          let main = (bed-heath_root(cell,501u,mixed(cell,501u)))*land.grass.z;
          let rim = min(bed,1.-bed);
          let pool = (1.-smoothstep(0.002,0.083,dot(main,main)))*smoothstep(0.,0.08,min(rim.x,rim.y));
          var cover = pool;
          if (land.grass_cell.z > 16.) {
            let sub = bed*vec2f(3.,2.);
            let root = 1u+u32(sub.y)+2u*u32(sub.x);
            let seed = 501u+root*17u;
            let local = fract(sub);
            let d = (local-heath_root(cell,seed,mixed(cell,seed)))*land.grass.z/vec2f(3.,2.);
            let border = min(local,1.-local);
            cover = max(pool,0.79*(1.-smoothstep(0.001,0.041,dot(d,d)))*smoothstep(0.,0.13,min(border.x,border.y)));
          }
          let radius = (0.5*land.grass_cell.z-1.)*land.grass.z;
          let fade = 1.-smoothstep(0.45,1.,away/min(radius,17.));
          albedo *= 1.-half(0.43*cover*fade*(1.-smoothstep(370.,740.,height))*(1.-smoothstep(0.03,0.07,wide)))*veg_only;
        }
        // Within ~25 m, fine interwoven stems, thatch, soil grit and tiny clods replace coarse aerial bumps.
        if (wide < 0.18) {
          let close = between(0.16, 0.014, wide) * near;
          let fine_close = between(0.06, 0.008, wide) * near;
          let stems = soft_at(vec2f(place.x * 0.8 + place.y * 0.6, (place.y * 0.8 - place.x * 0.6) * 2.5) / 2.8, 2.8, wide).g * 0.55
            + soft_at(vec2f(place.y * 0.94 - place.x * 0.34, (place.x * 0.94 + place.y * 0.34) * 2.1) / 1.15, 1.15, wide).g * 0.45;
          let clods = rounds_at(place / 3.9, 3.9, wide);
          let grit = rounds_at(vec2f(place.y * 0.87 - place.x * 0.5, place.x * 0.87 + place.y * 0.5) / 1.35, 1.35, wide);
          albedo *= mix(1.0, 0.62 + 0.72 * stems, close * veg_only * (1.0 - urban_lawn * 0.45));
          albedo *= mix(1.0, 0.84 + 0.32 * grit.r, fine_close * veg_only);
          albedo = mix(albedo, albedo * mix(half3(0.84, 0.90, 0.74), half3(1.18, 1.08, 0.92), smoothstep(half(0.30), half(0.75), stems)), close * 0.45 * veg_only);
          bump += (slope(clods) * 0.20 * close + slope(grit) * 0.24 * fine_close) * veg_only * calm;
        }
      }
    }

    // Ground with nothing on it: river gravel and scree, tidal mud, ice, and towns.
    sheen = landing.x * landing.y * 0.30;
    if (bare > 0.0) {
      // Cobbles and sand, sorted by old floods into long tongues.
      let tongue = half2(textureSampleGrad(strokes, repeats, tongue_uv, tongue_dx, tongue_dy).rg);
      var ground = mix(half3(0.172, 0.168, 0.160), half3(0.255, 0.246, 0.228), smoothstep(half(0.25), half(0.75), tongue.g * 0.35 + patchy.r * 0.45 + small.g * 0.2)) * (0.82 + 0.34 * small.r);
      if (TIER >= 2 && detail > 0.0 && away < 1100.0) {
        let stones = half4(textureSampleGrad(tops, repeats, stone_uv, stone_dx, stone_dy));
        ground *= mix(1.0, 0.68 + 0.64 * stones.r, detail * between(1.1, 0.3, wide) * between(0.06, 0.22, wide) * between(1100.0, 650.0, away));
      }
      // Where a strand ran last week it is darker.
      ground *= 1.0 - 0.48 * damp * (1.0 - landing.x);
      if (!PLAIN && landing.x > 0.0) {
        // Fine and pale where it is firm, larger stones at the edges, and dark smooth silt where it is not.
        let cobbles = half4(textureSampleLevel(tops, repeats, place / 11.0, log2(max(wide * 46.0, 1.0))));
        var fit = half3(0.265, 0.258, 0.242) * (0.90 + 0.16 * small.r) * mix(half(1.0), 0.50 + 0.95 * cobbles.r, landing.z * between(0.5, 0.05, wide));
        fit = mix(fit, half3(0.125, 0.118, 0.106) * (0.92 + 0.14 * small.g), landing.y);
        ground = mix(ground, fit, landing.x);
      }
      let whole = max(m.gravel, 0.05);
      // From far off `cut` is so soft that a little would be seen where there is none at all.
      var ice = half(0.0);
      if (!PLAIN && kind.x > 0.0) { ice = cut(f32(kind.x) / whole, uneven * 0.7, k); }
      let mud = cut(f32(kind.y) / whole, uneven, k);
      let town = half(clamp(kind.z / whole, 0.0, 1.0)) * (1.0 - ice) * (1.0 - mud);
      // Lawns and trees, drives and yards: the roads and the houses are drawn on top.
      let plot = half(textureSampleGrad(tops, repeats, plot_uv, plot_dx, plot_dy).g);
      let lot_cell = half(chance(mixed(vec2i(floor(place / 28.0)), 728u)));
      let paved = smoothstep(half(0.62), half(0.88), small.r * 0.34 + plot * 0.30 + (1.0 - green) * 0.32);
      let lawn_green = mix(half3(0.088, 0.132, 0.044), half3(0.155, 0.168, 0.068), patchy.r * 0.55 + lot_cell * 0.45);
      let lawn_autumn = mix(half3(0.102, 0.134, 0.046), half3(0.185, 0.165, 0.070), patchy.r * 0.50 + lot_cell * 0.50);
      var yard = mix(mix(lawn_green, lawn_autumn, autumn), half3(0.145, 0.138, 0.124), paved);
      yard = mix(yard, mix(half3(0.075, 0.100, 0.036), half3(0.230, 0.160, 0.035), autumn), smoothstep(half(0.58), half(0.75), stand.r * 0.5 + patchy.r * 0.5) * (1.0 - paved) * 0.65);
      ground = mix(ground, yard * (0.82 + 0.36 * patchy.g), town);
      if (TIER >= 2 && wide < 0.18 && ice < 0.5 && detail > 0.0) {
        // Close-range gravel pebbles, fine sand/grit, and lawn thatch so bare dirt and yards stay crisp within metres.
        let near_bare = between(0.18, 0.020, wide) * (1.0 - ice) * detail;
        let fine_bare = between(0.07, 0.008, wide) * (1.0 - ice) * detail;
        let pebble = rounds_at(place / 3.4, 3.4, wide);
        let grit = rounds_at(vec2f(place.y * 0.8 + place.x * 0.6, place.x * 0.8 - place.y * 0.6) / 1.15, 1.15, wide);
        let streak = soft_at(vec2f(place.x * 0.72 + place.y * 0.69, (place.y * 0.72 - place.x * 0.69) * 2.2) / 2.4, 2.4, wide).g;
        let mineral = mix(half3(0.84, 0.85, 0.88), half3(1.16, 1.09, 0.98), pebble.g);
        let gravel_like = (1.0 - town * (1.0 - paved * 0.5)) * (1.0 - mud * 0.65);
        let lawn_like = town * (1.0 - paved);
        ground *= mix(1.0, (0.72 + 0.48 * pebble.r) * mix(1.0, 0.80 + 0.40 * grit.r, fine_bare), near_bare * gravel_like);
        ground = mix(ground, ground * mineral, near_bare * gravel_like * 0.45);
        ground *= mix(1.0, 0.68 + 0.60 * streak, near_bare * lawn_like);
        ground *= mix(1.0, 0.82 + 0.36 * grit.r, fine_bare * (mud + town * paved));
        bump += (slope(pebble) * 0.24 * near_bare * gravel_like + slope(grit) * 0.20 * fine_bare * (gravel_like + lawn_like * 0.7 + town * paved * 0.45)) * bare;
      }
      if (mud > 0.0) {
        // Channels wind across it, and what is lowest is wettest.
        let vein = abs(patchy.r - 0.5 + (small.r - 0.5) * 0.35);
        let run = smoothstep(half(0.055), half(0.015), vein) * between(40.0, 10.0, wide);
        sheen = max(sheen, mud * max(run * 0.9, smoothstep(half(0.55), half(0.30), mid_patch.r) * 0.45));
        ground = mix(ground, half3(0.168, 0.152, 0.132) * (0.82 + 0.30 * small.g + 0.20 * patchy.g), mud);
      }
      if (!PLAIN && ice > 0.0) {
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
    // What is about to be covered goes smoothly.
    bump *= detail;
    sheen *= detail;
  }

  // Grey rock, in bands that stand on end.
  let rocky = smoothstep(half(0.60), half(0.92), half(steep) + (patchy.r - 0.5) * 0.35 + between(1000.0, 1700.0, height) * 0.25) * (1.0 - forest * 0.85) * (1.0 - bare * half(kind.x));
  if (rocky > 0.0) {
    let strike = dot(place,vec2f(0.55,0.83));
    let layer = soft_at(vec2f(strike, height + 0.24*strike + 74.*(f32(mid_patch.g)-0.5))
      / vec2f(1120.,670.),670.,wide).g;
    var rock = mix(half3(0.085, 0.093, 0.112), half3(0.222, 0.207, 0.193), smoothstep(half(0.35), half(0.65), layer)) * (0.62 + 0.72 * small.r);
    if (TIER >= 2 && wide < 0.18) {
      let close_rock = between(0.18, 0.020, wide);
      let scree = rounds_at(place / 3.6, 3.6, wide);
      rock *= mix(1.0, 0.70 + 0.56 * scree.r, close_rock);
      bump += slope(scree) * 0.30 * close_rock * rocky;
    }
    albedo = mix(albedo, rock, rocky);
  }

  // Woods: gold birch and near-black spruce.
  let woods = vec2f(place.y, -place.x) / 2300.0 + vec2f(0.21, 0.63);
  let tree = place / 400.0;
  let copse = vec2f(place.x * 0.6 - place.y * 0.8, place.y * 0.6 + place.x * 0.8) / 900.0;
  let woods_dx = dpdx(woods); let woods_dy = dpdy(woods);
  let tree_dx = dpdx(tree); let tree_dy = dpdy(tree);
  let copse_dx = dpdx(copse); let copse_dy = dpdy(copse);
  var wood_bump = half2(0.0);
  if (forest > 0.0) {
    let clumps = half4(textureSampleGrad(tops, repeats, woods, woods_dx, woods_dy));
    var crown = half4(0.5);
    var group = clumps;
    if (TIER >= 1) {
      crown = half4(textureSampleGrad(tops, repeats, tree, tree_dx, tree_dy));
      group = half4(textureSampleGrad(tops, repeats, copse, copse_dx, copse_dy));
    }
    let single = between(6.0, 1.7, wide);
    let which = mix(mix(clumps.g, group.g, between(26.0, 9.0, wide)), crown.g, single);
    let spruce = smoothstep(half(0.30), half(0.70), green + (patchy.r - 0.5) * 0.45 + (which - 0.5) * mix(half(0.30), half(1.1), single));
    let turned_leaf = clamp(mid_patch.r * 0.7 + (which - 0.5) * 0.8 + 0.18, half(0.0), half(1.0));
    var leaf = mix(half3(0.105, 0.135, 0.040), half3(0.330, 0.215, 0.030), smoothstep(half(0.22), half(0.55), turned_leaf) * autumn);
    leaf = mix(leaf, half3(0.300, 0.140, 0.028), smoothstep(half(0.72), half(0.95), turned_leaf) * autumn * 0.7);
    // In winter a birch is a haze of bare twigs.
    leaf = mix(leaf, half3(0.118, 0.104, 0.100) * (0.85 + 0.3 * turned_leaf), half(winter_at(place)));
    let needle = half3(0.026, 0.042, 0.027) * (0.8 + 0.6 * which);
    var wood = mix(leaf, needle, spruce) * (0.75 + 0.5 * patchy.r);
    wood *= mix(0.66 + 0.52 * group.r, half(1.0), single);
    var worn = half(1.0);
    if (TIER >= 2) {
      var floor_c = mix(half3(0.052, 0.047, 0.024), wood * 0.40, 0.25 + 0.75 * spruce) * (0.6 + 0.8 * small.r);
      // Crown colour describes a view from above. Below the branches
      // the ground is a mosaic of moss, needles and dry leaves instead.
      let moss = smoothstep(half(0.29), half(0.71), small.g * 0.55 + patchy.r * 0.45);
      let litter = mix(half3(0.115, 0.080, 0.038), half3(0.082, 0.121, 0.041), moss);
      floor_c = mix(floor_c, litter * (0.62 + 0.76 * small.r), floor_view);
      if (wide < 0.18) {
        let close_w = between(0.16, 0.015, wide);
        let duff = rounds_at(place / 2.3, 2.3, wide);
        let twigs = soft_at(place.yx / 1.4, 1.4, wide).g;
        worn = mix(1.0, 0.64 + 0.50 * duff.r + 0.24 * twigs, close_w);
        floor_c *= worn;
        bump += slope(duff) * 0.20 * close_w * forest;
      }
      wood = mix(floor_c, wood, between(500.0, 1700.0, away) * 0.75);
    }
    if (PACIFIC) {
      // As further south: at road level the tree shadows already fall on the litter and the moss.
      let litter = half3(0.088, 0.064, 0.038) * (0.60 + 0.80 * small.r);
      let moss = mix(litter, half3(0.070, 0.092, 0.036) * (0.65 + 0.75 * small.g), smoothstep(half(0.36), half(0.60), patchy.r * 0.6 + small.g * 0.4));
      wood = mix(moss * worn, half3(0.045, 0.080, 0.050) * (0.7 + 0.6 * which), between(300.0, 1300.0, away));
    }
    albedo = mix(albedo, wood, forest);
    wood_bump = forest * (1. - floor_view) * (slope(crown) * 0.75 * between(8.0, 1.7, wide) + slope(group) * 0.55 * (1.0 - single) + slope(clumps) * 0.45);
  }

  let bank = between(0.16, 0.36, m.water) * (1.0 - water) * between(14.0, 4.0, wide);
  albedo = mix(albedo, half3(0.190, 0.178, 0.160) * (0.60 + 0.45 * small.g + 0.40 * patchy.g), bank * 0.85);

  // Tilt the bedding through the hill, then cut it across the grain.
  // All coordinates are in world metres. Project onto the face as well
  // as the map so the strata do not stretch up an escarpment.
  var pockets = half(0.);
  let mountain = between(610.,980.,height) * between(9000.,5200.,away)
    * (1.-water) * (1.-forest) * (1.-field) * (1.-half(kind.x));
  if (!PLAIN && TIER >= 1 && mountain > 0. && steep > 0.09) {
    let across = dot(place,vec2f(0.84,-0.54));
    let along = dot(place,vec2f(0.54,0.84));
    let bed = along + 0.25*height + 0.12*across + 19.*(f32(mid_patch.g)-0.5) + 5.*(f32(patchy.r)-0.5);
    // A grazing pixel can straddle several gullies. Filter the snow
    // boundary along the longer axis before sharpening the cuts.
    let footprint = max(wide,0.66*max(length(dx),length(dy))) * sqrt(1. + steep*steep);
    // Sample a fractured bed with its baked slope. The first axis
    // crosses the layers, the second runs along their strike.
    // Thin, dipping strata break along the strike. The old near-square
    // projection made the whole mountainside read as individual boulders.
    // Stretch the existing sample, with a little lateral displacement from
    // the local rock grain. Filter on the narrower axis to avoid shimmer.
    let bedding = vec2f(bed + 0.46*height,across + 0.32*along) + vec2f(small-0.5)*vec2f(0.83,2.4);
    let seams = rounds_at(bedding / vec2f(43.,176.),43.,footprint);
    // The long axis of a stroke follows the fall line. Blend two fixed
    // projections so turning a corner never flips the grain of a cliff.
    let cut_at = place + 25.*(vec2f(patchy)-0.5) + 7.*(vec2f(seams.rg)-0.5);
    let east = soft_at(vec2f(cut_at.y,height + 0.21*cut_at.x) / vec2f(287.,425.),287.,footprint);
    let north_face = soft_at(vec2f(cut_at.x,height - 0.17*cut_at.y) / vec2f(319.,470.),319.,footprint);
    let faults = mix(north_face,east,between(0.30,0.94,abs(m.climb.x)/steep));
    let flank = mountain * between(0.09,0.41,steep);
    let lip = smoothstep(half(0.34),half(0.66),seams.g*0.37 + faults.r*0.30 + faults.g*0.33);
    let trench = smoothstep(half(0.41),half(0.71),faults.g*0.82 + small.g*0.18);
    let broken = smoothstep(half(0.48),half(0.68),half(steep)*0.44 + patchy.r*0.37 + seams.r*0.30);
    let exposure = flank * saturate(0.21 + 0.68*broken + 0.41*lip - 0.28*trench);
    let shale = mix(half3(0.046,0.056,0.077),half3(0.250,0.235,0.222),lip)
      * (0.68 + 0.64*faults.r) * (0.72 + 0.54*small.r);
    albedo = mix(albedo,shale,exposure) * (1.-flank*trench*0.43);
    // Transform the two stored slopes back to map coordinates. Mips
    // average the facets as they recede, independent of the pixel grid.
    let cross_bed = 0.71*m.climb + vec2f(0.6408,0.7752);
    let strike = vec2f(1.0128,-0.2712);
    // Shale fractures into plates. Keep broad faces quieter than the
    // exposed lips and let the fine scree take over at driving distance.
    let split = smoothstep(half(0.27),half(0.69),seams.r*0.62 + small.g*0.38);
    albedo *= 1. + flank * (split-0.5) * (0.18 + 0.30*broken);
    let rise = vec2f(slope(seams)) * f32(0.38 + 0.60*broken);
    let tilt = rise.x*cross_bed + rise.y*(43./176.)*strike;
    bump += half2(tilt * inverseSqrt(1. + dot(tilt,tilt))) * flank * 0.47;
    pockets = flank * (trench*1.32 - 0.31 - lip*0.76 + (0.5-seams.r)*0.63);
  }

  // The first snow of autumn lies thin: it fills the hollows and leaves the ribs.
  let line_height = select(land.season.x, mix(-400.0, 1400.0, smoothstep(0.3, 2.0, coast_zone(place))), PACIFIC);
  let cold = height - line_height + (f32(mid_patch.r) - 0.5) * 300.0 + (f32(patchy.r) - 0.5) * 190.0 + (f32(small.r) - 0.5) * 120.0 + m.climb.y * 190.0;
  let snow = between(-70.0, 260.0, cold - steep * 230.0 + 212.0 * f32(pockets)) * (1.0 - water);
  albedo = mix(albedo, half3(0.80, 0.83, 0.88), snow * (1.0 - forest * 0.75));

  if (winter > 0.0) {
    // The wind takes it off the ribs and lays it in the hollows, in long drifts that lie across the wind.
    // Wind bends around the same outcrops that break through the snow.
    // Warp with the broad, filtered terrain samples shared by both views.
    let wind = vec2f(place.x * 0.80 + place.y * 0.60, place.y * 0.80 - place.x * 0.60);
    let along = wind + (vec2f(patchy) - 0.5) * 26. + (vec2f(small) - 0.5) * 3.8;
    var drift = half2(0.5);
    var ripple = half2(0.5);
    if (TIER >= 1) { drift = soft(along / vec2f(38.0, 130.0)); }
    // The small ridges hardly turn with the drifts, or they would curl like the grain of wood.
    let ridge = wind + (vec2f(patchy) - 0.5) * 7. + (vec2f(small) - 0.5) * 2.2;
    if (TIER >= 2) { ripple = soft(ridge / vec2f(9.0, 31.0)); }
    // Brush without its leaves and grass under frost: brown and grey, and no green but the spruces.
    let grey = dot(albedo, half3(0.30, 0.55, 0.15));
    albedo = mix(albedo, grey * half3(0.99, 0.93, 0.90) + half3(0.012, 0.010, 0.011), winter * mix(half(0.96), half(0.45), forest));
    let deep = max(lies, frozen * smoothstep(half(0.30), half(0.52), drift.r * 0.6 + patchy.g * 0.4));
    // Bare ice between the drifts on a lake: dark, and cracked white.
    let crack = smoothstep(half(0.030), half(0.010), abs(small.g - 0.5)) * between(4.0, 0.8, wide);
    albedo = mix(albedo, mix(half3(0.115, 0.165, 0.195), half3(0.50, 0.57, 0.62), crack * 0.7), frozen);
    let white = half3(SNOW) * (0.90 + 0.12 * drift.g) * (0.97 + 0.06 * ripple.r);
    albedo = mix(albedo, white, winter * deep * mix(half(1.0), under, forest));
    // Wind strips the projecting ribs first. Keep a common broad pattern
    // across terrain tiers, even where the finer bedding has faded away.
    var exposed = half(0.);
    let windward = mountain * between(0.19, 0.55, steep) * (1. - frozen);
    if (!PLAIN && windward > 0.) {
      let pixel = max(wide, 0.65 * max(length(dx), length(dy))) * sqrt(1. + steep * steep);
      let warped = place + (vec2f(mid_patch) - 0.5) * 92.;
      let cross = soft_at(vec2f(warped.x + 0.24*height, height + 0.11*warped.y) / vec2f(208.,510.),208.,pixel);
      let lengthwise = soft_at(vec2f(warped.y - 0.18*height, height - 0.13*warped.x) / vec2f(238.,480.),238.,pixel);
      let folds = mix(cross, lengthwise, between(0.22,0.93,abs(m.climb.x)/steep));
      // Rock ledges cut across the long snow runs. Keep the smaller
      // fractures on the high tier and filter them before they shimmer.
      var ledge = (small.g - 0.5) * 0.16;
      if (RICH && pixel < 5.) {
        let bed = height + dot(place,vec2f(0.16,-0.09)) + 8.*(f32(folds.g)-0.5);
        let strike = dot(place,vec2f(0.49,0.87));
        let plates = rounds_at(vec2f(bed / 37.,strike / 91.),37.,pixel);
        ledge += (plates.r - 0.5) * 0.54 * between(5.,1.,pixel);
      }
      let cut = ledge + (folds.r - 0.5)*0.90 + (folds.g - 0.5)*0.65 + (mid_patch.g - 0.5)*0.38 - pockets*0.24;
      let rock = smoothstep(half(0.045), half(0.26), cut + half(clamp(steep - 0.52,-0.25,0.35))*0.45);
      let scour = winter * windward * between(22.,5.,pixel);
      let slate = mix(half3(0.068,0.081,0.104), half3(0.30,0.27,0.24), folds.g);
      exposed = scour * rock;
      albedo = mix(albedo, slate * (1. + ledge * 1.6), exposed * 0.89);
      albedo *= 1. - scour * (1. - rock) * smoothstep(half(-0.07),half(0.17),cut) * 0.18;
    }
    // A steep bank low down, as over the road along the arm: ledges of dark rock with snow on them, and trees where
    // there is a hold. Two projections, so that no side of a hill is smeared.
    let crag = winter * between(0.52, 0.86, steep) * between(980., 610., height) * between(3200., 1700., away)
      * (1. - water) * (1. - frozen) * (1. - half(kind.x));
    var broken = half2(0.);
    if (crag > 0.) {
      let pixel = max(wide, 0.65 * max(length(dx), length(dy))) * sqrt(1. + steep * steep);
      let bed = height + dot(place, vec2f(0.13, -0.08)) + 5. * (f32(patchy.g) - 0.5);
      let facing = between(0.30, 0.94, abs(m.climb.x) / steep);
      // Where the rock stands out of the hill, and the ledges and cracks across it.
      let knobs = mix(rounds_at(vec2f(place.x, 0.8 * height) / 96., 96., pixel), rounds_at(vec2f(place.y, 0.8 * height) / 96., 96., pixel), facing);
      let plates = mix(rounds_at(vec2f(bed / 34., place.x / 71.), 34., pixel), rounds_at(vec2f(bed / 34., place.y / 71.), 34., pixel), facing);
      let grain = mix(soft_at(vec2f(place.x / 13., bed / 21.), 13., pixel), soft_at(vec2f(place.y / 13., bed / 21.), 13., pixel), facing);
      // Snow lies along the ledges, so they decide where it ends. The round stones only shape the rock.
      let shelf = mix(soft_at(vec2f(place.x / 210., bed / 37.), 37., pixel), soft_at(vec2f(place.y / 210., bed / 37.), 37., pixel), facing);
      let cut = (knobs.r - 0.5) * 0.42 + (patchy.r - 0.5) * 0.75 + (shelf.r - 0.5) * 1.05 + (grain.g - 0.5) * 0.46 + (grain.r - 0.5) * 0.24
        + half(clamp(steep - 0.92, -0.3, 0.3)) * 1.1 - select(half(0.10), half(0.36), PACIFIC) - 0.75 * (1. - crag);
      // From far off a pixel holds rock and snow together.
      let mixed_in = 0.13 * half(smoothstep(1.5, 12., pixel));
      let rock = smoothstep(half(-0.02) - mixed_in, half(0.07) + mixed_in, cut);
      // Rock grows out of the snow as the hill steepens. It never shows half through it.
      let hold = smoothstep(half(0.0), half(0.25), crag);
      let slate = mix(half3(0.032, 0.038, 0.050), half3(0.112, 0.112, 0.116), smoothstep(half(0.25), half(0.75), plates.g * 0.55 + grain.r * 0.45)) * (0.62 + 0.76 * grain.g);
      albedo = mix(albedo, mix(half3(SNOW) * (0.88 + 0.12 * knobs.g), slate, rock), hold * 0.96);
      exposed = max(exposed, hold * rock);
      broken = (slope(knobs) * 0.40 + (slope(plates) * 0.60 + (grain - half2(0.5)) * 0.50) * rock) * hold;
    }
    let near = between(900.0, 300.0, away) * deep * winter * (1.0 - forest);
    // Among houses the wind lays no dunes, and between shops and offices the snow is walked flat.
    let lived_in = half(smoothstep(0.08, 0.40, kind.z)) * (1. - frozen) * (1. - mountain);
    let trampled = half(smoothstep(0.42, 0.86, kind.z + 0.30 * (f32(small.r) - 0.5))) * lived_in;
    bump = mix(bump, half2(0.0), deep * winter * 0.94 * (1. - exposed)) + broken;
    // A hard wind crust shows through on the crests. Fill the lee with
    // cooler powder and interrupt the long ridges where the wind dies.
    let crest = smoothstep(half(0.29), half(0.70), drift.r * 0.64 + small.g * 0.36);
    let loose = near * (1. - frozen) * (1. - exposed) * (1. - 0.8 * lived_in);
    let crust = mix(half3(0.85,0.91,0.98), half3(1.085,1.055,1.02), crest);
    albedo *= mix(half3(1.), crust, loose);
    bump += ((drift - 0.5) * (0.17 + 0.24 * crest) + (ripple - 0.5) * 0.25 * between(0.9, 0.15, wide)) * near * (1. - 0.72 * lived_in) * (1. - 0.6 * trampled);
    if (trampled > 0.) {
      // Boots and small ploughs press it grey, and it wears through in paths.
      let steps = rounds_at(place / 2.7, 2.7, wide);
      let paths = smoothstep(half(0.40), half(0.68), small.g * 0.55 + patchy.r * 0.45);
      let pressed = mix(half3(0.66, 0.685, 0.72), half3(0.36, 0.365, 0.375), paths * trampled);
      albedo = mix(albedo, pressed * (0.86 + 0.28 * steps.r), trampled * winter * deep * 0.78);
      bump += slope(steps) * 0.26 * between(0.14, 0.02, wide) * trampled * near;
    }
    // Where no wind blows it about the snow lies soft and round over what it fell on, and keeps every track.
    let still = near * (1. - frozen) * (1. - exposed) * (1. - mountain);
    if (TIER >= 2 && still > 0. && away < 260.) {
      let broad = small.r;
      // Large ones and small, here crowded and there hardly any.
      let crowd = smoothstep(half(0.34), half(0.62), broad);
      var mounds = rounds_at(place / 113. + 0.37, 113., max(wide, 0.50));
      if (RICH) { mounds = mix(mounds, rounds_at(vec2f(place.y, -place.x) / 41. + 0.13, 41., max(wide, 0.16)), 0.35 * crowd); }
      let lit_side = half(dot(vec2f(slope(mounds)), frame.sun.xz));
      let calm = still * mix(half(0.45), half(1.0), lived_in) * (0.35 + 0.65 * crowd) * between(260., 120., away);
      albedo *= mix(half3(1.), mix(half3(0.86, 0.91, 0.99), half3(1.04, 1.02, 0.99), smoothstep(half(0.25), half(0.70), broad * 0.6 + mounds.r * 0.4)), calm);
      albedo *= 1. - calm * clamp(lit_side, half(-0.25), half(0.25)) * 0.35;
      bump += slope(mounds) * 0.16 * calm;
      if (away < 130. && steep < 0.5) {
        let crossed = crossings(place, wide, mix(0.24, 0.62, f32(lived_in)));
        let fresh = still * between(130., 70., away);
        albedo *= mix(half3(1.), half3(0.47, 0.54, 0.66), half(crossed.x) * fresh);
        bump += half2(crossed.yz) * fresh * 0.60;
      }
    }
    if (RICH && DRIFTS && away < 110. && wide < 0.42 && near > 0.) {
      let pixel = max(length(dx), length(dy));
      let cover = near * between(110., 55., away) * between(0.42, 0.12, pixel) * (1. - frozen) * (1. - 0.8 * lived_in);
      let swell = rounds_at(along / vec2f(35., 54.), 35., pixel);
      let hollow = smoothstep(half(0.54), half(0.22), swell.r);
      let side_light = saturate(0.5 - dot(vec2f(slope(swell)), frame.sun.xz));
      let frost_light = half(frost(place, pixel));
      let tint = mix(half3(0.84, 0.92, 1.01), half3(1.09, 1.02, 0.93), half(side_light));
      albedo *= mix(half3(1.), tint * (1. - 0.17 * hollow) + frost_light * 1.1, cover);
      bump += slope(swell) * cover * 0.16;
    }
  }
  // Ice that has broken off a glacier lies in the water before it.
  if (!PLAIN && near_map && water > 0.5 && height > 3.0) {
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
  bump += wood_bump;
  let leafy = mix(half(0.55), half(0.40), forest) * (1.0 - rocky) * (1.0 - snow) * (1.0 - bare) * (1.0 - winter * 0.8);
  // Silt from the glaciers: grey-brown in the inlet, turquoise in the lakes, and the deep sea clear.
  let silt = green * mix(half3(0.160, 0.160, 0.152), half3(0.085, 0.225, 0.250), smoothstep(half(0.10), half(0.75), bright));
  var depths = mix(half3(0.012, 0.024, 0.026) + silt, half3(0.205, 0.215, 0.205), river * 0.9);
  var slick = half(0.0);
  var scum = half(0.0);
  // The inlet and its two arms: thirty feet of tide run through them twice a day, brown with rock flour. It runs
  // along the arms, one to the north-east and one to the south-east, in lanes that slide past each other.
  let tidal = water * salt;
  if (!PLAIN && tidal > 0.0) {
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
    if (winter > 0.0) {
      // Pans of ice go up and down with the tide, jostled round and grey with silt, closer packed in some lanes than others.
      let packed = f32(smoothstep(half(0.34), half(0.64), half(lane) * 0.6 + half(eddy.g) * 0.4));
      let frayed = (vec2f(small) - 0.5) * 7.0 * f32(between(6.0, 1.0, wide));
      let flow = vec2f(run.x - drift, run.y) + frayed;
      let large = ice_pans(flow, 64.0, packed * 0.9 - 0.06, mix(7.0, 1.2, packed), wide);
      let lesser = ice_pans(vec2f(flow.y, -flow.x) + 31.0, 17.0, packed * 0.85 + 0.12, mix(3.0, 0.5, packed), wide);
      let under = lesser.cover * (1.0 - large.cover);
      // What they grind off each other floats between them, half under water.
      let brash = rounds(flow / 26.0);
      let slush = half(packed * (1.0 - large.cover) * (1.0 - lesser.cover)) * mix(half(0.45), smoothstep(half(0.42), half(0.72), brash.r), between(1.6, 0.5, wide));
      var pans = (half(large.cover + under) + slush * 0.6) * winter;
      // Out at sea there are few, and from far off they are one pale shade and not a pattern.
      if (PACIFIC) { pans = mix(half(0.10), pans, between(28.0, 9.0, wide)) * winter; }
      // Fresh snow lies on some, others are grey with silt, and every one has a pale rim pushed up by its neighbours.
      let tone = half((large.tone * large.cover + lesser.tone * under) / max(large.cover + under, 0.001));
      let rim = half(large.rim * large.cover + lesser.rim * under);
      let ice = mix(half3(0.36, 0.365, 0.36), half3(0.74, 0.77, 0.81), smoothstep(half(0.05), half(0.75), tone)) * (0.90 + 0.20 * half(small.r));
      albedo = mix(albedo, mix(ice, half3(0.80, 0.82, 0.84), rim * 0.55), pans);
      let falls = large.falls * large.cover + vec2f(-lesser.falls.y, lesser.falls.x) * under;
      bump = mix(bump, half2(ahead * falls.x + vec2f(ahead.y, -ahead.x) * falls.y), pans);
      water *= 1.0 - pans;
    }
    depths = mix(depths, half3(0.058, 0.062, 0.062), winter * 0.85 * tidal);
    // Foam and sticks gather along the seams.
    let seam = abs(lane - 0.5);
    scum = smoothstep(half(0.012), half(0.002), seam) * smoothstep(half(0.45), half(0.70), small.g) * between(7.0, 1.5, wide) * tidal * 0.7;
  }
  // At walking height the low-detail terrain otherwise has no small-scale variation.
  // Reuse the existing mip chain. No extra texture or grass geometry in either view.
  let peat_uv = place / 14.0;
  let straw_uv = vec2f(place.y * 0.8 + place.x * 0.6, place.x * 1.6 - place.y * 1.2) / 2.6;
  let peat_dx = dpdx(peat_uv); let peat_dy = dpdy(peat_uv);
  let straw_dx = dpdx(straw_uv); let straw_dy = dpdy(straw_uv);
  if (TIER < 2 && away < 72.0 && water < 1.0 && winter < 1.0) {
    let cover = between(72.0, 24.0, away) * between(0.24, 0.045, wide) * (1.0 - water);
    let peat = half2(textureSampleGrad(strokes, repeats, peat_uv, peat_dx, peat_dy).rg);
    let straw = half2(textureSampleGrad(strokes, repeats, straw_uv, straw_dx, straw_dy).rg);
    // Under snow neither shows.
    let shows = cover * (1.0 - winter);
    albedo *= mix(1.0, 0.38 + 0.55 * peat.g + 0.69 * straw.r, shows);
    bump += (straw - half2(0.5)) * shows * 0.29;
  }
  // The edge of a run wanders with the trees it was cut from.
  var runout = half(0.0);
  // Even the largest shift of the edge cannot bring a run here.
  if (!PLAIN && ski_cut(place, -12.0) > 0.0) {
    let drifts = rounds_at(place / 370.0 + 0.43, 370.0, max(wide, 3.0));
    // Trees stand into it here and hang back there.
    let margin = soft_at(place / 410.0 + 0.19, 410.0, wide);
    runout = half(ski_cut(place, clamp(f32(margin.r - 0.5) * 26.0 + f32(small.r - 0.5) * 7.0, -12.0, 12.0)));
    // Scraped where it is skied most, and deeper to the sides.
    let groomed = mix(half3(0.085, 0.135, 0.045), mix(half3(0.76, 0.81, 0.88), half3(0.89, 0.91, 0.95), smoothstep(half(0.25), half(0.75), margin.g * 0.6 + small.g * 0.4)), winter);
    albedo = mix(albedo, groomed, runout);
    bump = mix(bump, bump * 0.45 + slope(drifts) * 0.12, runout);
  }
  return Surface(albedo, m.climb + vec2f(bump), leafy * (1.0 - runout),
    max(water, sheen * (1.0 - water) * 0.55), forest * (1.0 - runout), depths, slick, scum);
}

// Offset from the nearest tyre centreline pair, in metres. Clamp at each bend so the outside rut rounds it.
fn closer_leg(p: vec2f, axis: vec2f, old: vec2f) -> vec2f {
  let q = p-axis*clamp(dot(p,axis)/dot(axis,axis),0.,1.);
  return select(old,q,dot(q,q)<dot(old,old));
}

fn bluff_track(place: vec2f, wide: f32, ground: vec3f, q: vec2f) -> vec4f {
  let bay = (place+vec2f(43994.,19381.))/vec2f(18.,9.);
  let seat = (place+vec2f(44149.,19376.))/vec2f(3.2,2.4);
  let ford = place+vec2f(44185.,19645.);
  let approach = vec2f(ford.x,abs(ford.y));
  let branch = closer_leg(approach-vec2f(5.,8.),vec2f(-5.,11.),vec2f(6.));
  let yard = min((length(bay)-1.)*9.,(length(seat)-1.)*2.4);
  let spur = min(length(branch),length(vec2f(approach.x-5.,max(approach.y-8.,0.))))-1.48;
  let d = length(q);
  if (min(yard,spur)>1.5 && d>2.6) { return vec4f(ground,0.); }
  let fine = textureSampleLevel(strokes,repeats,place/2.4,log2(max(wide*210.,1.))).rg-0.5;
  let coarse = textureSampleLevel(strokes,repeats,place.yx/13.,log2(max(wide*39.,1.))).rg-0.5;
  let scuff = coarse.x*0.52+fine.y*0.26;
  let px = min(wide,0.6);
  let wheel = min(d,spur+1.48)-0.84+0.22*coarse.y+0.09*fine.x;
  let track = 1.-smoothstep(0.13,0.39+px,abs(wheel));
  let edge = min(min(yard+scuff*3.,spur+scuff),d-1.43+scuff);
  let cover = 1.-smoothstep(-0.25,0.39+px,edge);
  let bank = 1.-smoothstep(0.,0.42+px,abs(edge-0.07));
  let snow = winter_at(place);
  let trampled = 1.-smoothstep(-0.6,0.3,min(yard,spur)+scuff);
  let mud = smoothstep(9.,12.,ford.y)*(1.-smoothstep(27.,30.,ford.y))*(1.-smoothstep(1.3,1.9,d));
  let chips = smoothstep(0.24,0.42,fine.x);
  let gravel = vec3f(0.133,0.107,0.079)*(1.+0.7*coarse.y+0.49*fine.y)+chips*0.051;
  let grass = (1.-smoothstep(0.08,0.59,d+scuff))*(1.-trampled)*(1.-mud);
  let soil = mix(gravel,ground*0.82,grass)*(1.-0.45*track)*(1.-0.61*mud);
  let powder = mix(vec3f(0.69,0.73,0.77),vec3f(0.265,0.29,0.33),max(track,0.56*trampled));
  let packed = powder*(1.+0.31*fine.y+0.21*coarse.x-0.24*mud)+bank*0.08;
  let worn = mix(soil,packed,snow);
  let slope = wheel*track*(1.-trampled)-0.29*bank*sign(edge-0.07);
  return vec4f(mix(ground,worn,cover),slope);
}
