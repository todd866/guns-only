// Buildings: one box with a pitched roof, drawn once for each. See land/towns.rs. What a wall or a roof is
// made of, and where its windows are, is worked out here from the kind of building and its place.

@group(1) @binding(14) var<uniform> squares: array<vec4f, 1024>;

// So far off that a roof is a flat lid, and only the two walls that face the eye are drawn.
override RICH: bool = false;
override FAR: bool = false;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) @interpolate(flat) n: vec3f,
  // Along the wall or across the roof, and up it, metres.
  @location(2) at: vec2f,
  // Length of this wall, height to the eaves, 1 for a roof or -1..-4 for house walls, and a number of its own 0..1.
  @location(3) @interpolate(flat) wall: vec4f,
  @location(4) @interpolate(flat) build: u32,
  @location(5) @interpolate(flat) color: vec3f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(6) @interpolate(flat) sun: vec4f,
  @location(7) @interpolate(flat) pitch: f32,
  // How far the ground stands over the bottom of a works wall, at its left and its right end.
  @location(8) @interpolate(flat) ground: vec2f,
}

const HOUSE = 0u; const BLOCK = 1u; const SHED = 2u; const HANGAR = 3u; const TOWER = 4u; const BARN = 5u; const TANK = 6u;
const TRAILER = 7u; const MAST = 8u; const GLASSHOUSE = 9u; const SILO = 11u; const CONCRETE = 12u; const TIMBER = 13u;
const STEEL = 14u; const CAR = 15u; const CABIN = 16u; const CONTAINER = 17u;

fn car_sort(b: f32) -> u32 { return min(u32(fract(b * 7.0) * 3.0), 2u); }
// Seven sorts of tower: pale concrete, buff stone, brown brick, white panels, and three kinds of glass.
fn tower_sort(a: f32) -> u32 { return min(u32(a * 7.0), 6u); }
fn tower_wall(a: f32) -> vec3f {
  var walls = array(vec3f(0.42, 0.40, 0.36), vec3f(0.36, 0.28, 0.19), vec3f(0.21, 0.115, 0.075), vec3f(0.58, 0.57, 0.54),
    vec3f(0.085, 0.105, 0.125), vec3f(0.10, 0.080, 0.055), vec3f(0.26, 0.28, 0.29));
  return walls[tower_sort(a)];
}
// How much of its walls is glass, all told.
fn tower_glass(a: f32) -> f32 {
  var shares = array(0.38, 0.32, 0.28, 0.45, 0.92, 0.85, 0.70);
  return shares[tower_sort(a)];
}

fn wall_color(build: u32, a: f32, b: f32) -> vec3f {
  switch (build) {
    case HOUSE: {
      // Siding: greys, tans, browns, a few blues, greens and barn reds.
      var c = mix(vec3f(0.36, 0.34, 0.30), vec3f(0.215, 0.195, 0.165), b);
      if (a < 0.16) { c = mix(vec3f(0.135, 0.175, 0.215), vec3f(0.235, 0.275, 0.300), b); }
      else if (a < 0.28) { c = mix(vec3f(0.120, 0.150, 0.110), vec3f(0.210, 0.225, 0.170), b); }
      else if (a < 0.36) { c = mix(vec3f(0.215, 0.060, 0.045), vec3f(0.260, 0.130, 0.080), b); }
      else if (a < 0.52) { c = mix(vec3f(0.150, 0.095, 0.055), vec3f(0.235, 0.160, 0.095), b); }
      else if (a < 0.66) { c = vec3f(0.56, 0.55, 0.51); }
      return c;
    }
    case SHED: { return mix(vec3f(0.42, 0.42, 0.40), select(vec3f(0.17, 0.22, 0.27), vec3f(0.36, 0.31, 0.23), a > 0.5), b * 0.8); }
    case HANGAR: { return mix(vec3f(0.50, 0.475, 0.415), vec3f(0.36, 0.365, 0.355), b); }
    case TOWER: { return tower_wall(a) * (0.85 + 0.3 * b); }
    case BARN: { return select(vec3f(0.250, 0.052, 0.036), vec3f(0.38, 0.37, 0.34), a > 0.6); }
    case TANK: { return mix(vec3f(0.56, 0.56, 0.53), vec3f(0.44, 0.42, 0.36), a); }
    case SILO: { return vec3f(0.44, 0.45, 0.45); }
    case TRAILER: { return mix(vec3f(0.52, 0.51, 0.47), vec3f(0.30, 0.31, 0.30), a); }
    case MAST: { return select(vec3f(0.60, 0.58, 0.55), vec3f(0.50, 0.075, 0.035), fract(b * 7.0) > 0.5); }
    case GLASSHOUSE: { return vec3f(0.40, 0.44, 0.43); }
    case 20u: { return vec3f(0.53,0.072,0.026); }
    case 21u: { return vec3f(0.74,0.76,0.79); }
    case 22u: { return vec3f(0.32,0.33,0.35); }
    case 23u: { return vec3f(0.38,0.086,0.043); }
    case 24u, CONCRETE: { return vec3f(0.285, 0.278, 0.258); }
    case TIMBER: { return vec3f(0.120, 0.098, 0.078); }
    case STEEL: { return vec3f(0.30, 0.31, 0.31); }
    case CAR: {   // the same as `paint` of parked.rs
      if (a < 0.16) { return vec3f(0.055, 0.10, 0.20); }
      if (a < 0.24) { return vec3f(0.24, 0.045, 0.035); }
      if (a < 0.46) { return mix(vec3f(0.045, 0.05, 0.055), vec3f(0.13, 0.135, 0.14), b); }
      if (a < 0.54) { return vec3f(0.050, 0.115, 0.085); }
      if (a < 0.60) { return vec3f(0.30, 0.215, 0.12); }
      if (a < 0.78) { return mix(vec3f(0.21, 0.225, 0.24), vec3f(0.36, 0.37, 0.38), b); }
      return mix(vec3f(0.50, 0.50, 0.50), vec3f(0.66, 0.66, 0.64), b);
    }
    case CABIN: { return vec3f(0.018, 0.022, 0.026); }
    case CONTAINER: {
      var paints = array(vec3f(0.050, 0.095, 0.200), vec3f(0.235, 0.050, 0.030), vec3f(0.50, 0.50, 0.48), vec3f(0.255, 0.090, 0.030), vec3f(0.060, 0.130, 0.085), vec3f(0.27, 0.27, 0.27));
      return paints[min(u32(a * 6.0), 5u)] * (0.75 + 0.4 * b);
    }
    default: { return mix(vec3f(0.335, 0.300, 0.250), vec3f(0.270, 0.275, 0.280), a) * (0.72 + 0.5 * b); }
  }
}

fn roof_color(build: u32, a: f32, b: f32) -> vec3f {
  switch (build) {
    case HOUSE: { return mix(mix(vec3f(0.052, 0.054, 0.056), vec3f(0.095, 0.076, 0.058), b), vec3f(0.048, 0.082, 0.062), step(0.82, a)); }
    case SHED, HANGAR: { return mix(vec3f(0.40, 0.41, 0.41), vec3f(0.255, 0.265, 0.270), b); }
    case BARN: { return mix(vec3f(0.36, 0.36, 0.35), vec3f(0.215, 0.145, 0.105), a); }
    case TRAILER: { return vec3f(0.40, 0.40, 0.385); }
    case BLOCK, TOWER: { return mix(vec3f(0.215, 0.212, 0.205), vec3f(0.460, 0.455, 0.440), b * b); }
    case CABIN: { return wall_color(CAR, b, a); }
    default: { return wall_color(build, b, a); }
  }
}

// A long low block is several fronts side by side, as a street has them; one with more floors is one building.
fn fronts(long: f32, tall: f32) -> f32 { return select(1., clamp(floor(long / 19. + 0.5), 1., 12.), tall < 15.); }

// One front: what it is made of (brick, plaster or panels), which windows it has, two numbers of its own, metres to where the
// next begins, and how long it is.
struct Front { color: vec3f, sort: u32, windows: u32, own: vec2f, edge: f32, long: f32 }

