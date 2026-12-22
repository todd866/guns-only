// How light behaves, in one place, so that a jet, a tree and a hillside agree with each other and
// with the sky behind them. Positions are relative to the eye, in metres.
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

// Share of the sun's light that clouds let through to p.
fn cloud_shadow(p: vec3f) -> f32 {
  let h = frame.eye.w + p.y;
  if (clouds.eye.z == 0.0 || h > clouds.turn.w) { return 1.0; }
  // Below the clouds, look where the way to the sun goes in under them.
  let climb = max(CLOUD_BASE + 60.0 - h, 0.0) / max(frame.sun.y, 0.03);
  let q = vec3f(clouds.eye.xy + to_field(clouds.turn, p.xz + frame.sun.xz * climb), h + frame.sun.y * climb);
  let kept = textureSampleLevel(cloud_shade, tiled, field_uvw(q), 0.0).r;
  // Even a deep cloud passes some on, and its sunlit neighbours throw more into its shade.
  return mix(1.0, mix(0.3, 1.0, exp(-shade_depth(kept))), smoothstep(0.0, 0.05, frame.sun.y));
}

// Sunlight arriving at a point if there were no hills. For passes that look the hills up themselves.
fn open_sun_light(p: vec3f) -> vec3f {
  let h = clamp((frame.eye.w + p.y) * 0.001, 0.0, AIR_TOP);
  // Far round the curve of the world the sun stands a little higher or lower.
  let mu = frame.sun.y + dot(p.xz, frame.sun.xz) / (PLANET * 1000.0);
  return air.sun.rgb * sun_through_air(transmittance, smooth_clamp, h, mu) * cloud_shadow(p);
}

// Share of the sun that the hills let past to p.
fn hill_shadow(p: vec3f) -> f32 { return past_hills(outlook(place_of(p)), frame.eye.w + p.y + fallen(p.xz)); }

// Sunlight arriving at a point, after air, clouds and high ground have taken their share.
fn sun_light(p: vec3f) -> vec3f { return open_sun_light(p) * hill_shadow(p); }

// Light from the whole sky and the ground falling on a surface that faces n.
fn sky_light(n: vec3f) -> vec3f {
  let light = ambient[0].rgb + ambient[1].rgb * n.y + ambient[2].rgb * n.z + ambient[3].rgb * n.x
    + ambient[4].rgb * (n.x * n.y) + ambient[5].rgb * (n.y * n.z) + ambient[6].rgb * (3.0 * n.z * n.z - 1.0)
    + ambient[7].rgb * (n.x * n.z) + ambient[8].rgb * (n.x * n.x - n.y * n.y);
  return max(light, vec3f(0.0));
}

// The clear sky in one direction, without the sun's disc.
fn clear_sky(d: vec3f) -> vec3f {
  return textureSampleLevel(sky_view, smooth_clamp, sky_view_uv(d, eye_height()), 0.0).rgb;
}

// The sky as seen in a reflection. rough 0 is a mirror, 1 is matt.
fn sky_mirror(d: vec3f, rough: f32) -> vec3f {
  let dip = -horizon_dip(eye_height());
  let sharp = clear_sky(d) + ambient[9].rgb * (1.0 - smoothstep(-0.06, 0.02, d.y - dip));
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
  return (color * b.through + b.light * (1.0 - kept.z)) * cloud.a + cloud.rgb;
}

// The share of light from p that reaches the eye, without the light the air adds on the way. For
// flames and glints, which are added to a picture that has that light already.
fn air_lets_through(p: vec3f) -> vec3f {
  let uv = on_screen(p);
  return air_between(p).through * cloud_before(uv, textureSampleLevel(cloud_reach, smooth_clamp, uv, 0.0), length(p)).a;
}
