// Cold glass: flakes going by in front of it, ice that has crept in from the frame, and breath that comes and goes on
// the inside. The windows have no glass of their own from the seat, so this is laid over all that is behind them.
@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen {
  let v = full_screen(i, 0.0);
  return FullScreen(vec4f(v.clip.xy, frame.lens.z / GLASS, 1.0), v.ndc);
}

// Metres from the eye. The cabin is nearer.
const GLASS = 1.1;

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let d = normalize(frame.forward.xyz + in.ndc.x * frame.lens.x * frame.right.xyz + in.ndc.y * frame.lens.y * frame.up.xyz);
  // The same in the aircraft, so that it stays where it is on the glass when the head turns.
  let turn = vec4f(-frame.craft.xyz, frame.craft.w);
  let b = d + 2.0 * cross(turn.xyz, cross(turn.xyz, d) + turn.w * d);
  let sky = sky_light(vec3f(0.0, 1.0, 0.0));
  // In from the sides and the top, never over the ground that the pilot looks at.
  let side = max(abs(b.x - 0.04) - 0.42, 0.75 * (b.y - 0.20));
  let ferns = roll(vec3f(b.x * 26.0 + 64.0, b.y * 26.0, b.z * 9.0), 128) * 0.6 + roll(vec3f(b.x * 90.0 + 512.0, b.y * 70.0 + b.x * 30.0, 3.0), 1024) * 0.4;
  let ice = frame.white.y * smoothstep(-0.02, 0.22, side + 0.20 * (ferns - 0.5)) * (0.55 + 0.45 * ferns);
  // One breath in about four seconds: there at once, and gone before the next.
  let since = fract(frame.sun.w / 4.1);
  let puff = smoothstep(0.0, 0.10, since) * smoothstep(0.85, 0.15, since);
  let at = (vec2f(b.x + 0.20, b.y + 0.12)) / vec2f(0.17, 0.10);
  let breath = frame.white.y * 0.45 * puff * exp(-dot(at, at)) * (0.8 + 0.4 * ferns);
  let glass = saturate(1.0 - (1.0 - ice * 0.85) * (1.0 - breath));
  let snow = flakes(d) * (1.0 - glass);
  let cover = glass + snow;
  // The flakes are out in the light, and the ice is seen against it.
  return vec4f(sky * mix(0.50, 1.15 + 1.6 * frame.shift.z, snow / max(cover, 1e-4)), cover);
}

// Flakes a few metres off, blown across. They all go one way, which looks like going the other way oneself.
fn flakes(d: vec3f) -> f32 {
  let amount = frame.snow.w * frame.white.w;
  if (amount <= 0.0) { return 0.0; }
  let along = normalize(vec3f(0.35, -0.22, 0.90));
  var seen = 0.0;
  for (var i = 0; i < 5; i++) {
    let far = 2.2 + 1.7 * f32(i);
    let size = 0.34 + 0.10 * f32(i);
    let q = (d * far - along * frame.sun.w * (5.0 + f32(i))) / size;
    let c = vec3i(floor(q));
    if (rolled(c) > 0.55 * amount) { continue; }
    let middle = vec3f(rolled(c + vec3i(7, 0, 0)), rolled(c + vec3i(0, 7, 0)), rolled(c + vec3i(0, 0, 7))) * 0.4 + 0.3;
    let off = (q - floor(q) - middle) * size;
    // Across the way it is looked at, and with the length it goes while one picture is taken.
    let flat = off - d * dot(off, d);
    let way = normalize(along - d * dot(along, d));
    let run = max(abs(dot(flat, way)) - 0.035, 0.0);
    let wide = length(flat - way * dot(flat, way));
    seen = max(seen, smoothstep(0.0075, 0.0, length(vec2f(run * 0.4, wide))));
  }
  return seen * 0.65;
}