fn front_of(in: V) -> Front {
  let code = -in.wall.z;
  let count = floor(code / 8.);
  let side = code - 8. * count;
  let long = in.wall.x;
  // Metres along from the same end of the building whichever long wall it is, so that front and back agree. An end wall belongs
  // to the front that it closes off.
  let along = select(long - in.at.x, in.at.x, side < 1.5);
  var k = select(0., clamp(floor(along / long * count), 0., count - 1.), side < 2.5);
  if (side > 2.5 && side < 3.5) { k = count - 1.; }
  let h = mixed(vec2i(i32(k), i32(in.wall.w * 9000.)), 741u);
  let a = chance(h);
  let b = chance(h >> 7u);
  var paints = array(vec3f(0.200, 0.098, 0.071), vec3f(0.320, 0.228, 0.150), vec3f(0.140, 0.078, 0.060),
    vec3f(0.460, 0.420, 0.330), vec3f(0.150, 0.205, 0.245), vec3f(0.420, 0.270, 0.105), vec3f(0.185, 0.225, 0.155),
    vec3f(0.360, 0.360, 0.345), vec3f(0.105, 0.115, 0.125), vec3f(0.400, 0.375, 0.325));
  let which = min(u32(a * 10.), 9u);
  var f: Front;
  f.sort = select(select(2u, 1u, which < 7u), 0u, which < 3u);
  f.color = paints[which] * (0.85 + 0.3 * b);
  f.windows = min(u32(chance(h >> 13u) * 3.), 2u);
  f.own = vec2f(a, b);
  let part = select(long, long / count, side < 2.5);
  f.long = part;
  f.edge = select(1000., min(fract(along / part), 1. - fract(along / part)) * part, side < 2.5 && count > 1.);
  return f;
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) size: vec2u, @location(2) kind: vec2u, @location(3) square: u32) -> V {
  let split_house = kind.y >= 64u && kind.y < 192u;
  let is_garage = kind.y >= 128u && kind.y < 192u;
  var build = kind.y;
  if (kind.y >= 38u && !split_house) { build = CONCRETE; }
  if (split_house || (kind.y == 25u || kind.y == 30u) || kind.y == 26u) { build = HOUSE; }
  if (kind.y == 29u) { build = BLOCK; }
  if (kind.y >= 33u && kind.y <= 35u) { build = CONCRETE; }
  if (kind.y == 31u || kind.y == 32u) { build = CONCRETE; }
  if (kind.y == 27u || kind.y == 28u) { build = TOWER; }
  let h = mixed(vec2i(i32(round(at.x * 32767.0)), i32(round(at.z * 32767.0))), 700u);
  var a = chance(h);
  if (kind.y == 27u) { a = 0.96; }
  var b = chance(mixed(vec2i(i32(h & 0xffffu), 3), 701u));
  if (split_house) {
    let ph = mixed(vec2i(i32(kind.y & 31u), 19), 703u);
    a = chance(ph);
    b = chance(mixed(vec2i(i32(ph & 0xffffu), 3), 701u));
  }
  let turn = at.w * 3.14159265;
  let s = sin(turn); let c = cos(turn);
  let place = at.xyz * 32767.0 / 16.0 + squares[square & 1023u].xyz;
  // Close by a parked car is a model: see parked.rs.
  if ((build == CAR || build == CABIN) && (kind.x == 0u || (!FAR && dot(place.xz, place.xz) < land.paint.w))) {
    var none: V;
    none.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    return none;
  }
  let half = vec2f(size) / 32.0;       // along x: the long side; y: the short one
  var tall = f32(kind.x) * 0.5;
  if (is_garage) { tall -= 0.35 * fract(a * 5.0); }
  if (build == STEEL && kind.x != 5u) { tall = 0.07; }
  // How far the ridge stands above the eaves.
  var rise = 0.0;
  switch (build) {
    case HOUSE: {
      rise = min(half.y * (0.55 + 0.35 * b), tall * 0.45);
      if (is_garage) {
        rise = min(min(half.y * (0.45 + 0.25 * b), tall * 0.42), max(tall - 2.48, 0.35));
      }
    }
    case BARN: { rise = min(half.y * 0.75, tall * 0.5); }
    case HANGAR, GLASSHOUSE: { rise = min(half.y * 0.30, tall * 0.45); }
    case SHED: { rise = half.y * 0.09; }
    case TRAILER: { rise = 0.35; }
    default: {}
  }
  if ((kind.y == 25u || kind.y == 30u)) { rise = 0.0; }
  let eaves = tall - rise;
  let over = select(0.0, 0.45, build == HOUSE || build == BARN);
  var q = vec3f(0.0);   // along, up, across
  var n = vec3f(0.0);
  var uv = vec2f(0.0);
  var wall = vec4f(0.0, eaves, 0.0, a);
  if (FAR) {
    // Two triangles a face, and which of the two faces on each side is told by where the eye is.
    var corners = array(vec2f(-1.0, 0.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0), vec2f(-1.0, 0.0), vec2f(1.0, 1.0), vec2f(1.0, 0.0));
    let k = corners[i % 6u];
    let level = tall - rise * 0.5;
    if (i < 6u) {
      let hand = select(1.0, -1.0, place.x * -c + place.z * s > 0.0);
      q = vec3f(k.x * half.x * hand, k.y * level, half.y * hand);
      n = vec3f(0.0, 0.0, hand);
      uv = vec2f((k.x + 1.0) * half.x, k.y * level);
      wall.x = 2.0 * half.x;
    } else if (i < 12u) {
      let hand = select(1.0, -1.0, place.x * s + place.z * c > 0.0);
      q = vec3f(half.x * hand, k.y * level, -k.x * half.y * hand);
      n = vec3f(hand, 0.0, 0.0);
      uv = vec2f((k.x + 1.0) * half.y, k.y * level);
      wall.x = 2.0 * half.y;
    } else {
      q = vec3f(k.x * half.x, level, (1.0 - 2.0 * k.y) * half.y);
      // One slope or the other, so that a roof still shines or not as it should.
      let lean = select(-1.0, 1.0, a > 0.5) * rise;
      n = normalize(vec3f(0.0, half.y, lean));
      uv = vec2f((k.x + 1.0) * half.x, k.y * half.y);
      wall = vec4f(2.0 * half.x, half.y, 1.0, a);
    }
  } else if (i < 8u) {
    // The long walls, each from bottom left, up, over and down as seen from outside.
    let hand = select(1.0, -1.0, i >= 4u);
    let k = i & 3u;
    let x = select(-1.0, 1.0, k >= 2u) * half.x;
    let y = select(0.0, eaves, k == 1u || k == 2u);
    q = vec3f(x * hand, y, half.y * hand);
    n = vec3f(0.0, 0.0, hand);
    uv = vec2f(x + half.x, y);
    wall.x = 2.0 * half.x;
  } else if (i < 18u) {
    // The ends: up to the eaves, to the ridge, and down again.
    let j = i - 8u;
    let hand = select(1.0, -1.0, j >= 5u);
    let k = j % 5u;
    let x = select(select(1.0, 0.0, k == 2u), -1.0, k < 2u) * half.y;
    let y = select(select(eaves, tall, k == 2u), 0.0, k == 0u || k == 4u);
    q = vec3f(half.x * hand, y, -x * hand);
    n = vec3f(hand, 0.0, 0.0);
    uv = vec2f(x + half.y, y);
    wall.x = 2.0 * half.y;
  } else {
    let j = i - 18u;
    let hand = select(1.0, -1.0, j >= 4u);
    let k = j & 3u;
    let sx = select(-1.0, 1.0, k >= 2u);
    let local_x = sx * hand;
    var end_over = over;
    if (kind.y >= 128u && kind.y < 160u && local_x < 0.0) { end_over = 0.0; }
    if (kind.y >= 160u && kind.y < 192u && local_x > 0.0) { end_over = 0.0; }
    let x = sx * (half.x + end_over);
    let top = k == 1u || k == 2u;
    let slip = select(rise * over / max(half.y, 0.1), 0.0, top);
    q = vec3f(x * hand, select(eaves - slip, tall, top), select(half.y + over, 0.0, top) * hand);
    n = normalize(vec3f(0.0, half.y, rise * hand));
    uv = vec2f(x + half.x, select(half.y, 0.0, top));
    if (build == HOUSE && !top) { uv.y += over; }
    wall = vec4f(2.0 * half.x, half.y, 1.0, a);
  }
  // Use the whole roof footprint for both the two slopes and the distant lid.
  if (wall.z == 1.0 && (build == BLOCK || build == TOWER)) {
    uv = q.xz + half;
    wall.y = 2.0 * half.y;
  }
  if (build == CABIN) {
    // A car, a tall one, or a truck with a bed behind.
    // How much of the box, how far forward of the middle, and how tall.
    var shape = vec3f(0.80, -0.15, 0.92);
    switch (car_sort(b)) { case 1u: { shape = vec3f(1.0, -0.45, 1.3); } case 2u: { shape = vec3f(0.56, 0.30, 1.2); } default: {} }
    let drawn_in = vec2f(select(select(0.80, 0.95, car_sort(b) == 1u && q.x < 0.0), 1.0, q.y == 0.0), select(0.86, 1.0, q.y == 0.0));
    // The bonnet falls away before the windscreen, so its foot reaches down to it.
    q = vec3f(q.x * shape.x * drawn_in.x + shape.y, select(q.y * shape.z, -0.2, q.y == 0.0), q.z * drawn_in.y);
  }
  if (build == CAR && q.y > 0.0) {
    // The sides lean in, the bonnet slopes, and both ends round off at the top.
    q = vec3f(q.x * select(0.95, 0.93, q.x > 0.0), q.y * select(0.97, 0.80, q.x > 0.0), q.z * 0.92);
  }
  if (build == MAST) {
    // Drawn in to a point, so that it reads as a lattice from afar.
    let thin = 1.0 - 0.8 * q.y / tall;
    q = vec3f(q.x * thin, q.y, q.z * thin);
  }
  // Sunk a little, so that no gap shows on uneven ground.
  if (PACIFIC && build == TOWER && square >> 10u != 0u && q.y == 0.) { q.y = -0.125*f32(square >> 10u); }
  if (kind.y == 29u && q.y == 0.) { q.y = -0.5; }
  if (q.y == 0.0 && build != CONCRETE && build < STEEL && kind.y != 25u && kind.y != 30u) { q.y = -0.8; }
  // Along is the heading; across is to its left, which keeps every face the right way round.
  if (build == STEEL) {
    for (var k = 0u; k < 64u; k++) {
      let panel = land.panels[k];
      if (dot(panel.zw,panel.zw)<0.5) { break; }
      // Packed centres are rounded to a sixteenth of a metre.
      let delta = place.xz-panel.xy;
      if (dot(delta,delta)<0.0144) {
        let up = select(select(0.,1.1,kind.x==2u),2.2,kind.x==1u);
        let h = q.y+up;
        let tilt = panel.z;
        let upright = panel.w;
        q = vec3f(q.x,h*upright+q.z*tilt-up+0.06*abs(tilt),q.z*upright-h*tilt);
        n = vec3f(n.x,n.y*upright+n.z*tilt,n.z*upright-n.y*tilt);
        break;
      }
    }
  }
  // Only the wall bottoms descend. Keep siding, windows and the ridge level.
  if (build == HOUSE && wall.z == 0. && q.y == 0.) {
    q.y = -0.125*f32(square >> 10u);
    uv.y = q.y;
  }
  if (kind.y == 28u) {
    let taper = 1.0 - 0.96 * q.y / tall;
    q = vec3f(q.x*taper,q.y,q.z*taper);
    n = normalize(n + vec3f(0.0,0.96*dot(abs(n.xz),half)/tall,0.0));
  }
  // Beams of the long bridges, and the slabs and rails of the others, which slope no more than a road.
  let slab = kind.y == CONCRETE && (square >> 10u) != 0u;
  if ((build >= 20u && build <= 24u) || slab) {
    let pitch = (f32(square >> 10u)-32.0)*select(0.04,0.005,slab);
    let h = q.y-tall*0.5;
    let u = cos(pitch);
    let v = sin(pitch);
    q = vec3f(q.x*u-h*v, q.x*v+h*u+tall*0.5, q.z);
    n = vec3f(n.x*u-n.y*v, n.x*v+n.y*u, n.z);
  }
  var p = place + vec3f(q.x * s - q.z * c, q.y, q.x * c + q.z * s);
  // Decide in local space before rotating. A diagonal house used to
  // qualify two walls as the front, including a narrow gable.
  if (build == HOUSE && wall.z == 0.) {
    wall.z = select(select(-4.,-3.,n.x>0.),select(-2.,-1.,n.z>0.),abs(n.z)>0.5);
    if (split_house && !is_garage && wall.z == -1.) { wall.z = -8.; }
    if (is_garage && wall.z == -1.) { wall.z = -6.; }
    let join_pos = (kind.y >= 64u && kind.y < 96u) || (kind.y >= 160u && kind.y < 192u);
    let join_neg = (kind.y >= 96u && kind.y < 128u) || (kind.y >= 128u && kind.y < 160u);
    if ((join_pos && wall.z == -3.) || (join_neg && wall.z == -4.)) { wall.z = -7.; }
  }
  if (kind.y == 30u && wall.z == -1.) { wall.z = -5.; }
  if (!PACIFIC && kind.y == BLOCK && wall.z == 0.) {
    let side = select(select(4., 3., n.x > 0.), select(2., 1., n.z > 0.), abs(n.z) > 0.5);
    wall.z = -(side + 8. * fronts(2. * half.x, tall));
  }
  let facing = vec3f(n.x * s - n.z * c, n.y, n.x * c + n.z * s);
  let height = p.y + frame.eye.y;
  p.y -= fallen(p.xz);
  let lit = past_hills(outlook(place_of(p)), height + 2.0);
  let roof = wall.z > 0.5;
  var color = select(wall_color(build, a, b), roof_color(build, b, a), roof);
  if (!roof && ((kind.y == 25u || kind.y == 30u) || kind.y == 26u)) {
    var paints = array(vec3f(0.78,0.67,0.53),vec3f(0.50,0.69,0.74),vec3f(0.84,0.55,0.45),vec3f(0.88,0.86,0.78));
    color = paints[min(3u,u32(4.0*a))];
    if (kind.y == 26u && b > 0.42) { color = vec3f(0.90,0.88,0.81); }
  }
  if (build == CABIN) { color = wall_color(CAR, a, b); }
  if (kind.y >= 33u && kind.y <= 35u) { wall.w = f32(kind.y); }
  if (kind.y == 31u || kind.y == 32u) {
    color = mix(vec3f(0.65,0.12,0.07),vec3f(0.06,0.39,0.45),step(0.5,a));
    if (kind.y == 32u) { wall.w = 36.0 + a; }
  }
  if (kind.y == 29u) { color = vec3f(0.86,0.89,0.87); }
  if (PACIFIC && (build == BLOCK || build == TOWER || build == HOUSE)) {
    let spot = place_of(p);
    if (roof && spot.y > 30000.) { color = vec3f(0.86,0.89,0.92); }
    if (!roof && kind.y != 27u && kind.y != 28u) {
      if (build == BLOCK && kind.y != 29u) {
        if (spot.y > 14000. && spot.y < 20000.) { color = mix(vec3f(0.23,0.48,0.52),vec3f(0.75,0.86,0.83),a); }
        if (spot.y < -14000. && spot.y > -19000.) { color = mix(vec3f(0.71,0.52,0.42),vec3f(0.92,0.87,0.72),a); }
      }
      if (spot.y > 30000.) { color = mix(vec3f(0.31,0.36,0.39),vec3f(0.69,0.63,0.54),a); }
      if (spot.y > 3000. && spot.y < 8000.) { color = mix(vec3f(0.42,0.13,0.07),vec3f(0.49,0.52,0.55),a); }
      if (build != BLOCK && kind.y != 30u && kind.y != 25u && spot.x > 23000. && spot.x < 30000.) { color = vec3f(0.62,0.61,0.57)+0.29*vec3f(a,b,1.-a); }
      if (spot.y < -31000.) { color = select(vec3f(0.89,0.84,0.7),vec3f(0.68,0.25,0.12),a<0.24); }
    }
  }
  if (kind.y >= 38u && !split_house) {
    wall.w = -f32(kind.y);
    if (kind.y == 38u && tall == 3. && half.x > 8.) {
      if (n.z > 0.5) { wall.w = -41.; }
      if (n.z < -0.5) { wall.w = -42.; }
    }
  }
  var ground = vec2f(0.0);
  if (!PACIFIC && !FAR && !roof && (build == SHED || build == BARN)) {
    // From left to right along the wall, as it is seen from outside.
    let along = vec2f(facing.z, -facing.x) * wall.x * 0.5;
    let middle = place.xz + facing.xz * select(half.x, half.y, abs(n.z) > 0.5);
    ground = vec2f(ground_height(place_of(vec3f(middle.x - along.x, 0.0, middle.y - along.y))),
      ground_height(place_of(vec3f(middle.x + along.x, 0.0, middle.y + along.y)))) - place.y - frame.eye.y;
    // A street and its pavement lie this much over it.
    ground = clamp(ground + 0.35, vec2f(0.0), vec2f(4.0));
  }
  return V(frame.view_proj * vec4f(p, 1.0), p, facing, uv, wall, build, color, vec4f(open_sun_light(p) * lit, lit), rise / max(half.y, 0.1), ground);
}

