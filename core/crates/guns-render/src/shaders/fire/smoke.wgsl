// Fire smoke, billowing white steam, and the distant leaning smoke column (seen from 2 km).
// Lit from above by the sun and sky, and warmly from below by the fire near its foot.
// Goes after FRAME_WGSL and LIGHT_WGSL.

@group(1) @binding(0) var folds: texture_2d<f32>;
@group(1) @binding(1) var again: sampler;

// ---- Part 1: Rolling smoke & steam puffs ----

struct PuffV {
  @builtin(position) clip: vec4f,
  @location(0) q: vec2f,
  @location(1) uv: vec2f,
  // x above ground (in radii, per-corner so it must interpolate smoothly across the quad), y opacity, z steam_flag, w roll_angle
  @location(2) info: vec4f,
  // Sun in billboard frame (xyz) and forward-scatter gain (w).
  @location(3) @interpolate(flat) sun_local: vec4f,
  @location(4) @interpolate(flat) direct: vec3f,
  @location(5) @interpolate(flat) high: vec3f,
  @location(6) @interpolate(flat) low: vec3f,
  // Fire underlighting rgb + strength in w.
  @location(7) @interpolate(flat) under: vec4f,
  @location(8) @interpolate(flat) through: vec3f,
  @location(9) @interpolate(flat) haze: vec3f,
}

fn hg(c: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * k * sqrt(k));
}

@vertex fn vs_puff(
  @builtin(vertex_index) i: u32,
  // xyz eye-relative pos, w radius
  @location(0) at: vec4f,
  // rgb base albedo, w opacity
  @location(1) tint: vec4f,
  // rgb fire underlight color, w underlight strength
  @location(2) under: vec4f,
  // x above ground (m), y seed, z age (s), w steam (0..1)
  @location(3) extra: vec4f,
  // xy how the ground rises east and north under it
  @location(4) slope: vec4f,
) -> PuffV {
  let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  var middle = at.xyz;
  middle.y -= fallen(middle.xz);
  let r = max(at.w, 0.15);
  let away = max(length(middle), 0.1);
  let d = middle / away;

  // Camera-oriented basis with slow turbulent roll so puffs never look frozen.
  let right0 = normalize(cross(vec3f(0.0, 1.0, 0.0), d) + vec3f(0.0001, 0.0, 0.0));
  let up0 = cross(d, right0);
  let roll_dir = select(-1.0, 1.0, fract(extra.y * 13.7) > 0.5);
  let ang = extra.y * 6.283185 + extra.z * 0.24 * roll_dir;
  let ca = cos(ang);
  let sa = sin(ang);
  let right = right0 * ca + up0 * sa;
  let up = -right0 * sa + up0 * ca;

  // The card stands at the front of the ball it shows, so that what it meets cuts it half as deep.
  let off = (right * q.x + up * q.y) * r;
  let p = middle - d * (0.45 * r) + off;
  let near = smoothstep(0.35 * r + 0.6, 1.8 * r + 3.2, away);
  let uv = q * 0.23 + fract(vec2f(extra.y * 7.13, extra.y * 3.71)) + vec2f(0.0, -extra.z * 0.025);

  let sun_l = sun_light(middle + vec3f(0.0, 0.45 * r, 0.0));
  let steam = extra.w;
  let fwd = hg(dot(d, frame.sun.xyz), mix(0.45, 0.62, steam)) * mix(0.42, 1.25, steam) + mix(0.08, 0.45, steam);
  let sun_local = vec4f(dot(frame.sun.xyz, right), dot(frame.sun.xyz, up), -dot(frame.sun.xyz, d), fwd);

  let clear = through_air(vec3f(1.0), middle);
  let haze = through_air(vec3f(0.0), middle);
  // Height over the ground under this corner, on a slope too: it thins out where the ground comes up into it.
  let ground_rise = slope.x * off.x + slope.y * off.z;
  let above_r = (extra.x + off.y - 0.45 * r * d.y - ground_rise) / r;

  return PuffV(
    frame.view_proj * vec4f(p, 1.0),
    q,
    uv,
    vec4f(above_r, tint.a * near, steam, ang),
    sun_local,
    tint.rgb * sun_l,
    tint.rgb * sky_light(vec3f(0.0, 1.0, 0.0)),
    tint.rgb * sky_light(vec3f(0.0, -0.5, 0.0)),
    under,
    clear - haze,
    haze,
  );
}

