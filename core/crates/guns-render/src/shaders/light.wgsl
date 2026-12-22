// How light behaves, in one place, so that a jet, a tree and a hillside agree with each other and
// with the sky behind them. Positions are relative to the eye. Everything is in scene light units.
//
// These five functions are the contract between the atmosphere and every other pass. The versions
// here are simple stand-ins with the right shape; the atmosphere module supplies the real ones.

const SUN_COLOR = vec3f(5.6, 4.9, 4.0);

// Sunlight arriving at a point, after air, clouds and high ground have taken their share.
fn sun_light(p: vec3f) -> vec3f {
  let low = clamp(frame.sun.y * 4.0, 0.0, 1.0);
  return SUN_COLOR * mix(vec3f(1.0, 0.55, 0.28), vec3f(1.0), low) * smoothstep(-0.02, 0.05, frame.sun.y);
}

// Light from the whole sky and the ground falling on a surface that faces n.
fn sky_light(n: vec3f) -> vec3f {
  return mix(vec3f(0.22, 0.20, 0.15), vec3f(0.42, 0.58, 0.86), n.y * 0.5 + 0.5);
}

// The sky as seen in a reflection. rough 0 is a mirror, 1 is matt.
fn sky_mirror(d: vec3f, rough: f32) -> vec3f {
  let up = clamp(d.y * mix(1.0, 0.4, rough) + 0.5 * rough, 0.0, 1.0);
  let sky = mix(vec3f(0.62, 0.74, 0.86), vec3f(0.10, 0.23, 0.52), pow(up, 0.42));
  return mix(vec3f(0.20, 0.22, 0.14), sky, smoothstep(-0.05 - rough * 0.3, 0.05 + rough * 0.3, d.y));
}

// What a colour at p looks like from here, through the air between.
fn through_air(color: vec3f, p: vec3f) -> vec3f {
  let haze = 1.0 - exp(-length(p) / 45000.0);
  return mix(color, vec3f(0.62, 0.74, 0.86), haze);
}

// The share of light from p that reaches the eye, without the light the air adds on the way. For
// flames and glints, which are added to a picture that has that light already.
fn air_lets_through(p: vec3f) -> vec3f {
  return vec3f(exp(-length(p) / 45000.0));
}
