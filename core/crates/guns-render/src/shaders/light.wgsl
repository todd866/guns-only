// How light behaves, in one place, so that a jet, a tree and a hillside agree with each other and
// with the sky behind them. Positions are relative to the eye, in metres.
//
// THICK is put after every source by `Gpu::shader_in`. It is false in what draws a scene with neither a blanket of
// cloud nor deep snow, which is nearly all of them, and there none of the work for those is even compiled.
//
// Light is counted as the brightness of matt white in it, so a surface of colour c that faces n shows
//   c * (sun_light(p) * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n))
// and a formula that wants light per area multiplies by PI.

@group(0) @binding(2) var<uniform> clouds: Clouds;
@group(0) @binding(3) var smooth_clamp: sampler;
// Repeats sideways, where the field of clouds does.
@group(0) @binding(4) var tiled: sampler;
// Nine numbers for the light from all round, the brightness of the ground, and sunlight at the eye.
@group(0) @binding(5) var<uniform> ambient: array<vec4f, 11>;
@group(0) @binding(6) var transmittance: texture_2d<f32>;
@group(0) @binding(7) var sky_view: texture_2d<f32>;
@group(0) @binding(8) var air_volume: texture_3d<f32>;
@group(0) @binding(9) var cloud_shade: texture_3d<f32>;
@group(0) @binding(10) var cloud_layer: texture_2d<f32>;
@group(0) @binding(11) var cloud_reach: texture_2d<f32>;

// How far the blanket reaches above a point `h` metres up, and how much of it there is there on average, 0..1.
fn blanket_above(h: f32) -> f32 {
  return clouds.blanket.z * clamp(clouds.blanket.y - 110.0 - h, 0.0, clouds.blanket.y - clouds.blanket.x) * 0.6;
}

// Share of the sun's light that clouds let through to p.
fn cloud_shadow(p: vec3f) -> f32 {
  let h = frame.eye.w + p.y;
  if (THICK) {
    if (clouds.blanket.z > 0.0 && h < clouds.blanket.y) { return exp(-BLANKET_LOSS * blanket_above(h) / max(frame.sun.y, 0.12)); }
  }
  if (clouds.eye.z == 0.0 || h > clouds.turn.w) { return 1.0; }
  // Below the clouds, look where the way to the sun goes in under them.
  let climb = max(CLOUD_BASE + 60.0 - h, 0.0) / max(frame.sun.y, 0.03);
  let q = vec3f(clouds.eye.xy + to_field(clouds.turn, p.xz + frame.sun.xz * climb), h + frame.sun.y * climb);
  let kept = textureSampleLevel(cloud_shade, tiled, field_uvw(q), 0.0).r;
  // Even a deep cloud passes some on, and its sunlit neighbours throw more into its shade.
  return mix(1.0, mix(0.3, 1.0, exp(-shade_depth(kept))), clouds.eye.z * smoothstep(0.0, 0.05, frame.sun.y));
}

// Sunlight arriving at a point if there were no hills. For passes that look the hills up themselves.
fn open_sun_light(p: vec3f) -> vec3f {
  let h = clamp((frame.eye.w + p.y) * 0.001, 0.0, AIR_TOP);
  // Far round the curve of the world the sun stands a little higher or lower.
  let mu = frame.sun.y + dot(p.xz, frame.sun.xz) / (PLANET * 1000.0);
  return golden_sun(air.sun.rgb * sun_through_air(transmittance, smooth_clamp, h, mu)) * cloud_shadow(p);
}

// A low sun is so red that a green wall lit by it alone would be brown. Eyes, and film, get used to most of that: what is
// white looks golden, and every other colour stays itself. As bright as before.
fn golden_sun(sun: vec3f) -> vec3f {
  let bright = dot(sun, vec3f(0.2126, 0.7152, 0.0722));
  let red = smoothstep(1.5, 5.0, sun.r / max(sun.g, 1e-6));
  return mix(sun, bright * vec3f(1.42, 0.93, 0.50), 0.62 * red);
}

// Share of the sun that the hills let past to p.
fn hill_shadow(p: vec3f) -> f32 { return past_hills(outlook(place_of(p)), frame.eye.w + p.y + fallen(p.xz)); }

