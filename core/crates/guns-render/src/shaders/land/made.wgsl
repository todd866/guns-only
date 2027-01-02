// Roads, railways, taxiways, car parks and aprons: thin sheets on the ground. See made.rs.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // Metres across to the right of the middle, and along. Banks carry fade times 64 in y.
  @location(1) at: vec2f,
  @location(2) @interpolate(flat) look: u32,
  @location(3) @interpolate(flat) half_width: f32,
  // Share of its drawn width that a road too thin to draw really fills. Then 1 where paint is allowed.
  @location(4) fill: f32,
  @location(5) climb: vec2f,
  // Unit world-space direction across the road to the right, for rut and camber normals.
  @location(6) across: vec2f,
  // Whether the plough leaves snow along the edges: 0 where another road opens off this one.
  @location(7) hem: f32,
  @location(8) end: f32,
}

const TWO_WAY = 0u; const ONE_WAY = 1u; const STREET = 2u; const TAXIWAY = 3u; const GRAVEL = 4u; const TRACK = 5u;
const RAIL = 6u; const CAR_PARK = 7u; const APRON = 8u; const DRIVE = 9u; const GRAVEL_STRIP = 10u; const GRASS_STRIP = 11u; const LINE = 12u; const HOLD = 13u; const BANK = 14u; const CROSSWALK = 15u;
// Fifteen in the low bits, and told apart by the lane bits.
const KERB_FACE = 31u; const SIDEWALK = 47u; const WINDROW = 63u; const WINDROW_BACK = 79u;
const DRIVEWAY = 95u;
const DERBY_TRACK = 111u;
const FORECOURT = 127u;
override DETAILED_GRAVEL: bool = false;

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4i, @location(1) side: vec2f, @location(2) kept: vec2u, @location(3) origin: vec4f) -> V {
  var p = vec3f(at.xyz) / 16.0 + origin.xyz;
  // Let the last low banks settle into the shoulder during a thaw.
  if ((kept.y & 127u) == WINDROW || (kept.y & 127u) == WINDROW_BACK) {
    p.y -= 1.1 * (1. - smoothstep(0., 0.8, winter_at(place_of(p))));
  }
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
  if (kept.y == FORECOURT) {
    // Position already lies on the ground. These two fields hold site coordinates.
    return V(clip,p,vec2f(half_width,f32(at.w)*0.25),kept.y,0.,1.,climb,vec2f(1.,0.),1.,0.);
  }
  // Split the signed bank weights before interpolation. The road-side
  // edge borrows the unused join channel, leaving ordinary roads alone.
  if ((kept.y & 15u) == BANK) {
    let fade = f32(at.w) / 256.;
    return V(clip, p, vec2f(hand * drawn, max(fade,0.) * 64.), kept.y, half_width,
      half_width / max(drawn, 1e-3), climb, vec2f(1.,0.), 1., max(-fade,0.));
  }
  if ((kept.y & 127u) == SIDEWALK || (kept.y & 127u) == KERB_FACE) {
    // See Pavement in made.rs: metres from the kerb to the yards, and in `hem` whether it is up or has come down to a street.
    let far = at.w < 0;
    let said = select(at.w, -1 - at.w, far);
    let broad = select(1.25, 2.5, (said & 16384) != 0);
    let from_kerb = select(0., broad, far);
    let level = (kept.y & 127u) == KERB_FACE;
    return V(clip, p, vec2f(select(from_kerb, hand * half_width, level), f32(said & 8191) * 0.25), kept.y, select(broad, half_width, level),
      1., climb, side / max(length(side), 1e-4), f32((said >> 13u) & 1), select(0., 1., far));
  }
  let side_len = length(side);
  // Both rails of a snowbank already face away from the road.
  let windrow = (kept.y & 127u) == WINDROW || (kept.y & 127u) == WINDROW_BACK;
  let across_dir = select(vec2f(1.0, 0.0), (side / side_len) * select(hand, 1., windrow), side_len > 1e-4);
  let job = at.w < -8000;
  let along = at.w + select(0,16000,job);
  return V(clip, p, vec2f(hand * drawn, f32(along) * 0.25), kept.y | select(0u,256u,job), half_width, select(half_width / max(drawn, 1e-3), 1.0, half_width == 0.0), climb, across_dir,
    select(1.0, f32((kept.y >> 4u) & 1u), (kept.y & 128u) != 0u),
    select(0.0, f32((kept.y >> 5u) & 3u) / 3.0, (kept.y & 128u) != 0u));
}

// 1 on a line `half` metres to each side of `middle`.
fn stripe(v: f32, middle: f32, half: f32, soft: f32) -> f32 {
  return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0) * min(1.0, 2.0 * half / soft);
}
fn dash(v: f32, long: f32, every: f32, soft: f32) -> f32 {
  let near = clamp((long * 0.5 - abs(fract(v / every) * every - long * 0.5)) / soft + 0.5, 0.0, 1.0);
  return mix(near, long / every, clamp(soft / every, 0.0, 1.0));
}

// Local repairs in survey coordinates. Road coordinates restart at map cuts.
// Keep the longest cut and its filtered edge inside its ten metre cell.
fn asphalt_mend(place: vec2f, grain: vec2f, fine: vec2f, wide: f32) -> vec2f {
  let cell = floor(place*0.1);
  let bits = mixed(vec2i(cell),836u);
  if ((bits & 7u) < 3u) { return vec2f(0.); }
  let jitter = vec2f(f32((bits>>3u)&255u),f32((bits>>11u)&255u))/255.-0.5;
  let p = place-cell*10.-5.-jitter*2.6;
  let q = select(p,p.yx,(bits & 0x80000u) != 0u);
  let age = f32((bits>>20u)&63u)/63.;
  let reach = 1.1+1.65*f32(bits>>26u)/63.;
  let fade = 1.-smoothstep(0.13,0.60,wide);
  let soft = max(wide,0.024);
  if ((bits & 7u) >= 6u) {
    // Newer mix is darker. The saw cut is roughest along the tarred rim.
    let half_size = vec2f(0.42+0.65*age,reach);
    let d = abs(q)-half_size;
    let edge = max(d.x,d.y)+0.085*(fine.x-0.5)+0.055*(grain.y-0.5);
    let fill = 1.-smoothstep(-soft,soft,edge);
    let rim = stripe(edge,0.,0.042,soft);
    return fade*vec2f(fill*(0.32-0.19*age+0.14*(fine.y-0.5)),rim);
  }
  // Frost splits meander across the older surface and peter out at both ends.
  let span = 1.-smoothstep(0.64*reach,reach,abs(q.y));
  let across = q.x+q.y*jitter.x+0.92*(grain.x-0.5)+0.26*(fine.y-0.5);
  let seal = stripe(across,0.,0.025+0.035*age,soft);
  return vec2f(0.,fade*span*seal);
}

// Same cells, interpolation and thresholds as guns_world::water::pool.
fn water_depth(place: vec2f) -> f32 {
  let point = place / POOL_CELL;
  let cell = vec2i(floor(point));
  let t = smoothstep(vec2f(0.), vec2f(1.), fract(point));
  let a = chance(mixed(cell,POOL_SEED));
  let b = chance(mixed(cell+vec2i(1,0),POOL_SEED));
  let c = chance(mixed(cell+vec2i(0,1),POOL_SEED));
  let d = chance(mixed(cell+vec2i(1,1),POOL_SEED));
  return smoothstep(POOL_LOW,POOL_HIGH,mix(mix(a,b,t.x),mix(c,d,t.x),t.y));
}

// Compare the reflected view ray with both stop lenses in chassis space.
// Wet aggregate stretches the reflection more along the road than across it.
fn stop_glow(i: u32, p: vec3f, bounce: vec3f, pool: f32) -> f32 {
  let stop = frame.stops[i];
  if (stop.w <= 0.) { return 0.; }
  let turn = frame.lamp_turns[i];
  let q = -turn.xyz;
  let delta = p - frame.headlights[i].xyz;
  let local = delta + 2.*cross(q,cross(q,delta) + turn.w*delta);
  let behind = stop.z-local.z;
  if (behind <= 0. || behind > 12. || abs(local.x)>6.) { return 0.; }
  let ray = bounce + 2.*cross(q,cross(q,bounce) + turn.w*bounce);
  if (ray.z < 0.08) { return 0.; }
  let hit = local.xy + ray.xy*(behind/ray.z);
  let width = 0.105 + behind*mix(0.13,0.062,pool);
  let x = (vec2f(hit.x) + vec2f(stop.x,-stop.x))/width;
  let y = (hit.y-stop.y)/(0.24+behind*mix(0.44,0.24,pool));
  let streaks = exp(-x*x-y*y);
  let fade = smoothstep(0.,0.26,behind)*(1.-smoothstep(6.,12.,behind));
  return stop.w*fade*(streaks.x+streaks.y)/(1.+0.13*behind*behind);
}

