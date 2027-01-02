// Rising swirling sparks and flying embers (Fire::embers) drawn as crisp glowing streaks.
// Goes after FRAME_WGSL and LIGHT_WGSL.

struct SparkV {
  @builtin(position) clip: vec4f,
  @location(0) local: vec2f,
  @location(1) @interpolate(flat) span: f32,
  @location(2) @interpolate(flat) light: vec3f,
}

@vertex fn vs(
  @builtin(vertex_index) i: u32,
  // xyz head (eye-relative), w size_px
  @location(0) head: vec4f,
  // xyz tail (eye-relative), w heat (0..1)
  @location(1) tail: vec4f,
) -> SparkV {
  let a = frame.view_proj * vec4f(tail.x, tail.y - fallen(tail.xz), tail.z, 1.0);
  let b = frame.view_proj * vec4f(head.x, head.y - fallen(head.xz), head.z, 1.0);
  if (a.w <= 0.2 || b.w <= 0.2) {
    return SparkV(vec4f(0.0, 0.0, -1.0, 1.0), vec2f(0.0), 0.0, vec3f(0.0));
  }
  let pixel = 2.0 * frame.size.zw;
  let delta = (b.xy / b.w - a.xy / a.w) / pixel;
  let span = min(length(delta), 28.0);
  let along = select(vec2f(1.0, 0.0), delta / max(length(delta), 0.001), span > 0.001);
  let across = vec2f(-along.y, along.x);
  let end = i >= 2u;
  let p = select(a, b, end);
  let unit = clamp(frame.size.y / 900.0, 0.75, 1.6) * head.w;
  let uv = 2.1 * vec2f(select(-1.0, 1.0, end), select(-1.0, 1.0, (i & 1u) == 1u));
  let clip = vec4f(p.xy + (along * uv.x + across * uv.y) * unit * pixel * p.w, p.zw);
  let local = uv + vec2f(select(0.0, span / unit, end), 0.0);

  let centre = (head.xyz + tail.xyz) * 0.5;
  let clear = air_lets_through(centre);
  let heat = clamp(tail.w, 0.0, 1.0);
  // Bright yellow-white newborn spark cooling to fiery orange and dying crimson ember.
  let c_hot = vec3f(18.0, 10.5, 2.8);
  let c_mid = vec3f(11.0, 3.2, 0.25);
  let c_dim = vec3f(3.2, 0.40, 0.04);
  var col = mix(c_dim, c_mid, smoothstep(0.0, 0.55, heat));
  col = mix(col, c_hot, smoothstep(0.50, 1.0, heat));
  // Keep sparks bright in daylight and dramatic at dusk/night without over-blooming.
  let dusk_gain = mix(0.55, 1.15, smoothstep(-0.02, 0.22, frame.sun.y));
  let dist_fade = 1.0 / (1.0 + dot(centre, centre) * 0.00004);
  return SparkV(clip, local, span / unit, col * dusk_gain * dist_fade * clear);
}

@fragment fn fs(in: SparkV) -> @location(0) vec4f {
  let x = clamp(in.local.x, 0.0, in.span);
  let d = in.local - vec2f(x, 0.0);
  let r2 = dot(d, d);
  let tail_fade = 0.35 + 0.65 * (x / max(in.span, 0.5));
  let core = exp(-3.2 * r2) + 0.14 * exp(-0.85 * r2);
  return vec4f(in.light * tail_fade * core, 0.0);
}
