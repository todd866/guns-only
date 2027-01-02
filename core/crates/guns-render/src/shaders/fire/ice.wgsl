// Wet ground turning into a clear shining ice rink with the fire mirrored in it (over snow,
// with soft organic edges and never squares), plus growing crystalline icicles at the eaves.
// Goes after FRAME_WGSL and LIGHT_WGSL.

fn h21_i(p: vec2f) -> f32 {
  var q = fract(p * vec2f(127.1, 311.7));
  q += dot(q, q + 34.5);
  return fract(q.x * q.y);
}

fn n2_i(p: vec2f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(h21_i(i), h21_i(i + vec2f(1.0, 0.0)), u.x),
    mix(h21_i(i + vec2f(0.0, 1.0)), h21_i(i + vec2f(1.0, 1.0)), u.x),
    u.y,
  );
}

fn fbm_i(p: vec2f) -> f32 {
  return n2_i(p) * 0.55 + n2_i(p * 2.17 + vec2f(5.3, 1.7)) * 0.30 + n2_i(p * 4.51 + vec2f(2.9, 8.1)) * 0.15;
}

// Mirror reflection of the burning fire's flames in a glossy wet or icy horizontal surface.
fn mirrored_fire(p: vec3f, n: vec3f, v: vec3f, rough: f32) -> vec3f {
  if (frame.fires[0].w <= 0.0) { return vec3f(0.0); }
  let r = reflect(v, n);
  let t = frame.sun.w;
  var refl = vec3f(0.0);
  for (var i = 0u; i < 4u; i++) {
    let g = frame.fires[i];
    if (g.w <= 0.0) { break; }
    // Reflect toward the luminous flame body rising above the hearth center.
    let to_fire = (g.xyz + vec3f(0.0, 1.8, 0.0)) - p;
    let dist = max(length(to_fire), 1.0);
    if (dist > 80.0) { continue; }
    let l = to_fire / dist;
    // Anisotropic-like vertical fire streak in the glossy reflection!
    let horiz_align = max(dot(normalize(vec2f(r.x, r.z) + vec2f(1e-5)), normalize(vec2f(l.x, l.z) + vec2f(1e-5))), 0.0);
    let vert_diff = abs(r.y - l.y);
    let tight = mix(28.0, 6.0, clamp(rough * 3.5, 0.0, 1.0));
    let lobe = pow(horiz_align, tight) * exp(-vert_diff * vert_diff * mix(18.0, 4.5, clamp(rough * 3.0, 0.0, 1.0)));
    let flicker = 0.86 + 0.14 * sin(t * 11.3 + f32(i) * 2.7 + p.x * 1.4);
    let exp_balance = mix(0.22, 1.0, smoothstep(-0.04, 0.22, frame.sun.y));
    let power = pow(g.w * 0.001, 0.55) * 4.4 * exp_balance / (1.0 + dist * 0.035);
    let fire_col = mix(vec3f(2.6, 0.65, 0.07), vec3f(3.8, 1.65, 0.32), pow(horiz_align, 36.0));
    refl += fire_col * lobe * power * flicker;
  }
  return refl;
}

// ---- Part 1: Wet yard and frozen ice rink ----

struct RinkV {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // World xz (mod small period) for seamless procedural organic edges & frozen ripples.
  @location(2) world_xz: vec2f,
  // x water (mm), y ice (mm)
  @location(3) wet_ice: vec2f,
}

@vertex fn vs_rink(
  @location(0) pos: vec3f,
  @location(1) water: f32,
  @location(2) norm: vec3f,
  @location(3) ice: f32,
  @location(4) world_xz: vec2f,
) -> RinkV {
  var p = pos;
  p.y -= fallen(p.xz);
  var clip = frame.view_proj * vec4f(p, 1.0);
  // Sit cleanly over the ground & snow without z-fighting.
  clip.z *= 1.0 + 0.0009 + 0.00002 * length(p);
  return RinkV(clip, p, norm, world_xz, vec2f(water, ice));
}

