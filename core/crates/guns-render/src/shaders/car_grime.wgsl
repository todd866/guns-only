// Shared fine-streak road-grime evaluator used by both the player's vehicle (`car.wgsl`)
// and all six workshop traffic & parked vehicles (`traffic.wgsl`).
// Produces a thin film thickest behind the wheel arches and along the lower sills, tapering
// upward in fine high-frequency diagonal spray streaks (never broad door-sized clouds) and
// ending cleanly below the door handles. `dot_wide` drops streaks finer than one pixel.

fn road_grime_streaks(
  bp: vec3f,
  bn: vec3f,
  rear_wake: f32,
  front_wake: f32,
  side_mask: f32,
  tail_face: f32,
  low_y0: f32,
  low_y1: f32,
  reach_y: f32,
  tail_top_y: f32,
  wear: f32,
  seed_shift: vec3f,
  dot_wide: f32,
) -> vec2f {
  if (wear <= 0.002) { return vec2f(0.0); }
  let arch_boost = max(rear_wake, front_wake * 0.90) * side_mask;
  // Above the spray & rear mist there is nothing to work out: most of a car is clean.
  if (bp.y > max(max(reach_y + 0.20, low_y1 + 0.10 * arch_boost), tail_top_y * step(0.0001, tail_face))) {
    return vec2f(0.0);
  }

  // Tight, fine high-frequency diagonal spray streaks (never broad zebra bands or round clouds!).
  let flow_y = bp.y - 0.13 * bp.z;
  let streak_a = roll(vec3f(bp.x * 26.0, flow_y * 62.0, bp.z * 14.0) + vec3f(17.0, 3.0, 11.0) + seed_shift, 512);
  var streak_b = 0.5;
  var micro = 0.5;
  let near = 1.0 - smoothstep(0.007, 0.011, dot_wide);
  if (near > 0.0) {
    streak_b = mix(0.5, roll(vec3f(bp.x * 48.0, flow_y * 96.0, bp.z * 22.0) + vec3f(43.0, 19.0, 7.0) + seed_shift * 1.3, 1024), near);
    micro = mix(0.5, roll(bp * vec3f(72.0, 90.0, 58.0) + vec3f(73.0, 29.0, 5.0) + seed_shift * 0.7, 1024), near);
  }
  let streak_val = 0.42 * streak_a + 0.36 * streak_b + 0.22 * micro;

  // Lower sill band carries thicker spray; climbs behind wheel arches & thins cleanly upward in fine streaks.
  let thick_low = 1.0 - smoothstep(low_y0, low_y1 + 0.10 * arch_boost, bp.y);
  let upper_fade = 1.0 - smoothstep(low_y1 - 0.04, reach_y + 0.20, bp.y);
  let fine_streaks = upper_fade * smoothstep(0.46, 0.80, streak_val) * (0.48 + 0.52 * arch_boost);
  let flank_slush = max(thick_low * (0.68 + 0.32 * streak_val), fine_streaks * 0.78);

  // Rear face: heavier spray near lower bumper, delicate fine road mist higher up.
  let low_tail = tail_face * (1.0 - smoothstep(low_y0 - 0.02, low_y1, bp.y)) * (0.48 + 0.34 * streak_val);
  let fine_dust = tail_face * (1.0 - smoothstep(low_y1, tail_top_y, bp.y)) * (0.07 + 0.13 * micro);
  let raw = max(flank_slush * (1.0 - tail_face * 0.72), max(low_tail, fine_dust));

  let upward_fade = 1.0 - smoothstep(0.72, 0.94, bn.y) * step(tail_top_y + 0.04, bp.y);
  return vec2f(raw * upward_fade, streak_val);
}