// Sunlight arriving at a point, after air, clouds and high ground have taken their share.
fn sun_light(p: vec3f) -> vec3f { return open_sun_light(p) * hill_shadow(p); }

// Light from the whole sky and the ground falling on a surface that faces n.
fn sky_light(n: vec3f) -> vec3f {
  if (THICK) { return sky_light_under(n); }
  return open_sky_light(n);
}

// The same on a road. Sunlit snow on both sides lights the road between it, so shade there is a cool grey, and only the snow
// beside it keeps the blue. (judgement: from how a street looks between white banks on a clear day)
fn road_light(n: vec3f, winter: f32) -> vec3f {
  let sky = sky_light(n);
  return mix(sky, dot(sky, vec3f(0.2126, 0.7152, 0.0722)) * vec3f(0.96, 1.00, 1.07), 0.66 * winter);
}

fn sky_light_under(n: vec3f) -> vec3f {
  let sky = open_sky_light(n);
  if (clouds.blanket.z == 0.0) { return sky; }
  // Under a blanket of cloud there is one grey light, more of it from above, and less the more cloud there is.
  let depth = BLANKET_LOSS * blanket_above(frame.eye.w);
  let all = dot(open_sky_light(vec3f(0.0, 1.0, 0.0)) + ambient[10].rgb * frame.sun.y * 0.6, vec3f(0.2126, 0.7152, 0.0722));
  let grey = vec3f(0.95, 0.99, 1.05) * all * (0.72 + 0.28 * n.y) / (1.0 + 0.05 * depth);
  return mix(sky, grey, 1.0 - exp(-0.6 * depth));
}

fn open_sky_light(n: vec3f) -> vec3f {
  let light = ambient[0].rgb + ambient[1].rgb * n.y + ambient[2].rgb * n.z + ambient[3].rgb * n.x
    + ambient[4].rgb * (n.x * n.y) + ambient[5].rgb * (n.y * n.z) + ambient[6].rgb * (3.0 * n.z * n.z - 1.0)
    + ambient[7].rgb * (n.x * n.z) + ambient[8].rgb * (n.x * n.x - n.y * n.y);
  // December: the snow all round throws back the high blue sky, and the last colour of the sun is far away.
  let blue = dot(max(light, vec3f(0.0)), vec3f(0.30, 0.45, 0.25)) * vec3f(0.70, 0.97, 1.36);
  // With the sun well up its own light comes back off the snow into every shadow, and shade is only a little blue.
  let high = smoothstep(0.08, 0.30, frame.sun.y);
  let back = ambient[10].rgb * max(frame.sun.y, 0.0) * (0.13 - 0.06 * n.y) * high;
  let shade = mix(max(light, vec3f(0.0)), blue, frame.white.z * mix(0.55, 0.10, high)) + back * frame.white.z;
  // White country lights its own shade: what falls on the snow goes up again, and the air and all that stands about sends a
  // good part of it back, nearly white. (judgement: matched to how far below the sun shade lies on clear winter days)
  return shade * (1.0 + 0.15 * frame.white.z) + dot(shade, vec3f(0.2126, 0.7152, 0.0722)) * vec3f(1.03, 1.00, 0.96) * 0.60 * frame.white.z;
}

// The clear sky in one direction, without the sun's disc.
fn clear_sky(d: vec3f) -> vec3f {
  return textureSampleLevel(sky_view, smooth_clamp, sky_view_uv(d, eye_height()), 0.0).rgb;
}

// The sky as seen in a reflection. rough 0 is a mirror, 1 is matt.
fn sky_mirror(d: vec3f, rough: f32) -> vec3f {
  let dip = -horizon_dip(eye_height());
  var sharp = clear_sky(d) + ambient[9].rgb * (1.0 - smoothstep(-0.06, 0.02, d.y - dip));
  if (THICK && clouds.blanket.z > 0.0) {
    // Under a blanket of cloud glass and paint mirror the cloud, not the blue behind it.
    sharp = mix(sharp, sky_light_under(vec3f(0.0, 1.0, 0.0)), 1.0 - exp(-0.6 * BLANKET_LOSS * blanket_above(frame.eye.w)));
  }
  return mix(sharp, sky_light(d), sqrt(clamp(rough, 0.0, 1.0)));
}