@fragment fn fs_rink(in: RinkV) -> @location(0) vec4f {
  let water = max(in.wet_ice.x, 0.0);
  let ice = max(in.wet_ice.y, 0.0);
  let total = water + ice;
  if (total < 0.01) { discard; }

  // Organic puddle/sheet boundary warped strongly by two-scale noise — feathered irregular fingers, NEVER oval or square!
  let macro_n = fbm_i(in.world_xz * 0.16 + vec2f(1.3, 4.7));
  let edge_noise = fbm_i(in.world_xz * 0.52);
  let fine = fbm_i(in.world_xz * 2.1 + vec2f(3.7, 9.1));
  let warp = (macro_n - 0.5) * 0.42 + (edge_noise - 0.5) * 0.24;
  let depth_sig = water * 0.52 + ice * 0.88;
  let cover = smoothstep(0.10, 0.72, depth_sig + warp) * smoothstep(0.015, 0.14, depth_sig);
  if (cover < 0.01) { discard; }

  let freeze = clamp(ice / max(total, 0.01), 0.0, 1.0);
  let ice_sheet = smoothstep(0.18, 0.78, freeze + (fine - 0.5) * 0.25);

  // Subtle frozen flow ripples on ice, tiny wind ripples on standing water.
  let t = frame.sun.w;
  let r_p = in.world_xz * 1.85 + vec2f(0.0, (1.0 - ice_sheet) * t * 0.35);
  let rx = n2_i(r_p + vec2f(0.12, 0.0)) - n2_i(r_p - vec2f(0.12, 0.0));
  let rz = n2_i(r_p + vec2f(0.0, 0.12)) - n2_i(r_p - vec2f(0.0, 0.12));
  let bump = mix(0.22, 0.14, ice_sheet);
  let n = normalize(normalize(in.n) + vec3f(rx * bump, 0.0, rz * bump));
  let v = normalize(in.p);
  let ndv = max(-dot(n, v), 0.0);

  // Dark wet slush/ground vs clear glacial shining ice rink!
  let wet_base = vec3f(0.025, 0.034, 0.048) * (0.85 + 0.30 * fine);
  let frost_edge = (1.0 - smoothstep(0.18, 0.80, cover)) * frame.white.z;
  let ice_base = mix(vec3f(0.07, 0.14, 0.22), vec3f(0.45, 0.56, 0.68), frost_edge * 0.55 + fine * 0.14);
  let albedo = mix(wet_base, ice_base, ice_sheet);

  let rough = mix(0.12, 0.035, ice_sheet) + frost_edge * 0.14;
  let fres = clamp(mix(0.08, 0.14, ice_sheet) + 0.86 * pow(1.0 - ndv, 3.6), 0.08, 0.98);

  let sun = sun_light(in.p);
  let sky = sky_light(n);
  let env = sky_mirror(reflect(v, n), rough);
  let fire_diff = fire_light(in.p);
  let fire_mirror = mirrored_fire(in.p, n, v, rough);

  // Crisp solar specular highlight on the ice & wet puddles.
  let h_vec = normalize(frame.sun.xyz - v);
  let ndh = max(dot(n, h_vec), 0.0);
  let spec_pow = mix(64.0, 260.0, ice_sheet);
  let sun_glint = sun * pow(ndh, spec_pow) * mix(0.9, 3.2, ice_sheet);

  let diffuse = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) * 0.85 + sky + fire_diff);
  let spec = (env * mix(0.85, 1.15, ice_sheet) + sun_glint + fire_mirror) * fres;
  let color = diffuse * (1.0 - fres * 0.62) + spec;

  // Soft blended edges over snow/road; thicker & more mirror-like in deep ice pools.
  let alpha = clamp(cover * mix(0.76, 0.90, ice_sheet) * (0.78 + 0.22 * fres), 0.0, 0.94);
  let out_c = through_air(color, in.p);
  return vec4f(out_c * alpha, alpha);
}

// ---- Part 1b: Burnt ground under a fire on open land ----
// Black where it has burnt, a thin line of glowing embers where it eats forward, and whatever grew there
// untouched in front. `water` carries how burnt, `ice` how hot.

