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

struct Corner {
  @location(0) pos: vec3f,
  @location(1) owner: vec4u,
  @location(2) normal: vec4f,
  @location(3) tangent: vec4f,
  @location(4) uv: vec2f,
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
  return out;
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

fn painted(in: Lit) -> vec4f {
  let panel_pixel = max(fwidth(in.uv.x), fwidth(in.uv.y));
  var paint = textureSample(color_map, skin, in.uv);
  var detail = textureSample(detail_map, skin, in.uv);
  if (in.material == SCREEN) {
    // Plain dark glass: its texture positions belong to the picture it shows.
    paint = vec4f(0.01, 0.01, 0.012, 0.22);
    detail = vec4f(0.5, 0.5, 1.0, 0.0);
  }
  let mud = muddy(in);
  paint = mix(paint, vec4f(0.100, 0.076, 0.052, 0.93), mud);
  detail.w *= 1.0 - mud;
  let facing = normalize(in.normal);
  let bump = detail.xy * 2.0 - 1.0;
  let across = cross(in.normal, in.tangent.xyz) * in.tangent.w;
  let n = normalize(in.tangent.xyz * bump.x + across * bump.y + facing * sqrt(max(1.0 - dot(bump, bump), 0.02)));
  let rough = steady(clamp(paint.a, 0.06, 1.0), dpdx(facing), dpdy(facing));
  let hollow = detail.z * in.sky;
  let metal = detail.w;

  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let coat = jets[in.jet].coat;
  let flakes = select(0.0, coat.z, in.material == SKIN);
  // The Raptor's flat panels pick up a cool sky at grazing angles. Retain the painted
  // value changes between panels and let the roughness map break up the satin highlight.
  if (flakes > 0.0) {
    let edge = (1.0 - nv) * (1.0 - nv);
    let sky = saturate(n.y * 0.5 + 0.5);
    let tint = mix(vec3f(0.92, 0.99, 1.06), vec3f(0.79, 0.94, 1.18), sky);
    paint = vec4f(paint.rgb * tint * (1.0 + 0.32 * edge), paint.a);
  }
  // Flakes are warmer than the paint they lie in.
  let f0 = mix(mix(vec3f(0.04), paint.rgb, metal), paint.rgb * FLAKE, flakes);
  let matt = paint.rgb * (1.0 - metal);

  let lit = sun_reaches(in.sun_at, jets[in.jet].sun_rect);
  let sun = in.sun * lit;
  // Flakes lie at many angles, so light from all round finds some that send it on, as matt paint
  // would, though most of it goes into what they mirror. Sunlight comes one way only, and they mirror
  // it all.
  var light = matt * (sun * saturate(dot(n, frame.sun.xyz)) * (1.0 - flakes) + sky_light(n) * hollow * (1.0 - 0.8 * flakes));
  // Keep sun glints distinct as the surrounding paint falls into shade.
  var specular = gleam(shine(n, v, frame.sun.xyz, rough, f0)) * sun;

  let back = reflect(-v, n);
  // Creases hide the sky from reflections too, and more so from blurred ones.
  let open = saturate(pow(nv + hollow, exp2(-16.0 * rough - 1.0)) - 1.0 + hollow);
  if (in.material == SKIN) {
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
    light += sky_mirror(back, rough) * sheen(f0, rough, nv) * open;
  }

  // The same night sky that lights the vehicles. Keep the instrument
  // panels and daytime flight path independent of the driving exposure.
  let night = driving_dark();
  if (night > 0.0 && in.material != SCREEN && jets[in.jet].outdoors == 1.0) {
    let direct = apron_beam(in.p,n,frame.headlights[0],frame.lamp_turns[0])
               + apron_beam(in.p,n,frame.headlights[1],frame.lamp_turns[1]);
    let sky = vec3f(0.018,0.032,0.063) * (0.64 + 0.36*n.y);
    let reflection = vec3f(0.012,0.022,0.046) * saturate(0.5 + 0.5*back.y);
    light += night * ((matt + f0*0.28) * (sky * hollow + vec3f(0.86,0.76,0.61)*direct)
                    + reflection * sheen(f0,rough,nv) * open);
  }
  // The instrument flood lights the panel even when the coaming
  // blocks the low sun. The cockpit pass has its own exposure.
  if (jets[in.jet].outdoors == 0.86 && in.material != SCREEN) {
    light = max(light, paint.rgb * vec3f(0.54, 0.58, 0.64));
  }
  light *= jets[in.jet].outdoors;

  light += (matt + f0 * 0.5) * flame_light(in.p, n, in.jet);
  if (in.material == GEAR_HANDLE && jets[in.jet].motion.w < 0.0) {
    // Only the translucent ivory grip lights up, leaving the ribs and shaft dark.
    let translucent = smoothstep(0.45,0.65,paint.r);
    light = mix(light,vec3f(2.2,0.024,0.006)+specular,translucent);
  } else if (in.material == NOZZLE_HOT) {
    light += hot_metal(jets[in.jet].exhaust.w) * hollow;
  } else if (in.material == SCREEN) {
    // The texture runs down the screen, as pictures do.
    let rects = SCREEN_RECTS;
    let rect = rects[select(min(in.screen, 5u), 1u, in.screen == 6u)];
    // -2 is an unpowered fighter, -1 its map. Zero selects the shared texture.
    if (jets[in.jet].instruments.w != 0.0 && textureDimensions(screens, 0).x == 1u) {
      light += flight_display(in.uv, in.screen, panel_pixel, jets[in.jet].world[1].xyz,
                              jets[in.jet].instruments, jets[in.jet].readings, jets[in.jet].air, jets[in.jet].approach,
                              jets[in.jet].motion, jets[in.jet].systems);
    } else if (jets[in.jet].instruments.w != -2.0) {
      light += textureSampleLevel(screens, skin, rect.xy + rect.zw * in.uv, 0.0).rgb * 1.4;
    }
  }
  return vec4f(through_near_air(light, in.p), 1.0);
}
