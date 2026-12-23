// Buildings: one box with a pitched roof, drawn once for each. See land/towns.rs. What a wall or a roof is
// made of, and where its windows are, is worked out here from the kind of building and its place.

@group(1) @binding(14) var<uniform> squares: array<vec4f, 1024>;

// So far off that a roof is a flat lid, and only the two walls that face the eye are drawn.
override FAR: bool = false;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) @interpolate(flat) n: vec3f,
  // Along the wall or across the roof, and up it, metres.
  @location(2) at: vec2f,
  // Length of this wall, height to the eaves, 1 for a roof, and a number of its own 0..1.
  @location(3) @interpolate(flat) wall: vec4f,
  @location(4) @interpolate(flat) build: u32,
  @location(5) @interpolate(flat) color: vec3f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(6) @interpolate(flat) sun: vec4f,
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
    case CONCRETE: { return vec3f(0.285, 0.278, 0.258); }
    case TIMBER: { return vec3f(0.120, 0.098, 0.078); }
    case STEEL: { return vec3f(0.30, 0.31, 0.31); }
    case CAR: {
      if (a < 0.16) { return vec3f(0.055, 0.10, 0.20); }
      if (a < 0.24) { return vec3f(0.24, 0.045, 0.035); }
      if (a < 0.52) { return mix(vec3f(0.045, 0.05, 0.055), vec3f(0.13, 0.135, 0.14), b); }
      return mix(vec3f(0.36, 0.37, 0.38), vec3f(0.66, 0.66, 0.64), b);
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
    case HOUSE: { return mix(mix(vec3f(0.068, 0.066, 0.064), vec3f(0.135, 0.108, 0.082), b), vec3f(0.060, 0.092, 0.072), step(0.86, a)); }
    case SHED, HANGAR: { return mix(vec3f(0.40, 0.41, 0.41), vec3f(0.255, 0.265, 0.270), b); }
    case BARN: { return mix(vec3f(0.36, 0.36, 0.35), vec3f(0.215, 0.145, 0.105), a); }
    case TRAILER: { return vec3f(0.40, 0.40, 0.385); }
    case BLOCK, TOWER: { return mix(vec3f(0.215, 0.212, 0.205), vec3f(0.460, 0.455, 0.440), b * b); }
    case CABIN: { return wall_color(CAR, b, a); }
    default: { return wall_color(build, b, a); }
  }
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) size: vec2u, @location(2) kind: vec2u, @location(3) square: u32) -> V {
  let build = kind.y;
  let h = mixed(vec2i(i32(round(at.x * 32767.0)), i32(round(at.z * 32767.0))), 700u);
  let a = chance(h);
  let b = chance(mixed(vec2i(i32(h & 0xffffu), 3), 701u));
  let turn = at.w * 3.14159265;
  let s = sin(turn); let c = cos(turn);
  let place = at.xyz * 32767.0 / 16.0 + squares[square].xyz;
  let half = vec2f(size) / 32.0;       // along x: the long side; y: the short one
  var tall = f32(kind.x) * 0.5;
  if (build == STEEL && half.x > 0.1) { tall = 0.07; }
  // How far the ridge stands above the eaves.
  var rise = 0.0;
  switch (build) {
    case HOUSE: { rise = min(half.y * (0.55 + 0.35 * b), tall * 0.45); }
    case BARN: { rise = min(half.y * 0.75, tall * 0.5); }
    case HANGAR, GLASSHOUSE: { rise = min(half.y * 0.30, tall * 0.45); }
    case SHED: { rise = half.y * 0.09; }
    case TRAILER: { rise = 0.35; }
    default: {}
  }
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
    let x = select(-1.0, 1.0, k >= 2u) * (half.x + over);
    let top = k == 1u || k == 2u;
    let slip = select(rise * over / max(half.y, 0.1), 0.0, top);
    q = vec3f(x * hand, select(eaves - slip, tall, top), select(half.y + over, 0.0, top) * hand);
    n = normalize(vec3f(0.0, half.y, rise * hand));
    uv = vec2f(x + half.x, select(half.y, 0.0, top));
    wall = vec4f(2.0 * half.x, half.y, 1.0, a);
  }
  if (build == CABIN) {
    // A car, a tall one, or a truck with a bed behind.
    // How much of the box, how far forward of the middle, and how tall.
    var shape = vec3f(0.80, -0.15, 0.92);
    switch (car_sort(b)) { case 1u: { shape = vec3f(1.0, -0.45, 1.3); } case 2u: { shape = vec3f(0.56, 0.30, 1.2); } default: {} }
    let drawn_in = vec2f(select(select(0.80, 0.95, car_sort(b) == 1u && q.x < 0.0), 1.0, q.y == 0.0), select(0.86, 1.0, q.y == 0.0));
    q = vec3f(q.x * shape.x * drawn_in.x + shape.y, q.y * shape.z, q.z * drawn_in.y);
  }
  if (build == MAST) {
    // Drawn in to a point, so that it reads as a lattice from afar.
    let thin = 1.0 - 0.8 * q.y / tall;
    q = vec3f(q.x * thin, q.y, q.z * thin);
  }
  // Sunk a little, so that no gap shows on uneven ground.
  if (q.y == 0.0 && build != CONCRETE && build < STEEL) { q.y = -0.8; }
  // Along is the heading; across is to its left, which keeps every face the right way round.
  var p = place + vec3f(q.x * s - q.z * c, q.y, q.x * c + q.z * s);
  let facing = vec3f(n.x * s - n.z * c, n.y, n.x * c + n.z * s);
  let height = p.y + frame.eye.y;
  p.y -= fallen(p.xz);
  let lit = past_hills(outlook(place_of(p)), height + 2.0);
  let roof = wall.z > 0.5;
  let color = select(wall_color(build, a, b), roof_color(build, b, a), roof);
  return V(frame.view_proj * vec4f(p, 1.0), p, facing, uv, wall, build, color, vec4f(open_sun_light(p) * lit, lit));
}

