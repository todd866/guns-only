// Every aircraft, and the cockpit around the pilot. One draw per aircraft: each corner names the
// part it belongs to and the part supplies the movement.
// Goes after frame, light, near_air and shine, and after the material numbers from models.rs.

// Keep in step with JetUniforms in jets/mod.rs. The 3x4 matrices hold rows, for vector * matrix.
struct Jet {
  // Body to the picture being drawn: the screen, or a little picture of a far jet.
  clip: mat4x4f,
  // Body to world, relative to the eye.
  world: mat3x4f,
  // Body to the square seen from the sun: x and y -1..1, z depth.
  sun_view: mat3x4f,
  // Where that square lies in the shadow map: corner and size. Size zero means no map.
  sun_rect: vec4f,
  // Where each flame begins, relative to the eye, and how strong it is.
  flame: array<vec4f, 2>,
  // xyz the way the exhaust goes, w how hot the nozzles are, 0..1.
  exhaust: vec4f,
  // rgb what canopy glass lets through, a how much it mirrors straight on.
  glass: vec4f,
  // The paint: how much its outer layer mirrors straight on, how rough that layer is, and the share
  // of metal flakes under it.
  coat: vec4f,
  // The jet's own up, in the world.
  // w: how muddy it is, 0..1.
  up: vec4f,
  first_part: u32,
  // How far a surface is moved off itself before looking it up in the shadow map, metres.
  lift: f32,
  // Share of outside light that reaches the aircraft or cockpit.
  outdoors: f32,
  // Which colour of the ground shadow texture holds its outline.
  channel: u32,
  instruments: vec4f,
  // Left and right ailerons, left and right stabilators.
  air: vec4f,
  // Calibrated knots, feet MSL, whole magnetic degrees, Mach.
  readings: vec4f,
  // Runway direction relative to the nose (sine, cosine), lateral and glide deviation.
  approach: vec4f,
  // AoA, vertical speed, on-speed AoA, gear lamps (+1 locked, -1 transit).
  motion: vec4f,
  // Fuel in pounds (-1 unlimited), starting progress, burner, startup warnings.
  systems: vec4f,
  // Scale reflected light from the paint before atmospheric attenuation.
  paint_light: vec4f,
}

@group(1) @binding(0) var<storage, read> jets: array<Jet>;
@group(1) @binding(1) var<storage, read> parts: array<mat3x4f>;
@group(1) @binding(2) var sun_map: texture_depth_2d;
@group(1) @binding(3) var sun_compare: sampler_comparison;
// What the cockpit displays show, laid out as in SCREEN_RECTS.
@group(1) @binding(4) var screens: texture_2d<f32>;

@group(2) @binding(0) var color_map: texture_2d<f32>;
@group(2) @binding(1) var detail_map: texture_2d<f32>;
@group(2) @binding(2) var skin: sampler;

// Set for machines with power to spare.
override RICH: bool = false;
// Whose cockpit this program draws, or none: everything seen from outside. What only the others need is left out of it
// altogether, because a cockpit fills half the picture and is drawn at its full size. Keep in step with `seat` in
// jets/pipelines.rs.
override WHOSE: u32 = 0u;
const FROM_OUTSIDE = 0u;
const IN_JET = 1u;
const IN_GUNSHIP = 2u;
const IN_HERON = 3u;
const IN_CUB = 4u;
const IN_CAB = 5u;

struct Corner {
  @location(0) pos: vec3f,
  @location(1) owner: vec4u,
  @location(2) normal: vec4f,
  @location(3) tangent: vec4f,
  @location(4) uv: vec2f,
  // Daylight worked out beforehand, in the axes of the part: where outside is and how much of it is seen; and what comes
  // off everything around, as its average and its lean. See daylight.rs.
  @location(5) seen: vec4f,
  @location(6) second: vec4f,
}

struct Lit {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) normal: vec3f,
  @location(2) tangent: vec4f,
  @location(3) uv: vec2f,
  @location(4) sun_at: vec3f,
  @location(5) @interpolate(flat) jet: u32,
  @location(6) @interpolate(flat) material: u32,
  @location(7) @interpolate(flat) screen: u32,
  // Sunlight before the jet's own shadow. The shadow of a cloud is far wider than a triangle, so
  // finding it once a corner is enough and saves two texture reads a pixel.
  @location(8) sun: vec3f,
  // How much of the sky a corner sees, for models that say.
  @location(9) sky: f32,
  // The way to the middle of what is seen of outside, and how much of it is seen. Nought in w: nobody has worked it out.
  @location(10) seen: vec4f,
  // What arrives second-hand, of the sky and the sun of this moment.
  @location(11) second: vec3f,
  // How bright the open sky over the aircraft is, the same for all of it.
  @location(12) @interpolate(flat) day_sky: f32,
  // What outside sends in, for machines without power to spare: the sky changes little across one triangle of a cockpit.
  @location(13) outside: vec3f,
}

@vertex fn vs(c: Corner, @builtin(instance_index) i: u32) -> Lit {
  let part = parts[jets[i].first_part + c.owner.x];
  let body = vec4f(c.pos, 1.0) * part;
  let normal = normalize(c.normal.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz) + vec3f(0.0, 1e-9, 0.0));
  let tangent = c.tangent.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz);
  let world = jets[i].world;
  let turn = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz);
  var out: Lit;
  out.clip = jets[i].clip * vec4f(body, 1.0);
  out.p = vec4f(body, 1.0) * world;
  out.normal = normal * turn;
  out.tangent = vec4f(tangent * turn, c.normal.w);
  out.uv = c.uv;
  out.sun_at = vec4f(body + normal * jets[i].lift, 1.0) * jets[i].sun_view;
  out.jet = i;
  out.material = c.owner.y;
  out.screen = c.owner.z;
  out.sun = sun_light(out.p);
  out.sky = 1.0 - f32(c.owner.w) / 255.0;
  out.seen = vec4f(c.seen.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz) * turn, c.seen.w);
  out.day_sky = dot(sky_light(jets[i].up.xyz), vec3f(0.25, 0.50, 0.25));
  out.second = vec3f(0.0);
  out.outside = vec3f(0.0);
  if (c.seen.w > 0.0) {
    if (!RICH) { out.outside = sky_light(normalize(out.seen.xyz + out.normal * 1e-3)) * c.seen.w; }
    // Kept as roots, so that deep shade has steps enough.
    let share = c.second * abs(c.second) * 0.25;
    let lean = share.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz) * turn;
    let steep = length(lean);
    let way = lean / max(steep, 1e-5);
    let near = sky_light(way);
    let far = sky_light(-way);
    out.second = max(2.0 * share.w * (near + far) + steep * (near - far), vec3f(0.0)) + out.sun * max(share.w + dot(lean, frame.sun.xyz), 0.0);
  }
  return out;
}