// Where an eye-relative point lands on the screen, 0..1 with y down.
fn on_screen(p: vec3f) -> vec2f {
  let v = vec2f(dot(p, frame.right.xyz) / frame.lens.x, -dot(p, frame.up.xyz) / frame.lens.y);
  return v / max(dot(p, frame.forward.xyz), 1e-4) * 0.5 + 0.5;
}

// The air between here and p: rgb the share of light it lets through, and the light it adds.
struct Between { through: vec3f, light: vec3f }

fn air_between(p: vec3f) -> Between {
  let w = sqrt(length(p) * 0.001 / AIR_REACH);
  let air_there = textureSampleLevel(air_volume, smooth_clamp, vec3f(on_screen(p), w), 0.0);
  // The first slice stands half a slice away. Nearer than that the air fades to nothing.
  let near = min(1.0, w * w * 4.0 * f32(textureDimensions(air_volume).z * textureDimensions(air_volume).z));
  return Between(pow(vec3f(mix(1.0, air_there.a, near)), air.loss.rgb), air_there.rgb * near);
}

// Cloud between here and something `away` metres off at a place on the screen: light added, and in a
// the share let through. `kept` is what cloud_reach holds there.
fn cloud_before(uv: vec2f, kept: vec4f, away: f32) -> vec4f {
  let layer = textureSampleLevel(cloud_layer, smooth_clamp, uv, 0.0);
  // The light of a cloud spreads a little past the edge of what is known of its distance. Out there nothing
  // says that it is in front of anything, so on solid things it fades to none: otherwise the outlines of
  // clouds behind a hill show through it.
  let hidden = (1.0 - layer.a) * smoothstep(0.0, 0.03, kept.w);
  if (hidden < 0.002) { return vec4f(0.0, 0.0, 0.0, 1.0); }
  let reach = kept.xy / max(kept.w, 1e-3) * 1000.0;
  // Cloud thickens smoothly from where it first shows, half of it by its average distance.
  let share = 1.0 - exp(-max(away - reach.x, 0.0) / max(reach.y - reach.x, 10.0));
  return vec4f(layer.rgb * smoothstep(0.0, 0.03, kept.w) * share, 1.0 - hidden * share);
}

// What a colour at p looks like from here, through the air and cloud between.
fn through_air(color: vec3f, p: vec3f) -> vec3f {
  let b = air_between(p);
  let uv = on_screen(p);
  let kept = textureSampleLevel(cloud_reach, smooth_clamp, uv, 0.0);
  let cloud = cloud_before(uv, kept, length(p));
  // z is the share of the haze's light that is missing where clouds have shaded the air.
  return through_snow((color * b.through + b.light * (1.0 - kept.z)) * cloud.a + cloud.rgb, p);
}

// Snow in the air, falling or blown up by a rotor, between the eye and p. Here, and not in a pass of its own, so that
// everything goes into it as the air does, and so that it costs nothing where there is none.
fn through_snow(color: vec3f, p: vec3f) -> vec3f {
  if (frame.snow.w <= 0.0 && frame.white.x <= 0.0) { return color; }
  let away = length(p);
  let d = p / max(away, 0.01);
  var depth = frame.white.x * min(away, 4000.0);
  if (frame.snow.w > 0.0) {
    let blown = blown_snow(d, away);
    depth += blown;
    // Deep, light snow is several times as thick, and round a pilot who is in it there is nothing else.
    if (THICK) { depth += frame.shift.z * (4.0 * blown + 0.075 * frame.snow.w * in_the_snow() * min(away, 80.0)); }
  }
  let share = 1.0 - exp(-depth);
  // Light goes round and round in it, and comes out alike on every side.
  var glow = sky_light(vec3f(0.0, 1.0, 0.0)) * 0.80 + sky_light(d) * 0.16;
  if (THICK) { glow += sun_in_snow(d, p); }
  return mix(color, glow, share);
}

// In deep snow the sun is in it too, most of all toward the sun. It has been round so often that little of its colour
// is left.
fn sun_in_snow(d: vec3f, p: vec3f) -> vec3f {
  if (frame.shift.z * frame.snow.w <= 0.0) { return vec3f(0.0); }
  let sun = open_sun_light(p);
  let pale = mix(sun, vec3f(dot(sun, vec3f(0.30, 0.50, 0.20))) * vec3f(0.97, 1.0, 1.06), 0.78);
  return pale * frame.shift.z * (0.17 + 0.25 * pow(max(dot(d, frame.sun.xyz), 0.0), 6.0));
}

