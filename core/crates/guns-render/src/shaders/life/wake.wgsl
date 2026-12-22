// White water behind a boat: a churned strip down the middle, and two feathered waves that open out.

@group(1) @binding(0) var folds: texture_2d<f32>;
@group(1) @binding(1) var again: sampler;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // Metres behind and to the side.
  @location(1) at: vec2f,
  @location(2) @interpolate(flat) long: f32,
  @location(3) @interpolate(flat) strength: f32,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) more: vec4f) -> V {
  let long = at.w;
  let back = f32(i >> 1u) * (long + 4.0) - 4.0;
  let side = (f32(i & 1u) * 2.0 - 1.0) * (0.36 * long + 2.0);
  let way = vec2f(sin(more.x), cos(more.x));
  let p = at.xyz + vec3f(-way.x * back + way.y * side, 0.0, -way.y * back - way.x * side);
  var clip = frame.view_proj * vec4f(p, 1.0);
  clip.z *= 1.0 + 0.0009 + 0.00002 * length(p);
  return V(clip, p, vec2f(back, side), long, more.y);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let back = max(in.at.x, 0.0);
  let side = abs(in.at.y);
  // It is left standing in the water, so it slips back past the boat.
  let slip = vec2f(-frame.sun.w * 0.22 * in.long, 0.0);
  let still = in.at + slip * 0.35;
  let foam = textureSample(folds, again, still * vec2f(0.055, 0.11)).r * 0.55 + textureSample(folds, again, still.yx * vec2f(0.37, 0.21) + 0.3).r * 0.45;
  let ending = smoothstep(in.long, in.long * 0.25, back) * smoothstep(-3.5, 0.5, in.at.x);
  // Waves open at the angle every wake has, about nineteen degrees to each side.
  let arm = 0.34 * back + 0.55;
  let wide = 0.35 + 0.055 * back;
  let wave = exp(-(side - arm) * (side - arm) / (wide * wide)) * (0.75 + 0.35 * sin(back * 1.9 - side * 3.0));
  let churn = smoothstep(0.65 + 0.05 * back, 0.15, side) * 1.2;
  let share = clamp((churn + wave * 0.8) * smoothstep(0.42, 0.72, foam + 0.22 * churn * ending) * ending * in.strength, 0.0, 0.9);
  if (share < 0.01) { discard; }
  let up = vec3f(0.0, 1.0, 0.0);
  let color = vec3f(0.90, 0.93, 0.95) * (sun_light(in.p) * max(frame.sun.y, 0.0) * 2.6 + sky_light(up));
  return vec4f(through_air(color, in.p) * share, share);
}