@fragment fn fs_puff(in: PuffV) -> @location(0) vec4f {
  let rr = dot(in.q, in.q);
  if (rr >= 1.0) { discard; }

  let large = textureSample(folds, again, in.uv);
  let small = textureSample(folds, again, in.uv * 2.4 + vec2f(0.37, 0.19));
  let billow = large.r * 0.62 + small.r * 0.38;

  let left = 1.0 - rr;
  let body = left * smoothstep(-0.22, 0.72, left * 0.92 + (billow - 0.58) * 1.45) * 1.45;
  let ground_fade = smoothstep(-0.05, 0.55, in.info.x);
  let share = clamp(in.info.y * body * ground_fade, 0.0, 0.95);
  if (share < 0.005) { discard; }

  // Perturbed spherical normal for heavy three-dimensional smoke folds.
  let bulge = sqrt(max(1.0 - rr, 0.0));
  let n_local = normalize(vec3f(in.q, bulge) + vec3f((large.gb - 0.5) * 1.45 + (small.gb - 0.5) * 0.75, 0.0));
  let facing = dot(n_local, in.sun_local.xyz);

  // World-ish vertical factor for top-vs-bottom lighting (un-rotate q.y by roll angle).
  let ca = cos(in.info.w);
  let sa = sin(in.info.w);
  let world_up_y = clamp(-in.q.x * sa + in.q.y * ca + (large.b - 0.5) * 0.4, -1.0, 1.0);

  let steam = in.info.z;
  // Thick brown-black smoke self-shadows deeply; white steam scatters light softly through its body.
  let sun_wrap = mix(
    mix(0.18, 1.0, smoothstep(-0.55, 0.70, facing)),
    mix(0.42, 1.0, smoothstep(-0.80, 0.55, facing)),
    steam,
  ) * mix(0.66, 1.12, billow);

  let sun_term = in.direct * sun_wrap * (in.sun_local.w + 0.52 * max(facing, 0.0));
  let sky_term = mix(in.low, in.high, world_up_y * 0.5 + 0.5) * mix(0.70, 1.05, billow);

  // Fire underlighting: strongest on the bottom folds & edges facing down toward the flames!
  let exp_balance = mix(0.14, 0.85, smoothstep(-0.04, 0.22, frame.sun.y));
  let bottom_face = smoothstep(0.45, -0.82, world_up_y) * (0.45 + 0.55 * (1.0 - bulge * 0.5));
  let thin_glow = mix(0.35, 1.0, (1.0 - share) * 0.5 + billow * 0.5);
  let fire_term = in.under.rgb * in.under.w * bottom_face * thin_glow * exp_balance;

  let color = sun_term + sky_term + fire_term;
  return vec4f((color * in.through + in.haze) * share, share);
}

// ---- Part 2: Distant leaning smoke column (cheap single ribbon visible from 2 km) ----

struct ColV {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // x across (-1..1), y along column (0..1)
  @location(1) uv: vec2f,
  // rgb base smoke color, w opacity (smoothly interpolated along the strip so near-fade never shows triangle edges)
  @location(2) tint: vec4f,
  // rgb fire base underlight, w far_glow (extra glowing base visible past 400 m)
  @location(3) under: vec4f,
  // x time, y seed, z sun_side (dot of right with sun), w height_m
  @location(4) @interpolate(flat) info: vec4f,
}

