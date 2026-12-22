// The eye getting used to the light. One pass samples the picture's brightness, a second sets the
// exposure from it, gently: most of the exposure comes from the height of the sun, so that evening
// looks like evening, and looking at a bright cloud only narrows the pupil a little.
struct Meter {
  // Sum of log brightness in 1/256 stops, and how many samples it holds.
  stops: atomic<i32>,
  count: atomic<i32>,
  exposure: f32,
}
struct Finish {
  // grey, tunnel, red, awake: see PilotFrame.
  pilot: vec4f,
  // Seconds since the last picture, or a negative number when there is none to follow on from.
  since: f32,
}
@group(0) @binding(1) var smooth_clamp: sampler;
@group(0) @binding(2) var scene: texture_2d<f32>;
@group(0) @binding(3) var<uniform> ambient: array<vec4f, 11>;
@group(0) @binding(4) var<uniform> finish: Finish;
@group(0) @binding(5) var<storage, read_write> meter: Meter;

const ACROSS = vec2f(40.0, 24.0);

fn brightness(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }

@compute @workgroup_size(8, 8) fn look(@builtin(global_invocation_id) id: vec3u) {
  let uv = (vec2f(id.xy) + 0.5) / ACROSS;
  let light = brightness(textureSampleLevel(scene, smooth_clamp, uv, 0.0).rgb);
  // The middle of the picture counts most.
  let from_centre = length((uv - 0.5) * vec2f(1.6, 1.2));
  let weight = i32(256.0 * mix(1.0, 0.25, smoothstep(0.2, 0.9, from_centre)));
  let stops = log2(clamp(light, 0.001, 64.0));
  atomicAdd(&meter.stops, i32(round(stops * f32(weight))));
  atomicAdd(&meter.count, weight);
}

@compute @workgroup_size(1) fn settle() {
  let seen = f32(atomicLoad(&meter.stops)) / max(f32(atomicLoad(&meter.count)), 1.0);
  atomicStore(&meter.stops, 0);
  atomicStore(&meter.count, 0);
  // What middle grey ground shows in this sunlight and sky.
  let day = log2(max(0.18 * brightness(ambient[10].rgb * max(frame.sun.y, 0.08) + ambient[0].rgb), 1e-4));
  let wanted = exp2(-2.0 - 0.82 * day - 0.22 * clamp(seen - day, -2.5, 2.5)) * frame.lens.w;
  // Eyes close quickly against glare and open slowly in the dark.
  let pace = select(1.4, 0.5, wanted < meter.exposure);
  let step = select(1.0 - exp(-finish.since / pace), 1.0, finish.since < 0.0);
  meter.exposure = exp2(mix(log2(max(meter.exposure, 1e-6)), log2(wanted), step));
}