fn band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }

// The sill is in front of the curtains. Its contents must obscure both the room
// light and the fabric, while reflections stay on the outer surface of the glass.
fn sill_objects(p: vec2f, seed: f32, wide: f32) -> vec4f {
  let clay = vec3f(0.38,0.115,0.048);
  let glaze = vec3f(0.045,0.20,0.215);
  let pot = select(clay,glaze,fract(11.*seed)>0.55);
  let x = abs(p.x);
  let lip = band(p.y,0.155,0.018,wide)*band(x,0.,0.122,wide);
  let body = band(p.y,0.075,0.075,wide)*band(x,0.,0.081+0.16*p.y,wide);
  let light = 1.-0.46*smoothstep(0.,0.11,x);
  var color = pot*(light+0.24*lip-0.27*band(p.y,0.129,0.009,wide));
  var mask = max(lip,body);
  let h = (p.y-0.16)/(0.69+0.57*fract(seed*27.));
  let stem = band(p.x-0.065*h,0.,0.009,wide)*band(h,0.135,0.135,wide);
  let leaf = vec2f((p.x-0.065*h)/(0.73+0.52*fract(seed*21.)),h);
  // A pair of broad low leaves and a smaller pair higher up the stem.
  let offset = abs(leaf.x)-0.081;
  let rise = leaf.y-0.52*abs(leaf.x)-0.055-0.18*leaf.x;
  let blade = band(offset,0.,0.088,wide);
  let low = band(rise,0.,max(0.,0.047-5.8*offset*offset),wide)*blade;
  let high = band(rise-0.11,0.,max(0.,0.035-6.*offset*offset),wide)*blade;
  let green = max(stem,max(low,high));
  color = mix(color,vec3f(0.052,0.18,0.036)*(0.76+high*0.65+leaf.x),green);
  return vec4f(color,max(mask,green));
}

// Vertical distance to the roof, including the rake on the two gable ends.
fn house_clearance(wall: V) -> f32 {
  let end = wall.build == HOUSE && (wall.wall.z == -3. || wall.wall.z == -4. || wall.wall.z == -7.);
  let run = min(wall.at.x, wall.wall.x - wall.at.x);
  return wall.wall.y - wall.at.y + select(0., wall.pitch * run, end);
}

// The wall of a workshop or a warehouse, bay by bay: roller doors, doors for people with a lamp over them, windows
// high up, a painted band under the eaves, downpipes, and a foot that has been splashed all winter.
struct Works { paint: vec3f, glass: f32, glow: f32, lit: f32 }

