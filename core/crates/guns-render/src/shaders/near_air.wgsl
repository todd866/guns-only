// Air for things that are often very near. Goes after light.
//
// Looking up the haze and cloud in front of a pixel costs several texture reads, and within a
// hundred metres it changes nothing the eye can see. So the cockpit and the player's own jet, which
// fill most of the screen, go without (but not without blown snow), and other jets fade it in as they draw away.
const CLEAR_AIR = vec2f(60.0, 150.0);

// What a colour at p looks like from here.
fn through_near_air(color: vec3f, p: vec3f) -> vec3f {
  let away = length(p);
  if (away < CLEAR_AIR.x) { return through_snow(color, p); }
  return mix(through_snow(color, p), through_air(color, p), smoothstep(CLEAR_AIR.x, CLEAR_AIR.y, away));
}

// The share of light from p that reaches here, for things that only add light to what is behind them.
fn past_near_air(p: vec3f) -> vec3f {
  let away = length(p);
  if (away < CLEAR_AIR.x) { return vec3f(1.0); }
  return mix(vec3f(1.0), air_lets_through(p), smoothstep(CLEAR_AIR.x, CLEAR_AIR.y, away));
}