// Whether the eye is in what the rotor has blown up, 0..1.
fn in_the_snow() -> f32 {
  let wide = 16.0 + 34.0 * frame.snow.w;
  return smoothstep(wide, wide * 0.80, length(frame.snow.xz)) * smoothstep(24.0, 12.0, -frame.snow.y);
}

// The rotor drives it down, out along the ground and up at the rim, in rolling fists. A ray is walked through that in a
// few steps, spread wider the farther they are.
fn blown_snow(d: vec3f, away: f32) -> f32 {
  const STEPS = 6;
  let amount = frame.snow.w;
  let wide = 16.0 + 34.0 * amount;
  let high = 4.0 + 19.0 * amount;
  let reach = min(away, 110.0);
  var depth = 0.0;
  var before = 0.0;
  for (var i = 1; i <= STEPS; i++) {
    let t = f32(i) / f32(STEPS);
    let at = reach * t * t;
    let q = d * (before + at) * 0.5 - frame.snow.xyz;
    let r = length(q.xz);
    let edge = smoothstep(wide * 1.25, wide * 0.55, r);
    if (edge > 0.0 && q.y < high * 2.2) {
      // Rolling outward: seen from the middle, the pattern keeps its direction and runs away along it.
      let turn = atan2(q.x, q.z) / 6.2832 * 14.0;
      let run = r / 6.5 - frame.sun.w * 1.7;
      let lump = mix(roll(vec3f(turn, run, q.y / 4.5 - frame.sun.w * 0.35), 14), roll(vec3f(turn * 2.0 + 0.5, run * 2.1, q.y / 2.1), 28), 0.35);
      // Thickest near the ground and at the rim; clear just under the hub, where the air comes straight down.
      let up = exp(-max(q.y, 0.0) / (high * (0.35 + 0.5 * smoothstep(5.0, wide, r))));
      depth += (at - before) * edge * up * mix(0.35, 1.0, smoothstep(2.0, 9.0, r)) * smoothstep(0.30, 0.68, lump) * 1.25;
    }
    before = at;
  }
  return depth * 0.16 * amount;
}

// Smooth noise that repeats every `round` cells of x.
fn roll(p: vec3f, round: i32) -> f32 {
  let c = floor(p);
  let f = p - c;
  let u = f * f * (3.0 - 2.0 * f);
  let i = vec3i(c);
  let x0 = ((i.x % round) + round) % round;
  let x1 = (x0 + 1) % round;
  let a = vec4f(rolled(vec3i(x0, i.yz)), rolled(vec3i(x1, i.yz)), rolled(vec3i(x0, i.y + 1, i.z)), rolled(vec3i(x1, i.y + 1, i.z)));
  let b = vec4f(rolled(vec3i(x0, i.y, i.z + 1)), rolled(vec3i(x1, i.y, i.z + 1)), rolled(vec3i(x0, i.yz + 1)), rolled(vec3i(x1, i.yz + 1)));
  let m = mix(a, b, u.z);
  return mix(mix(m.x, m.y, u.x), mix(m.z, m.w, u.x), u.y);
}

fn rolled(c: vec3i) -> f32 {
  var h = (u32(c.x) * 0x9E3779B1u) ^ (u32(c.y) * 0x85EBCA77u) ^ (u32(c.z) * 0xC2B2AE3Du);
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
  return f32((h ^ (h >> 12u)) & 0xFFFFu) / 65535.0;
}

// The share of light from p that reaches the eye, without the light the air adds on the way. For
// flames and glints, which are added to a picture that has that light already.
fn air_lets_through(p: vec3f) -> vec3f {
  let uv = on_screen(p);
  return air_between(p).through * cloud_before(uv, textureSampleLevel(cloud_reach, smooth_clamp, uv, 0.0), length(p)).a;
}