// `ends` is how far the ground stands over the bottom of the wall at either end.
fn works_wall(at: vec2f, size: vec2f, ends: vec2f, metal: vec3f, seed: i32, wide: f32) -> Works {
  let bays = max(round(size.x / 6.0), 2.0);
  let pitch = size.x / bays;
  let bay = floor(at.x / pitch);
  let x = at.x - (bay + 0.5) * pitch;
  // Doors stand level, where the ground is at the middle of their bay. Snow and splashes follow the ground.
  let sill = mix(ends.x, ends.y, (bay + 0.5) / bays);
  let y = at.y - sill;
  let over = at.y - mix(ends.x, ends.y, at.x / size.x);
  let tall = size.y - sill;
  let own = mixed(vec2i(i32(bay), seed), 751u);
  let kind = chance(own);
  let close = smoothstep(0.30, 0.05, wide);
  let weather = textureSampleLevel(strokes, repeats, at / vec2f(9.0, 23.0), log2(max(wide * 57.0, 1.0))).rg;
  var paints = array(vec3f(0.045, 0.120, 0.130), vec3f(0.240, 0.055, 0.030), vec3f(0.050, 0.085, 0.165), vec3f(0.270, 0.170, 0.060), vec3f(0.060, 0.125, 0.070));
  let trim = paints[u32(seed) % 5u];

  // Sheet metal: a fold every hand's breadth, a lap every few metres, streaks from above.
  var paint = metal * (1.0 - 0.13 * band(fract(at.x / 0.30) * 0.30, 0.15, 0.05, wide) * close);
  paint *= 1.0 - 0.14 * band(fract(at.y / 3.1) * 3.1, 0.0, 0.03, wide) * close;
  paint *= 0.90 + 0.22 * weather.r - 0.10 * weather.g;
  paint = mix(paint, trim, band(at.y, size.y - 0.45, 0.24, wide));
  // The splashed part, then the strip of concrete the sheets stand on.
  paint *= mix(vec3f(0.66, 0.62, 0.57), vec3f(1.0), smoothstep(0.4, 1.5 + 1.6 * weather.g, over));
  paint = mix(paint, vec3f(0.215, 0.208, 0.195) * (0.8 + 0.4 * weather.r), 1.0 - smoothstep(0.66 - wide, 0.66 + wide, over));
  let pipe = f32(i32(bay) % 3 == 1) * band(x, 0.16 - pitch * 0.5, 0.065, wide) * step(0.0, at.y);
  paint = mix(paint * (1.0 - 0.4 * f32(i32(bay) % 3 == 1) * band(x, 0.30 - pitch * 0.5, 0.08, wide)), vec3f(0.36, 0.36, 0.35), pipe);

  var out = Works(paint, 0.0, 0.0, 0.0);
  var open = 0.0;
  let middle = size.x < 30.0 && bay == floor(bays * 0.5);
  let door = min(3.9, tall - 0.9);
  if ((kind < 0.30 || middle) && pitch > 4.6 && tall > 3.2) {
    let frame_ = band(x, 0.0, 1.95, wide) * band(y, 0.0, door + 0.20, wide);
    let leaf = band(x, 0.0, 1.75, wide) * band(y, 0.0, door, wide);
    let slat = fract(y / 0.48) * 0.48;
    var sheet = mix(vec3f(0.44, 0.44, 0.42), trim * 1.25, step(0.5, chance(own >> 4u)));
    sheet *= (1.0 - 0.34 * band(slat, 0.0, 0.035, wide)) * (0.86 + 0.14 * slat / 0.48);
    sheet *= mix(0.62, 1.0, smoothstep(0.0, 0.9, y));
    out.paint = mix(mix(out.paint, trim * 0.55, frame_), sheet, leaf);
    out.glass = leaf * band(y, 1.68, 0.17, wide) * band(abs(x), 0.70, 0.36, wide);
    out.glow = 0.5 * step(0.45, chance(own >> 7u));
    // Steel posts that keep the lorries off the frame.
    let post = band(abs(x), 2.16, 0.10, wide) * band(y, 0.0, 1.05, wide);
    out.paint = mix(out.paint, mix(vec3f(0.60, 0.36, 0.02), vec3f(0.03), band(fract(y / 0.42) * 0.42, 0.10, 0.10, wide)), post);
    open = frame_;
  } else if (kind < 0.46) {
    let frame_ = band(x, 0.0, 0.62, wide) * band(y, 0.0, 2.24, wide);
    let leaf = band(x, 0.0, 0.50, wide) * band(y, 0.0, 2.12, wide);
    out.paint = mix(mix(out.paint, vec3f(0.40, 0.39, 0.37), frame_), trim * 0.9, leaf);
    out.paint = mix(out.paint, vec3f(0.42), band(x, 0.36, 0.05, wide) * band(y, 1.02, 0.07, wide));
    let pane = band(x, -0.04, 0.17, wide) * band(y, 1.58, 0.28, wide);
    let lamp = band(x, 0.0, 0.20, wide) * band(y, 2.62, 0.09, wide);
    out.glass = max(pane, lamp);
    out.glow = mix(0.6, 3.2, lamp);
    let reach = (vec2f(x, y) - vec2f(0.0, 2.1)) / vec2f(1.5, 1.7);
    out.lit = 0.55 * exp(-dot(reach, reach));
    open = frame_;
  } else if (kind < 0.80 && tall > 4.2) {
    let high = tall - 1.55;
    let frame_ = band(x, 0.0, pitch * 0.5 - 0.72, wide) * band(y, high, 0.60, wide);
    let pane = band(x, 0.0, pitch * 0.5 - 0.80, wide) * band(y, high, 0.52, wide);
    let bar = band(fract(x / 1.1 + 0.5) * 1.1, 0.0, 0.05, wide) + band(fract(x / 1.1 + 0.5) * 1.1, 1.1, 0.05, wide);
    out.paint = mix(out.paint, vec3f(0.30, 0.30, 0.29), frame_);
    out.glass = pane * (1.0 - min(bar, 1.0));
    out.glow = 0.55 * step(0.40, chance(own >> 7u));
  } else {
    // A fan behind slats.
    let box = band(x, 0.0, 0.62, wide) * band(y, min(3.1, tall - 1.3), 0.50, wide);
    let slats = band(fract(y / 0.16) * 0.16, 0.0, 0.05, wide);
    out.paint = mix(out.paint, vec3f(0.17, 0.17, 0.165) * (1.0 - 0.5 * slats), box);
  }
  // Snow the wind has left against the foot. The doors are kept clear.
  let drift = land.look.w * (0.16 + 0.62 * weather.g * weather.g + 0.16 * sin(at.x * 0.37 + f32(seed))) * (1.0 - open);
  let snow = clamp((drift - over) / max(wide, 0.04) + 0.5, 0.0, 1.0) * step(0.02, drift);
  out.paint = mix(out.paint, SNOW * 0.90, snow);
  return out;
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let v = normalize(in.p);
  let wide = max(max(length(dpdx(in.p)), length(dpdy(in.p))), 0.01);
  let place = place_of(in.p);
  var n = in.n;
  var albedo = in.color;
  var glass = 0.0;
  var warm_glow = 0.0;
  var furnishing = vec3f(0.);
  var reveal = 1.;
  var direct = 1.;
  var ambient = 1.;
  var lamplight = 0.;
  var eaves_glow = vec3f(0.);
  let roof = in.wall.z > 0.5;
  let street = !PACIFIC && in.build == BLOCK && in.wall.z < -8.;
  var front: Front;
  if (street) {
    front = front_of(in);
    albedo = front.color;
  }
  if (PACIFIC && in.wall.w == 33.) {
    if (roof || in.wall.x < 70.) { discard; }
    let p = in.at-vec2f(37.,42.);
    let r = length(p);
    let angle = atan2(p.y,p.x);
    let spoke = abs(sin(12.*angle))*r < 3. && r < 35.;
    let rim = abs(r-34.) < 0.8 || abs(r-31.) < 0.35;
    let support = p.y < 0. && abs(abs(p.x)+p.y*0.42) < 1.3;
    let car = abs(r-35.) < 2. && abs(sin(12.*angle))*r < 15.;
    if (!rim && !spoke && !support && !car && r>3.) { discard; }
    albedo = select(vec3f(0.82,0.87,0.91),vec3f(0.85,0.18,0.07),car);
  }
  if (PACIFIC && in.wall.w == 34.) {
    albedo = vec3f(0.08,0.56,0.65);
    if (roof && min(min(in.at.x,23.-in.at.x),min(in.at.y,7.-in.at.y)) < 0.4) { albedo = vec3f(0.9); }
  }
  if (PACIFIC && in.wall.w == 35.) {
    let p = in.at-vec2f(4.5,2.5);
    let star = abs(length(p)-1.5) < 0.15 || abs(p.x*p.y) < 0.2;
    albedo = select(vec3f(0.45,0.04,0.09),vec3f(1.,0.74,0.13),star);
  }
  if (PACIFIC && in.wall.w >= 36.) {
    // A shop's board: a pale border, a round badge and two lines of lettering, in one of five paints.
    let which = in.wall.w - 36.0;
    var paints = array(vec3f(0.035,0.14,0.15), vec3f(0.36,0.060,0.035), vec3f(0.045,0.075,0.17), vec3f(0.60,0.36,0.06), vec3f(0.06,0.15,0.07));
    let ink = vec3f(0.80,0.74,0.60);
    let p = vec2f(in.at.x - in.wall.x * 0.5, in.at.y - 0.75);
    let close = 1.0 - smoothstep(0.03, 0.22, wide);
    let border = 1.0 - band(p.x, 0.0, in.wall.x * 0.5 - 0.06, wide) * band(p.y, 0.0, 0.67, wide);
    let badge = band(length(p - vec2f(0.0, 0.22)), 0.20, 0.045, wide);
    let words = band(p.y, -0.20, 0.055, wide) * band(p.x, 0.0, 0.42, wide) + band(p.y, -0.40, 0.040, wide) * band(p.x, 0.0, 0.26 + 0.12 * which, wide);
    albedo = mix(paints[min(4u, u32(which * 5.0))], ink, clamp(border + badge + words, 0.0, 1.0) * close + 0.22 * (1.0 - close));
  }
  let round = in.build == TANK || in.build == SILO;
  if (round) {
    // One of the narrow ends of several boxes that make it: lit as the round thing they stand for.
    if (!roof) { n = normalize(n - vec3f(-n.z, 0.0, n.x) * (in.at.x / max(in.wall.x, 0.1) * 2.0 - 1.0) * 0.27); }
    albedo *= 0.92 + 0.08 * step(0.12, fract(in.at.y / 2.4));
  } else if (roof) {
    let grain = textureSampleLevel(strokes, repeats, in.at / 19.0, log2(max(wide * 27.0, 1.0))).rg;
    albedo *= 0.78 + 0.44 * grain.r;
    if (in.build == HOUSE) {
      // Standing-seam metal roofs (~35% in Alaska, to shed snow) or layered asphalt shingle courses.
      let close = 1.0 - smoothstep(0.06, 0.32, wide);
      let overhang = select(0.45, 0.0, FAR);
      let rim = min(min(in.at.x + overhang, in.wall.x + overhang - in.at.x), in.wall.y + overhang - in.at.y);
      if (in.wall.w > 0.65) {
        let seam = band(fract(in.at.x / 0.46) * 0.46, 0.23, 0.03, wide);
        albedo = mix(albedo, vec3f(0.10, 0.135, 0.115), 0.35) * (1.0 - 0.24 * seam * close);
      } else if (RICH) {
        let course = floor(in.at.y / 0.24);
        let row_line = band(fract(in.at.y / 0.24) * 0.24, 0.0, 0.025, wide);
        let tab = band(fract((in.at.x + course * 0.18) / 0.36) * 0.36, 0.0, 0.015, wide);
        let tab_tone = 0.92 + 0.16 * chance(mixed(vec2i(i32(floor((in.at.x + course * 0.18) / 0.36)), i32(course)), 723u));
        albedo *= mix(1.0, tab_tone * (1.0 - 0.28 * row_line - 0.14 * tab), close);
      }
      // Folded edge flashing and narrow weather streaks at the drip line.
      let drip = band(rim,0.065,0.065,wide);
      let stain = band(rim,0.26,0.12,wide)*(0.35+grain.g);
      albedo *= 1.+close*(0.48*drip-0.24*stain);
      // Crisp ridge cap and eaves fascia edge.
      let ridge_edge = band(in.at.y, 0.0, 0.16, wide) * close;
      albedo = mix(albedo, albedo * 0.65, ridge_edge);
      if (!FAR && land.look.w > 0.0) {
        // Roll the light over the snow at the drip line. Keep a narrow strip of flashing exposed.
        let edge = 1.0 - smoothstep(0.04, 0.28 + wide, rim);
        let roll = edge * land.look.w * (1.0 - smoothstep(0.12, 0.55, wide));
        n = normalize(n - vec3f(0.0, 0.52 * roll, 0.0));
        albedo = mix(albedo, SNOW * (0.94 - 0.24 * edge), land.look.w * smoothstep(0.02, 0.10 + wide, rim));
      }
    }
    if (in.build == SHED || in.build == HANGAR || in.build == BARN) { albedo *= 1.0 - 0.18 * band(fract(in.at.x / 1.2) * 1.2, 0.6, 0.1, wide) * min(1.0, 0.4 / wide); }
    if ((in.build == BLOCK || in.build == TOWER) && wide < 3.0) {
      // Plant on the roof, and the parapet round it.
      let cell = floor(in.at / 7.0);
      let r = mixed(vec2i(cell) + i32(in.wall.w * 9000.0), 710u);
      let box = band(fract(in.at.x / 7.0) * 7.0, 3.5, 1.3, wide) * band(fract(in.at.y / 7.0) * 7.0, 3.5, 0.9, wide) * step(chance(r), 0.22);
      albedo = mix(albedo, vec3f(0.33, 0.34, 0.34), box);
      let edge = min(in.at, in.wall.xy - in.at);
      let rim = min(edge.x, edge.y);
      albedo = mix(albedo, vec3f(0.45, 0.44, 0.42), band(rim, 0.14, 0.14, wide));
      albedo *= 1.0 - 0.38 * band(rim, 0.39, 0.11, wide);
    }
  } else if (wide < 2.5) {
    let fade = smoothstep(2.5, 0.8, wide);
    let close = smoothstep(0.45, 0.04, wide);
    let u = in.at.x;
    let y = in.at.y;
    if (in.build == TOWER || in.build == BLOCK) {
      let floors = select(3.4, 3.7, in.build == TOWER);
      let up = fract(y / floors) * floors;
      let top = step(y, in.wall.y - 0.75) * step(0.55, y);
      // Look past the jamb and lintel to the pane set back in the opening.
      let ray = vec2f(dot(v.xz, vec2f(n.z, -n.x)), v.y) / max(0.18, -dot(v, n));
      let inset = ray * 0.16;
      let pane_up = up + inset.y;
      if (in.build == TOWER) {
        switch (tower_sort(in.wall.w)) {
          // Punched windows, in ones and in pairs.
          case 0u, 1u, 2u: {
            let style = tower_sort(in.wall.w);
            let pitch = select(3.0, select(2.3, 4.6, style == 2u), style != 0u);
            let half_w = select(0.95, select(0.55, 1.55, style == 2u), style != 0u);
            let half_h = select(0.95, select(1.05, 0.80, style == 2u), style != 0u);
            let center = select(1.8, 1.7, style == 2u);
            let x = fract(u / pitch) * pitch - pitch * 0.5;
            let opening = band(up, center, half_h, wide) * band(x, 0.0, half_w, wide);
            let pane = band(pane_up, center, half_h, wide) * band(x + inset.x, 0.0, half_w, wide);
            let pier = select(0.0, band(x, 0.0, 0.15, wide), style == 2u);
            glass = min(opening, pane) * (1.0 - pier);
            albedo *= 1.0 - 0.62 * (opening - glass) * top;
            let sill = band(up, center - half_h - 0.07, 0.07, wide) * band(x, 0.0, half_w + 0.1, wide);
            albedo *= 1.0 + 0.35 * sill * top * close;
          }
          // Ribbons from corner to corner, with vertical curtain-wall mullions so close-up walls never look like flat stripes.
          case 3u: {
            let mullion = band(fract(u / 1.65) * 1.65, 0.0, 0.07, wide) * smoothstep(1.2, 0.25, wide);
            glass = band(up, 1.8, 0.90, wide) * (1.0 - 0.82 * mullion);
            let seam = band(fract(u / 3.3) * 3.3, 0.0, 0.04, wide) * smoothstep(0.6, 0.1, wide);
            albedo *= 1.0 - 0.18 * seam;
          }
          case 6u: {
            let mullion = band(fract(u / 1.8) * 1.8, 0.0, 0.07, wide) * smoothstep(1.2, 0.25, wide);
            glass = max(band(up, 1.9, 1.25, wide) * (1.0 - band(fract(u / 9.0) * 9.0, 4.5, 0.7, wide)), 0.0) * (1.0 - 0.78 * mullion);
          }
          // Nothing but glass, in a grid of thin bars.
          default: { glass = 1.0 - 0.75 * max(band(up, 0.1, 0.16, wide), band(fract(u / 1.5) * 1.5, 0.75, 0.05, wide)); }
        }
        // Ground-floor lobby colonnade.
        if (y < 4.2) {
          let bay = band(fract(u / 4.5) * 4.5, 2.25, 1.65, wide) * band(y, 2.1, 1.65, wide);
          glass = max(glass * step(3.8, y), bay);
        }
        glass *= top;
      } else {
        // Commercial & civic block: subtle brick/precast joints, parapet coping, framed upper windows, and ground-floor storefront.
        if (street) {
          // Weather first: darker streaks under the coping and the sills, and no two patches quite alike.
          let stain = textureSampleLevel(strokes, repeats, vec2f(u / 7.0, y / 31.0) + front.own, log2(max(wide * 37.0, 1.0))).rg;
          albedo *= 0.84 + 0.32 * stain.r;
          if (front.sort == 0u) {
            // Brick, with a course of pale stone at each floor. Single bricks only from the pavement.
            let row = floor(y / 0.085);
            let brick = vec2f(u / 0.26 + 0.5 * (row - 2. * floor(row * 0.5)), y / 0.085);
            let joint = 1. - band(fract(brick.x), 0.5, 0.46, wide / 0.26) * band(fract(brick.y), 0.5, 0.42, wide / 0.085);
            let near = smoothstep(0.045, 0.012, wide);
            let tone = chance(mixed(vec2i(floor(brick)), 742u));
            albedo *= 1. + near * ((tone - 0.5) * 0.42 - 0.24 * joint);
            let blotch = textureSampleLevel(strokes, repeats, in.at / vec2f(3.1, 1.7) + front.own.yx, log2(max(wide * 165.0, 1.0))).r;
            albedo *= 0.86 + 0.28 * blotch;
            albedo = mix(albedo, vec3f(0.42, 0.39, 0.33), 0.75 * band(up, 0.10, 0.13, wide) * step(3.9, y));
          } else if (front.sort == 1u) {
            // Plaster: a joint at each floor and here and there down the wall.
            let joint = max(band(up, 0.06, 0.025, wide), band(fract(u / 6.8) * 6.8, 0.0, 0.02, wide));
            albedo *= 1. - 0.30 * joint * close;
          } else {
            // Panels, each a little lighter or darker than the next.
            let cell = vec2f(u / 1.7, y / (0.5 * floors));
            let tone = chance(mixed(vec2i(floor(cell)) + i32(front.own.x * 900.), 743u));
            let joint = max(band(fract(cell.x) * 1.7, 0.0, 0.03, wide), band(fract(cell.y) * 0.5 * floors, 0.0, 0.03, wide));
            albedo *= (1. + (tone - 0.5) * 0.16) * (1. - 0.38 * joint * close);
          }
          // Where one front ends and the next begins: a flat pier that stands a little proud, and its line of shadow.
          let pier = band(front.edge, 0.0, 0.34, wide);
          albedo = mix(albedo, albedo * 0.72 + vec3f(0.045), pier * step(3.6, y));
          albedo *= 1. - 0.45 * band(front.edge, 0.40, 0.05, wide) * close;
        } else {
          let panel_v = band(fract(u / 3.4) * 3.4, 0.0, 0.04, wide) * close;
          let panel_h = band(fract(y / 1.1) * 1.1, 0.0, 0.03, wide) * close;
          albedo *= 1.0 - 0.12 * panel_v - 0.07 * panel_h;
        }
        // Concrete plinth at the foot.
        albedo = mix(albedo, vec3f(0.24, 0.235, 0.225), step(y, 0.45));
        // Ground-floor storefront windows and clean architectural fascia band (no logos or brands).
        if (y < 3.7 && in.wall.x > 7.0 && in.wall.y >= 3.5) {
          // Divide long podiums into shops of roughly three bays, without a partial shop at either corner.
          let run = select(in.wall.x, front.long, street);
          let gone = u - floor(u / run) * run;
          let count = max(1., floor(run / 3.6 + 0.5));
          let pitch = run / count;
          let cell = floor(gone / pitch);
          let shop_bay = fract(gone / pitch) * 3.6;
          let win_outer = band(y, 1.65, 1.12, wide) * band(shop_bay, 1.8, 1.42, wide);
          let win_inner = band(y, 1.65, 1.02, wide) * band(shop_bay, 1.8, 1.32, wide);
          let mullion = band(shop_bay, 1.8, 0.045, wide) * close;
          albedo = mix(albedo, vec3f(0.08, 0.085, 0.092), win_outer * (1.0 - win_inner));
          let shops = max(1., floor(count / 3. + 0.5));
          let shop = floor(cell * shops / count);
          let first = ceil(shop * count / shops);
          let end = ceil((shop + 1.) * count / shops);
          let entry = cell == floor((first + end) * 0.5);
          let seed = vec2i(i32(shop), i32(select(in.wall.w, fract(front.own.x * 7.3 + front.own.y), street) * 9000.));
          let style = chance(mixed(seed, 733u));
          let detail = 1. - smoothstep(0.26, 0.93, wide);
          let jamb = band(abs(shop_bay - 1.8), 0.54, 0.055, wide);
          let rail = band(y, 2.28, 0.055, wide);
          let frame_bar = max(rail, select(mullion, jamb, entry));
          let door = select(0.0, band(shop_bay, 1.8, 0.49, wide) * band(y, 1.15, 1.10, wide), entry);
          let recess = band(y + inset.y, 1.65, 1.02, wide) * band(shop_bay + inset.x, 1.8, 1.32, wide);
          glass = max(min(win_inner, recess), door) * (1.0 - frame_bar);
          albedo = mix(albedo, vec3f(0.065, 0.075, 0.08), max(win_inner, door));
          let dusk = 1.0 - smoothstep(0.12, 0.30, frame.sun.y);
          let trims = array(vec3f(0.035,0.15,0.16), vec3f(0.45,0.115,0.055),
                            vec3f(0.065,0.09,0.15), vec3f(0.51,0.31,0.09), vec3f(0.13,0.22,0.12));
          let trim = trims[min(4u,u32(style * 5.))];
          let edge = min(gone - first*pitch, end*pitch - gone);
          let fascia = band(y, 3.22, 0.36, wide) * smoothstep(0., 0.24, edge);
          albedo = mix(albedo, trim, fascia * detail);
          let piping = band(y, 2.97, 0.045, wide) * close;
          albedo += vec3f(0.48,0.37,0.21) * fascia * piping;
          // A recessed display with a lit back panel and staggered plinths.
          // Clip the parallax at the jambs so stock never slides between shops.
          let back = vec2f(shop_bay,y) + ray * 0.88;
          let panel = band(back.x,1.8,1.43,wide) * band(back.y,1.65,1.15,wide);
          let front = vec2f(shop_bay,y) + ray * 0.39;
          let level = 0.86 + 0.55 * chance(mixed(vec2i(i32(cell),seed.y),734u));
          let stand = band(front.x,1.8,0.96,wide) * (1. - smoothstep(level-wide,level+wide,front.y));
          let display = select(1.,0.,entry);
          let shade = mix(vec3f(0.62,0.37,0.18),vec3f(0.23,0.41,0.48),style);
          furnishing = detail * mix(shade * panel * 0.72, trim * 0.42, stand) * display;
          let strip = band(y + ray.y * 0.22,2.48,0.07,wide);
          warm_glow = detail * (0.58 * strip + (0.09 + 0.53*dusk) * panel * (1.-stand) * display + dusk*0.08);
          albedo *= 1.0 - 0.42 * band(y, 2.80, 0.08, wide);
        } else {
          var pitch = select(3.4,2.7+1.4*in.wall.w,PACIFIC);
          // Half the width of the opening, half its height, and its middle.
          var size = vec3f(1.20, 0.84, 1.75);
          var casing = vec3f(0.56, 0.55, 0.52);
          if (street) {
            let bays = max(1., floor(front.long / select(select(3.4, 2.4, front.windows == 1u), 4.4, front.windows == 2u) + 0.5));
            pitch = front.long / bays;
            // Tall and narrow with a stone over each, wide in threes, or square.
            if (front.windows == 1u) { size = vec3f(0.62 * 3.4 / pitch, 1.08, 1.92); }
            if (front.windows == 2u) { size = vec3f(1.42, 0.78, 1.80); }
            casing = select(vec3f(0.56, 0.55, 0.52), vec3f(0.075, 0.08, 0.085), front.own.y > 0.55 && front.sort != 0u);
          }
          let bay = fract(u / pitch) * 3.4;
          let frame_box = band(up, size.z, size.y + 0.10, wide) * band(bay, 1.7, size.x + 0.10, wide) * top;
          let pane = band(up, size.z, size.y, wide) * band(bay, 1.7, size.x, wide) * top;
          var mullion = band(bay, 1.7, 0.04, wide) * close;
          if (street && front.windows == 1u) { mullion = band(up, size.z + 0.1, 0.045, wide) * close; }
          if (street && front.windows == 2u) { mullion = band(abs(bay - 1.7), 0.5, 0.04, wide) * close; }
          let show = select(1.0, 0.0, !street && !PACIFIC && in.wall.w < 0.30 && floor(y / floors) > 0.5);
          if (street && front.windows == 1u) {
            let stone = band(up, size.z + size.y + 0.20, 0.13, wide) * band(bay, 1.7, size.x + 0.20, wide) * top;
            albedo = mix(albedo, vec3f(0.42, 0.39, 0.33), stone * close);
          }
          if (street && front.windows == 2u && front.sort != 0u) {
            // A coloured panel under each window ties the floors together.
            let under = band(up, size.z - size.y - 0.42, 0.26, wide) * band(bay, 1.7, size.x + 0.10, wide) * top;
            albedo = mix(albedo, albedo * vec3f(0.42, 0.50, 0.56), under * smoothstep(1.4, 0.4, wide));
          }
          albedo = mix(albedo, casing, frame_box * (1.0 - pane) * show * close);
          let inset_pane = band(pane_up, size.z, size.y, wide) * band(bay + inset.x, 1.7, size.x, wide);
          glass = min(pane, inset_pane) * (1.0 - 0.85 * mullion) * show;
          albedo *= 1.0 - 0.65 * (pane * show - glass);
          // Roller shades stop at different heights in each upstairs room.
          let room = vec2i(floor(vec2f(u / select(3.4, pitch, street),y / floors))) + i32(in.wall.w*9000.);
          let blind = chance(mixed(room,735u));
          let cloth = smoothstep(2.9 - 1.9*blind - wide,2.9 - 1.9*blind + wide,pane_up);
          let detail = 1. - smoothstep(0.3,1.,wide);
          furnishing = vec3f(0.48,0.43,0.35) * cloth * detail;
          warm_glow = (1. - smoothstep(0.08,0.3,frame.sun.y)) * detail *
                      step(0.69,chance(mixed(room,736u))) * (0.55 - 0.34*cloth);
          let sill = band(up, size.z - size.y - 0.09, 0.09, wide) * band(bay, 1.7, size.x + 0.18, wide);
          albedo *= 1.0 + 0.42 * sill * show * top * close;
          if (street) {
            // Snow lies along every sill, deeper at one end than at the other, and the wall is wet under it.
            let heap = 0.055 + 0.05 * chance(mixed(room, 744u)) + 0.02 * (bay - 1.7);
            let lies = band(up, size.z - size.y + heap - 0.02, heap, wide) * band(bay, 1.7, size.x + 0.14, wide) * top * land.look.w * min(1., 0.16 / wide);
            albedo = mix(albedo, SNOW * 0.92, lies);
            glass *= 1. - lies;
          }
        }
        if (PACIFIC && in.wall.x < 3. && in.wall.y > 6.) {
          glass = band(fract(y/2.8)*2.8,1.4,1.1,wide)*band(u,in.wall.x*0.5,in.wall.x*0.5-0.1,wide);
        }
      }
    } else if (in.build == CAR) {
      // Wheels, arches, bumpers, headlights and taillights.
      albedo = mix(albedo, vec3f(0.014), band(y, 0.0, 0.30, wide));
      if (in.wall.x > 3.0) {
        let hub = vec2f(min(abs(u - 0.95), abs(u - 3.75)), y - 0.33);
        albedo = mix(albedo, vec3f(0.012), clamp((0.40 - length(hub)) / wide + 0.5, 0.0, 1.0));
        albedo = mix(albedo, vec3f(0.32), clamp((0.20 - length(hub)) / wide + 0.5, 0.0, 1.0));
        // Subtle door seam and lower rocker trim.
        let seam = band(u, 2.35, 0.025, wide) * smoothstep(0.15, 0.03, wide);
        albedo *= 1.0 - 0.25 * seam;
      } else {
        // Front/rear lamps + dark bumper strip + number plate rectangle.
        albedo = mix(albedo, vec3f(0.05), band(y, 0.36, 0.10, wide));
        let lamp_c = select(vec3f(0.45, 0.04, 0.03), vec3f(0.75, 0.72, 0.60), in.n.z > 0.0);
        albedo = mix(albedo, lamp_c, band(y, 0.72, 0.09, wide) * band(abs(u - 0.92), 0.72, 0.19, wide));
        albedo = mix(albedo, vec3f(0.65, 0.64, 0.60), band(y, 0.56, 0.07, wide) * band(u, 0.92, 0.16, wide));
      }
    } else if (in.build == CABIN) {
      glass = 1.0;
    } else if (in.build == HOUSE || in.build == TRAILER) {
      let trim = select(vec3f(0.68, 0.67, 0.63), vec3f(0.22, 0.20, 0.18), in.wall.w > 0.78);
      if (RICH) {
        // Horizontal clapboard siding (75%) or vertical Alaskan board-and-batten (25%).
        if (in.build == HOUSE && in.wall.w < 0.25) {
          let batten = band(fract(u / 0.32) * 0.32, 0.0, 0.035, wide) * smoothstep(0.16, 0.03, wide);
          albedo *= 1.0 - 0.16 * batten;
        } else {
          let lap = fract(y / 0.22) * 0.22;
          let lap_shadow = band(lap, 0.025, 0.032, wide) * smoothstep(0.12, 0.035, wide);
          let lap_hi = band(lap, 0.18, 0.03, wide) * smoothstep(0.12, 0.035, wide);
          albedo *= 1.0 - 0.24 * lap_shadow + 0.08 * lap_hi;
        }
        // Colour variation follows individual boards. Fade the fine
        // fibres before a board spans less than a few screen pixels.
        if (wide < 0.13 && y>0.52) {
          let vertical = in.build == HOUSE && in.wall.w < 0.25;
          let timber = select(in.at,in.at.yx,vertical);
          let course = i32(floor(timber.y/select(0.22,0.32,vertical)));
          let tone = chance(mixed(vec2i(course,i32(in.wall.w*8192.)),781u));
          let grain = textureSampleLevel(strokes,repeats,timber/vec2f(9.,1.4)+in.wall.w,log2(max(wide*365.,1.))).rg;
          let wear = (1.-smoothstep(0.02,0.13,wide));
          let splash = (1.-smoothstep(0.55,1.13,y))*(0.04+0.18*grain.g);
          albedo *= 1.+wear*((tone-0.5)*0.14+(grain.r-0.5)*0.34-splash);
        }
      }
      // Poured concrete foundation / stem wall (or trailer skirting) at the base, plus sill trim.
      let base_h = select(0.52, 0.45, in.build == TRAILER);
      if (y < base_h + 0.08) {
        let skirt = smoothstep(base_h + 0.04, base_h - 0.04, y);
        let fond = vec3f(0.25, 0.245, 0.232) * mix(0.76, 1.0, smoothstep(0.0, 0.30, y));
        albedo = mix(albedo, fond, skirt);
        albedo = mix(albedo, trim, band(y, base_h + 0.03, 0.04, wide) * close);
      }
      // Crisp vertical corner trim boards and horizontal eaves fascia board.
      let corner_trim = max(band(u, 0.0, 0.15, wide), band(u, in.wall.x, 0.15, wide));
      let gable = in.build == HOUSE && (in.wall.z == -3. || in.wall.z == -4. || in.wall.z == -7.);
      let below = house_clearance(in);
      let fascia_trim = band(below, 0.12, 0.13, wide);
      albedo = mix(albedo, trim, max(corner_trim, fascia_trim) * close);
      // Winter string of small coloured lights along the eaves of about one house in five, lit from dusk.
      let eaves_dusk = evening();
      if (!FAR && in.build == HOUSE && land.look.w > 0.0 && eaves_dusk > 0.0 && in.wall.z != -7.
          && fract(in.wall.w * 11.37) < 0.20) {
        let dist_fade = 1.0 - smoothstep(165.0, 260.0, length(in.p));
        if (dist_fade > 0.0 && below > -0.05 && below < 0.48) {
          let pitch = 0.46;
          let idx = i32(floor(u / pitch));
          let cell_u = fract(u / pitch) * pitch - 0.5 * pitch;
          let sag = 0.15 + 0.045 * (1.0 - cos(fract(u / (pitch * 2.0)) * 6.283185));
          let d_bulb = length(vec2f(cell_u, below - sag));
          let core = 1.0 - smoothstep(0.024, 0.052 + wide * 0.45, d_bulb);
          let halo = exp(-dot(vec2f(cell_u, below - sag) / 0.16, vec2f(cell_u, below - sag) / 0.16));
          let edge_cut = smoothstep(0.10, 0.28, u) * smoothstep(0.10, 0.28, in.wall.x - u);
          var palette = array(
            vec3f(1.45, 0.92, 0.28),
            vec3f(1.35, 0.16, 0.12),
            vec3f(0.18, 1.10, 0.28),
            vec3f(0.24, 0.58, 1.45),
            vec3f(1.40, 0.52, 0.12),
          );
          let bulb_c = palette[u32(max(idx, 0) + i32(in.wall.w * 50.0)) % 5u];
          eaves_glow += bulb_c * (core * 1.9 + halo * 0.16) * eaves_dusk * dist_fade * edge_cut;
        }
      }
      // Project the 45 cm overhang down the long wall. When sunlight
      // rakes across the facade the nearer gable end limits its shadow.
      if (in.build==HOUSE && (in.wall.z>=-2. || in.wall.z == -6. || in.wall.z == -8.) && y>0.) {
        let toward = dot(n,frame.sun.xyz);
        let along = dot(vec2f(n.z,-n.x),frame.sun.xz);
        let edge = select(u,in.wall.x-u,along>0.)+0.45;
        let travel = min(0.45/max(toward,0.001),edge/max(abs(along),0.001));
        let lip = min(0.45,travel*max(toward,0.))*0.63;
        let shade = lip+travel*max(frame.sun.y,0.);
        let penumbra = 0.035+wide;
        direct = mix(1.,smoothstep(shade-penumbra,shade+penumbra,below),close);
        ambient = mix(1.,0.50+0.50*smoothstep(0.,0.85,below),close);
      }
      // The rake shades the end wall. The local wall seed keeps both ends
      // of the same house in the same finish, even across a camera cut.
      if (gable) {
        ambient *= mix(1., 0.55 + 0.45 * smoothstep(0., 0.72, below), close);
        let shade = 0.45 * max(frame.sun.y, 0.) / max(dot(n, frame.sun.xyz), 0.12);
        direct *= mix(1., smoothstep(shade-wide, shade+wide, below), close);
        let h = y-in.wall.y;
        if (!FAR && h > -0.6 && in.pitch > 0. && wide < 0.65) {
          let x = u-in.wall.x*0.5;
          let rise = in.pitch*in.wall.x*0.5;
          let style = fract(in.wall.w*13.17);
          let detail = 1.-smoothstep(0.19,0.65,wide);
          let field = smoothstep(-wide,wide,h)*smoothstep(0.13-wide,0.13+wide,below);
          // Painted vertical boards or weathered cedar shakes over a drip cap.
          var finish = select(albedo*0.80,vec3f(0.25,0.128,0.064),style < 0.34);
          if (style > 0.62) { finish = mix(albedo,vec3f(0.057,0.107,0.13),0.76); }
          if (RICH && wide < 0.19) {
            let row = floor(h/0.24);
            let shake = style < 0.34;
            let plank = (x+select(0.,row*0.137,shake))/select(0.33,0.25,shake);
            let grain = fract(floor(plank)*0.618+select(0.,row*0.39,shake)+style);
            let seam = band(fract(plank),0.5,0.45,wide/0.30);
            let lap = select(0.,band(fract(h/0.24),0.10,0.10,wide/0.24),shake);
            finish *= 1.+(1.-smoothstep(0.045,0.19,wide))*((grain-0.5)*0.20-0.22*(1.-seam)-0.28*lap);
          }
          albedo = mix(albedo,finish,field*detail);
          albedo *= 1.-0.32*band(h,-0.16,0.09,wide)*detail;
          albedo = mix(albedo,trim,band(h,0.,0.09,wide)*detail);
          // Size the opening from the actual roof slope so its casing
          // clears the rake even on a narrow roof. Leave joined end walls solid.
          if (rise > 1.45 && in.wall.z != -7.) {
            let opening = fract(in.wall.w*37.71);
            let pane = opening > 0.60 && rise > 2.15;
            let span = min(select(0.38,0.65,pane),0.19*rise);
            let at = vec2f(x,h-rise*0.40);
            let box_edge = max(abs(at.x),abs(at.y)*select(1.17,0.86,pane));
            let edge = select(box_edge,length(at),pane && opening > 0.88);
            let rim = band(edge,0.,span+0.095,wide);
            let hole = band(edge,0.,span,wide);
            var bar = 0.34;
            if (pane) {
              bar = max(band(x,0.,0.043,wide),band(at.y,0.,0.043,wide));
              glass = hole*(1.-bar)*detail;
            } else if (RICH) {
              bar = mix(0.34,band(fract(at.y/0.10),0.5,0.22,wide/0.10),1.-smoothstep(0.025,0.10,wide));
            }
            albedo = mix(albedo,trim,rim*detail);
            albedo = mix(albedo,mix(vec3f(0.028),trim*0.76,bar),hole*detail);
          }
        }
      }
      // Windows, front entry door, and panelled garage door per wall bay.
      // Centre whole bays between the corners, including on short walls.
      let far = max(1.,floor(in.wall.x/3.2+0.5));
      let bay_w = in.wall.x/far;
      let cell = floor(u / bay_w);
      let floor_idx = floor((y - base_h) / 2.8);
      let up = fract(max(y - base_h, 0.0) / 2.8) * 2.8;
      let bx = fract(u / bay_w) * bay_w;
      let r = chance(mixed(vec2i(i32(cell) + i32(in.wall.w * 9000.0), i32(max(floor_idx, 0.))+17*i32(in.wall.z)), 711u));
      let door_bay = select(floor(far * 0.5),0.,in.wall.z == -5.);
      let short_home = in.build == HOUSE && in.wall.y < base_h + 2.30;
      let sill = select(1.50, min(1.30, in.wall.y - base_h - 0.83), short_home);
      let fits_bay = step(cell + 1.0, far) * step(0.0, cell);
      // Put the front entry door on at most one face of each house (chosen deterministically from its orientation).
      let front_face = in.wall.z == -1. || in.wall.z == -5. || in.wall.z == -8.;
      if (in.build == HOUSE && in.wall.z == -6. && in.wall.y >= 2.35) {
        // Attached garage front face: centred one-car or two-car panelled door with top window lites.
        let door_half = select(min(1.38, in.wall.x * 0.5 - 0.45), min(2.35, in.wall.x * 0.5 - 0.55), in.wall.x >= 5.2);
        let door_h = min(2.15, in.wall.y - 0.25);
        let gx = u - in.wall.x * 0.5;
        let g_outer = band(gx, 0.0, door_half + 0.10, wide) * band(y, door_h * 0.5 + 0.05, door_h * 0.5 + 0.05, wide);
        let g_inner = band(gx, 0.0, door_half, wide) * band(y, door_h * 0.5, door_h * 0.5, wide);
        let sec_line = band(fract(y / 0.53) * 0.53, 0.0, 0.025, wide) * close;
        let top_win = band(y, door_h - 0.28, 0.15, wide) * band(fract((gx + door_half) / 0.85) * 0.85, 0.425, 0.26, wide) * g_inner;
        let panel_shade = mix(0.84, 1.0, smoothstep(0.0, 0.45, y));
        albedo = mix(albedo, trim, g_outer * (1.0 - g_inner));
        albedo = mix(albedo, vec3f(0.58, 0.57, 0.54) * panel_shade * (1.0 - 0.22 * sec_line), g_inner);
        glass = max(glass, top_win);
      } else if (in.build == HOUSE && front_face && y < base_h + 2.8 && abs(cell - door_bay) < 0.5
          && fits_bay > 0.5 && in.wall.x >= 5.5 && in.wall.y >= base_h + 2.16) {
        // The porch landing meets this threshold. On bare foundations show the step and its nosing.
        let step_face = band(bx, bay_w*0.5, 0.74, wide) * band(y, base_h-0.09, 0.09, wide);
        let nosing = band(bx, bay_w*0.5, 0.77, wide) * band(y, base_h-0.025, 0.025, wide);
        albedo = mix(albedo, vec3f(0.16, 0.145, 0.12), step_face);
        albedo = mix(albedo, vec3f(0.38, 0.35, 0.30), nosing * close);
        // Recessed residential front entry door with white casing, raised panel relief, and small upper glass lite.
        let casing = band(bx, bay_w * 0.5, 0.58, wide) * band(y, base_h + 1.08, 1.08, wide);
        let leaf = band(bx, bay_w * 0.5, 0.47, wide) * band(y, base_h + 1.04, 1.04, wide);
        let door_c = select(select(vec3f(0.24, 0.06, 0.045), vec3f(0.055, 0.10, 0.18), in.wall.w > 0.35), vec3f(0.14, 0.095, 0.055), in.wall.w > 0.70);
        let panel = band(bx, bay_w * 0.5, 0.30, wide) * band(y, base_h + 0.62, 0.34, wide);
        let lite = band(bx, bay_w * 0.5, 0.28, wide) * band(y, base_h + 1.56, 0.30, wide);
        albedo = mix(albedo, trim, casing * (1.0 - leaf));
        albedo = mix(albedo, door_c * (1.0 - 0.20 * panel * close), leaf);
        glass = max(glass, lite * leaf);
        if (RICH) {
          let latch = vec2f(bx-bay_w*0.5+0.38,y-base_h-1.01);
          let plate = band(latch.x,0.,0.04,wide)*band(latch.y,0.,0.105,wide);
          let lever = band(latch.x,0.052,0.075,wide)*band(latch.y,0.021,0.019,wide);
          albedo = mix(albedo,vec3f(0.052,0.045,0.037),plate*close);
          albedo = mix(albedo,vec3f(0.63,0.44,0.19),lever*close);
        }
        // The jamb shades only the recessed edge of the door. Some lots
        // have no canopy, so never bake a rectangular shadow onto siding.
        let offset = bx-bay_w*0.5;
        let recess = max(abs(offset)-0.47,y-base_h-2.08);
        let jamb = smoothstep(-0.067,0.,recess)*leaf;
        let bead = band(offset,0.,0.315,wide)*band(y,base_h+1.56,0.34,wide)-lite;
        albedo *= 1.-0.46*jamb*close;
        albedo = mix(albedo,trim*0.77,max(0.,bead)*close);
        let kick = band(offset,0.,0.405,wide)*band(y,base_h+0.105,0.067,wide);
        albedo = mix(albedo,vec3f(0.21,0.195,0.16),kick*close);
        // Dusk porch sconce and warm light wash on the siding beside the front door.
        let dusk = evening();
        if (dusk > 0.0) {
          let sconce = band(offset, 0.68, 0.085, wide) * band(y, base_h + 1.56, 0.13, wide);
          let bulb = band(offset, 0.68, 0.055, wide) * band(y, base_h + 1.56, 0.085, wide);
          albedo = mix(albedo, vec3f(0.05, 0.05, 0.055), sconce * close);
          albedo = mix(albedo, vec3f(0.95, 0.78, 0.45), bulb * close);
          let reach = vec2f(offset - 0.55, y - (base_h + 1.45)) / vec2f(1.35, 1.55);
          lamplight = max(lamplight, dusk * (0.48 * exp(-dot(reach, reach)) + 2.4 * bulb));
        }
      } else if (in.build == HOUSE && (in.wall.z == -1. || in.wall.z == -5.) && cell == far-1. && bay_w >= 3. && r > 0.68 && y < base_h + 2.8 && fits_bay > 0.5 && in.wall.x > 8.5 && in.wall.y >= 2.55) {
        // Panelled residential garage door with 4 horizontal sections, top windows, and white trim.
        let g_outer = band(bx, bay_w * 0.5, 1.38, wide) * band(y, 1.15, 1.15, wide);
        let g_inner = band(bx, bay_w * 0.5, 1.28, wide) * band(y, 1.10, 1.10, wide);
        let sec_line = band(fract(y / 0.55) * 0.55, 0.0, 0.025, wide) * close;
        let top_win = band(y, 1.92, 0.16, wide) * band(fract(bx / 0.62) * 0.62, 0.31, 0.20, wide) * g_inner;
        albedo = mix(albedo, trim, g_outer * (1.0 - g_inner));
        albedo = mix(albedo, vec3f(0.58, 0.57, 0.54) * (1.0 - 0.22 * sec_line), g_inner);
        glass = max(glass, top_win);
      } else if (in.wall.z != -7. && floor_idx >= 0. && base_h + floor_idx*2.8 + sill + 0.80 <= in.wall.y
          && sill >= 0.85 && bay_w >= 2.1 && fits_bay > 0.5 && (r >= 0.24 || cell == 0.)) {
        // Framed residential window with sill shadow, white casing, and cross mullions.
        let win_w = min(0.48 + 0.34 * r, bay_w * 0.5 - 0.34);
        let win_h = 0.58;
        let outer = band(up, sill, win_h + 0.10, wide) * band(bx, bay_w * 0.5, win_w + 0.10, wide);
        let inner = band(up, sill, win_h, wide) * band(bx, bay_w * 0.5, win_w, wide);
        let sill_shadow = band(up, sill - win_h - 0.14, 0.06, wide) * band(bx, bay_w * 0.5, win_w + 0.14, wide);
        let mull_v = band(bx, bay_w * 0.5, 0.04, wide) * close;
        let mull_h = band(up, sill, 0.04, wide) * close;
        let mullions = max(mull_v, mull_h);
        albedo *= 1.0 - 0.30 * sill_shadow * close;
        albedo = mix(albedo, trim, outer * (1.0 - inner) * close);
        albedo = mix(albedo, trim * 0.92, inner * mullions);
        glass = inner * (1.0 - 0.90 * mullions);
        if (fract(r * 13.7) > 0.72) { warm_glow = glass * (1.-smoothstep(0.14,0.32,frame.sun.y)); }
        // Follow the sightline from the glass to a cloth layer behind
        // the frame. Keep glints on the pane when the room is occluded.
        if (RICH && glass > 0. && wide < 0.14) {
          let detail = 1.-smoothstep(0.035,0.14,wide);
          let ray = vec2f(dot(v.xz, vec2f(n.z,-n.x)),v.y)/max(0.14,-dot(v,n));
          let pane_at = vec2f(bx-bay_w*0.5,up-sill);
          let inset = abs(pane_at + ray*0.105)-vec2f(win_w,win_h);
          reveal = 1.-detail*smoothstep(-0.07,0.,max(inset.x,inset.y));
          let cloth = pane_at + ray*0.34;
          let folds = abs(fract(cloth.x*8.+r)-0.5);
          let curtain = smoothstep(-wide,wide,abs(cloth.x)-win_w*(0.46+0.44*r)+cloth.y*0.1);
          let blind = smoothstep(-wide,wide,cloth.y-(fract(7.*r)*0.68-0.12));
          let slat = band(fract(cloth.y/0.067),0.5,0.14,wide/0.067);
          let linen = mix(vec3f(0.18,0.116,0.069),vec3f(0.11,0.145,0.16),step(0.51,r));
          let cloth_mask = select(curtain,blind,fract(r*5.3)>0.55);
          let tone = select(0.48+folds,0.92-0.38*slat,fract(r*5.3)>0.55);
          furnishing = linen*detail*cloth_mask*mix(0.8,tone,1.-smoothstep(0.018,0.08,wide));
          warm_glow *= 1.-detail*cloth_mask*0.80;
          if (wide<0.075) {
            let near = 1.-smoothstep(0.022,0.075,wide);
            // A shaded return wall and a bookcase against the far wall. Keep
            // the shelf behind the cloth and let it disappear past the jamb.
            let back = pane_at+ray*2.45;
            let span = max(abs(back.x)/1.58,abs(back.y+0.1)/1.26);
            let room = (1.-smoothstep(0.68,1.,span))*(1.-cloth_mask)*near;
            let shelf = back.x+0.68-1.36*fract(r*7.);
            let level = (back.y+0.48)/0.38;
            let row = fract(level)*0.38;
            let edge = band(shelf,0.,0.64,wide)*band(back.y,0.09,0.57,wide);
            let spine = shelf/(0.055+0.033*fract(floor(level)*0.41+r));
            let book = fract(floor(spine)*0.618+r+floor(level)*0.37);
            let height = 0.17+book*0.14;
            let books = band(row,height*0.5,height,wide)*band(fract(spine),0.5,0.43,wide/0.092);
            let ink = mix(vec3f(0.23,0.073,0.035),vec3f(0.048,0.14,0.18),fract(book*7.));
            let label = band(row,height-0.065,0.016,wide)*step(0.57,fract(book*5.));
            let cover = mix(ink,vec3f(0.45,0.34,0.18),label);
            let wood = vec3f(0.12,0.063,0.035)*(0.36+band(row,0.36,0.02,wide));
            furnishing += room*mix(vec3f(0.11,0.086,0.060),mix(wood,cover,books),edge);
            warm_glow *= 1.-near*(1.-cloth_mask)*(0.75-0.6*room*(1.-edge));
            let ledge = pane_at+ray*0.16+vec2f(0.,win_h-0.055);
            let ledge_mask = band(ledge.y,0.,0.046,wide);
            furnishing = mix(furnishing,trim*0.54,near*ledge_mask);
            warm_glow *= 1.-near*ledge_mask;
            if (fract(17.*r)<0.64 && ledge.y<0.54) {
              let at = ledge-vec2f(select(-0.45,0.45,r>0.52)*win_w,0.04);
              let plant = sill_objects(at,r,wide);
              furnishing = mix(furnishing,plant.rgb,plant.a*near);
              warm_glow *= 1.-plant.a*near;
            }
          }
        }
      }
    } else if (in.build == CONTAINER) {
      albedo *= 1.0 - 0.28 * band(fract(u / 0.28) * 0.28, 0.14, 0.06, wide) * smoothstep(0.25, 0.05, wide);
      albedo *= 1.0 - 0.35 * band(y, 0.0, 0.10, wide);
    } else if (!PACIFIC && (in.build == SHED || (in.build == BARN && in.wall.w > 0.6)) && in.wall.x > 11.0 && in.wall.y > 3.4) {
      let wall = works_wall(in.at, in.wall.xy, in.ground, albedo, i32(in.wall.w * 900.0 + floor(n.x * 3.0 + 0.5) + 8.0), wide);
      albedo = wall.paint;
      glass = wall.glass;
      warm_glow = evening() * wall.glow;
      lamplight = evening() * wall.lit;
    } else if (in.build == SHED || in.build == HANGAR || in.build == BARN) {
      albedo *= 1.0 - 0.16 * band(fract(u / 1.0), 0.5, 0.12, wide) * smoothstep(0.8, 0.2, wide);
      if (in.build == SHED) {
        albedo = mix(albedo, vec3f(0.25, 0.245, 0.235), step(y, 0.50));
      }
      if (in.build == HANGAR) {
        // A dark foot, a coloured band under the eaves, and windows high in the long walls.
        albedo *= mix(0.72, 1.0, smoothstep(0.9, 1.1, y));
        albedo = mix(albedo, vec3f(0.060, 0.085, 0.135), band(y, in.wall.y - 0.9, 0.5, wide));
        if (in.wall.x > 45.0) { glass = 0.8 * band(y, in.wall.y * 0.62, 0.8, wide) * band(fract(u / 6.0) * 6.0, 3.0, 1.9, wide); }
        // A door for people, and a lamp's worth of light over it.
        albedo = mix(albedo, vec3f(0.055, 0.075, 0.105), band(y, 1.05, 1.05, wide) * band(fract(u / 24.0) * 24.0, 4.0, 0.5, wide));
      }
      // Doors in the ends.
      let short = in.wall.x < 90.0;
      let door = select(4.2, min(in.wall.y - 0.8, 14.0), in.build == HANGAR);
      let middle = abs(u - in.wall.x * 0.5);
      let gap = select(2.2, in.wall.x * 0.42, in.build == HANGAR);
      if (short && in.build == HANGAR) {
        // Leaves that slide past one another, each with a small window, and the rail they hang from.
        let leaf = fract((u - in.wall.x * 0.5) / 5.4 + 0.5) * 5.4;
        let inside = band(middle, 0.0, gap, wide) * band(y, 0.0, door, wide);
        let n_leaf = floor((u - in.wall.x * 0.5) / 5.4 + 0.5);
        let panel = mix(vec3f(0.43, 0.435, 0.42), vec3f(0.36, 0.365, 0.36), fract(n_leaf * 0.5) * 2.0) * (1.0 - 0.45 * band(leaf, 0.0, 0.12, wide)) * (1.0 - 0.12 * band(fract(y / 2.2) * 2.2, 0.0, 0.08, wide));
        albedo = mix(albedo, panel, inside);
        albedo = mix(albedo, vec3f(0.05), band(y, door, 0.18, wide) * band(middle, 0.0, gap + 1.0, wide));
        glass = max(glass, inside * band(leaf, 2.7, 0.9, wide) * band(y, 3.1, 0.55, wide));
      } else if (short) { albedo = mix(albedo, albedo * select(vec3f(0.45), vec3f(0.60, 0.62, 0.65), in.build == HANGAR), band(middle, 0.0, gap, wide) * band(y, 0.0, door, wide)); }
    }
    glass *= fade;
    // Windows too small to draw are still dark, and still shine.
    if (in.build == TOWER) { glass = mix(tower_glass(in.wall.w), glass, fade); }
    if (in.build == BLOCK) { albedo *= mix(0.66, 1.0, fade); glass = max(glass, 0.26 * evening() * (1.0 - fade)); }
  } else if (in.build == TOWER) {
    glass = tower_glass(in.wall.w);
  } else if (in.build == BLOCK) {
    albedo *= 0.66;
    glass = 0.26 * evening();
  }
  if (in.build == CABIN && !roof) {
    // Dark glass in a painted frame: a rail over it, a pillar at each corner and one between the doors.
    let u = in.at.x;
    let ends = max(band(u, 0.0, 0.11, wide), band(u, in.wall.x, 0.11, wide));
    let doors = band(u, in.wall.x * 0.52, 0.05, wide) * step(2.0, in.wall.x);
    let pane = band(in.at.y, 0.21, 0.19, wide) * (1.0 - max(ends, doors));
    albedo = mix(albedo, vec3f(0.018, 0.022, 0.026), pane);
    glass = pane;
  }
  if ((in.build == CABIN || in.build == CAR) && !roof && in.wall.w > 0.30) {
    // The edge of the snow that lies on it.
    let lip = band(in.at.y, in.wall.y, select(0.05, 0.04, in.build == CAR), wide);
    albedo = mix(albedo, SNOW * 0.90, lip * land.look.w);
  }
  if (roof && land.look.w > 0.0) {
    // A winter's snow, settled in soft folds, thin along the ridge and gone in places where the wind or the heat has had it.
    let fold = textureSampleLevel(strokes, repeats, in.at / vec2f(21.0, 13.0) + in.wall.w * 7.0, log2(max(wide * 39.0, 1.0))).rg;
    let pitched = in.build == HOUSE || in.build == TRAILER || in.build == BARN || in.build == SHED;
    let thin = select(0.0, smoothstep(0.60, 0.74, fold.r * 0.7 + fold.g * 0.3 + 0.16 * smoothstep(1.2, 0.0, in.at.y)), pitched && in.wall.w > 0.45);
    if (in.build == HOUSE && !FAR) {
      // Broad folds stay visible after the shingle courses have faded.
      albedo *= 0.96 + 0.08 * fold.r;
    } else {
      // Some of the cars have been out today.
      let out = (in.build == CAR || in.build == CABIN) && in.wall.w <= 0.30;
      albedo = snowed(albedo, n.y, 0.96 * (1.0 - 0.85 * thin) * select(1.0, 0.12, out));
    }
    n = normalize(n + vec3f(fold.r - 0.5, 0.0, fold.g - 0.5) * 0.55 * (1.0 - smoothstep(0.3, 2.5, wide)));
  }
  if (PACIFIC && !FAR && !roof && in.build == BLOCK && wide < 0.24) {
    let ledge = band(fract(in.at.y / 3.4)*3.4,0.15,0.11,wide);
    let canopy = band(in.at.y,3.15,0.32,wide);
    let stripes = step(0.5,fract(in.at.x*1.6));
    let cloth = mix(vec3f(0.18,0.09,0.05),vec3f(0.06,0.23,0.25),in.wall.w);
    albedo = mix(albedo, mix(cloth,vec3f(0.85,0.76,0.6),stripes),canopy);
    albedo = mix(albedo,vec3f(0.78,0.81,0.84),ledge*land.look.w);
    if (in.wall.w > 0.5 && in.at.y > 3.5) {
      let rail = band(fract(in.at.y / 3.4)*3.4,1.05,0.045,wide);
      let bars = band(fract(in.at.x*4.),0.5,0.08,wide*4.);
      albedo = mix(albedo,vec3f(0.09),max(rail,bars*band(fract(in.at.y/3.4)*3.4,0.6,0.45,wide)));
    }
  }
  if (!roof && (in.build == BLOCK || in.build == TOWER)) {
    // A projecting coping, its dark underside and the shadow down the wall.
    let below = in.wall.y - in.at.y;
    let coping = band(below, 0.18, 0.18, wide);
    let cornice = band(below, 0.48, 0.07, wide);
    let detail = 1.0 - smoothstep(0.35, 1.8, wide);
    albedo = mix(albedo, vec3f(0.46, 0.45, 0.43), max(coping, cornice) * detail);
    let sunward = max(dot(n, frame.sun.xyz), 0.12);
    let shade = 0.36 + 0.24 * max(frame.sun.y, 0.0) / sunward;
    direct *= mix(1.0, smoothstep(shade - wide, shade + wide, below), detail);
    ambient *= 1.0 - 0.45 * band(below, 0.45, 0.14, wide) * detail;
    // The snow wraps over the coping. Keep its lower edge in shade.
    let snow = band(below, 0.12, 0.12, wide) * land.look.w * min(1.0, 0.48 / wide);
    albedo = mix(albedo, SNOW * mix(0.92, 0.64, smoothstep(0.08, 0.24, below)), snow);
    direct = mix(direct, 1.0, snow);
    glass *= 1.0 - band(below, 0.28, 0.28, wide);
  }
  // Seen edge on under the eaves, a hand's breadth or two deep.
  if (!roof && land.look.w > 0.0 && (in.build == HOUSE || in.build == TRAILER)) {
    var lip = band(in.at.y, in.wall.y + 0.10, 0.24, wide) * step(in.at.y, in.wall.y + 0.35);
    if (in.build == HOUSE) {
      lip = band(house_clearance(in), 0.075, 0.075, wide) * (1.0 - smoothstep(0.16, 0.64, wide));
    }
    albedo = mix(albedo, SNOW * 0.90, lip * land.look.w);
  }
  // The foot of a wall sees less sky, and is splashed.
  let open = select(mix(0.62, 0.92, smoothstep(0.0, 5.0, in.at.y)), 1.0, roof);
  let sun = in.sun.rgb * jet_shadow(in.p) * direct;
  var color = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open * ambient);
  color += albedo * lamplight * vec3f(1.35, 0.88, 0.38);
  color += eaves_glow;
  if (glass > 0.0) {
    // Coated glass on a tower throws back much more of the sky than a window does.
    let coat = select(0.05, 0.24, in.build == TOWER);
    let bright = window_sky(n,v,sun,coat,in.at.xy,i32(in.wall.w * 9000.0),wide);
    var lamp = vec3f(1.35, 0.88, 0.38);
    if ((in.build == TOWER || in.build == BLOCK) && in.at.y > 4.2 && evening() > 0.0) {
      // Rooms with somebody in. Far off, where one cannot be told from the next, all share the light of those.
      let tall = select(3.4, 3.7, in.build == TOWER);
      // A room is as wide as its windows are apart.
      var across = array(3.0, 2.3, 4.6, 3.3, 3.0, 3.0, 4.5);
      let broad = select(3.4, across[tower_sort(in.wall.w)], in.build == TOWER);
      let room = mixed(vec2i(floor(vec2f(in.at.x / broad, in.at.y / tall))) + i32(in.wall.w * 9000.0) + i32(n.x * 40.0), 733u);
      let one = step(chance(room), 0.34) * (0.45 + 0.55 * chance(room >> 3u));
      warm_glow = evening() * 0.42 * mix(one, 0.25, smoothstep(0.9, 3.2, wide));
      lamp = mix(vec3f(1.35, 0.80, 0.31), vec3f(1.05, 0.95, 0.72), step(0.72, chance(room >> 5u)));
      // The pyramid is dark glass, with a light at its point.
      if (PACIFIC && in.n.y > 0.1) { warm_glow = evening() * 1.6 * smoothstep(0.90, 0.94, in.at.y / in.wall.y); }
    }
    let interior = window_room(n,furnishing,lamp,warm_glow);
    color = mix(color, interior * reveal + bright, glass * 0.92);
  }
  if (PACIFIC && in.wall.w >= 36.) { color += albedo * 0.7 * evening(); }
  if (PACIFIC && in.wall.w == 35.) {
    color += albedo*3.*(1.-smoothstep(0.04,0.24,frame.sun.y));
  }
  if (in.wall.w < 0.) {
    let p = in.at;
    let grain = textureSampleLevel(strokes,repeats,p/vec2f(5.,1.),log2(max(wide*200.,1.))).r;
    let board = select(p.x,p.y,roof);
    let seam = band(fract(board/0.25),0.5,0.44,wide*4.);
    albedo = vec3f(0.17,0.082,0.038)*(0.55+grain)*mix(0.6,1.,seam);
    if (in.wall.w == -39.) { albedo *= 1.8; }
    if (in.wall.w == -40.) {
      let row = floor(p.y*3.);
      let mortar = min(fract(p.y*3.),fract(p.x*1.6+row*0.5));
      albedo = vec3f(0.46,0.42,0.36)*(0.65+grain)*mix(0.45,1.,smoothstep(0.,0.07+wide,mortar));
    }
    color = albedo*(sky_light(n)+sun*max(dot(n,frame.sun.xyz),0.));
    if (in.wall.w <= -43.) {
      var trim = vec3f(0.13,0.36,0.39);
      if (place.y > 30000.) { trim = vec3f(0.64,0.16,0.055); }
      if (place.y > 45000.) { trim = vec3f(0.13,0.26,0.48); }
      if (place.y > 0. && place.y < 30000.) { trim = vec3f(0.11,0.31,0.19); }
      if (place.y < -20000.) { trim = vec3f(0.74,0.35,0.05); }
      if (place.x > 50000.) { trim = vec3f(0.48,0.12,0.13); }
      albedo = vec3f(0.79,0.77,0.68);
      if (in.wall.w == -44.) { albedo = trim; }
      if (in.wall.w == -46.) {
        let screen = band(p.y,1.35,0.33,wide)*band(p.x,in.wall.x*0.5,0.4,wide);
        let stripe = band(p.y,0.45,0.2,wide);
        albedo = mix(albedo,trim,stripe);
        albedo = mix(albedo,vec3f(0.036,0.078,0.08),screen);
        let meter = band(p.y,1.42,0.09,wide)*band(p.x,in.wall.x*0.5,0.24,wide);
        let hose = band(abs(p.x-in.wall.x*0.5),0.46,0.05,wide)*band(p.y,0.91,0.57,wide)
                 + band(length(vec2f(p.x-in.wall.x*0.5,p.y-0.34)),0.46,0.05,wide)*step(p.y,0.34);
        let nozzle = band(p.y,1.18,0.22,wide)*band(p.x,in.wall.x*0.5+0.46,0.085,wide);
        albedo = mix(albedo,vec3f(0.52,0.77,0.71),meter);
        albedo = mix(albedo,vec3f(0.032,0.034,0.036),clamp(hose+nozzle,0.,1.));
      }
      if (in.wall.w == -43. && !roof) {
        let pane = band(p.y,1.85,1.3,wide)*band(fract(p.x/2.),0.5,0.44,wide*0.5);
        let door = band(p.x,in.wall.x*0.5,0.85,wide)*band(p.y,1.3,1.3,wide);
        albedo = mix(albedo,vec3f(0.045,0.09,0.11),pane);
        albedo = mix(albedo,trim,door);
        let glass_door = band(p.x,in.wall.x*0.5,0.69,wide)*band(p.y,1.62,0.76,wide);
        albedo = mix(albedo,vec3f(0.08,0.14,0.16),glass_door);
        albedo += 0.6*band(p.y,1.15,0.04,wide)*band(p.x,in.wall.x*0.5,0.52,wide);
      }
      color = albedo*(sky_light(n)+sun*max(dot(n,frame.sun.xyz),0.));
    }
    if (in.wall.w == -42.) {
      let door = band(p.x,8.5,0.68,wide)*band(p.y,1.15,1.15,wide);
      let slot = band(p.y,1.85,0.4,wide)*band(abs(p.x-8.5),4.,2.3,wide);
      let handle = band(p.x,8.1,0.05,wide)*band(p.y,1.1,0.18,wide);
      color = mix(color,vec3f(0.055,0.09,0.105)+vec3f(0.8,0.48,0.18)*evening(),slot);
      color = mix(color,vec3f(0.27,0.12,0.045)+handle*0.7,door);
    }
    if (in.wall.w == -41.) {
      let mullion = band(fract(p.x/2.125),0.5,0.47,wide/2.);
      let panes = mullion*band(p.y,1.5,1.44,wide);
      let sofa = band(p.x,9.,2.,wide)*band(p.y,0.48,0.43,wide);
      let shade = band(p.x,6.,0.42,wide)*band(p.y,1.65,0.28,wide);
      let stand = band(p.x,6.,0.04,wide)*band(p.y,0.69,0.69,wide);
      let room = mix(vec3f(0.23,0.13,0.066),vec3f(0.58,0.47,0.31),sofa+stand)+shade;
      let reflection = sky_mirror(reflect(v,n),0.08)*0.12;
      let light = room*(sky_light(n)*0.65+vec3f(1.5,0.83,0.35)*evening());
      color = mix(color,light+reflection,panes);
    }
  }
  let o = outlook(place);
  color += albedo * headlamps(in.p);
  color = misty(color, in.p, place, in.p.y + frame.eye.y, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}