// What a surface faces n at a place that sees only part of outside gets from there. `flat_n` is the surface without its small
// relief, which still shows in the shade: what leans toward the opening is lighter.
fn from_outside(seen: vec4f, at_corners: vec3f, n: vec3f, flat_n: vec3f) -> vec3f {
  let way = normalize(seen.xyz + flat_n * 1e-3);
  let relief = clamp((0.35 + 0.65 * dot(n, way)) / max(0.35 + 0.65 * dot(flat_n, way), 0.15), 0.35, 1.8);
  if (!RICH) { return at_corners * relief; }
  return sky_light(normalize(way + (n - flat_n))) * seen.w * relief;
}

// A picture made for the sky shows the inside of an aircraft nearly black, and a pilot does not see it so: eyes open up for
// what lies in the shade and leave bright things alone. `outside` is what a white card gives under the same sky, so this
// holds at any hour. (judgement: a middle grey panel in the shade comes out about as it does in good photographs)
fn eye_for_inside(light: vec3f, outside: f32) -> f32 {
  let share = dot(light, vec3f(0.2126, 0.7152, 0.0722)) / max(outside, 1e-3);
  return 1.0 + 4.4 * smoothstep(0.02, 0.20, outside) / (1.0 + share / 0.06);
}

// How much of what a surface mirrors is outside. What is seen of outside is taken for a round opening, and so is the spread of
// the mirror image (after Jimenez and others, "Practical Realtime Strategies for Accurate Indirect Occlusion").
fn mirrors_outside(seen: vec4f, back: vec3f, rough: f32) -> f32 {
  let opening_cos = sqrt(saturate(1.0 - seen.w));
  let spread_cos = exp2(-3.32 * rough * rough);
  let opening = acos(opening_cos);
  let spread = acos(spread_cos);
  let apart = acos(clamp(dot(normalize(seen.xyz + back * 1e-3), back), -1.0, 1.0));
  let least = abs(opening - spread);
  let share = 1.0 - smoothstep(0.0, 1.0, saturate((apart - least) / max(opening + spread - least, 1e-3)));
  return share * saturate((1.0 - opening_cos) / max(1.0 - spread_cos, 1e-3));
}

// Jets beyond the last shadow map get about the light one with a map would show on average.
const NO_MAP = 0.75;

// 1 where the sun reaches, 0 in the jet's own shadow.
fn sun_reaches(at: vec3f, rect: vec4f) -> f32 {
  if (rect.z == 0.0) { return NO_MAP; }
  let inside = all(abs(at.xy) < vec2f(1.0));
  let uv = rect.xy + rect.zw * (at.xy * vec2f(0.5, -0.5) + 0.5);
  let texel = 1.0 / vec2f(textureDimensions(sun_map));
  var lit = 0.0;
  if (RICH) {
    // Five texels across, with the weights of a tent, from nine filtered reads.
    for (var y = -1; y <= 1; y++) {
      for (var x = -1; x <= 1; x++) {
        let k = vec2f(f32(x), f32(y));
        let weight = (2.0 - abs(k.x)) * (2.0 - abs(k.y)) / 16.0;
        lit += weight * textureSampleCompareLevel(sun_map, sun_compare, uv + k * 1.5 * texel, at.z);
      }
    }
  } else {
    for (var i = 0; i < 4; i++) {
      let k = vec2f(f32(i & 1), f32(i >> 1)) - 0.5;
      lit += 0.25 * textureSampleCompareLevel(sun_map, sun_compare, uv + k * texel, at.z);
    }
  }
  return select(1.0, lit, inside);
}

const FLAKE = vec3f(0.92, 0.82, 0.70);
const FLAME_COLOR = vec3f(1.0, 0.42, 0.16);

// Light from the two flames on the tail and the back of the wings.
fn flame_light(p: vec3f, n: vec3f, jet: u32) -> vec3f {
  var sum = 0.0;
  for (var k = 0; k < 2; k++) {
    let flame = jets[jet].flame[k];
    // A long flame lights things like a lamp a little way behind the nozzle.
    let to = flame.xyz + jets[jet].exhaust.xyz * 1.6 - p;
    let far = dot(to, to);
    sum += flame.w * saturate(dot(n, to) / sqrt(far) * 0.8 + 0.2) / (far + 0.6);
  }
  return FLAME_COLOR * sum * 9.0;
}

// The inside of a nozzle: nearly black when the engine idles, dull red at full power, and bright
// orange once the afterburner is lit.
fn hot_metal(heat: f32) -> vec3f {
  let h = heat * heat;
  return vec3f(5.0, 1.45, 0.28) * h * h + vec3f(0.30, 0.04, 0.01) * h;
}

// The sun's gleam, held to about a quarter of the light of white in the sun. A brighter one shows as a flat
// white wing, and its edge as stairs, because even one of a pixel's four samples is then enough to
// make it white.
fn gleam(shone: vec3f) -> vec3f {
  return shone / (1.0 + max(shone.r, max(shone.g, shone.b)) / 0.25);
}

@fragment fn fs_solid(in: Lit) -> @location(0) vec4f { return painted(in); }

// What the wheels and the rotor throw up on a working helicopter: thick along the belly and behind the wheels, in
// specks higher up, and washed thin again by the rain. 0 for everything else.
fn muddy(in: Lit) -> f32 {
  let much = jets[in.jet].up.w;
  if (much <= 0.0 || in.material != SKIN) { return 0.0; }
  let world = jets[in.jet].world;
  let at = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz) * (in.p - vec3f(world[0].w, world[1].w, world[2].w));
  let blots = roll(at * vec3f(1.7, 2.6, 1.3) + vec3f(64.0, 0.0, 0.0), 128) * 0.6 + roll(at * vec3f(6.0, 9.0, 4.5) + vec3f(256.0, 0.0, 0.0), 512) * 0.4;
  let specks = roll(at * 24.0 + vec3f(1024.0, 0.0, 0.0), 2048);
  // Metres above the wheels, more or less.
  let high = at.y + 1.25;
  let caked = smoothstep(0.42, 0.62, blots + 0.32 - 0.70 * high + 0.10 * smoothstep(1.0, -1.5, at.z));
  let thrown = smoothstep(0.80, 0.88, specks + 0.16 * blots - 0.16 * max(high - 0.5, 0.0));
  // Specks smaller than a pixel would only shimmer.
  return much * max(0.75 * caked, 0.6 * thrown * smoothstep(55.0, 22.0, length(in.p)));
}