@fragment fn fs_scorch(in: RinkV) -> @location(0) vec4f {
  let burnt = clamp(in.wet_ice.x, 0.0, 1.0);
  let hot = clamp(in.wet_ice.y, 0.0, 1.0);
  if (burnt + hot < 0.02) { discard; }
  let big = fbm_i(in.world_xz * 0.11 + vec2f(7.1, 2.3));
  let mid = fbm_i(in.world_xz * 0.45 + vec2f(1.9, 5.5));
  let fine = fbm_i(in.world_xz * 2.3);
  // A ragged rim, never a square: the field is warped at two sizes before it is cut.
  let edge = burnt + (big - 0.5) * 0.38 + (mid - 0.5) * 0.22;
  let cover = smoothstep(0.16, 0.42, edge);
  // The line where it eats forward: hot ground that is not yet black.
  let line_at = smoothstep(0.14, 0.26, edge) * (1.0 - smoothstep(0.30, 0.44, edge));
  let embers = line_at * smoothstep(0.15, 0.55, hot + (fine - 0.5) * 0.5) * smoothstep(0.35, 0.75, mid + fine * 0.4);
  // Coals that still glow behind it, in specks.
  let specks = cover * smoothstep(0.55, 0.9, hot) * smoothstep(0.72, 0.9, fine);
  let glow = embers + specks * 0.5;
  if (cover + glow < 0.01) { discard; }

  let n = normalize(in.n);
  let ash = mix(vec3f(0.016, 0.014, 0.013), vec3f(0.075, 0.070, 0.064), smoothstep(0.55, 0.85, fine) * 0.7);
  let scorched = mix(vec3f(0.060, 0.040, 0.022), ash, smoothstep(0.30, 0.60, edge));
  let lit = sun_light(in.p) * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) + fire_light(in.p);
  let flicker = 0.75 + 0.25 * n2_i(in.world_xz * 1.3 + vec2f(frame.sun.w * 2.1, 0.0));
  let exp_balance = mix(0.25, 1.0, smoothstep(-0.04, 0.22, frame.sun.y));
  let ember = mix(vec3f(2.2, 0.32, 0.03), vec3f(5.5, 1.6, 0.18), fine) * glow * flicker * exp_balance;
  let alpha = clamp(max(cover * 0.93, glow * 0.8), 0.0, 0.95);
  let color = (scorched * lit * cover * 0.93 + ember) / max(alpha, 0.01);
  return vec4f(through_air(color, in.p) * alpha, alpha);
}

// ---- Part 2: Growing crystalline icicles at the eaves ----

struct IcicleV {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // x along icicle (0 top root .. 1 sharp tip), y seed
  @location(2) uv: vec2f,
}

@vertex fn vs_icicle(
  @location(0) pos: vec3f,
  @location(1) along: f32,
  @location(2) norm: vec3f,
  @location(3) seed: f32,
) -> IcicleV {
  var p = pos;
  p.y -= fallen(p.xz);
  return IcicleV(frame.view_proj * vec4f(p, 1.0), p, norm, vec2f(along, seed));
}

@fragment fn fs_icicle(in: IcicleV) -> @location(0) vec4f {
  let n = normalize(in.n);
  let v = normalize(in.p);
  let ndv = max(-dot(n, v), 0.0);
  let fres = 0.08 + 0.88 * pow(1.0 - ndv, 3.2);

  let sun = sun_light(in.p);
  let sky = sky_light(n);
  let fire = fire_light(in.p);
  let env = sky_mirror(reflect(v, n), 0.05);

  // Clear blue-white crystalline ice catching bright sunlight and warm refracted firelight!
  let crystal = mix(vec3f(0.32, 0.48, 0.62), vec3f(0.62, 0.76, 0.88), in.uv.x * 0.45);
  let h_vec = normalize(frame.sun.xyz - v);
  let glint = sun * pow(max(dot(n, h_vec), 0.0), 110.0) * 3.0;
  let internal = crystal * (sky * 0.85 + sun * (0.40 + 0.60 * max(dot(n, frame.sun.xyz), 0.0)) + fire * 1.10);
  let color = internal * (1.0 - fres * 0.55) + (env + glint + fire * 0.65) * fres;
  let alpha = clamp(mix(0.76, 0.52, in.uv.x) + fres * 0.22, 0.0, 0.92);
  let out_c = through_air(color, in.p);
  return vec4f(out_c * alpha, alpha);
}