// Dipped beams in the vehicle's frame, independent of either camera. `headlamps` has the same sums for two lamps at once.
fn dipped(p: vec3f, lamp: vec4f, turn: vec4f) -> f32 {
  if (lamp.w == 0.0) { return 0.0; }
  let q = -turn.xyz;
  let v = p - lamp.xyz;
  let d = v + 2.0 * cross(q, cross(q,v) + turn.w*v);
  if (d.z < 1.9 || d.z > 104.0) { return 0.0; }
  let z = d.z - 1.85;
  let width = 0.72 + z*0.186;
  let x = (vec2f(d.x) + vec2f(-0.63,0.63)) / width;
  let lobes = exp(-x*x);
  let spill = 1.0 - smoothstep(0.8+0.16*z, 2.5+0.56*z, abs(d.x));
  let cutoff = 1.0 - smoothstep(-0.012*z,0.28+0.012*z,d.y);
  let down = smoothstep(-0.54-0.38*z,-0.035*z,d.y);
  let fade = smoothstep(0.0,1.7,z) * (1.0-smoothstep(67.0,102.0,z));
  let beam = (lobes.x+lobes.y)*0.51 + 0.28*spill;
  return beam * cutoff *
    down * fade / (1.0+0.0012*z*z);
}

// Apron floods. The street-lamp quadratic falloff modulates the actual surface colour
// so the same pool can cross the tarmac, a coat, and a passing car.
fn strip_light(p: vec3f, normal: vec3f) -> vec3f {
  if (frame.floods[0].w == 0.) { return vec3f(0.); }
  var power = 0.;
  for (var i = 0u; i < 5u; i++) {
    let d = frame.floods[i].xyz - p;
    let r = max(0., 1.-dot(d.xz,d.xz)/(52.*52.));
    let diffuse = 0.36+0.64*max(0.,dot(normal,d)*inverseSqrt(max(1.,dot(d,d))));
    power += r*r*diffuse*smoothstep(0.,12.,d.y)*(1.-smoothstep(27.,45.,d.y));
  }
  return vec3f(0.94,0.83,0.69)*power*frame.floods[0].w;
}

// Warm flickering light from burning buildings and brush: reaches snow, trees, vehicles and walls.
// Every dot of the country asks for it and nearly always nothing burns. All that does not change from dot to dot is in the
// hearths already (life/blaze/hearth.rs). No loop and no branch here: a card keeps room for both, taken or not.
fn fire_light(p: vec3f) -> vec3f {
  let a = p - frame.hearths[0].xyz;
  let b = p - frame.hearths[2].xyz;
  let r2 = vec2f(dot(a, a), dot(b, b));
  let near = saturate(1.19 - 1.19 * r2 * vec2f(frame.hearths[0].w, frame.hearths[2].w));
  let much = near * near / (1.0 + 0.028 * r2);
  return frame.hearths[1].xyz * much.x + frame.hearths[3].xyz * much.y;
}