fn driveway(p: vec2f) -> bool {
  if (!HAS_STATIONS) { return false; }
  for (var i = 0u; i < SITE_COUNT; i++) {
    let site = STATIONS[i];
    let d = p - site.xy;
    if (dot(d,d) > 1100.) { continue; }
    let x = dot(d, site.zw);
    let z = abs(dot(d, vec2f(-site.w,site.z))) - DRIVE_SLOPE * x;
    if (x >= DRIVE_BOUNDS.x && x <= DRIVE_BOUNDS.y && z >= DRIVE_BOUNDS.z && z <= DRIVE_BOUNDS.w) { return true; }
  }
  return false;
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let look = select(in.look & 15u, in.look & 127u, (in.look & 15u) == CROSSWALK);
  let painted = (in.look & 128u) == 0u;
  let place = place_of(in.p);
  let sx = max(length(vec2f(dpdx(in.at.x), dpdy(in.at.x))), 0.02);
  let sy = max(length(vec2f(dpdx(in.at.y), dpdy(in.at.y))), 0.02);
  let dx = dpdx(in.p.xz);
  let dy = dpdy(in.p.xz);
  let road_dx = dpdx(in.at);
  let road_dy = dpdy(in.at);
  let wide = max(length(dx), length(dy));
  let grain = textureSampleLevel(strokes, repeats, place / 23.0, log2(max(wide * 22.0, 1.0))).rg;
  let patchy = textureSampleLevel(strokes, repeats, place.yx / 190.0, log2(max(wide * 2.7, 1.0))).rg;
  let fine = textureSampleLevel(strokes, repeats, place / 2.4, log2(max(wide * 180.0, 1.0))).rg;
  let x = in.at.x;
  let ax = abs(x);
  let w = in.half_width;
  var c = vec3f(0.0);
  var a = 1.0;
  var tracks = 0.0;
  var ice_track = 0.;
  var paint_mask = 0.0;
  var tarred = 0.;
  // How much of what lies here is not under snow.
  var bared = 1.0;
  var relief = vec2f(0.);
  var gravel_gloss = 0.0;
  var snow_scour = 0.;
  let close = smoothstep(0.25, 0.025, wide);
  let fine_close = smoothstep(0.08, 0.009, wide);
  let coarse = select(vec4f(0.5), textureSampleLevel(tops, repeats, place / 4.2, log2(max(wide * 120.0, 1.0))), close > 0.0);
  let grit = select(vec4f(0.5), textureSampleLevel(tops, repeats, place / 1.8, log2(max(wide * 270.0, 1.0))), fine_close > 0.0);
  let face = cross(dpdx(in.p),dpdy(in.p));
  switch (look) {
    case TWO_WAY, ONE_WAY, STREET, DRIVE: {
      c = mix(vec3f(0.060, 0.064, 0.068), vec3f(0.102, 0.105, 0.110), patchy.r * 0.55 + grain.g * 0.45);
      if (look == STREET || look == DRIVE) { c = c * 1.12 + 0.012; }
      // Tyres darken the middle of each lane.
      // None are counted at a junction: then there are as many as there is room for.
      let lanes = max(select(round((2.0 * w - 0.5) / 3.65), f32((in.look >> 4u) & 7u), painted), 1.0);
      let spacing = clamp((2.0 * w - 0.5) / lanes, 0.1, 3.65);
      let shoulder = w - 0.5 * lanes * spacing;
      let lane = x / spacing + lanes * 0.5;
      if (look != DRIVE) { c *= 1.0 - 0.14 * smoothstep(0.5, 0.0, abs(fract(lane) - 0.5) * 2.0) * smoothstep(3.0, 0.8, sx); }
      // Paired tyre paths, pale gravel dragged off the shoulder and chipped paint.
      // Reuse the two filtered world-space samples so the texture stays put through bends.
      let close = 1.0 - smoothstep(0.08, 0.85, wide);
      let wheel = abs(fract(lane) - 0.5) * spacing;
      let path = tyre_path(wheel,grain.r);
      tracks = path;
      let mouth = ax > w - shoulder - 0.5 && driveway(place);
      let unbroken = select(1., 0., mouth);
      let edge = smoothstep(w - shoulder - 0.4, w, ax + 0.55 * (grain.g - 0.5)) * unbroken;
      let wear = smoothstep(0.25, 0.72, grain.r * 0.7 + patchy.g * 0.3);
      if (look == TWO_WAY || look == ONE_WAY) {
        if (wide < 0.45) {
          let chips = textureSampleLevel(strokes, repeats, place / 3.1, log2(max(wide * 165.0, 1.0))).rg;
          let aggregate = (chips.r - 0.5) * 0.24 + (chips.g - 0.5) * 0.11;
          c *= 1.0 + (1.0 - smoothstep(0.025, 0.45, wide)) * aggregate;
          // A chipped asphalt lip with grit worked in from the loose verge.
          let lip = w - ax + 0.19 * (grain.r - 0.5) + 0.13 * (chips.g - 0.5);
          let spill = unbroken * (1. - smoothstep(0.02, 0.42, lip)) * (1. - smoothstep(0.05, 0.35, wide));
          let fleck = smoothstep(0.43, 0.61, chips.r * 0.7 + grain.g * 0.3);
          c = mix(c, vec3f(0.24,0.19,0.135) * (0.5 + 0.83 * chips.g), spill * (0.24 + 0.7 * fleck));
          c *= 1. - 0.32 * spill * stripe(lip, 0.095, 0.036, sx);
          relief += (chips - 0.5) * 0.26 * spill;
        }
        c *= 1.0 + close * (0.16 * (grain.r - 0.5) - 0.155 * path * (1.0 - edge));
        c = mix(c, vec3f(0.29, 0.25, 0.19), edge * (0.15 + 0.50 * wear) * close);
      }
      // Repairs sit under paint and winter cover, inside the kerbs.
      if (look != DRIVE && wide < 0.60) {
        let margin = select(0.35,1.56,look == STREET);
        let pavement = 1.-smoothstep(w-margin-0.35,w-margin,ax);
        let mend = asphalt_mend(place,grain,fine,wide)*pavement;
        tarred = mend.y;
        c *= 1.-mend.x-0.43*tarred;
      }
      // Milled pockets beyond the paint. Fade the repeated pattern before it
      // falls below two pixels, keeping a faint continuous band in the distance.
      if ((look == ONE_WAY || look == TWO_WAY) && shoulder >= 0.9 && !mouth) {
        let strip = stripe(ax, w - shoulder + 0.49, 0.18, max(sx, 0.035));
        let detail = 1.0 - smoothstep(0.05,0.21,sy);
        let groove = dash(in.at.y, 0.18, 0.4, sy);
        let lip = dash(in.at.y - 0.09, 0.045, 0.4, sy);
        c *= 1.0 + strip * close * mix(-0.14, -0.49 * groove + 0.29 * lip, detail);
      }
      let opacity = 0.9 - 0.35 * close * wear;
      if (painted && sx < 4.0 && (look == TWO_WAY || look == ONE_WAY)) {
        var white = unbroken * stripe(ax, w - shoulder + 0.1, 0.08, sx);
        let nearest = round(lane);
        let inner = nearest > 0.5 && nearest < lanes - 0.5;
        let middle = look == TWO_WAY && abs(nearest * 2.0 - lanes) < 0.6;
        if (inner && !middle) { white = max(white, stripe((lane - nearest) * spacing, 0.0, 0.07, sx) * dash(in.at.y, 3.0, 12.0, sy)); }
        c = mix(c, vec3f(0.58, 0.57, 0.53), white * opacity);
        var yellow = 0.0;
        if (look == TWO_WAY && lanes > 1.0) { yellow = max(stripe(x, -0.14, 0.06, sx), stripe(x, 0.14, 0.06, sx)); }
        else if (look == ONE_WAY) { yellow = unbroken * stripe(x, -(w - shoulder + 0.1), 0.08, sx); }
        paint_mask = max(white, yellow) * opacity;
        c = mix(c, vec3f(0.52, 0.34, 0.05), yellow * opacity);
      }
      if (look == STREET) {
        // Winter grit right along the gutter, crisp dark kerb reveal, then concrete kerb & jointed footway.
        // Follow inset_kerb in made.rs. A narrow Pacific street has
        // asphalt all the way to the raised walk outside its surveyed edge.
        let outside_walk = PACIFIC && w < 8.5;
        let lip = select(w-1.30, w, outside_walk);
        let grit = smoothstep(lip - 0.55, lip - 0.02, ax) * step(ax, lip + 0.02);
        c = mix(c, vec3f(0.19, 0.175, 0.150), grit * 0.45 * close);
        // The wide Pacific boulevards carry two through lanes. Mark their
        // actual lane spacing and reserve the strip outside for parallel bays.
        if (PACIFIC && painted && lanes == 2. && shoulder >= 4.7) {
          let curb = w - 1.30;
          let outside = spacing + 0.12;
          let bay = curb - 2.55;
          let stone = smoothstep(bay - sx, bay + sx, ax);
          let scuff = clamp(0.55 + 0.42*grain.g + 0.32*(fine.r-0.5) - 0.23*wear, 0., 1.);
          let seam = stripe(fract(in.at.y/3.6)*3.6,1.8,0.019,sy);
          let gutter_slab = vec3f(0.17,0.165,0.15)*(0.71+0.42*grain.r-0.23*seam);
          c = mix(c,gutter_slab,stone*0.70);
          c *= 1. - close*(0.17*path*(1.-stone)+0.11*stripe(ax,bay+1.23,0.48,0.65));
          let centre = stripe(ax,0.135,0.059,sx);
          let edge_line = stripe(ax,outside,0.063,sx);
          let divider = stripe(fract(in.at.y/7.2)*7.2,3.6,0.055,sy);
          let end_mark = divider*stripe(ax,bay+1.20,1.19,sx);
          let corner = stripe(ax,bay,0.06,sx)*dash(in.at.y-3.04,1.12,7.2,sy);
          let pale = max(edge_line,max(end_mark,corner));
          let paint = max(centre,pale)*scuff*(1.-smoothstep(0.20,0.90,sx));
          c = mix(c,select(vec3f(0.76,0.73,0.64),vec3f(0.83,0.50,0.064),centre>pale),paint);
          paint_mask = max(paint_mask,paint);
        }
        if (outside_walk && painted) {
          let d = w-ax;
          // Concrete drainage strip with periodic recessed iron grates.
          let channel = 1.-smoothstep(0.32-sx,0.32+sx,d);
          let along = fract((in.at.y+select(0.,12.,x>0.))/24.)*24.;
          let seam = stripe(fract(along/3.)*3.,1.5,0.018,sy);
          let rim = stripe(d,0.18,0.14,sx)*stripe(along,12.,0.50,sy);
          let slots = dash(along,0.055,0.10,sy)*stripe(d,0.18,0.10,sx);
          let slab = vec3f(0.19,0.18,0.16)*(0.85+0.26*fine.g-0.36*seam);
          c = mix(c,slab,channel*(1.-smoothstep(0.2,0.7,sx)));
          c = mix(c,vec3f(0.055,0.052,0.048)*(1.-0.9*slots),rim);
          c *= 1.-0.16*path*(1.-channel)*(1.-smoothstep(0.15,0.65,sx));
        }
        let gutter = stripe(ax, lip - 0.04, 0.07, max(sx, 0.03));
        let kerb_top = select(clamp((ax - lip) / max(sx, 0.04) + 0.5, 0.0, 1.0),0.,outside_walk);
        let joint = stripe(fract(in.at.y / 1.5) * 1.5, 0.0, 0.025, max(sy, 0.02)) * close;
        let slab = 0.94 + 0.12 * chance(mixed(vec2i(i32(floor(in.at.y / 1.5)), i32(sign(x))), 725u));
        let concrete = vec3f(0.32, 0.312, 0.295) * slab * (1.0 - 0.32 * joint) * mix(1.0, 0.90 + 0.20 * fine.r, close);
        c = mix(c, vec3f(0.045, 0.043, 0.040), gutter * 0.75 * close);
        c = mix(c, concrete, kerb_top * 0.92);
      }
      a = clamp((w - ax) / max(sx, 0.15) + 0.5, 0.0, 1.0);
      if (PACIFIC && look == DRIVE && sx < 0.75) {
        // Sand blows over the broken edge in broad tongues. Anchor both scales
        // to the land so the verge stays put through bends and camera changes.
        // The road narrows across the screen more slowly than it recedes.
        let detail = 1. - smoothstep(0.12, 0.75, sx);
        let zone = coast_zone(place);
        let dust = mix(vec3f(0.21,0.18,0.145), vec3f(0.46,0.31,0.18), smoothstep(3.5,4.9,zone));
        let drift = 0.68*(grain.r-0.5) + 0.96*(patchy.g-0.5) + 0.18*(fine.g-0.5);
        let margin = w - ax - max(0., 0.12 + drift);
        let verge = in.hem * detail * (1. - smoothstep(0.04, min(1.05, 0.32*w), margin));
        let gravel = smoothstep(0.32,0.69,0.6*grain.g + 0.4*fine.r);
        c = mix(c, dust*(0.67 + 0.55*gravel), verge*(0.42 + 0.55*gravel));
        relief += (fine - 0.5)*0.22*verge;
        a *= mix(1., smoothstep(-0.08, 0.38 + sx, margin), detail*in.hem);
        // Faded guide paint and rubber scuffing stop where the drive opens
        // onto the wide RC pad. No extra texture fetches for the markings.
        if (painted && lanes == 2. && w >= 3. && w <= 5.) {
          c *= 1. + detail*(0.24*(grain.g-0.5) - 0.20*path*(1.-verge));
          let centre = stripe(x,0.,0.075,sx) * dash(in.at.y,2.6,7.5,sy);
          let scuff = clamp(0.56 + 0.6*(grain.r-0.5) + 0.85*(fine.r-0.5),0.,0.92);
          paint_mask = centre*scuff*detail;
          c = mix(c,vec3f(0.73,0.47,0.085),paint_mask);
        }
      }
    }
    case TAXIWAY, APRON: {
      let joint = max(stripe(fract(place.x / 7.5) * 7.5, 3.75, 0.05, wide), stripe(fract(place.y / 7.5) * 7.5, 3.75, 0.05, wide));
      let slab = chance(mixed(vec2i(floor(place / 7.5 + 0.5)), 9u));
      c = vec3f(0.265, 0.256, 0.235) * (0.80 + 0.22 * grain.r + 0.12 * patchy.g + 0.10 * slab) * (1.0 - 0.40 * joint * smoothstep(3.5, 1.2, wide));
      if (fine_close > 0.0) {
        c *= mix(1.0, 0.90 + 0.20 * grit.r, fine_close);
        relief += (grit.ba * 2.0 - 1.0) * 0.08 * fine_close;
      }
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
        // Broom finish and spalling along the sealant. The coarse and fine
        // samples already carry mip levels for each half of the screen.
        let pores = coarse.r - 0.5;
        let edge = min(abs(fract(place.x / 7.5) - 0.5), abs(fract(place.y / 7.5) - 0.5)) * 7.5;
        let chips = 1.0 - smoothstep(0.04, 0.18, edge + pores * 0.21);
        c *= 1.0 + close * (0.39 * pores + 0.32 * (fine.g - 0.5) - chips * 0.26);
        relief += (coarse.ba * 2.0 - 1.0) * close * (0.09 + chips * 0.21);

        // Elmendorf motor pool, in metres from the pickup. Two rows of
        // service bays open west, with a hatched aisle beyond the bumpers.
        let yard = place + vec2f(35222.0, 6436.0);
        if (abs(yard.x) < 30.0 && abs(yard.y) < 30.0) {
          let filter_m = max(0.018, wide);
          let bay = abs(fract(yard.y / 3.5) - 0.5) * 3.5;
          let end = abs(yard.x - 4.0);
          let stall = abs(end - 4.0);
          let rows = stripe(yard.y, 0.0, 8.75, filter_m);
          let borders = stripe(bay, 0.0, 0.069, filter_m) * stripe(stall, 0.0, 3.1, filter_m);
          let stops = stripe(end, 0.95, 0.073, filter_m);
          let white = max(borders, stops) * rows;
          // The second driver joins in a staggered bay ahead of the pickup.
          let forward = stripe(yard.x, -6.5, 2.95, filter_m);
          let companion = stripe(abs(yard.y+4.8), 1.65, 0.069, filter_m) * forward;
          let lane = abs(yard.x + 11.5);
          let rail = stripe(lane, 1.48, 0.094, filter_m);
          let hatch = stripe(fract((yard.y+yard.x)/1.55)*1.55, 0.775, 0.105, filter_m*1.42);
          let amber = max(rail, stripe(lane, 0.0, 1.48, filter_m)*hatch) * rows;
          let rubber = stripe(bay, 0.95, 0.16, filter_m+0.23) * stripe(stall, 0.0, 3.2, filter_m) * rows;
          let wear = clamp(0.56 + 0.82*(grain.r-0.5) + close*(pores + fine.r-0.5), 0.04, 0.94);
          c *= 1.0 - rubber * (0.13 + 0.18*grain.g);
          c = mix(c, vec3f(0.76,0.75,0.68), max(white, companion)*wear);
          c = mix(c, vec3f(0.89,0.51,0.025), amber*wear);
        }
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
    case CROSSWALK: {
      var paint = 0.;
      if (PACIFIC) {
        // Metres towards the junction from the lane paint break. A full
        // crossing reaches both kerbs, the stop line only the incoming lanes.
        let span = w - select(1.45,0.25,painted);
        let across = stripe(x,0.,span,sx);
        // Fit an even number of whole bars with a gap on the centreline.
        let pitch = span / max(2.,round(span/1.12));
        let bars = stripe(in.at.y,2.92,1.38,sy) * dash(x-0.24*pitch,0.52*pitch,pitch,sx);
        let stop = stripe(in.at.y,0.55,0.22,sy) * smoothstep(0.06,0.18,x);
        paint = across * max(bars,stop);
      } else {
        let bars = stripe(x, 0.55, 0.92, sx) * dash(in.at.y, 0.55, 1.18, sy);
        let stop_bar = stripe(x, -1.28, 0.22, sx) * smoothstep(0.0, 0.15, in.at.y) * smoothstep(4.2, 3.8, in.at.y);
        paint = max(bars, stop_bar);
      }
      let wear = 0.78 + 0.22 * fine.g;
      c = vec3f(0.66, 0.65, 0.61) * wear;
      a = paint * 0.86 * smoothstep(2.5, 0.35, wide);
    }
    case KERB_FACE: {
      // Vertical 16 cm concrete curb face: darker gutter splash below, bright concrete lip at top.
      let up_t = saturate(x / max(w, 0.1) * 0.5 + 0.5);
      let joint = stripe(fract(in.at.y / 1.5) * 1.5, 0.0, 0.025, max(sy, 0.02)) * smoothstep(0.35, 0.04, wide);
      c = vec3f(0.28, 0.275, 0.262) * mix(0.62, 1.05, up_t) * (0.90 + 0.20 * fine.r) * (1.0 - 0.30 * joint);
      a = smoothstep(2.2, 0.35, wide);
    }
    case SIDEWALK: {
      // Raised poured-concrete sidewalk with 1.5 m expansion joints and slab-to-slab shade variation.
      let close = smoothstep(0.35, 0.04, wide);
      let slab_id = i32(floor(in.at.y / 1.5));
      let tone = 0.94 + 0.12 * chance(mixed(vec2i(slab_id, i32(w * 4.0)), 726u));
      let joint = stripe(fract(in.at.y / 1.5) * 1.5, 0.0, 0.025, max(sy, 0.02)) * close;
      let curb_seam = stripe(x, 0.16, 0.012, max(sx, 0.02)) * close;
      c = vec3f(0.355, 0.348, 0.332) * tone * mix(1.0, 0.90 + 0.20 * fine.r, close) * (1.0 - 0.32 * joint - 0.12 * curb_seam);
      a = smoothstep(2.5, 0.40, wide);
    }
    case GRAVEL, GRAVEL_STRIP: {
      c = mix(vec3f(0.225, 0.205, 0.172), vec3f(0.330, 0.305, 0.262), grain.r * 0.5 + patchy.r * 0.5);
      if (look == GRAVEL_STRIP) {
        c *= 1.+0.10*(1.-smoothstep(0.,0.55,abs(ax-2.2)));
      }
      // The grazing footprint can be metres long while still resolving
      // individual tyre paths across the lane. Keep those two scales apart.
      // Dust and crushed fines settle back over the compacted bed in
      // patches. Use the same world-space field at both viewing distances.
      // Leave tracks intact for water, snow and the surveyed grip line.
      let deposit = smoothstep(0.38,0.67,0.56*grain.r+0.29*grain.g+0.15*patchy.g);
      let exposed = 1.-0.75*deposit;
      var worn = 0.;
      // The grader leaves no continuous berm where another lane opens.
      // The two sheets share the ground noise even through a right-angle turn.
      let bare = 1.-winter_at(place);
      let opening = max(1.-in.hem,in.end);
      let drift = 0.92*(grain.g-0.5)+0.56*(grain.r-0.5)+0.24*(fine.g-0.5);
      let mouth = bare*smoothstep(0.,1.,opening+drift*opening*(1.-opening));
      var shoulder_tone = 0.;
      if (look == GRAVEL && sx < 1.6) {
        let clarity = 1.-smoothstep(0.54,1.6,sx);
        tracks = gravel_coverage(w,x,sx)*clarity;
        let exposure = smoothstep(0.24,0.73,0.62*grain.g+0.38*patchy.r);
        worn = tracks*(0.30+0.14*exposure)*exposed;
        shoulder_tone = gravel_fringe(w,ax)*(1.-mouth)*clarity*(0.16+0.21*exposure);
      }
      var bank_light = 0.;
      var distance_blend = 1.;
      var feather = 0.7;
      var erosion = (grain.g - 0.4) * 1.5;
      if (look == GRAVEL && wide < 2.0) {
        // A grazing pixel is long and narrow. Let the repeating sampler
        // integrate along it without smudging the tread across the road.
        let area = abs(dx.x*dy.y - dx.y*dy.x);
        let footprint = max(area / max(wide,0.0001), wide * 0.25);
        let close = 1. - smoothstep(0.08,0.50,footprint);
        distance_blend = 1.-close;
        let chips = textureSampleGrad(strokes,repeats,place/4.2,dx/4.2,dy/4.2).rg;
        let line = gravel_line(w,ax);
        let edge = gravel_fringe(w,ax)*(1.-mouth);
        // The grader leaves narrow streaks along the running surface.
        // 24 m divides the 7200 m station wrap exactly.
        let scale = vec2f(1./1.45,1./24.);
        let drag = textureSampleGrad(strokes,repeats,in.at*scale,road_dx*scale,road_dy*scale).rg;
        let dust = 0.52*(chips.x-0.5) + 0.28*(drag.x-0.5) + 0.16*(grain.g-0.5);
        // Keep the packed cores on the physics survey. The soft sides
        // break up where loose material washes back across a wheel path.
        let wash = smoothstep(0.31,0.69,0.63*grain.r + 0.37*chips.y);
        let side = 4.*line*(1.-line);
        let packed = clamp(line*line + side*(0.61*(drag.y-0.5) + 0.48*(chips.x-0.5)),0.,1.);
        let tyre = packed * (1.13 - 0.44*wash) * exposed;
        // Keep the scour fixed to the ground through bends. A broad pixel
        // falls back to the integrated tread below, even at grazing angles.
        snow_scour = close * (0.82*(chips.y-0.5) + 0.52*(drag.x-0.5) + 0.31*(grain.g-0.5));
        let berm = smoothstep(0.07,0.48,side*(1.-line)) * (1.-wash);
        let loose = clamp(0.54 + 0.66*(chips.y-0.5) + 0.52*edge + 0.34*berm - 0.47*tyre,0.,1.);
        if (frame.road.x > 0.001) {
          // Loose chips shed water. Smooth packed strips hold a broken
          // film, without the deep pools reserved for the sealed roads.
          let pores = smoothstep(0.26,0.76,0.42*grain.g+0.39*drag.y+0.19*chips.x);
          gravel_gloss = close*(1.-edge)*(0.16+0.84*packed)*(0.21+0.79*pores);
        }
        c = mix(c,vec3f(0.26,0.207,0.147),close*0.52);
        c *= 1. + close*(dust - 0.24*tyre + 0.10*loose + 0.12*berm + 0.46*packed*(drag.x-0.5));
        // Two grades of aggregate, fixed to the ground. The larger
        // stones collect on the verge and between wheel paths.
        if (footprint < 0.19) {
          let rock = textureSampleGrad(tops,repeats,place/4.47,dx/4.47,dy/4.47);
          let grit = textureSampleGrad(tops,repeats,place.yx/1.73,dx.yx/1.73,dy.yx/1.73);
          let coarse = loose * (1.-smoothstep(0.025,0.19,footprint));
          let fine = (1.-0.47*tyre) * (1.-smoothstep(0.009,0.075,footprint));
          // Exposed pale chips and dark fractured faces interrupt the
          // rounded stone bed, especially along the windrows.
          let slate = smoothstep(0.20,0.55,rock.r) * (rock.g-0.5);
          let facets = smoothstep(0.29,0.65,rock.r + 0.42*(grit.r-0.5)) - 0.5;
          c *= 1. + coarse*(1.23*slate + 0.33*facets + 0.32*(rock.r-0.52)) + fine*(0.63*(grit.g-0.5) + 0.45*(grit.r-0.52));
          relief = (1.-2.*rock.ba)*0.52*coarse + (1.-2.*grit.ab)*0.34*fine;
        }
        if (footprint < 0.50) {
          let cut = close * exposed * (1.-0.65*wash) * (0.65+0.7*drag.x);
          bank_light = cut;
          relief += gravel_wave(place,line,edge,dx,dy)*close;
          // The same stones displaced by traffic settle just outside the
          // compacted strips. Occlusion stays visible under an overcast sky.
          let shoulder = smoothstep(0.28,0.85,side) * (1.-wash*0.65);
          let scoop = exposed * smoothstep(0.12,0.82,line) * (0.64+0.36*drag.y);
          c *= 1. + close*(0.14*shoulder - 0.18*scoop + 0.31*loose*(chips.y-0.5));
          c = mix(c,c*vec3f(0.78,0.91,1.10),loose*close*0.48);
          // Keep the larger fragments readable from the seat. Reuse the
          // coarse stone sample on TV and resolve a third scale on Mac.
          var bed = mix(vec4f(0.5),coarse,1.-smoothstep(0.12,0.25,wide));
          if (DETAILED_GRAVEL) {
            bed = textureSampleGrad(tops,repeats,place/10.7,dx/10.7,dy/10.7);
          }
          // Broad clusters of fractured stone stay legible beyond the fine grit.
          // Flatten the polished cores and leave the broken faces on the crowns.
          let chips_out = smoothstep(0.34,0.71,bed.r + 0.27*(grain.g-0.5));
          let rubble = loose * close * (0.5+chips_out) * (1.-0.7*packed);
          relief += (1.-2.*bed.ba) * (select(0.22,0.45,DETAILED_GRAVEL)*rubble);
          c *= 1. + rubble*(0.48*(bed.g-0.5)+0.29*(chips_out-0.5)) - cut*0.12*packed;
          c = mix(c,c*vec3f(0.83,0.92,1.08),rubble*0.40);
        }
        c = mix(c,vec3f(0.14,0.085,0.042),0.33*close*edge);
        // Break the grader's lip into clumps without softening the tyre lines.
        feather = mix(feather,0.24,close);
        erosion = mix(erosion,0.15 + 0.76*(grain.g-0.5) + 0.65*(chips.x-0.5) + 0.24*(coarse.g-0.5),close);
      }
      // At driver height one pixel can span metres along the lane but
      // only centimetres across it. Filter the two rut walls across the
      // road, fading from the individual chips to their average exposure.
      if (look == GRAVEL && sx < 0.75) {
        let resolved = 1.-smoothstep(0.18,0.75,sx);
        let step_m = clamp(sx,0.045,0.32);
        let banks = (gravel_line(w,abs(x+step_m))-gravel_line(w,abs(x-step_m)))/(2.*step_m);
        let light = bank_light + 0.66*distance_blend*exposed;
        relief += normalize(in.across)*banks*(0.053*light*resolved);
        if (frame.road.x > 0.001) {
          gravel_gloss += 0.52*tracks*distance_blend*resolved;
        }
      }
      // The near pass supplies its own shadow in the ruts. Crossfade to
      // the integrated coverage as chips and small-scale relief disappear.
      c *= 1.-distance_blend*(worn+shoulder_tone);
      if (look == GRAVEL) {
        // Loose pale fines soften the banks. Rain darkens the bed and
        // suppresses the dry dust colour before the wet pass below.
        c *= 1.+(deposit-0.5)*vec3f(0.24,0.20,0.14)*(1.-saturate(frame.road.x));
        // Keep the aggregate relief and the wheel paths visible through
        // the junction. Cross traffic scuffs pale fines into the dark ruts.
        let margin = w-ax;
        c *= 1.+mouth*(0.19*tracks+0.17*drift);
        // Loose stone collects in an uneven ridge just inside the grass.
        // Resolve its two slopes across the lane and lose them together
        // once the crest is narrower than a pixel. Reuse filtered samples.
        let spare = bare*(1.-mouth)*(1.-tracks)*(1.-smoothstep(0.17,0.64,sx));
        let crest = margin-clamp(0.46+drift,0.16,0.82);
        let width = 0.19+0.18*grain.g+0.5*sx;
        let slope = clamp(crest/width,-1.,1.);
        let pile = spare*(1.-slope*slope)*(0.45+0.83*grain.r);
        let pebbles = smoothstep(0.29,0.71,coarse.r+0.34*(fine.r-0.5));
        relief -= in.across*sign(x)*slope*pile*0.47;
        c *= 1.+pile*(0.68*(pebbles-0.5)+0.25)-0.22*spare*smoothstep(0.,width,-crest);
        erosion = mix(erosion,clamp(erosion+0.44*drift,0.035,0.65),spare);
        feather = mix(feather,0.42,spare);
      }
      a = clamp((w-ax-erosion)/max(sx,feather)+0.5,0.,1.);
    }
    case TRACK: {
      let off = ax - 0.85;
      let rut = stripe(ax, 0.85, 0.42, max(sx, 0.22));
      let worn = clamp((w - ax - (grain.g - 0.4) * 1.1 - (coarse.r - 0.5) * 0.45 * close) / max(sx, 0.75) + 0.5, 0.0, 1.0);
      c = mix(vec3f(0.165, 0.135, 0.098), vec3f(0.255, 0.212, 0.150), grain.r * 0.6 + patchy.g * 0.4);
      c *= mix(1.0, 0.78, rut * smoothstep(2.0, 0.3, sx));
      if (close > 0.0) {
        c *= mix(1.0, 0.72 + 0.50 * coarse.r, close) * mix(1.0, 0.80 + 0.40 * grit.r, fine_close);
        let rut_slope = clamp(off / 0.40, -1.0, 1.0) * smoothstep(0.55, 0.10, abs(off)) * sign(x) * 0.28 * close;
        relief += normalize(in.across) * rut_slope + (coarse.ba * 2.0 - 1.0) * 0.28 * close + (grit.ba * 2.0 - 1.0) * 0.24 * fine_close;
      }
      a = worn * mix(0.50, 1.0, rut) * mix(1.0, 0.8, clamp(sx * 0.5, 0.0, 1.0));
    }
    case RAIL: {
      let bed = clamp((w - 0.2 - ax - (grain.g - 0.5) * 0.5) / max(sx, 0.35) + 0.5, 0.0, 1.0);
      c = vec3f(0.165, 0.150, 0.138) * (0.7 + 0.6 * grain.r);
      if (close > 0.0) {
        c *= mix(1.0, 0.70 + 0.58 * coarse.r, close);
        relief += (coarse.ba * 2.0 - 1.0) * 0.32 * close;
      }
      let tie = stripe(fract(in.at.y / 0.6) * 0.6, 0.3, 0.12, sy) * stripe(ax, 0.0, 1.3, sx);
      c = mix(c, vec3f(0.085, 0.066, 0.052), tie * 0.8);
      c = mix(c, vec3f(0.36, 0.33, 0.31), stripe(ax, 0.75, 0.045, sx));
      a = bed;
    }
    case BANK: {
      // Break up road fill with coarse scree, smaller chips and dry moss.
      // Height in the lookup keeps texture on steep exposed cuts.
      let h = in.p.y + frame.eye.y + fallen(in.p.xz);
      let bank = place + vec2f(0.31,-0.23)*h + 0.38*(grain-0.5);
      let stone = textureSampleLevel(tops, repeats, bank/6.8, log2(max(wide*75.,1.)));
      let grit = textureSampleLevel(tops, repeats, bank.yx/1.83, log2(max(wide*280.,1.)));
      let veins = textureSampleLevel(strokes, repeats, bank/6., log2(max(wide*85.,1.))).rg;
      let moss = smoothstep(0.38,0.74,grain.g*0.46 + veins.x*0.4 + patchy.g*0.14);
      let soil = mix(vec3f(0.128,0.095,0.069),vec3f(0.217,0.163,0.087),moss);
      let rock = mix(vec3f(0.136,0.111,0.090),vec3f(0.246,0.216,0.171),stone.g);
      c = mix(soil,rock,smoothstep(0.31,0.64,stone.r*0.61 + veins.y*0.39));
      c *= 0.72 + 0.25*grit.g + 0.31*veins.x;
      relief = (stone.ba*2.-1.)*0.18 + (grit.ab*2.-1.)*0.12;
      // Grass comes through the scree in patches. Anchor the irregular
      // edge in the same filtered world textures as the stones.
      let toe = in.at.y / 64.;
      let broken = 0.53*(grain.g-0.5) + 0.45*(veins.y-0.5) + 0.33*(grit.r-0.5);
      let cover = clamp(toe + 4.*toe*(1.-toe)*broken,0.,1.);
      let drift = saturate(in.end - 2. * in.end * (1. - in.end) * broken);
      a = (1. - smoothstep(0.12,0.98,cover)) * (1. - winter_at(place) * smoothstep(0.14,0.94,drift));
    }
    case DRIVEWAY: {
      // Bare crushed gravel in summer, with two compacted tyre paths and soft feathered edges.
      c = mix(vec3f(0.225, 0.192, 0.148), vec3f(0.315, 0.272, 0.214), grain.r * 0.55 + patchy.g * 0.45);
      let wheel = stripe(ax, 0.78, 0.26, max(sx, 0.14));
      tracks = wheel;
      if (close > 0.0) {
        c *= mix(1.0, 0.72 + 0.54 * coarse.r, close) * mix(1.0, 0.82 + 0.36 * grit.r, fine_close);
        relief += (coarse.ba * 2.0 - 1.0) * 0.30 * close + (grit.ba * 2.0 - 1.0) * 0.22 * fine_close;
      }
      c *= 1.0 - 0.26 * wheel * smoothstep(1.2, 0.15, sx);
      let erosion = (grain.g - 0.45) * 0.42;
      let dist_fade = 1.0 - smoothstep(200.0, 260.0, length(in.p));
      a = clamp((w - ax - erosion) / max(sx, 0.28) + 0.5, 0.0, 1.0) * dist_fade;
    }
    case DERBY_TRACK: {
      // Ploughed Alaskan derby track: bare packed earth with worn wheel ruts and grassy verge in summer,
      // wet dark mud hole across the pond (d = 64..245 m past start at 42 m), and edge-to-edge chequered start + grid.
      let d_start = in.at.y - 42.0;
      let pond = smoothstep(56.0, 74.0, d_start) * (1.0 - smoothstep(235.0, 255.0, d_start));
      let earth = mix(vec3f(0.155, 0.115, 0.072), vec3f(0.245, 0.188, 0.122), grain.r * 0.55 + patchy.g * 0.45);
      let mud = mix(vec3f(0.072, 0.052, 0.034), vec3f(0.120, 0.088, 0.058), grain.g * 0.6 + fine.r * 0.4);
      c = mix(earth, mud, pond);
      // Twin heavily worn wheel tracks + centre polish along the racing line.
      let rut_a = stripe(ax, 1.65, 0.68, max(sx, 0.18));
      let rut_b = stripe(ax, 3.05, 0.52, max(sx, 0.20));
      let wheel = clamp(rut_a + 0.65 * rut_b, 0.0, 1.0);
      tracks = wheel;
      if (close > 0.0) {
        let sum_only = 1.0 - winter_at(place);
        c *= mix(1.0, 0.74 + 0.48 * coarse.r, close * sum_only) * mix(1.0, 0.82 + 0.34 * grit.r, fine_close * sum_only);
        let rut_slope = (clamp((ax - 1.65) / 0.55, -1.0, 1.0) * smoothstep(0.75, 0.10, abs(ax - 1.65)) * sign(x)) * 0.26 * close;
        relief += normalize(in.across) * rut_slope + (coarse.ba * 2.0 - 1.0) * 0.24 * close * sum_only * (1.0 - 0.65 * pond);
      }
      c *= 1.0 - 0.28 * wheel * smoothstep(2.2, 0.25, sx);
      // Grassy edge fringe in summer where field meets bare earth.
      let grass_edge = smoothstep(w - 1.05, w - 0.08, ax + 0.45 * (grain.g - 0.5));
      c = mix(c, vec3f(0.135, 0.165, 0.062) * (0.82 + 0.36 * grain.r), grass_edge * 0.78 * (1.0 - winter_at(place)));
      // Edge-to-edge chequered start/finish line at along = 42.0 m.
      let on_line = stripe(d_start, 0.0, 1.10, max(sy, 0.04)) * smoothstep(w - 0.15, w - 0.55, ax);
      if (on_line > 0.01) {
        let sq_x = i32(floor((x + 12.0) / 0.95));
        let sq_y = i32(floor((d_start + 1.10) / 1.10));
        let white_sq = f32(((sq_x + sq_y) & 1) == 0);
        let cheq = mix(vec3f(0.032, 0.035, 0.040), vec3f(0.78, 0.79, 0.77), white_sq);
        let wear = 0.88 - 0.16 * wheel * grain.r;
        c = mix(c, cheq, on_line * wear);
        paint_mask = max(paint_mask, on_line * wear);
      }
      // Painted starting grid brackets on the flat yard straight (player slot at d=-2, 6 rival slots at d=6.5,13,19.5).
      if (d_start > -5.5 && d_start < 23.5) {
        let bar = 0.16;
        var grid = 0.0;
        // Player front line & side ticks at d = -2.0, x = 0.0
        let p_front = stripe(d_start, -0.4, bar, max(sy, 0.04)) * stripe(x, 0.0, 1.40, max(sx, 0.04));
        let p_sides = stripe(ax, 1.40, bar, max(sx, 0.04)) * stripe(d_start, -1.7, 1.35, max(sy, 0.04));
        grid = max(p_front, p_sides);
        // Three staggered pairs of rival grid boxes at x = +-2.6 m
        let gx = abs(ax - 2.6);
        for (var row = 0; row < 3; row++) {
          let r_front = 8.1 + f32(row) * 6.5;
          let f_bar = stripe(d_start, r_front, bar, max(sy, 0.04)) * stripe(gx, 0.0, 1.20, max(sx, 0.04));
          let s_bar = stripe(gx, 1.20, bar, max(sx, 0.04)) * stripe(d_start, r_front - 1.25, 1.25, max(sy, 0.04));
          grid = max(grid, max(f_bar, s_bar));
        }
        let g_vis = grid * (0.90 - 0.14 * grain.r) * (1.0 - smoothstep(0.55, 2.0, max(sx, sy)));
        c = mix(c, vec3f(0.92, 0.90, 0.80), g_vis);
        paint_mask = max(paint_mask, g_vis);
      }
      let erosion = (grain.g - 0.48) * 0.35;
      a = clamp((w - ax - erosion) / max(sx, 0.25) + 0.5, 0.0, 1.0);
    }
    case FORECOURT: {
      let z = in.at.y;
      let pad = smoothstep(10.0,10.2,x);
      // Join both diagonal driveways to the near lane with a tangent
      // 45 degree arc. Use signed distance so the tracks stay parallel.
      let along = abs(z);
      let lane = PUMP_X - BAY_OFFSET;
      let radius = (0.5*(DRIVE_BOUNDS.z+DRIVE_BOUNDS.w) - lane - 3.) / (sqrt(2.) - 1.);
      let delta = vec2f(x - lane + radius, max(along - 3., 0.));
      let turn = select(length(delta) - radius, (x + along - 0.5*(DRIVE_BOUNDS.z+DRIVE_BOUNDS.w)) * 0.707107, delta.y > delta.x);
      let soft = max(sx, sy);
      let spur = smoothstep(3.5, 5.5, x);
      let far = x - (PUMP_X + BAY_OFFSET);
      let wear = min(abs(abs(turn) - 0.81), abs(abs(far) - 0.81) + max(along - 9., 0.));
      tracks = (1. - smoothstep(0.07, 0.36 + soft, wear + 0.13*(grain.g-0.5))) * spur;
      let side = abs(x-PUMP_X);
      let oil = stripe(side,BAY_OFFSET,1.32,0.65) * stripe(z,0.,BAY_END,2.);
      let joint = max(stripe(fract(x/4.),0.5,0.005,sx/4.),stripe(fract(z/4.),0.5,0.005,sy/4.));
      let asphalt = vec3f(0.089,0.091,0.095) * (0.70+0.59*grain.r);
      let concrete = vec3f(0.249,0.235,0.209) * (0.76+0.41*grain.g-0.26*oil-0.3*joint);
      c = mix(asphalt,concrete,pad) * (1. - 0.27*tracks);
      let guide = stripe(side,5.55,0.08,sx)*stripe(z,0.,8.5,sy);
      let stop = stripe(along,8.5,0.12,sy)*stripe(x,PUMP_X,5.6,sx);
      let buffer = stripe(side,1.2,0.095,sx)*stripe(z,0.,BAY_END,sy);
      let hatch = dash(x+z,0.22,1.1,sx+sy)*stripe(x,PUMP_X,1.2,sx)*stripe(along,5.4,1.2,sy);
      let edge = stripe(abs(turn),1.85,0.075,soft)*dash(along,1.05,1.8,sy)*spur*smoothstep(8.5,9.,along);
      paint_mask = max(edge,max(max(guide,stop),max(buffer,hatch))) * (0.69 + 0.29 * grain.r - 0.30 * tracks);
      c = mix(c,vec3f(0.84,0.56,0.088),paint_mask);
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
      // Paint on the ground passes for a car from the air only. Who drives by sees those that stand there.
      let real = smoothstep(0.16, 0.42, wide) * smoothstep(18.0, 45.0, -in.p.y);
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

  if (winter_at(place) > 0.0) {
    // Ploughed, salted, and packed by whatever drives on it. A big road is dry tarmac, grey with salt, and white only
    // between the wheels and at its edges; a street keeps a packed layer with the wheels' tracks worn through it.
    let drag = textureSampleLevel(strokes, repeats, vec2f(x / 1.9, in.at.y / 30.0), log2(max(max(sx * 270.0, sy * 17.0), 1.0))).rg;
    // The local stroke coordinates restart at each cut in the map.
    // Keep the broad patches continuous and use the strokes for fine detail.
    let ragged = mix(grain.r, drag.r, 0.18 * (1.0 - smoothstep(0.08, 0.35, sx)));
    var kept = 0.96;
    var trodden = 0.0;
    if (look == TWO_WAY || look == ONE_WAY || look == STREET || look == DRIVE) {
      let main = look == TWO_WAY || look == ONE_WAY;
      let broken = (grain.g - 0.5) * 0.8 + (fine.r - 0.5) * 0.35 * close;
      let join = smoothstep(0.04, 0.98, in.end + broken * in.end * (1.0 - in.end));
      let side = 1.0 - smoothstep(0.0, max(1.25, sx), w - ax + broken);
      let blend = max(join, side * (1.0 - in.hem));
      tracks *= (1.0 - blend) * (1.0 - smoothstep(0.18, 0.55, sx));
      let hem = select(1.5, 1.1, main) + 0.9 * (patchy.r - 0.5);
      let edge = smoothstep(w - hem - 0.7, w - hem + 0.5, ax + 1.3 * (ragged - 0.5));
      let film = smoothstep(select(0.40, 0.18, main), select(0.70, 0.86, main), ragged * 0.7 + patchy.g * 0.3 + select(0.22, 0.0, main));
      let worn = saturate(tracks * select(0.80, 0.94, main) + select(0.0, 0.18, main));
      let between_wheels = select(0.86, 0.50, main) * film * (1.0 - worn);
      // Where roads meet, the plough has been through each way and left no edge.
      let hemmed = edge * smoothstep(0.30, 0.62, in.hem + (ragged - 0.5) * 0.5);
      kept = max(between_wheels, 0.95 * hemmed);
      trodden = 1.0 - hemmed;
      if (RICH && ICE_TRACKS) {
        let resolved = 1. - smoothstep(0.13, 0.46, sx);
        ice_track = tracks * trodden * resolved * (1. - 0.85 * paint_mask) * winter_at(place);
        // A ploughed road: a dusting between the tracks, thin enough to show the asphalt and the lines.
        let powder = (1. - tracks) * (0.05 + 0.22 * film) * (1. - paint_mask) * resolved;
        kept = max(kept, powder);
        c *= 1. - 0.32 * ice_track * (0.62 + 0.68 * ragged);
      }
      // Salt dries pale on tarmac, most where nothing rolls over it.
      let salt = vec3f(0.235, 0.240, 0.246) * (0.82 + 0.36 * ragged);
      c = mix(c, salt, winter_at(place) * select(0.34, 0.52, main) * (1.0 - 0.55 * tracks) * (1.0 - 0.7 * paint_mask));
      // Both sheets converge on the same packed surface at the mouth.
      // Leave the underlying road visible through the last fringe of snow.
      let packed_snow = 0.42 + 0.32 * grain.r + 0.14 * patchy.g;
      kept = mix(kept, packed_snow, blend);
      trodden = mix(trodden, 1.0, blend);
      c = mix(c, vec3f(0.16, 0.165, 0.17), blend * winter_at(place));
      let fringe = smoothstep(0.0, max(0.85, sx), w - ax + broken * 0.55);
      a *= mix(1.0, fringe * (1.0 - join), winter_at(place) * (1.0 - paint_mask));
    } else if (look == GRAVEL) {
      let driven = smoothstep(0.62, 0.30, grain.r * 0.5 + patchy.g * 0.5) * smoothstep(w, w * 0.55, ax);
      // The tyres polish the core and push broken snow out to either side.
      // Only erode the margins, leaving the surveyed grip lines in place.
      let margin = 4. * tracks * (1. - tracks);
      let pressed = saturate(tracks + margin * snow_scour);
      let ridge = margin * (1. - tracks) * (1. - smoothstep(0.08,0.36,sx));
      kept = saturate(0.94 - 0.13*driven - 0.37*pressed + 0.15*ridge);
      trodden = pressed * (0.30 + 0.45*grain.g);
      // Snow fills the gravel shoulder. Fade the compacted sheet before
      // the triangulated bank breaks through it, leaving wheel ruts sharp.
      // Loose snow blows over the graded edge in tongues. Anchor the
      // broad outline to world space so it carries across road sections.
      let drift = 0.78*(patchy.g-0.5) + 0.62*(grain.g-0.5) + 0.22*(ragged-0.5);
      let verge = max(0., w - ax);
      let shoulder = max(pressed, smoothstep(0., max(1.32,sx), verge - max(0.,0.16 + drift)));
      let powder = (1. - pressed) * (1. - smoothstep(0.45,2.1,verge));
      kept = mix(kept, 0.99, powder);
      c *= 1. + powder * (0.55*(grain.g-0.5) + 0.28*(ragged-0.5));
      a *= mix(1., shoulder, winter_at(place));
    } else if (look == TAXIWAY || look == APRON || look == LINE || look == HOLD || look == CROSSWALK) {
      // Swept: a skin of snow in long feathers where the wind has brought it back.
      kept = 0.72 * smoothstep(0.52, 0.74, grain.r * 0.4 + patchy.g * 0.6);
      if (look == LINE || look == HOLD || look == CROSSWALK) { kept = 0.0; a *= 1.0 - 0.72 * smoothstep(0.52, 0.74, grain.r * 0.4 + patchy.g * 0.6); }
    } else if (look == DRIVEWAY) {
      // Cleared drive in winter: packed snow with two darker wheel tracks and whiter edges by the banks.
      let wheel = stripe(ax, 0.78, 0.26, max(sx, 0.12)) * (1.0 - smoothstep(0.35, 1.4, sx));
      let edge = smoothstep(w - 0.45, w, ax + 0.25 * (grain.g - 0.5));
      kept = mix(0.78 + 0.10 * grain.r - wheel * (0.48 + 0.14 * grain.g), 0.96, edge);
      trodden = mix(0.62 + 0.38 * wheel, 0.15, edge);
      c = mix(c, vec3f(0.12, 0.125, 0.132), wheel * 0.72);
      let dist_fade = 1.0 - smoothstep(200.0, 260.0, length(in.p));
      a *= clamp((w - ax + 0.15) / max(sx, 0.30) + 0.5, 0.0, 1.0) * dist_fade;
    } else if (look == DERBY_TRACK) {
      // Clearly darker and smoother than the bright snowfield: hard-packed churned snow worn down to
      // frozen dirt and polished icy wheel lines, with swept glossy dark blue-grey ice on the pond.
      let d_start = in.at.y - 42.0;
      let pond = smoothstep(56.0, 74.0, d_start) * (1.0 - smoothstep(235.0, 255.0, d_start));
      let edge = smoothstep(w - 0.95, w - 0.05, ax + 0.35 * (grain.g - 0.5));
      let wheel = tracks * (1.0 - edge);
      // Dark packed dirt/ice snow bed so the course reads from 200 m away and from above!
      let track_base = mix(vec3f(0.185, 0.195, 0.215), vec3f(0.285, 0.295, 0.315), grain.r * 0.55 + patchy.g * 0.45);
      let dirt_rut = mix(vec3f(0.088, 0.075, 0.064), vec3f(0.135, 0.130, 0.128), drag.r);
      let pond_ice = mix(vec3f(0.105, 0.155, 0.225), vec3f(0.185, 0.245, 0.320), grain.g * 0.6 + drag.g * 0.4);
      let winter_bed = mix(mix(track_base, dirt_rut, wheel * 0.72), pond_ice, pond * (1.0 - edge * 0.85));
      // Keep painted start chequers and grid boxes crisp on top of the packed surface!
      c = mix(winter_bed, c, paint_mask * 0.92);
      kept = mix(0.16 + 0.12 * grain.r - 0.10 * wheel, 0.92, edge) * (1.0 - paint_mask * 0.95) * (1.0 - pond * 0.75);
      trodden = mix(0.85, 0.25, edge);
      ice_track = max(wheel * 0.62, pond * (1.0 - edge) * 0.92) * (1.0 - paint_mask * 0.85);
      a = clamp((w - ax + 0.20) / max(sx, 0.25) + 0.5, 0.0, 1.0);
    } else if (look == CAR_PARK || look == FORECOURT) {
      kept = mix(0.30, 0.86, smoothstep(0.34, 0.62, grain.r * 0.5 + patchy.g * 0.5));
      trodden = 1.0;
    } else if (look == RAIL) {
      kept = 0.82;
    } else if (look == SIDEWALK) {
      if ((in.look & 128u) != 0u) {
        // Cleared shopfront pavement & apron: bare poured concrete with thin trodden winter dusting and scattered grit.
        kept = mix(0.05, 0.30, smoothstep(0.44, 0.76, grain.r * 0.55 + patchy.g * 0.45));
        trodden = 1.0;
        let grit_s = smoothstep(0.70, 0.92, fine.r) * (1.0 - smoothstep(0.05, 0.26, wide));
        c = mix(c, vec3f(0.16, 0.14, 0.115), grit_s * 0.45);
      } else {
        // Shovelled every morning: concrete with a trodden dusting on it, and the snow of the yard along its far edge.
        let spill = 1.0 - smoothstep(0.0, max(0.55, sx), w - x + 0.9 * (ragged - 0.5));
        let thrown = 0.72 * (1.0 - smoothstep(0.0, max(0.30, sx), x + 0.5 * (ragged - 0.5)));
        kept = max(max(0.96 * spill, thrown), mix(0.10, 0.62, smoothstep(0.38, 0.66, grain.r * 0.5 + patchy.g * 0.5)));
        trodden = 1.0 - max(spill, 0.6 * thrown);
        if (w < 2.0) {
          // Among houses nobody clears it down to the stone. Boots pack it along the middle, where it wears through in
          // places, and the snow of the yard and the road lies over both its edges.
          let uneven = 0.55 * (ragged - 0.5) + 0.35 * (grain.g - 0.5);
          let walked = 1.0 - smoothstep(0.20, 0.58, abs(x - 0.5 * w) + uneven);
          kept = 0.98 - 0.50 * walked * smoothstep(0.56, 0.74, grain.r * 0.5 + patchy.g * 0.5);
          trodden = 0.85 * walked;
          a *= mix(1.0, smoothstep(0.02, 0.42, x + uneven) * smoothstep(0.02, 0.42, w - x + uneven), winter_at(place));
        }
        // At a corner feet have carried the snow over it, and it goes under without an edge.
        let corner = 1.0 - smoothstep(0.30, 0.95, in.hem + 0.9 * (grain.g - 0.5) + 0.3 * (ragged - 0.5));
        a *= 1.0 - corner * winter_at(place);
      }
    } else if (look == KERB_FACE) {
      // On the side of the yards the snow stands against it.
      kept = mix(mix(0.30, 0.95, smoothstep(0.34, 0.60, grain.r * 0.5 + patchy.g * 0.5)), 0.97, in.end);
      a *= mix(1.0, smoothstep(0.0, 0.6, in.hem), winter_at(place));
    }
    // On the yard routes the removable surface carries all the fresh snow.
    // The steel leaves long wet streaks with grit and a few packed feathers.
    if ((in.look & 256u) != 0u) {
      let line = select(0.,stripe(ax,0.10,0.048,sx),painted && (look == STREET || look == GRAVEL));
      let wet = vec3f(0.026,0.035,0.046)*(0.55+0.65*grain.r+0.38*drag.g);
      let specks = textureSampleLevel(strokes,repeats,place/0.61,log2(max(wide*830.,1.))).r;
      let grit = vec3f(0.13,0.09,0.06)*smoothstep(0.72,0.94,specks)*close;
      a = max(a,1.-smoothstep(w-0.42,w,ax));
      let asphalt = mix(wet+grit, c, paint_mask);
      c = mix(c,mix(asphalt,vec3f(0.72,0.46,0.08),line),winter_at(place));
      kept = max(smoothstep(w-0.58,w-0.12,ax+0.23*(grain.r-0.5)),
                 0.19*smoothstep(0.61,0.86,drag.r)*(1.-smoothstep(0.04,0.22,sx)));
      trodden = 0.;
      ice_track = 0.85;
    }
    bared = 1.0 - kept * winter_at(place);
    // Packed under tyres it goes grey, and the grit in it shows.
    let packed = packed_snow(grain.g,ragged,trodden);
    c = mix(c, packed, winter_at(place) * kept);
  }
  // Gravel spills across the end of the paved access at the bluff.
  if (!PACIFIC && HAS_STATIONS && all(abs(place+vec2f(43978.,19378.25))<vec2f(6.,6.))) {
    let edge = place.x+43977.75+1.3*(grain.r-0.5)+0.4*(fine.g-0.5);
    a *= smoothstep(0.,2.8,edge);
  }
  if (PACIFIC && HAS_RC) {
    let footprint = max(abs(dx) + abs(dy), vec2f(0.03));
    // Subtract the field origin before adding the eye-relative point.
    // At 51 km, adding first would quantise the surface in 4 mm steps.
    let local = (frame.eye.xz - RC_START) + in.p.xz;
    let lane = rc_pavement(local, footprint, footprint, wide, grain, patchy.g, vec4f(c, paint_mask));
    c = lane.rgb;
    paint_mask = lane.paint;
    relief += lane.slope;
    tracks = max(tracks, lane.polish);
  }
  let rain = select(0.,frame.road.x*(1.-winter_at(place)),look == GRAVEL);
  if (rain > 0.001) {
    // Absorption applies to the headlamp pass too. Use the same rain
    // fraction as the tyre model, even where grit is too small to draw.
    c *= gravel_absorption(rain,tracks,grain.r-0.5);
  }
  var base = vec3f(-in.climb.x, 1.0, -in.climb.y);
  if (look == BANK && dot(face,face) > 1e-14) {
    // Snow rounds a slope off. On a strip a pixel wide the face is only noise, and shows as a row of dots.
    base = mix(normalize(base),normalize(face)*select(-1.,1.,face.y >= 0.),0.31*(1.-winter_at(place)));
  }
  let bump = relief * bared;
  let n = normalize(base + vec3f(bump.x,0.,bump.y));
  let o = outlook(place);
  let height = in.p.y + frame.eye.y + fallen(in.p.xz);
  let uv = (in.p.xz - land.paint.xy) * land.paint.z;
  let coverage = textureSampleLevel(paint, blended, uv + 0.5, 0.0).r;
  var shade = 1.0 - coverage * smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
  if (RICH && SOFT_SHADE && winter_at(place) > 0. && length(in.p) < 110.) {
    let filtered = winter_shade(uv + 0.5, length(in.p), coverage);
    shade += (coverage - filtered) * (1. - smoothstep(85., 110., length(in.p)));
  }
  if (PACIFIC) { shade = mix(0.28, 1.0, shade); }
  let lit = past_hills(o, height) * shade * jet_shadow(in.p);
  let sun = open_sun_light(in.p);
  let fill = road_light(n, select(winter_at(place), 0.0, look == BANK));
  // The first snow does not lie on a road that is driven on.
  var color = c * (sun * lit * max(dot(n, frame.sun.xyz), 0.0) + fill * o.sky * mix(0.75, 1.0, shade));
  // Refrozen drainage spans several car lengths. The same survey cells
  // control all four contacts in wheels/under.rs, even in split screen.
  let sealed = look == TWO_WAY || look == ONE_WAY || look == STREET || look == DRIVE;
  if (winter_at(place) > 0. && wide < 1.6 && (sealed || look == GRAVEL || look == TRACK)) {
    let pool = water_depth(place * 0.25);
    let ice = winter_at(place) * pool * (1. - smoothstep(0.45,1.6,wide)) * (1. - 0.8 * paint_mask);
    let glaze = ice * select(0.34,0.62,look == STREET || look == DRIVE);
    // Ice fills the relief between stones. Use the road slope for the
    // broad reflection so it does not sparkle like exposed aggregate.
    let rim = 1. - saturate(-dot(normalize(in.p), normalize(base)));
    let sheen = vec3f(0.68,0.80,0.94) * fill * o.sky * mix(0.38,0.76,rim*rim);
    // Polished ruts catch more sky than granular snow. Restrict the
    // highlight to actual refrozen drainage on both quality tiers.
    let polish = select(0., tracks * rim * rim * (0.48 + 0.52 * grain.r), look == GRAVEL);
    color = mix(color, color * vec3f(0.44,0.46,0.48) + sheen * (1. + polish), glaze);
    ice_track = max(ice_track,ice * 0.83);
  }
  if (look == DERBY_TRACK) {
    let ray = normalize(in.p);
    let normal = normalize(base + vec3f(bump.x, 0., bump.y) * 0.14);
    let glancing = 1. - saturate(-dot(ray, normal));
    if (winter_at(place) > 0. && ice_track > 0.05) {
      let bounce = reflect(ray, normal);
      let shine = (0.08 + 0.34 * glancing * glancing) * ice_track;
      let sky = sky_mirror(bounce, 0.32) * o.sky * shade;
      let glint = pow(saturate(dot(bounce, frame.sun.xyz)), 24.);
      color = mix(color, sky + sun * lit * glint * 0.7, shine);
    } else if (winter_at(place) <= 0.01) {
      let d_start = in.at.y - 42.0;
      let pond = smoothstep(56.0, 74.0, d_start) * (1.0 - smoothstep(235.0, 255.0, d_start));
      if (pond > 0.05) {
        let bounce = reflect(ray, normal);
        let mud_wet = pond * (0.10 + 0.32 * glancing * glancing) * (0.5 + 0.5 * grain.g);
        let sky = sky_mirror(bounce, 0.28) * o.sky * shade;
        color = mix(color, sky, mud_wet);
      }
    }
  }
  if (RICH && ICE_TRACKS && ice_track > 0.) {
    let ray = normalize(in.p);
    let normal = normalize(base + vec3f(bump.x, 0., bump.y) * 0.09);
    let bounce = reflect(ray, normal);
    let glancing = 1. - saturate(-dot(ray, normal));
    let shine = (0.045 + 0.34 * glancing * glancing) * ice_track * (0.66 + 0.54 * grain.r);
    let sky = sky_mirror(bounce, 0.36) * o.sky * shade;
    let glint = pow(saturate(dot(bounce, frame.sun.xyz)), 28.);
    color = mix(color, sky + sun * lit * glint * 0.8, shine);
  }
  if (rain > 0.001 && (wide < 2. || gravel_gloss > 0.)) {
    // Reflect the broad sky in a shallow film. Smooth the facet normal
    // in the wheel paths and keep the sun behind local shadow casters.
    let film = rain*rain*max(1.-smoothstep(0.50,2.,wide),gravel_gloss);
    let normal = normalize(base + vec3f(bump.x,0.,bump.y)*(0.47-0.34*tracks));
    let ray = normalize(in.p);
    let bounce = reflect(ray,normal);
    let glancing = 1.-saturate(-dot(ray,normal));
    let shine = (0.017+0.18*gravel_gloss)*(0.24+0.76*glancing*glancing);
    let sky = sky_mirror(bounce,0.54-0.24*gravel_gloss)*o.sky*shade;
    let glint = pow(saturate(dot(bounce,frame.sun.xyz)),26.+48.*gravel_gloss);
    color = mix(color,sky+sun*lit*glint*0.52,shine*film);
  }
  // Centimetre aggregate and unbroken joints, anchored to the survey. Filter
  // each octave by world footprint to avoid crawling at driving speeds.
  let paved = look == TWO_WAY || look == ONE_WAY || look == STREET || look == DRIVE || look == CAR_PARK || look == FORECOURT;
  if (paved && wide < 1.5) {
    let near = 1.0 - smoothstep(0.15, 1.5, wide);
    let grit = textureSampleLevel(strokes, repeats, place / 0.83, log2(max(wide * 617.0, 1.0))).rg - 0.5;
    let chip = textureSampleLevel(strokes, repeats, place.yx / 5.7, log2(max(wide * 90.0, 1.0))).rg - 0.5;
    let fine = 1.0 - smoothstep(0.012, 0.15, wide);
    let roughness = chip.x * 0.17 + fine * (grit.x * 0.50 + grit.y * 0.32);
    // A longitudinal paving joint drifts a little on either side of the
    // lane seam. The dark tar narrows into the lane at distance.
    let seam = abs(abs(x) - (1.74 + 0.062 * chip.y + 0.16 * (grain.r - 0.5)));
    let seal = (1.0 - smoothstep(0.015, 0.04 + sx, seam)) * (1.0 - smoothstep(0.03, 0.14, sx));
    let coverage = near * bared;
    color *= 1.0 + coverage * (roughness - 0.24 * seal) * (1.0 - 0.68 * paint_mask);
    if (frame.road.x > 0.001) {
      // Tyres displace standing water. Low spots catch a broader sky
      // reflection, with sun highlights masked by terrain and car shadows.
      let depth = water_depth(place);
      // Keep the hydraulic footprint. Break up the shallow margins with
      // the same road aggregate and wheel paths as the dry surface.
      let rim = (chip.x*0.64 + (grain.g-0.5)*0.47 - tracks*0.13)*near;
      let pool = smoothstep(0.08,0.76,depth + rim*4.*depth*(1.-depth))*frame.road.x;
      let film = frame.road.x * coverage;
      // Advect a small wave normal over the fixed pool. Filter before
      // it reaches the horizon so distant water cannot glitter.
      var wave = vec2f(0.);
      if (pool > 0.01 && wide < 0.26) {
        let flow = place - vec2f(0.24,0.18)*frame.sun.w;
        let ripple = textureSampleLevel(tops,repeats,flow/3.7,log2(max(wide*138.,1.))).ba;
        wave = (ripple-0.5)*pool*(1.-smoothstep(0.04,0.26,wide))*0.112;
      }
      let tilt = chip*mix(0.19,0.039,pool)*(1.-0.55*tarred) + wave;
      let normal = normalize(n + vec3f(tilt.x,0.,tilt.y));
      let ray = normalize(in.p);
      let glancing = 1.0 - clamp(-dot(ray,normal),0.,1.);
      let fresnel = 0.035 + 0.965*pow(glancing,5.);
      let broken = clamp(1.-0.19*tracks+0.34*chip.y+0.19*(grain.r-0.5),0.53,1.2);
      let sheen = film*mix(0.055+0.13*fresnel,(0.16+0.59*fresnel)*broken,pool);
      let bounce = reflect(ray,normal);
      let glint = pow(max(0.,dot(bounce,frame.sun.xyz)),mix(42.,230.,pool));
      let sky = sky_mirror(bounce,mix(0.44,0.058,pool))*o.sky*shade;
      let wet = color * (1. - film*(0.54-0.32*paint_mask));
      color = mix(wet,sky + sun*lit*glint*1.6,sheen*(1.-0.44*paint_mask));
      let tails = stop_glow(0u,in.p,bounce,pool) + stop_glow(1u,in.p,bounce,pool);
      color += vec3f(1.,0.023,0.009)*tails*film*(0.39+0.63*pool)*(0.82+chip.y*0.48);
    }
  }
  color += c * (1.0 + 0.75 * paint_mask) * (headlamps(in.p) + brake_spill(in.p));
  color = misty(color, in.p, place, height, o, sun, lit);
  return vec4f(through_air(color, in.p), a);
}

// The ridge of snow beside a ploughed road. `at.y` is 64 along its top and nothing at its foot.
override BANK_SAMPLES: f32 = 1.0;
struct BankPixel {
  @location(0) color: vec4f,
  @builtin(sample_mask) mask: u32,
}
@fragment fn fs_bank(in: V) -> BankPixel {
  let look = in.look & 127u;
  let place = place_of(in.p);
  let wide = max(length(dpdx(in.p.xz)), length(dpdy(in.p.xz)));
  let up = saturate(in.at.y / 64.0);
  let height = in.p.y + frame.eye.y + fallen(in.p.xz);
  // What a plough throws aside lies in round lumps. Lay them up one face and down the other, whichever way the road
  // runs, or they stretch into stripes down its steep sides.
  let outer = look == WINDROW_BACK;
  let surface = place + in.across * (0.62 * select(up, 2.0 - up, outer));
  let span = max(length(dpdx(surface)), length(dpdy(surface)));
  let lumps = textureSampleLevel(tops, repeats, surface / 8.3, log2(max(span * 62.0, 1.0)));
  let clods = textureSampleLevel(tops, repeats, surface.yx / 2.9, log2(max(span * 177.0, 1.0)));
  let blot = textureSampleLevel(strokes, repeats, place / 13.0, log2(max(wide * 39.0, 1.0))).r;
  // Blocks as the blade broke them off lie in heaps, and between the heaps the snow has slid smooth.
  let blocks = textureSampleLevel(tops, repeats, surface / 27.0 + 0.3, log2(max(span * 19.0, 1.0)));
  let heap = smoothstep(0.38, 0.66, textureSampleLevel(strokes, repeats, place / 31.0 + 0.4, log2(max(wide * 16.0, 1.0))).r + 0.30 * (blocks.g - 0.5));
  let near = (1.0 - smoothstep(0.03, 0.30, wide)) * mix(0.22, 1.0, heap);
  // The face between its rails, turned over at the top and out at the foot so that no edge shows.
  let face = cross(dpdx(in.p), dpdy(in.p));
  let flat_ = select(vec3f(0.0, 1.0, 0.0), normalize(face) * select(-1.0, 1.0, face.y >= 0.0), dot(face, face) > 1e-14);
  // The plough cuts the inner wall steeply. On the outside the loose
  // tail settles into the verge. Break up the transition with the same
  // world-space clods on both faces so the crest never splits.
  let scatter = (blot - 0.5) * 0.40 + (lumps.r - 0.5) * 0.26 + (clods.r - 0.5) * 0.22 * near;
  let foot = smoothstep(0.04, select(0.37, 0.68, outer), up + scatter * (1.0 - up));
  let flank = foot * (1.0 - smoothstep(0.52, 1.0, up));
  let terrain = normalize(vec3f(-in.climb.x, 1.0, -in.climb.y));
  let tilt = ((0.5 - lumps.ba) * mix(0.28, 0.80, heap) + (0.5 - blocks.ba) * mix(0.35, 0.85, heap)) * (1.0 - smoothstep(0.1, 0.9, span)) + (0.5 - clods.ab) * 0.70 * near;
  // Relax the diagonal between the two triangles of each plough pass.
  let slope = in.across * select(-0.65, 0.48, outer);
  let rounded = normalize(terrain + vec3f(slope.x, 0., slope.y));
  let wall = mix(rounded, flat_, 0.32);
  var n = normalize(mix(terrain, wall, flank) + vec3f(tilt.x, 0.0, tilt.y) * mix(0.24, 1.0, foot));
  // Grit and brine thrown up by the traffic: most low down on the side toward the road.
  let toward_road = select(0.0, 1.0, look == WINDROW);
  let dirt = toward_road * (1.0 - smoothstep(0.10, 0.92, up + 0.55 * (blot - 0.5) + 0.35 * (clods.r - 0.5) * near));
  var c = SNOW * (0.86 + 0.14 * mix(0.75, mix(lumps.r, blocks.r, 0.5), 0.3 + 0.7 * heap)) * (1.0 - 0.16 * near * smoothstep(0.45, 0.15, clods.r));
  c = mix(c, vec3f(0.300, 0.285, 0.262) * (0.72 + 0.56 * clods.r), dirt * 0.66);
  let o = outlook(place);
  let uv = (in.p.xz - land.paint.xy) * land.paint.z;
  let coverage = textureSampleLevel(paint, blended, uv + 0.5, 0.0).r;
  var shade = 1.0 - coverage * smoothstep(0.5, 0.42, max(abs(uv.x), abs(uv.y)));
  if (RICH && SOFT_SHADE && winter_at(place) > 0. && length(in.p) < 110.) {
    let filtered = winter_shade(uv + 0.5, length(in.p), coverage);
    shade += (coverage - filtered) * (1. - smoothstep(85., 110., length(in.p)));
  }
  if (PACIFIC) { shade = mix(0.28, 1.0, shade); }
  let lit = past_hills(o, height) * shade * jet_shadow(in.p);
  let sun = open_sun_light(in.p);
  if (RICH && CRUMBS) {
    let pixel = span;
    let close = (1. - smoothstep(0.025, 0.14, pixel)) * foot;
    if (close > 0.) {
      let broken = textureSampleLevel(tops, repeats, surface / 5.2, log2(max(1., pixel * 98.)));
      let chips = textureSampleLevel(tops, repeats, surface.yx / 1.7, log2(max(1., pixel * 301.)));
      let fine = 1. - smoothstep(0.009, 0.048, pixel);
      let relief = ((0.5 - broken.ba) * 0.55 + (0.5 - chips.ab) * 0.46 * fine) * mix(0.30, 1.0, heap);
      n = normalize(n + vec3f(relief.x, 0., relief.y) * close);
      let pocket = smoothstep(0.53, 0.22, broken.r) * mix(0.15, 1.0, heap);
      let tint = vec3f(1.04, 1., 0.97) - vec3f(0.38, 0.26, 0.12) * pocket;
      c *= mix(vec3f(1.), tint * (1. + 0.36 * (chips.r - 0.5) * fine), close);
      c += vec3f(frost(surface, pixel) * (1. - dirt) * 0.4);
    }
  }
  // Little sky reaches the foot of it.
  let open = o.sky * mix(mix(0.56, 0.86, frame.white.z), 1.0, shade) * mix(0.76, 1.0, foot);
  // Keep the road face and crest opaque. The last thrown clumps lie
  // over the already drawn verge and pick up its colour and shadow.
  let cover = select(1., smoothstep(0.12, 0.63, up + scatter * (1.0 - up)), outer);
  var color = c * (sun * lit * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open);
  color += c * headlamps(in.p);
  color = misty(color, in.p, place, height, o, sun, lit);
  // Leave depth clear for track marks and shadows behind the fringe.
  // Round up to whole samples, then blend away the excess so coverage
  // varies continuously without a screen-space dithering pattern.
  let weight = cover * BANK_SAMPLES;
  let samples = ceil(weight);
  let alpha = weight / max(1., samples);
  return BankPixel(vec4f(through_air(color, in.p), alpha), (1u << u32(samples)) - 1u);
}
