// The eye getting used to the light. One pass samples the picture's brightness, a second sets the
// exposure from it, gently: most of the exposure comes from the height of the sun, so that evening
// looks like evening, and looking at a bright cloud only narrows the pupil a little.
struct Meter {
  // Sum of log brightness in 1/256 stops, and how many samples it holds.
  stops: atomic<i32>,
  count: atomic<i32>,
  exposure: f32,
  // How much warmer than white the sunlit snow is, in stops between red and blue, as far as the eye takes it for white.
  warm: f32,
}
struct Finish {
  // grey, tunnel, red, awake: see PilotFrame.
  pilot: vec4f,
  // Seconds since the last picture, or a negative number when there is none to follow on from.
  since: f32,
}
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var<uniform> finish: Finish;
@group(1) @binding(2) var<storage, read_write> meter: Meter;

// Stops of exposure for each stop of glare, for being shut in by cloud, and held back at dusk.
const GLARE = 0.5;
const WHITEOUT = 0.5;
const DUSK = 1.5;
// And for a sun low enough to look into.
const LOW_SUN = 0.5;
const SNOW_ALLOWED = 0.6;
// Nobody takes snow under a low sun for sand: the eye makes it white again, all but a little. (judgement)
const SNOW_IS_WHITE = 0.6;

@compute @workgroup_size(8, 8) fn look(@builtin(global_invocation_id) id: vec3u) {
  let uv = (vec2f(id.xy) + 0.5) / EYE_ACROSS;
  let light = brightness(textureSampleLevel(scene, smooth_clamp, uv, 0.0).rgb);
  if (!eye_usable(light)) { return; }
  let weight = i32(256.0 * eye_weight(uv));
  let stops = log2(clamp(light, 0.001, 64.0));
  atomicAdd(&meter.stops, i32(round(stops * f32(weight))));
  atomicAdd(&meter.count, weight);
}

// How far the eye is shut in by cloud: the share of the picture hidden by cloud that begins close by.
fn enclosed() -> f32 {
  var sum = 0.0;
  for (var i = 0; i < 9; i++) {
    let uv = (vec2f(f32(i % 3), f32(i / 3)) + 0.5) / 3.0;
    let kept = textureSampleLevel(cloud_reach, smooth_clamp, uv, 0.0);
    let near = kept.x / max(kept.w, 1e-3) * 1000.0;
    sum += smoothstep(0.7, 0.98, kept.w) * (1.0 - smoothstep(50.0, 120.0, near));
  }
  return sum / 9.0;
}

@compute @workgroup_size(1) fn settle() {
  let seen = f32(atomicLoad(&meter.stops)) / max(f32(atomicLoad(&meter.count)), 1.0);
  atomicStore(&meter.stops, 0);
  atomicStore(&meter.count, 0);
  // What middle grey ground shows in this sunlight and sky.
  let day = log2(max(0.18 * brightness(ambient[10].rgb * max(frame.sun.y, 0.08) + ambient[0].rgb), 1e-4));
  // A picture brighter than that narrows the pupil more than a darker one widens it.
  let glare = clamp(seen - day, -2.5, 2.5);
  // Snow all round is meant to be white: the eye allows for most of it, where a meter would make it grey.
  let narrowed = glare * select(0.22, GLARE * (1.0 - SNOW_ALLOWED * frame.white.z), glare > 0.0);
  // The inside of a cloud should dazzle, not settle to grey. Dusk should look like dusk.
  let inside = enclosed();
  let low = 1.0 - smoothstep(0.05, 0.35, frame.sun.y);
  let dusk = 1.0 - smoothstep(-0.1, 0.03, frame.sun.y);
  let wanted = exp2(-2.0 - 0.82 * day - narrowed * (1.0 - inside) + WHITEOUT * inside - DUSK * dusk - LOW_SUN * low) * frame.lens.w;
  // Snow lies every way, so more of it faces the sun than level ground does. As the sun goes down the colours stay as they are.
  let sunlit = ambient[10].rgb * max(frame.sun.y, 0.35) + ambient[0].rgb;
  meter.warm = clamp(log2(max(sunlit.r, 1e-4) / max(sunlit.b, 1e-4)), 0.0, 2.0) * SNOW_IS_WHITE * frame.white.z * smoothstep(0.03, 0.10, frame.sun.y);
  // Eyes close quickly against glare and open slowly in the dark. A cloud is crossed in a second, so
  // inside one they may not dawdle.
  // Retain the road paint and instrument detail when the unlit sky fills the view.
  let road = mix(wanted, min(wanted, 3.2 * frame.lens.w), driving_dark());
  meter.exposure = eye_adapt(meter.exposure, road, finish.since, mix(EYE_CLOSE_PACE, 0.4, inside), mix(EYE_OPEN_PACE, 0.4, inside));
}