fn band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }

@fragment fn fs(in: V) -> @location(0) vec4f {
  let v = normalize(in.p);
  let wide = max(max(length(dpdx(in.p)), length(dpdy(in.p))), 0.01);
  let place = place_of(in.p);
  var n = in.n;
  var albedo = in.color;
  var glass = 0.0;
  let roof = in.wall.z > 0.5;
  let round = in.build == TANK || in.build == SILO;
  if (round) {
    // One of the narrow ends of several boxes that make it: lit as the round thing they stand for.
    if (!roof) { n = normalize(n - vec3f(-n.z, 0.0, n.x) * (in.at.x / max(in.wall.x, 0.1) * 2.0 - 1.0) * 0.27); }
    albedo *= 0.92 + 0.08 * step(0.12, fract(in.at.y / 2.4));
  } else if (roof) {
    let grain = textureSampleLevel(strokes, repeats, in.at / 19.0, log2(max(wide * 27.0, 1.0))).rg;
    albedo *= 0.78 + 0.44 * grain.r;
    if (in.build == SHED || in.build == HANGAR || in.build == BARN) { albedo *= 1.0 - 0.18 * band(fract(in.at.x / 1.2) * 1.2, 0.6, 0.1, wide) * min(1.0, 0.4 / wide); }
    if ((in.build == BLOCK || in.build == TOWER) && wide < 3.0) {
      // Plant on the roof, and the parapet round it.
      let cell = floor(in.at / 7.0);
      let r = mixed(vec2i(cell) + i32(in.wall.w * 9000.0), 710u);
      let box = band(fract(in.at.x / 7.0) * 7.0, 3.5, 1.3, wide) * band(fract(in.at.y / 7.0) * 7.0, 3.5, 0.9, wide) * step(chance(r), 0.22);
      albedo = mix(albedo, vec3f(0.33, 0.34, 0.34), box);
      let rim = max(band(in.at.x, 0.0, 0.4, wide), max(band(in.at.x, in.wall.x, 0.4, wide), band(in.at.y, in.wall.y, 0.4, wide)));
      albedo = mix(albedo, albedo * 0.6, rim);
    }
  } else if (wide < 2.5) {
    let fade = smoothstep(2.5, 0.8, wide);
    let u = in.at.x;
    let y = in.at.y;
    if (in.build == TOWER || in.build == BLOCK) {
      let floors = select(3.4, 3.7, in.build == TOWER);
      let up = fract(y / floors) * floors;
      let top = step(y, in.wall.y - 1.0) * step(0.6, y);
      if (in.build == TOWER) {
        switch (tower_sort(in.wall.w)) {
          // Punched windows, in ones and in pairs.
          case 0u: { glass = band(up, 1.8, 0.95, wide) * band(fract(u / 3.0) * 3.0, 1.5, 0.95, wide); }
          case 1u: { glass = band(up, 1.8, 1.05, wide) * band(fract(u / 2.3) * 2.3, 1.15, 0.55, wide); }
          case 2u: { glass = band(up, 1.7, 0.80, wide) * band(fract(u / 4.6) * 4.6, 2.3, 1.55, wide) * (1.0 - band(fract(u / 4.6) * 4.6, 2.3, 0.15, wide)); }
          // Ribbons from corner to corner.
          case 3u: { glass = band(up, 1.8, 0.90, wide); }
          case 6u: { glass = max(band(up, 1.9, 1.25, wide) * (1.0 - band(fract(u / 9.0) * 9.0, 4.5, 0.7, wide)), 0.0); }
          // Nothing but glass, in a grid of thin bars.
          default: { glass = 1.0 - 0.75 * max(band(up, 0.1, 0.16, wide), band(fract(u / 1.5) * 1.5, 0.75, 0.05, wide)); }
        }
        glass *= top;
      } else {
        glass = band(up, 1.75, 0.85, wide) * band(fract(u / 3.4) * 3.4, 1.7, 1.22, wide) * top;
      }
      if (in.build == BLOCK && in.wall.w < 0.35 && floor(y / floors) > 0.5) { glass = 0.0; }
    } else if (in.build == CAR) {
      // Wheels, and the dark under it between them.
      albedo = mix(albedo, vec3f(0.012), band(y, 0.0, 0.30, wide));
      if (in.wall.x > 3.0) {
        let hub = vec2f(min(abs(u - 0.95), abs(u - 3.75)), y - 0.33);
        albedo = mix(albedo, vec3f(0.012), clamp((0.40 - length(hub)) / wide + 0.5, 0.0, 1.0));
        albedo = mix(albedo, vec3f(0.22), clamp((0.20 - length(hub)) / wide + 0.5, 0.0, 1.0));
      } else {
        albedo = mix(albedo, vec3f(0.20, 0.03, 0.025), band(y, 0.72, 0.08, wide) * band(abs(u - 0.92), 0.72, 0.18, wide));
      }
    } else if (in.build == HOUSE || in.build == TRAILER) {
      let up = fract(y / 2.8) * 2.8;
      let cell = floor(u / 3.3);
      let r = chance(mixed(vec2i(i32(cell) + i32(in.wall.w * 9000.0), i32(floor(y / 2.8))), 711u));
      let far = floor(in.wall.x / 3.3);
      let fits = step(y + 0.6, in.wall.y) * step(cell + 1.0, far);
      glass = band(up, 1.55, 0.58, wide) * band(fract(u / 3.3) * 3.3, 1.65, 0.45 + 0.4 * r, wide) * step(0.28, r) * fits;
      // Garage door.
      if (r > 0.9 && y < 2.6) { glass = 0.0; albedo = mix(albedo, vec3f(0.50, 0.49, 0.46), band(fract(u / 3.3) * 3.3, 1.65, 1.35, wide) * band(y, 1.15, 1.15, wide)); }
      albedo *= 1.0 - 0.10 * band(fract(y / 0.25) * 0.25, 0.02, 0.03, wide) * smoothstep(0.12, 0.03, wide);
    } else if (in.build == CONTAINER) {
      albedo *= 1.0 - 0.28 * band(fract(u / 0.28) * 0.28, 0.14, 0.06, wide) * smoothstep(0.25, 0.05, wide);
      albedo *= 1.0 - 0.35 * band(y, 0.0, 0.10, wide);
    } else if (in.build == SHED || in.build == HANGAR || in.build == BARN) {
      albedo *= 1.0 - 0.16 * band(fract(u / 1.0), 0.5, 0.12, wide) * smoothstep(0.8, 0.2, wide);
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
    if (in.build == BLOCK) { albedo *= mix(0.66, 1.0, fade); }
  } else if (in.build == TOWER) {
    glass = tower_glass(in.wall.w);
  } else if (in.build == BLOCK) {
    albedo *= 0.66;
  }
  if (roof) { albedo = snowed(albedo, n.y, 0.95); }
  // The foot of a wall sees less sky, and is splashed.
  let open = select(mix(0.62, 0.92, smoothstep(0.0, 5.0, in.at.y)), 1.0, roof);
  let sun = in.sun.rgb * jet_shadow(in.p);
  var color = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open);
  if (glass > 0.0) {
    // Coated glass on a tower throws back much more of the sky than a window does.
    let coat = select(0.05, 0.24, in.build == TOWER);
    let glancing = coat + (0.80 - coat) * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
    // No two panes hang quite true.
    let pane = floor(vec2f(in.at.x / 1.5, in.at.y / 3.7));
    let tilt = (chance(mixed(vec2i(pane) + i32(in.wall.w * 9000.0), 712u)) - 0.5) * 0.05 * smoothstep(3.0, 0.8, wide);
    var back = reflect(v, normalize(n + vec3f(0.0, tilt, 0.0)));
    back.y = max(back.y, 0.015);
    let bright = sky_mirror(back, 0.05) * glancing + sun * pow(max(dot(n, normalize(frame.sun.xyz - v)), 0.0), 400.0) * 1.5;
    color = mix(color, vec3f(0.018, 0.022, 0.026) * sky_light(n) + bright, glass * 0.92);
  }
  let o = outlook(place);
  color = misty(color, in.p, place, in.p.y + frame.eye.y, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}