@vertex fn vs_col(
  // xyz eye-relative pos, w u (-1 or +1)
  @location(0) pos: vec4f,
  // x v (0..1 along column), y opacity, z time, w height_m
  @location(1) span: vec4f,
  // rgb smoke color, w seed
  @location(2) tint: vec4f,
  // rgb underlight color, w far_glow
  @location(3) under: vec4f,
  // xyz right vector of ribbon, w spare
  @location(4) side: vec4f,
) -> ColV {
  var p = pos.xyz;
  p.y -= fallen(p.xz);
  let sun_side = dot(normalize(side.xyz + vec3f(0.0001, 0.0, 0.0)), frame.sun.xyz);
  return ColV(
    frame.view_proj * vec4f(p, 1.0),
    p,
    vec2f(pos.w, span.x),
    vec4f(tint.rgb, span.y),
    under,
    vec4f(span.z, tint.w, sun_side, span.w),
  );
}

@fragment fn fs_col(in: ColV) -> @location(0) vec4f {
  let u = in.uv.x;
  let v = in.uv.y;
  let t = in.info.x;
  let seed = in.info.y;

  // Slowly rising turbulent billows rolling up the leaning plume.
  let scroll = t * 0.095;
  let uv1 = vec2f(u * 0.34 + 0.5 + seed, v * 1.8 - scroll);
  let uv2 = vec2f(u * 0.72 + 0.2 - seed * 0.7, v * 3.6 - scroll * 1.7);
  let f1 = textureSample(folds, again, uv1);
  let f2 = textureSample(folds, again, uv2);
  let billow = f1.r * 0.65 + f2.r * 0.35;

  // Meandering ragged edges so the column reads as organic billowing smoke, never a straight cone.
  let meander = (f1.g - 0.5) * 0.34 * smoothstep(0.0, 0.35, v);
  let across = abs(u + meander);
  let edge = 1.0 - smoothstep(0.28, 0.96, across - (billow - 0.52) * 0.42);
  // Nought at the sides of the sheet whatever the billows do, so that its edge never shows as a line.
  let sides = 1.0 - smoothstep(0.70, 0.97, abs(u));
  // Its foot is ragged and soft over a long way, so that where the puffs below give way to it no line shows.
  let bot_in = smoothstep(0.0, 0.30, v + (billow - 0.55) * 0.22 - abs(u) * 0.06);
  let top_out = 1.0 - smoothstep(0.68, 1.0, v);
  let share = clamp(in.tint.a * edge * sides * bot_in * top_out * (0.65 + 0.55 * billow), 0.0, 0.90);
  if (share < 0.008) { discard; }

  // Cylindrical shading across the column: sunlit side vs shadow side.
  let bulge = sqrt(max(1.0 - u * u, 0.0));
  let side_lit = u * in.info.z + (f1.g - 0.5) * 0.6 + bulge * 0.25;
  let sun_l = sun_light(in.p);
  let sun_wrap = mix(0.20, 1.0, smoothstep(-0.65, 0.75, side_lit)) * mix(0.72, 1.12, billow);
  let sky = mix(sky_light(vec3f(0.0, -0.3, 0.0)), sky_light(vec3f(0.0, 1.0, 0.0)), smoothstep(0.0, 0.8, v));

  var color = in.tint.rgb * (sun_l * sun_wrap * 0.65 + sky * mix(0.75, 1.05, billow));

  // Warm firelight illuminating ONLY the lowest throat of the smoke column from below!
  let exp_balance = mix(0.18, 0.90, smoothstep(-0.04, 0.22, frame.sun.y));
  let foot_glow = exp(-v * 11.5) * (0.45 + 0.55 * billow) * exp_balance;
  color += in.under.rgb * foot_glow;

  // At > 400 m, a compact glowing ember/flame heart right at the very foot of the column.
  if (in.under.w > 0.01 && v < 0.10) {
    let heart = exp(-v * 34.0) * smoothstep(0.60, 0.0, across) * in.under.w * exp_balance;
    color += vec3f(6.5, 2.0, 0.22) * heart * (0.85 + 0.15 * sin(t * 9.0 + seed * 13.0));
  }

  let out_c = through_air(color, in.p);
  return vec4f(out_c * share, share);
}
