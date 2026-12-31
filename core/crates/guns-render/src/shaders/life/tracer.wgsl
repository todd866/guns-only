// A short exposure of a moving point of light. Screen distance sets the
// softness of the edges. Each end keeps its own depth in the scene.
struct Streak {
  @builtin(position) clip: vec4f,
  @location(0) @interpolate(linear) local: vec2f,
  @location(1) @interpolate(flat) span: f32,
  @location(2) @interpolate(flat) light: vec3f,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) head: vec3f, @location(1) tail: vec3f) -> Streak {
  let a = frame.view_proj * vec4f(tail, 1.0);
  let b = frame.view_proj * vec4f(head, 1.0);
  let pixel = 2.0 * frame.size.zw;
  let delta = (b.xy / b.w - a.xy / a.w) / pixel;
  let span = length(delta);
  // Viewed end-on the streak becomes a small disc.
  let along = select(vec2f(1.0, 0.0), delta / max(span, 0.001), span > 0.001);
  let across = vec2f(-along.y, along.x);
  let end = i >= 2u;
  let p = select(a, b, end);
  let unit = clamp(frame.size.y / 900.0, 0.85, 1.8);
  let uv = 2.4 * vec2f(select(-1.0, 1.0, end), select(-1.0, 1.0, (i & 1u) == 1u));
  let clip = vec4f(p.xy + (along * uv.x + across * uv.y) * unit * pixel * p.w, p.zw);
  let local = uv + vec2f(select(0.0, span / unit, end), 0.0);
  let centre = (head + tail) * 0.5;
  let clear = max(through_air(vec3f(1.0), centre) - through_air(vec3f(0.0), centre), vec3f(0.0));
  let power = 1.0 / (1.0 + dot(centre, centre) * 0.0000015);
  return Streak(clip, local, span / unit, clear * power * vec3f(8.0, 2.4, 0.45));
}

@fragment fn fs(in: Streak) -> @location(0) vec4f {
  let x = clamp(in.local.x, 0.0, in.span);
  let d = in.local - vec2f(x, 0.0);
  let r2 = dot(d, d);
  let hot = 1.0 - 0.8 * (in.span - x) / max(in.span, 1.0);
  let intensity = exp(-2.6 * r2) + 0.085 * exp(-0.75 * r2);
  return vec4f(in.light * hot * intensity, 0.0);
}