// The beams of both cars and the turning lamp of a plough, worked out side by side. By day, and out of reach of a beam,
// one test is all there is: every dot of the country asks, and with the sums written out once for each lamp a card kept
// room for all of them, lit or not. That was a millisecond of a television's picture at noon.
fn headlamps(p: vec3f) -> vec3f {
  let power = driving_dark();
  let base = fire_light(p) + power * vec3f(0.018, 0.032, 0.063);
  let v0 = p - frame.headlights[0].xyz;
  let v1 = p - frame.headlights[1].xyz;
  let r2 = vec2f(dot(v0, v0), dot(v1, v1));
  // Off, on, and over 1.5 a plough, whose lamps burn by day.
  let on = vec2f(frame.headlights[0].w, frame.headlights[1].w) * step(r2, vec2f(11200.0));
  if (on.x + on.y == 0.0) { return base; }
  let q0 = -frame.lamp_turns[0].xyz;
  let q1 = -frame.lamp_turns[1].xyz;
  let d0 = v0 + 2.0 * cross(q0, cross(q0, v0) + frame.lamp_turns[0].w * v0);
  let d1 = v1 + 2.0 * cross(q1, cross(q1, v1) + frame.lamp_turns[1].w * v1);
  let x = vec2f(d0.x, d1.x);
  let y = vec2f(d0.y, d1.y);
  let z = max(vec2f(d0.z, d1.z) - 1.85, vec2f(0.0));
  let narrow = 1.0 / (0.72 + z * 0.186);
  let left = (x - 0.63) * narrow;
  let right = (x + 0.63) * narrow;
  let lobes = exp(-left * left) + exp(-right * right);
  let spill = 1.0 - smoothstep(0.8 + 0.16 * z, 2.5 + 0.56 * z, abs(x));
  let cutoff = 1.0 - smoothstep(-0.012 * z, 0.28 + 0.012 * z, y);
  let down = smoothstep(-0.54 - 0.38 * z, -0.035 * z, y);
  let fade = smoothstep(vec2f(0.0), vec2f(1.7), z) * (1.0 - smoothstep(vec2f(67.0), vec2f(102.0), z));
  let beam = saturate(on) * (lobes * 0.51 + 0.28 * spill) * cutoff * down * fade / (1.0 + 0.0012 * z * z);
  let lit = base + vec3f(0.86, 0.76, 0.61) * (power * (beam.x + beam.y));
  let works = step(vec2f(1.5), on);
  if (works.x + works.y == 0.0) { return lit; }
  let angle = frame.sun.w * 7.0;
  let way = vec2f(cos(angle), -sin(angle));
  let across = vec2f(dot(d0.xz - vec2f(0.0, 1.22), way), dot(d1.xz - vec2f(0.0, 1.22), way));
  let sweep = 1.0 - smoothstep(vec2f(0.25), 1.3 + 0.009 * r2, abs(across));
  // Only the rotating pool washes out in clear daylight. Leave the
  // dipped lamps and the reflection under a snow shower alone.
  let clear_day = select(0.0, smoothstep(0.10, 0.23, frame.sun.y), frame.snow.w <= 0.0 && frame.white.x <= 0.0);
  let tint = mix(vec3f(1.0, 0.35, 0.036), vec3f(0.045, 0.027, 0.003), clear_day);
  let amber = works * sweep * (1.0 - smoothstep(vec2f(180.0), vec2f(900.0), r2)) / (1.0 + 0.023 * r2);
  let white = works * beam * (1.0 - smoothstep(vec2f(600.0), vec2f(900.0), r2));
  return lit + tint * (amber.x + amber.y) + vec3f(0.45, 0.41, 0.37) * ((1.0 - power) * (white.x + white.y));
}

// Deep red brake-lamp glow thrown backward onto snow, road, and exhaust/spray smoke behind a braking car.
fn brake_spill(p: vec3f) -> vec3f {
  // Nobody brakes in most pictures, and the glow reaches ten metres: nearly every dot is done here.
  if (max(frame.stops[0].w, frame.stops[1].w) <= 0.01) { return vec3f(0.0); }
  var total = 0.0;
  for (var i = 0u; i < 2u; i++) {
    let stop = frame.stops[i];
    let delta = p - frame.headlights[i].xyz;
    if (stop.w <= 0.01 || dot(delta, delta) > 144.0) { continue; }
    let turn = frame.lamp_turns[i];
    let q = -turn.xyz;
    let local = delta + 2.0 * cross(q, cross(q, delta) + turn.w * delta);
    let behind = stop.z - local.z;
    if (behind < -0.9 || behind > 7.0 || abs(local.x) > 4.2 || abs(local.y) > 2.6) { continue; }
    let d_l = local - vec3f(-stop.x, stop.y, stop.z);
    let d_r = local - vec3f( stop.x, stop.y, stop.z);
    let r2_l = dot(d_l, d_l);
    let r2_r = dot(d_r, d_r);
    // The lens wraps round the corner: the pool begins softly under the bumper, not at a line across the road.
    let cone_l = smoothstep(-0.55, 0.95, -d_l.z / sqrt(r2_l + 0.04));
    let cone_r = smoothstep(-0.55, 0.95, -d_r.z / sqrt(r2_r + 0.04));
    let glow_l = cone_l / (0.28 + r2_l * 1.45);
    let glow_r = cone_r / (0.28 + r2_r * 1.45);
    let fade = (1.0 - smoothstep(3.0, 6.8, behind)) * (1.0 - smoothstep(2.0, 4.2, abs(local.x))) * smoothstep(-0.9, -0.2, behind);
    total += stop.w * fade * (glow_l + glow_r);
  }
  if (total <= 0.0005) { return vec3f(0.0); }
  let dark = driving_dark();
  // Vivid crimson spill: visible on bright winter snow in daylight, rich and deep at dusk/night!
  return vec3f(0.92, 0.016, 0.005) * total * mix(0.32, 0.42, dark);
}
