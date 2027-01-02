// A rotor too fast to follow: one cone of thin air with the blades spread out in it by how long each
// was at every place. Goes after frame, light and near_air.

// Keep in step with DiscUniforms in jets/rotors.rs.
struct Disc {
  middle: vec4f,
  x: vec4f,
  y: vec4f,
  z: vec4f,
  lie: vec4f,
  paint: vec4f,
  tip: vec4f,
}
@group(1) @binding(0) var<storage, read> discs: array<Disc>;

struct Place {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // On the disc, in metres from the middle.
  @location(1) at: vec2f,
  @location(2) @interpolate(flat) disc: u32,
  @location(3) @interpolate(flat) sun: vec3f,
}

const ROUND = 48.0;
const QUARTER = 1.5707963;

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Place {
  let d = discs[i];
  let corner = k % 6u;
  let far = corner == 1u || corner == 2u || corner == 4u;
  let next = corner == 2u || corner == 4u || corner == 5u;
  let a = (f32(k / 6u) + select(0.0, 1.0, next)) / ROUND * 4.0 * QUARTER;
  // Corners stand out a little so that the sides between them reach the tips.
  let r = select(d.x.w, d.middle.w * 1.003, far);
  let round = vec2f(cos(a), sin(a));
  let up = d.lie.y + dot(d.lie.zw, round);
  let p = d.middle.xyz + (d.x.xyz * round.x + d.y.xyz * round.y + d.z.xyz * up) * r;
  return Place(frame.view_proj * vec4f(p, 1.0), p, round * r, i, sun_light(d.middle.xyz));
}

@fragment fn fs(in: Place) -> @location(0) vec4f {
  let d = discs[in.disc];
  let r = length(in.at);
  let soft = fwidth(r);
  if (r > d.middle.w) { discard; }
  // How far this place is ahead of the first blade, and half the angle a blade takes up here.
  let ahead = atan2(in.at.y, in.at.x) - d.lie.x;
  let half_blade = 0.5 * d.y.w / r;
  // Half a picture's worth of turning, as a film camera's shutter takes it, and never less than the blade itself:
  // at flight speed four soft streaks. One sees that it turns, and sees through it.
  // Whoever sits under it sees no blades, only thinner light: an eye adds up more than one picture.
  let under = smoothstep(9.0, 6.0, length(d.middle.xyz));
  let fast = smoothstep(0.10, 0.35, d.z.w);
  let swept = mix(max(d.z.w * mix(1.0, 0.5, fast), 0.02), 0.94 * QUARTER, under * fast);
  var there = 0.0;
  let first = ahead - QUARTER * floor(ahead / QUARTER);
  for (var k = -3; k <= 1; k++) {
    let off = first + f32(k) * QUARTER;
    there += max(min(off + half_blade, 0.0) - max(off - half_blade, -swept), 0.0);
  }
  let tip_fade = smoothstep(d.middle.w, d.middle.w - max(2.0 * soft, 0.05), r);
  let thin = mix(1.0, 0.90, fast);
  let share = saturate(there / swept) * tip_fade * thin;
  if (share < 0.002) { discard; }

  let v = normalize(-in.p);
  let above = dot(d.z.xyz, v) > 0.0;
  let n = select(-d.z.xyz, d.z.xyz, above);
  let along = r / d.middle.w;
  let edge = max(soft / d.middle.w, 0.006);
  let band = smoothstep(d.paint.w - edge, d.paint.w + edge, along) * (1.0 - smoothstep(d.tip.w - edge, d.tip.w + edge, along));
  let paint = mix(d.paint.rgb, d.tip.rgb, band);
  let facing = saturate(dot(n, frame.sun.xyz));
  var light = paint * (in.sun * facing + sky_light(n));
  // A little of the sky on it, and no more edge-on: shining, it has the colour of the water behind it and is gone.
  let h = normalize(v + frame.sun.xyz);
  light += in.sun * 0.06 * pow(saturate(dot(n, h)), 24.0) + sky_light(reflect(-v, n)) * 0.06;
  // Edge-on one looks through more of it, and sees the blades' edges: a dark line, and still not a solid bar.
  let seen = 1.0 - pow(1.0 - share, 1.0 / max(abs(dot(n, v)), 0.22));
  return vec4f(through_near_air(light, in.p), 1.0) * seen;
}