// Aircraft share the cars' dipped beams. Light reflected off the apron
// reaches the belly above the cut-off, fading with height above the lamps.
fn apron_beam(p: vec3f, n: vec3f, lamp: vec4f, turn: vec4f) -> f32 {
  if (lamp.w == 0.0) { return 0.0; }
  let v = lamp.xyz - p;
  let distance2 = dot(v,v);
  if (distance2 > 11000.0) { return 0.0; }
  let facing = saturate(dot(n,v) * inverseSqrt(max(distance2,0.01)));
  let direct = dipped(p,lamp,turn) * facing;
  let bounce = 0.13 * saturate(0.45 - n.y) * (1.0 - smoothstep(0.0,5.5,abs(v.y)));
  if (bounce <= 0.0) { return direct; }
  return direct + bounce * dipped(vec3f(p.x,lamp.y-0.7,p.z),lamp,turn);
}

// Fighter and trainer: by day their own shadows keep the depth, at night a soft emerald flood.
fn fighter_fill(paint: vec3f, hollow: f32, inboard: vec3f, known: bool, daylight: f32) -> vec3f {
  let day_fill = paint * (vec3f(0.15, 0.165, 0.18) * hollow + vec3f(0.036, 0.040, 0.046));
  // The flood hangs under the coaming: it reaches the panel and the consoles, and hardly the frame. White paint
  // would otherwise shine brighter than any dial.
  let from_flood = inboard - vec3f(0.0, -0.36, 0.56);
  let reach = 1.0 / (1.0 + 7.0 * dot(from_flood, from_flood));
  let dim = min(paint, vec3f(0.11)) + 0.10 * paint;
  let night_flood = dim * (vec3f(0.011, 0.024, 0.016) * reach + vec3f(0.0008, 0.0011, 0.0014)) * (0.35 + 0.65 * hollow);
  return mix(night_flood, select(day_fill, vec3f(0.0), known), daylight);
}

// The fighter's or the trainer's cockpit where it is drawn once more afterwards, at the size of the display (see
// finish/deck.rs). Nothing shows of this one but its outline and how bright it is to the eye, so it is matt and has no pictures on
// its screens.
@fragment fn fs_under(in: Lit) -> @location(0) vec4f {
  let paint = textureSample(color_map, skin, in.uv);
  let detail = textureSample(detail_map, skin, in.uv);
  let n = normalize(in.normal);
  let hollow = detail.z * in.sky;
  let known = in.seen.w > 0.0;
  let daylight = smoothstep(0.02, 0.26, in.day_sky);
  let facing = dot(n, frame.sun.xyz);
  var sun = vec3f(0.0);
  if (facing > 0.0) { sun = in.sun * sun_reaches(in.sun_at, jets[in.jet].sun_rect) * facing; }
  let around = select(sky_light(n) * hollow, (in.outside + in.second) * detail.z, known);
  // Metal has no colour of its own, and hands on about as much as paint of its brightness would.
  var light = select(paint.rgb, vec3f(0.01), in.material == SCREEN) * (sun * (1.0 - detail.w) + around);
  let inboard = mat3x3f(jets[in.jet].world[0].xyz, jets[in.jet].world[1].xyz, jets[in.jet].world[2].xyz) * in.p;
  light = max(light, fighter_fill(paint.rgb, hollow, inboard, known, daylight)) * jets[in.jet].outdoors;
  if (known && in.material != SCREEN) { light *= eye_for_inside(light, in.day_sky); }
  return vec4f(through_snow(light, in.p), 1.0);
}

// A dusting of winter snow settled on the upper painted faces of a parked helicopter on the apron.
// Never falls on glass (drawn in glass.wgsl), blades (PLAIN material), or in flight (air.z == 0).
fn apron_snow_dusting(in: Lit, n: vec3f) -> f32 {
  let parked = jets[in.jet].air.z;
  let winter = saturate(frame.white.z);
  if (parked <= 0.001 || winter <= 0.001 || in.material != SKIN) { return 0.0; }
  let up_face = smoothstep(0.46, 0.88, dot(n, jets[in.jet].up.xyz));
  if (up_face <= 0.001) { return 0.0; }
  let world = jets[in.jet].world;
  let at = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz) * (in.p - vec3f(world[0].w, world[1].w, world[2].w));
  // Never dust interior cockpit bulkheads or sills inside the enclosed canopy glass!
  if (abs(at.x) < 0.58 && at.y > -0.25 && at.y < 1.14 && at.z > 0.55 && at.z < 4.18) { return 0.0; }
  let broad = roll(at * vec3f(1.8, 1.8, 1.5) + vec3f(37.0, 11.0, 19.0), 256);
  let mid = roll(at * vec3f(6.5, 6.0, 5.5) + vec3f(13.0, 47.0, 71.0), 512);
  let fine = roll(at * vec3f(18.0, 18.0, 16.0) + vec3f(91.0, 5.0, 29.0), 1024);
  let drift = 0.50 * broad + 0.30 * mid + 0.20 * fine;
  let cover = 0.16 + 0.84 * smoothstep(0.26, 0.82, drift);
  return parked * winter * up_face * cover * 0.58;
}

