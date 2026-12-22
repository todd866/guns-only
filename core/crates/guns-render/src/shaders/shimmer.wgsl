// Hot air behind the nozzles bends the picture behind it. Goes after frame.
// Give it a place on the screen, -1..1 with y up, and look the scene up at the answer instead.
fn shimmered(at: vec2f) -> vec2f {
  let strength = frame.plume_look.z;
  if (strength <= 0.0) { return at; }
  // Work in units that are the same across and up.
  let wide = vec2f(frame.lens.x / frame.lens.y, 1.0);
  let start = frame.plume.xy * wide;
  let run = frame.plume.zw * wide - start;
  let q = at * wide - start;
  let along = clamp(dot(q, run) / max(dot(run, run), 1e-6), 0.0, 1.0);
  let radius = mix(frame.plume_look.x, frame.plume_look.y, along);
  let off = length(q - run * along) / radius;
  if (off >= 1.0) { return at; }
  let amount = strength * radius * (1.0 - off * off) * smoothstep(0.0, 0.15, along) * (1.0 - along);
  // Two crossing sets of ripples, streaming aft, finer near the nozzle.
  let s = q * 16.0 / radius;
  let t = frame.sun.w;
  let bend = vec2f(sin(s.y + 1.7 * sin(s.x * 0.7 - t * 21.0) + t * 13.0), sin(s.x * 1.1 + 1.5 * sin(s.y * 0.8 + t * 17.0) - t * 25.0));
  return at + bend * amount * 0.012 / wide;
}