fn painted(in: Lit) -> vec4f {
  let panel_pixel = max(fwidth(in.uv.x), fwidth(in.uv.y));
  var paint = textureSample(color_map, skin, in.uv);
  var detail = textureSample(detail_map, skin, in.uv);
  if (in.material == SCREEN) {
    // Plain dark glass: its texture positions belong to the picture it shows.
    paint = vec4f(0.01, 0.01, 0.012, 0.22);
    detail = vec4f(0.5, 0.5, 1.0, 0.0);
  }
  var mud = 0.0;
  if (WHOSE == FROM_OUTSIDE) { mud = muddy(in); }
  paint = mix(paint, vec4f(0.100, 0.076, 0.052, 0.93), mud);
  detail.w *= 1.0 - mud;
  let facing = normalize(in.normal);
  let bump = detail.xy * 2.0 - 1.0;
  let across = cross(in.normal, in.tangent.xyz) * in.tangent.w;
  let n = normalize(in.tangent.xyz * bump.x + across * bump.y + facing * sqrt(max(1.0 - dot(bump, bump), 0.02)));
  var frost = 0.0;
  if (WHOSE == FROM_OUTSIDE) {
    frost = apron_snow_dusting(in, n);
    if (frost > 0.001) {
      paint = mix(paint, vec4f(0.84, 0.88, 0.94, 0.88), frost);
      detail.w *= 1.0 - frost;
    }
  }
  let rough = select(steady(clamp(paint.a, 0.06, 1.0), dpdx(facing), dpdy(facing)), 0.06, in.material == VISOR);
  let hollow = detail.z * in.sky;
  // In the fighter: mirrors above the eye, and below it the glass the projector looks up through.
  let polished = WHOSE != FROM_OUTSIDE && in.material == VISOR && jets[in.jet].outdoors == 0.86;
  let lens = polished && dot(in.p, jets[in.jet].up.xyz) < 0.0;
  let metal = select(select(detail.w, 0.72, polished), 0.0, lens);

  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let coat = jets[in.jet].coat;
  let flakes = select(0.0, coat.z, WHOSE == FROM_OUTSIDE && in.material == SKIN);
  // The Raptor's flat panels pick up a cool sky at grazing angles. Retain the painted
  // value changes between panels and let the roughness map break up the satin highlight.
  if (WHOSE == FROM_OUTSIDE && flakes > 0.0) {
    let edge = (1.0 - nv) * (1.0 - nv);
    let sky = saturate(n.y * 0.5 + 0.5);
    let tint = mix(vec3f(0.92, 0.99, 1.06), vec3f(0.79, 0.94, 1.18), sky);
    paint = vec4f(paint.rgb * tint * (1.0 + 0.32 * edge), paint.a);
  }
  // Flakes are warmer than the paint they lie in.
  var f0 = mix(mix(vec3f(0.04), paint.rgb, metal), paint.rgb * FLAKE, flakes);
  if (polished) { f0 = select(vec3f(0.55, 0.60, 0.64), vec3f(0.004, 0.012, 0.009), lens); }
  let matt = paint.rgb * (1.0 - metal);

  // What is turned from the sun gets none, whatever its shadow map says.
  var sun = vec3f(0.0);
  if (dot(n, frame.sun.xyz) > 0.0) { sun = in.sun * sun_reaches(in.sun_at, jets[in.jet].sun_rect); }
  // Inside a cockpit, and only where its painted-in shade is deep, what light there is has come off warm trim.
  // In the open nothing changes; each aircraft's own floor of light follows further down.
  let warm_shade = mix(vec3f(1.16, 1.01, 0.84), vec3f(1.0), hollow) * (0.16 + 0.84 * hollow);
  let known = in.seen.w > 0.0;
  var ambient_sky: vec3f;
  if (known) {
    ambient_sky = (from_outside(in.seen, in.outside, n, facing) + in.second) * detail.z;
  } else {
    ambient_sky = sky_light(n) * select(vec3f(hollow), warm_shade, jets[in.jet].outdoors < 0.9);
  }
  // Flakes lie at many angles, so light from all round finds some that send it on, as matt paint
  // would, though most of it goes into what they mirror. Sunlight comes one way only, and they mirror
  // it all. Direct sunlight is never weakened by sky occlusion.
  var light = matt * (sun * saturate(dot(n, frame.sun.xyz)) * (1.0 - flakes) + ambient_sky * (1.0 - 0.8 * flakes));
  // Keep sun glints distinct as the surrounding paint falls into shade.
  var specular = vec3f(0.0);
  if (sun.g > 0.0) { specular = gleam(shine(n, v, frame.sun.xyz, rough, f0)) * sun; }

  let back = reflect(-v, n);
  // Creases hide the sky from reflections too, and more so from blurred ones.
  let open = saturate(pow(nv + hollow, exp2(-16.0 * rough - 1.0)) - 1.0 + hollow);
  if (WHOSE == FROM_OUTSIDE && in.material == SKIN) {
    // One look at the sky serves both layers: blurred a little for the smooth outer one, and further
    // for the paint under it.
    let finish = coat.y + flakes * (rough - 0.5) * 0.32;
    let smooth_layer = steady(clamp(finish, 0.12, 0.8), dpdx(facing), dpdy(facing));
    let glossy = sky_mirror(back, smooth_layer);
    let over = sheen(vec3f(coat.x), smooth_layer, nv);
    light += mix(glossy, sky_light(back), rough) * sheen(f0, rough, nv) * open;
    // What the outer layer turns back never reaches the paint.
    light = light * (1.0 - over) + glossy * over * open;
    specular = specular * (1.0 - over) + gleam(shine(n, v, frame.sun.xyz, smooth_layer, vec3f(coat.x))) * sun;
  } else {
    if (known) {
      // What is mirrored is either outside or the cockpit itself, which is about as bright as the light it hands on.
      let inside = in.second / max(1.0 - in.seen.w, 0.25);
      // The lens is coated so that it mirrors little: a seventh of what bare glass would.
      let film = select(vec3f(1.0), vec3f(0.13, 0.17, 0.11), lens);
      var image = inside;
      if (!RICH && rough > 0.58 && metal < 0.5) {
        // Matt paint mirrors a blur of all there is, which is what already falls on it.
        image = in.outside + in.second;
      } else {
        let outside = mirrors_outside(in.seen, back, rough);
        if (outside > 0.0) { image = mix(inside, sky_mirror(back, rough), outside); }
      }
      light += image * sheen(f0, rough, nv) * film * saturate(detail.z * 1.5);
    } else {
      light += sky_mirror(back, rough) * sheen(f0, rough, nv) * open;
    }
  }

  // The same night sky that lights the vehicles. Keep the instrument
  // panels and daytime flight path independent of the driving exposure.
  let night = driving_dark();
  if (WHOSE == FROM_OUTSIDE && night > 0.0 && in.material != SCREEN && jets[in.jet].outdoors == 1.0) {
    let direct = apron_beam(in.p,n,frame.headlights[0],frame.lamp_turns[0])
               + apron_beam(in.p,n,frame.headlights[1],frame.lamp_turns[1]);
    let sky = vec3f(0.018,0.032,0.063) * (0.64 + 0.36*n.y);
    let reflection = vec3f(0.012,0.022,0.046) * saturate(0.5 + 0.5*back.y);
    light += night * ((matt + f0*0.28) * (sky * hollow + vec3f(0.86,0.76,0.61)*direct)
                    + reflection * sheen(f0,rough,nv) * open);
  }
  // Cockpit interior fill: in daylight, gentle sky bounce modulated by ambient occlusion keeps shadowed
  // panels legible without wiping out real frame/hood shadows; at dusk and night it fades down to a soft
  // instrument flood glow so nothing is pure black while the displays stay the brightest thing inside.
  let day_sky = in.day_sky;
  let daylight = smoothstep(0.02, 0.26, day_sky);
  let is_heron = WHOSE == IN_HERON;
  // The trainer's own canopy frame is drawn with its cockpit and lit as what it is: part of the outside.
  let within = WHOSE != FROM_OUTSIDE && jets[in.jet].outdoors == 0.86;
  if (within && in.material != SCREEN) {
    let day = smoothstep(-0.04, 0.14, frame.sun.y);
    // Right, up and ahead of the pilot's eye, whichever way the aircraft lies.
    let inboard = mat3x3f(jets[in.jet].world[0].xyz, jets[in.jet].world[1].xyz, jets[in.jet].world[2].xyz) * in.p;
    if (is_heron) {
      let sky_up = dot(sky_light(vec3f(0.0, 1.0, 0.0)), vec3f(0.2126, 0.7152, 0.0722));
      let bounce = paint.rgb * (0.04 + 0.11 * hollow) * clamp(sky_up, 0.004, 1.5);
      // The rescue helicopter: strongest near the front instruments, very quiet on pillars and walls.
      let near_panel = smoothstep(0.15, 0.65, inboard.z) * (1.0 - smoothstep(-0.35, 0.05, inboard.y));
      let night_ambient = paint.rgb * (vec3f(0.0018, 0.0022, 0.0026) + vec3f(0.0045, 0.0085, 0.0060) * near_panel)
                        * (0.45 + 0.55 * hollow) * (1.0 - day);
      light = select(max(light, bounce), light, known) + night_ambient;
    } else if (WHOSE == IN_GUNSHIP) {
      // The attack helicopter: quiet by night but for what its screens throw back and its lit lettering.
      let dark = 1.0 - day * (1.0 - night);
      let shade = 0.42 + 0.58 * hollow;
      let day_fill = vec3f(0.42, 0.46, 0.52) * shade;
      let moon = vec3f(0.012, 0.020, 0.036) * (0.45 + 0.55 * saturate(n.y * 0.5 + 0.5)) * hollow;
      let panel_glow = vec3f(0.010, 0.018, 0.014) * saturate(0.35 + 0.65 * hollow);
      light = max(light, paint.rgb * mix(select(day_fill, vec3f(0.0), known), moon + panel_glow, dark));
      if (dark > 0.01) {
        let world = jets[in.jet].world;
        let m = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz);
        let at = m * (in.p - vec3f(world[0].w, world[1].w, world[2].w));
        let nb = normalize(m * n);
        let vb = normalize(m * v);
        let rear = at.z < 1.04;
        let s_fwd = normalize(select(vec3f(0.0, 0.24, -0.97), vec3f(0.0, 0.21, -0.978), rear));
        var s_pos = array<vec3f, 3>(
          select(vec3f(0.0, -0.850, 2.055), vec3f(-0.228, -0.453, 0.725), rear),
          select(vec3f(-0.268, -0.891, 2.165), vec3f(0.228, -0.453, 0.725), rear),
          select(vec3f(0.268, -0.891, 2.165), vec3f(0.0, -0.300, 0.690), rear),
        );
        var s_col = array<vec3f, 3>(
          select(vec3f(0.18, 1.05, 0.38), vec3f(0.14, 0.78, 0.56), rear),
          select(vec3f(0.16, 0.86, 0.34), vec3f(0.20, 0.84, 0.36), rear),
          select(vec3f(0.18, 0.80, 0.42), vec3f(0.16, 0.96, 0.34), rear),
        );
        var s_pow = array<f32, 3>(
          select(0.052, 0.070, rear),
          select(0.048, 0.070, rear),
          select(0.048, 0.062, rear),
        );
        var bounce = vec3f(0.0);
        for (var k = 0; k < 3; k++) {
          let to_s = s_pos[k] - at;
          let d2 = dot(to_s, to_s);
          let dist = sqrt(max(d2, 0.0009));
          let l_dir = to_s / dist;
          let cone = smoothstep(-0.34, 0.34, dot(-l_dir, s_fwd));
          let ndl = saturate(dot(nb, l_dir) * 0.80 + 0.20);
          let fade = smoothstep(0.92, 0.26, dist);
          let atten = s_pow[k] * cone * fade / (d2 * 6.8 + 0.022);
          // Subtle grazing floor so matte dark rolled lips & gloves catch soft phosphor sheen near screens
          let diff = (matt + vec3f(0.015)) * ndl;
          let spec = shine(nb, vb, l_dir, rough, f0) * 0.55 * saturate(dot(nb, l_dir) + 0.15);
          bounce += (diff + spec) * s_col[k] * atten;
        }
        light += bounce * dark * (0.45 + 0.55 * hollow);

        // Faint green NVG-compatible backlighting on Band 2 instrument/console plate lettering only.
        if (in.uv.y > 0.128 && in.uv.y < 0.74 && metal < 0.25) {
          let ink = smoothstep(0.12, 0.42, min(paint.r, min(paint.g, paint.b)));
          let led = smoothstep(0.14, 0.40, paint.g - paint.r * 0.75);
          let warn_r = smoothstep(0.16, 0.36, paint.r - max(paint.g, paint.b) * 1.45);
          light += dark * (vec3f(0.036, 0.25, 0.088) * ink
                         + vec3f(0.050, 0.44, 0.140) * led
                         + vec3f(0.240, 0.024, 0.010) * warn_r);
        }
      }
      // Short warm muzzle flash from the chin gun below and ahead, flickering with each round.
      let muzzle_flash = jets[in.jet].exhaust.w;
      if (muzzle_flash > 0.005) {
        let world = jets[in.jet].world;
        let m = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz);
        let at = m * (in.p - vec3f(world[0].w, world[1].w, world[2].w));
        let nb = normalize(m * n);
        let vb = normalize(m * v);
        let to_f = vec3f(0.0, 0.12, 3.85) - at;
        let d2 = dot(to_f, to_f);
        let dist = sqrt(max(d2, 0.04));
        let l_dir = to_f / dist;
        let ndl = saturate(dot(nb, l_dir) * 0.72 + 0.28);
        let atten = muzzle_flash * (0.52 + 0.48 * hollow) / (0.30 + d2 * 0.16);
        // By day the sky is far brighter than a flash below the nose; and ten flashes a second over the whole picture
        // would hurt the eyes.
        let flash_col = vec3f(3.0, 1.35, 0.34) * mix(0.22, 0.03, daylight);
        let diff = (matt + vec3f(0.035)) * ndl;
        let spec = shine(nb, vb, l_dir, rough, f0) * 0.85 * saturate(dot(nb, l_dir) + 0.20);
        light += (diff + spec) * flash_col * atten;
      }
    } else {
      light = max(light, fighter_fill(paint.rgb, hollow, inboard, known, daylight));
    }
  }
  light *= jets[in.jet].outdoors;
  if (known && in.material != SCREEN) { light *= eye_for_inside(light, day_sky); }

  if (WHOSE == IN_CUB) {
    // The bush plane's dials are lit from behind, and a little of that finds its way round the cabin.
    let seat = mat3x3f(jets[in.jet].world[0].xyz, jets[in.jet].world[1].xyz, jets[in.jet].world[2].xyz) * in.p;
    let away = seat - vec3f(0.0, -0.30, 0.55);
    light += paint.rgb * vec3f(0.020, 0.0115, 0.0052) * (1.0 - daylight) * (0.35 + 0.65 * hollow) / (1.0 + 5.0 * dot(away, away));
  }

  if (WHOSE == IN_CAB) {
    // At night the lamps behind the dials light the brow, the wheel and the column, and the snow outside the rest.
    let seat = mat3x3f(jets[in.jet].world[0].xyz, jets[in.jet].world[1].xyz, jets[in.jet].world[2].xyz) * in.p;
    let from_dials = seat - vec3f(0.0, -0.31, 0.70);
    let spill = 1.0 / (1.0 + 14.0 * dot(from_dials, from_dials));
    light += (paint.rgb + vec3f(0.012)) * driving_dark() * (0.30 + 0.70 * hollow)
           * (vec3f(0.170, 0.096, 0.040) * spill + vec3f(0.030, 0.036, 0.050) * (0.6 + 0.4 * n.y));
  }

  if (WHOSE == FROM_OUTSIDE) { light += (matt + f0 * 0.5) * flame_light(in.p, n, in.jet); }
  if (WHOSE == IN_JET && within
      && (in.material == LIGHT_RED || in.material == LIGHT_GREEN || in.material == LIGHT_WHITE)) {
    // In the fighter and the trainer: warning lenses, the green rim of the head-up glass, and AoA indexers.
    let lamp = select(select(vec3f(1.3, 0.10, 0.05), vec3f(0.06, 1.15, 0.36), in.material == LIGHT_GREEN),
                      vec3f(1.0, 0.90, 0.58), in.material == LIGHT_WHITE);
    light += lamp * mix(0.14, 0.48, daylight);
  }
  // Attack helicopter: live mechanical standby horizon, airspeed, altimeter, wet compass, and eyebrow warning lamps.
  if (WHOSE == IN_GUNSHIP && in.material == PLAIN) {
    let px = in.uv * 2048.0;
    let gun_pwr = jets[in.jet].systems.y >= 0.05;
    let dial_gain = mix(select(0.06, 0.34, gun_pwr), 0.95, daylight);
    if (px.y >= 272.0 && px.y <= 448.0 && px.x >= 16.0 && px.x <= 684.0) {
      let dp = panel_pixel * (2048.0 / 88.0);
      if (px.x <= 192.0) {
        let p = (px - vec2f(104.0, 360.0)) / 88.0;
        if (length(p) < 0.94) {
          light = gunship_standby_att(p, jets[in.jet].instruments.y, jets[in.jet].instruments.z, gun_pwr, dp) * dial_gain;
        }
      } else if (px.x >= 208.0 && px.x <= 384.0) {
        let p = (px - vec2f(296.0, 360.0)) / 88.0;
        if (length(p) < 0.94) {
          light = gunship_standby_ias(p, jets[in.jet].readings.x, dp) * dial_gain;
        }
      } else if (px.x >= 400.0 && px.x <= 576.0) {
        let p = (px - vec2f(488.0, 360.0)) / 88.0;
        if (length(p) < 0.94) {
          light = gunship_standby_alt(p, jets[in.jet].approach.z, dp) * dial_gain;
        }
      } else if (px.x >= 592.0 && px.x <= 684.0 && px.y <= 328.0) {
        let cuv = (px - vec2f(592.0, 272.0)) / vec2f(92.0, 56.0);
        light = gunship_standby_compass(cuv, jets[in.jet].readings.z, panel_pixel * 2048.0 / 56.0) * dial_gain;
      }
    } else if (px.x >= 704.0 && px.x <= 1224.0 && px.y >= 272.0 && px.y <= 384.0) {
      // Eyebrow Master Warn / Master Caut / Engine & APU Fire backing: dark until their own fault is real.
      let lx = px.x - 704.0;
      let ly = px.y - 272.0;
      let mask = u32(jets[in.jet].systems.w + 0.5);
      var bit = 99u;
      var col = vec3f(1.3, 0.14, 0.06);
      if (lx >= 12.0 && lx <= 152.0 && ly >= 10.0 && ly <= 52.0) {
        bit = 0u;
      } else if (lx >= 12.0 && lx <= 152.0 && ly >= 60.0 && ly <= 102.0) {
        bit = 1u;
        col = vec3f(1.25, 0.72, 0.06);
      } else if (lx >= 193.0 && lx <= 277.0 && ly >= 23.0 && ly <= 79.0) {
        bit = 2u;
      } else if (lx >= 298.0 && lx <= 382.0 && ly >= 23.0 && ly <= 79.0) {
        bit = 3u;
      } else if (lx >= 403.0 && lx <= 487.0 && ly >= 23.0 && ly <= 79.0) {
        bit = 4u;
      }
      if (bit < 5u) {
        let on = ((mask >> bit) & 1u) != 0u;
        if (on) {
          let ink = smoothstep(0.06, 0.34, max(paint.r, max(paint.g, paint.b)));
          light = mix(col * 0.22, col * 1.05, ink) * mix(0.08, 0.80, daylight);
        } else {
          let luma = dot(light, vec3f(0.22, 0.52, 0.14));
          light = mix(vec3f(luma), light, 0.24) * 0.20;
        }
      }
    } else if (!gun_pwr && px.x >= 16.0 && px.x <= 272.0 && px.y >= 464.0 && px.y <= 518.0) {
      // Keyboard waypoint LED strip turns off when unpowered.
      light = vec3f(dot(light, vec3f(0.04, 0.04, 0.04)));
    } else if (px.x >= 1280.0 && px.x <= 1536.0 && px.y >= 128.0 && px.y <= 256.0) {
      // 3D red fire T-handles on the left eyebrow (rear pilot & front gunner cockpits): dark until fire.
      let w = jets[in.jet].world;
      let at = mat3x3f(w[0].xyz, w[1].xyz, w[2].xyz) * (in.p - vec3f(w[0].w, w[1].w, w[2].w));
      let mask = u32(jets[in.jet].systems.w + 0.5);
      var fbit = 99u;
      if (at.y >= -0.318 && at.y <= -0.278 && at.z >= 0.665 && at.z <= 0.700) {
        if (at.x >= -0.302 && at.x <= -0.258) { fbit = 2u; }
        else if (at.x >= -0.250 && at.x <= -0.206) { fbit = 3u; }
        else if (at.x >= -0.198 && at.x <= -0.153) { fbit = 4u; }
      } else if (at.y >= -0.776 && at.y <= -0.738 && at.z >= 2.090 && at.z <= 2.125) {
        if (at.x >= -0.272 && at.x <= -0.230) { fbit = 2u; }
        else if (at.x >= -0.224 && at.x <= -0.184) { fbit = 3u; }
        else if (at.x >= -0.178 && at.x <= -0.136) { fbit = 4u; }
      }
      if (fbit < 5u) {
        let on = ((mask >> fbit) & 1u) != 0u;
        if (on) {
          light += vec3f(1.40, 0.12, 0.05) * mix(0.08, 0.78, daylight);
        } else {
          let luma = dot(light, vec3f(0.18, 0.50, 0.12));
          light = mix(vec3f(luma), light, 0.22) * 0.16;
        }
      }
    }
  }
  // Trainer: three green landing gear circles and 12 caution annunciators on the main panel. They are found by where they
  // stand on its face, 1700 to the metre, so that its picture can be laid out afresh without putting them out.
  if (WHOSE == IN_JET && jets[in.jet].paint_light.w == 7.0 && in.material == PLAIN) {
    let w = jets[in.jet].world;
    let at = mat3x3f(w[0].xyz, w[1].xyz, w[2].xyz) * (in.p - vec3f(w[0].w, w[1].w, w[2].w));
    let on_face = abs(dot(at, vec3f(0.0, -0.13917, 0.99027)) - 0.6212) < 0.002;
    let px = select(vec2f(0.0), vec2f(530.0 + 1700.0 * at.x, -374.85 - 1716.74 * at.y), on_face);
    if (px.x >= 62.0 && px.x <= 129.0 && px.y >= 374.0 && px.y <= 437.0) {
      let gear_on = jets[in.jet].systems.z > 0.5;
      let is_lens = paint.g > paint.r * 1.15;
      if (gear_on && is_lens) {
        light += vec3f(0.08, 1.15, 0.30) * mix(0.08, 0.58, daylight);
      } else if (!gear_on && is_lens) {
        let luma = dot(light, vec3f(0.22, 0.45, 0.15));
        light = mix(vec3f(luma), light, 0.15) * 0.18;
      }
    } else if (px.x >= 98.0 && px.x <= 961.0 && px.y >= 476.0 && px.y <= 578.0) {
      let col = u32(clamp(floor((px.x - 98.0) / 146.2), 0.0, 5.0));
      let lx = px.x - (98.0 + f32(col) * 146.2);
      let in_row0 = px.y >= 476.0 && px.y <= 522.0;
      let in_row1 = px.y >= 534.0 && px.y <= 578.0;
      if (lx >= 2.0 && lx <= 130.0 && (in_row0 || in_row1)) {
        let row = select(1u, 0u, in_row0);
        let idx = row * 6u + col;
        let mask = u32(jets[in.jet].systems.w + 0.5);
        if (((mask >> idx) & 1u) != 0u) {
          let glow = select(vec3f(1.25, 0.68, 0.06), vec3f(1.35, 0.14, 0.05), idx == 0u);
          let ink = smoothstep(0.03, 0.24, max(paint.r, max(paint.g, paint.b)));
          light = mix(glow * 0.26, glow * 1.05, ink) * mix(0.08, 0.82, daylight);
        }
      }
    }
  }
  // Bush plane: VHF radio display turns off when switched off on the ground (panel uses NOZZLE_HOT for post-lighting).
  if (WHOSE == IN_CUB && jets[in.jet].systems.y < 0.05 && (in.material == PLAIN || in.material == NOZZLE_HOT)) {
    let px = in.uv * 2048.0;
    if (px.x >= 394.0 && px.x <= 758.0 && px.y >= 1024.0 && px.y <= 1116.0) {
      light = vec3f(dot(light, vec3f(0.03, 0.03, 0.03)));
    }
  }
  // Rescue helicopter: fire T-handles flanking the eyebrow bar stay dark until fire, and pedestal radios turn off when unpowered.
  if (is_heron && in.material == PLAIN) {
    let eyebrow_mask = u32(jets[in.jet].systems.z + 0.5);
    let fire_on = ((eyebrow_mask >> 5u) & 1u) != 0u;
    let w = jets[in.jet].world;
    let seat_p = mat3x3f(w[0].xyz, w[1].xyz, w[2].xyz) * (in.p - vec3f(w[0].w, w[1].w, w[2].w));
    let on_fire_handle = abs(seat_p.y + 0.282) < 0.022 && seat_p.z > 0.525 && seat_p.z < 0.568
        && (abs(seat_p.x + 0.221) < 0.022 || abs(seat_p.x - 0.261) < 0.022
            || abs(seat_p.x + 1.481) < 0.022 || abs(seat_p.x + 0.999) < 0.022);
    if (on_fire_handle && paint.r > paint.g * 1.8) {
      if (fire_on) {
        light += vec3f(1.4, 0.12, 0.04) * mix(0.08, 0.72, daylight);
      } else {
        let luma = dot(light, vec3f(0.18, 0.50, 0.12));
        light = mix(vec3f(luma), light, 0.18) * 0.14;
      }
    }
    // The radios' plates: the flat top of the pedestal, and the part that slopes up to the panel.
    let plate = select(-0.60 + (seat_p.z + 0.62) * 0.04266, -0.56 + (seat_p.z - 0.32) * 0.115, seat_p.z > 0.32);
    if (jets[in.jet].systems.y < 0.05 && seat_p.x > -0.79 && seat_p.x < -0.43 && seat_p.z > -0.62 && seat_p.z < 0.58
        && abs(seat_p.y - plate) < 0.0015 && (paint.r > 0.10 || paint.g > 0.10)) {
      light = vec3f(dot(light, vec3f(0.04, 0.04, 0.04)));
    }
  }
  if (in.material == GEAR_HANDLE && jets[in.jet].motion.w < 0.0) {
    // Only the translucent ivory grip lights up, leaving the ribs and shaft dark.
    let translucent = smoothstep(0.45,0.65,paint.r);
    light = mix(light,vec3f(2.2,0.024,0.006)+specular,translucent);
  } else if (is_heron && (in.material == LIGHT_RED || in.material == LIGHT_GREEN || in.material == LIGHT_WHITE)) {
    let day_factor = smoothstep(-0.04, 0.14, frame.sun.y);
    // Lamps are found by where they stand, so that the cockpit's picture can be laid out afresh without mixing them up.
    let w = jets[in.jet].world;
    let at = mat3x3f(w[0].xyz, w[1].xyz, w[2].xyz) * (in.p - vec3f(w[0].w, w[1].w, w[2].w));
    // A lit lamp shines through its letters; the plate round them only glimmers. Of the paint, the letters alone have blue.
    let shine = mix(0.04, 1.0, smoothstep(0.007, 0.024, paint.b));
    if (in.material == LIGHT_RED) {
      // Eyebrow annunciator bar: 6 capsules (WARN, CAUT, ENG 1, ENG 2, RPM, FIRE), one bar before each pilot.
      let along = at.x + select(1.4466, 0.1866, at.x > -0.6);
      let idx = u32(clamp(floor(along / 0.06888), 0.0, 5.0));
      let mask = u32(jets[in.jet].systems.z + 0.5);
      let on = ((mask >> idx) & 1u) != 0u;
      if (on) {
        let is_amber = idx == 1u || idx == 4u;
        let glow = select(vec3f(1.45, 0.14, 0.05), vec3f(1.35, 0.76, 0.06), is_amber);
        light = light * 0.35 + glow * (shine * mix(0.03, 0.72, day_factor));
      } else {
        let luma = dot(light, vec3f(0.30, 0.59, 0.11));
        light = mix(vec3f(luma), light, 0.25) * 0.22;
      }
    } else if (in.material == LIGHT_GREEN) {
      // Caution / Advisory Panel (CAP): 4 cols x 6 rows between the pilots.
      let col = u32(clamp(floor((at.x + 0.9618) / 0.1159), 0.0, 3.0));
      let row = u32(clamp(floor((0.18656 - at.y - at.z) / 0.023099), 0.0, 5.0));
      let idx = row * 4u + col;
      let mask = u32(jets[in.jet].systems.w + 0.5);
      let on = ((mask >> idx) & 1u) != 0u;
      if (on) {
        let is_red = idx == 16u || idx == 17u || idx == 18u;
        let is_green = idx == 5u || idx == 6u || idx == 7u || idx == 9u || idx == 10u
                    || idx == 11u || idx == 12u || idx == 13u || idx == 22u;
        let glow = select(select(vec3f(1.25, 0.72, 0.06), vec3f(0.14, 1.05, 0.38), is_green),
                          vec3f(1.40, 0.14, 0.05), is_red);
        light = light * 0.35 + glow * (shine * mix(0.03, 0.72, day_factor));
      } else {
        let luma = dot(light, vec3f(0.30, 0.59, 0.11));
        light = mix(vec3f(luma), light, 0.18) * 0.28;
      }
    } else if (jets[in.jet].systems.y >= 0.05) {
      light += paint.rgb * vec3f(0.85, 0.92, 0.82) * mix(0.16, 0.28, day_factor);
    }
  } else if ((WHOSE == FROM_OUTSIDE || WHOSE == IN_CUB) && in.material == NOZZLE_HOT) {
    light += hot_metal(jets[in.jet].exhaust.w) * hollow;
  } else if (in.material == SCREEN) {
    // The texture runs down the screen, as pictures do. Dim displays gracefully at night so colors stay rich.
    let rects = SCREEN_RECTS;
    let rect = rects[select(min(in.screen, 5u), 1u, in.screen == 6u)];
    let screen_gain = mix(0.05, 1.0, smoothstep(0.0, 0.5, day_sky));
    // -2 is an unpowered fighter, -1 its map. Zero selects the shared texture.
    if (WHOSE != FROM_OUTSIDE && jets[in.jet].instruments.w != 0.0 && textureDimensions(screens, 0).x == 1u) {
      let display = flight_display(in.uv, in.screen, panel_pixel, jets[in.jet].world[1].xyz,
                              jets[in.jet].instruments, jets[in.jet].readings, jets[in.jet].air, jets[in.jet].approach,
                              jets[in.jet].motion, jets[in.jet].systems, jets[in.jet].paint_light);
      light += display * screen_gain;
    } else if (jets[in.jet].instruments.w != -2.0) {
      light += textureSampleLevel(screens, skin, rect.xy + rect.zw * in.uv, 0.0).rgb * (1.4 * screen_gain);
    }
  }
  if (WHOSE != FROM_OUTSIDE) { return vec4f(through_snow(light, in.p), 1.0); }
  return vec4f(through_near_air(light, in.p), 1.0);
}
