// Automotive exterior body shader for textured GLB vehicles (Kodiak pickup & future workshop vehicles).
// Shares the `Jet` storage table, `parts` node transforms, `sun_map`, and `color_map`/`detail_map` bindings,
// adding automotive two-layer clear coat with horizon reflection, metallic flop, winter salt haze & mud,
// snow accumulation on horizontal ledges, wetness sheen, scuff damage, clean wiper arcs on windscreen glass,
// clear polycarbonate lamp covers, and live tail/brake/turn/reverse/head/marker/plate lamps.

struct CarLit {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) normal: vec3f,
  @location(2) tangent: vec4f,
  @location(3) uv: vec2f,
  @location(4) sun_at: vec3f,
  @location(5) @interpolate(flat) jet: u32,
  @location(6) @interpolate(flat) material: u32,
  @location(7) sun: vec3f,
  @location(8) body_pos: vec3f,
  @location(9) body_n: vec3f,
}

@vertex fn vs_car(c: Corner, @builtin(instance_index) i: u32) -> CarLit {
  let part = parts[jets[i].first_part + c.owner.x];
  let body = vec4f(c.pos, 1.0) * part;
  let bn = normalize(c.normal.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz) + vec3f(0.0, 1e-9, 0.0));
  let tangent = c.tangent.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz);
  let world = jets[i].world;
  let turn = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz);
  var out: CarLit;
  out.clip = jets[i].clip * vec4f(body, 1.0);
  out.p = vec4f(body, 1.0) * world;
  out.normal = bn * turn;
  out.tangent = vec4f(tangent * turn, c.normal.w);
  out.uv = c.uv;
  out.sun_at = vec4f(body + bn * jets[i].lift, 1.0) * jets[i].sun_view;
  out.jet = i;
  out.material = c.owner.y;
  out.sun = sun_light(out.p);
  out.body_pos = body;
  out.body_n = bn;
  return out;
}

// Sharp automotive environment reflection: sky above, crisp horizon ribbon, rich dark asphalt/snow below!
fn car_env_reflect(ray: vec3f, rough: f32, sun: vec3f) -> vec3f {
  let sky = sky_mirror(ray, rough);
  let winter = frame.white.z;
  let sky_up = sky_light(vec3f(0.0, 1.0, 0.0));
  // Rich dark asphalt directly below with crisp contrast against bright winter sky/horizon!
  let road_col = mix(vec3f(0.022, 0.025, 0.030), vec3f(0.055, 0.068, 0.088), winter * 0.65) * (sky_up + sun * 0.14);
  let verge = smoothstep(0.28, 0.78, abs(ray.x)) * winter * 0.45;
  let ground = road_col * (1.0 + verge);
  let sharp = mix(1.0, 0.22, rough);
  let below = smoothstep(0.020 * (2.0 - sharp), -0.038 * (2.0 - sharp), ray.y);
  let horiz_glow = exp(-abs(ray.y) * mix(28.0, 5.5, rough)) * 0.18 * (1.0 - rough * 0.60);
  return mix(sky, ground, below) + sky_light(normalize(vec3f(ray.x, 0.05, ray.z))) * horiz_glow;
}

// Thrown winter slush & mud spray climbing from the wheels in fine diagonal streaks (never round blots!),
// thick behind the arches and on the lower third, thinning upward in fine streaks;
// plus delicate rear powder dusting that gathers on ledges while keeping plate & lamps half clear.
// Shares `road_grime_streaks` in `car_grime.wgsl` with traffic vehicles.
fn car_road_grime(bp: vec3f, bn: vec3f, wear: f32, is_lamp: bool, dot_wide: f32) -> vec2f {
  if (wear <= 0.002) { return vec2f(0.0); }
  let side = abs(bp.x);
  let rear_wake = 1.0 - smoothstep(-2.48, -1.92, bp.z);
  let front_wake = smoothstep(0.32, 0.96, bp.z) * (1.0 - smoothstep(1.16, 1.48, bp.z));
  let side_mask = smoothstep(0.64, 0.90, side);
  let tail_face = 1.0 - smoothstep(-3.04, -2.92, bp.z);
  let arch_boost = max(rear_wake, front_wake * 0.90) * side_mask;
  let reach_y = 0.62 + 0.26 * arch_boost + 0.12 * wear;
  let base = road_grime_streaks(
    bp, bn, rear_wake, front_wake, side_mask, tail_face,
    0.50, 0.70, reach_y, 1.18, wear, vec3f(0.0), dot_wide,
  );
  if (base.x <= 0.0001) { return vec2f(0.0); }

  // Number plate & lamp centres wiped half clear!
  var clear_wipe = 1.0;
  if (bp.z < -3.02 && abs(bp.x) < 0.185 && bp.y > 0.45 && bp.y < 0.64) {
    let p_edge = max(abs(bp.x) / 0.165, abs(bp.y - 0.545) / 0.082);
    clear_wipe = mix(0.20, 0.70, smoothstep(0.55, 1.05, p_edge));
  }
  if (is_lamp) {
    clear_wipe = 0.16 + 0.32 * (1.0 - smoothstep(0.68, 0.90, bp.y));
  }

  let amount = saturate(sqrt(wear) * 1.02 * base.x * clear_wipe);
  return vec2f(amount, base.y);
}

// Rounded snow cushions settled on roof edges, bed rails, rescue box, toolbox, bumper top,
// plus fine powder gathered on tailgate ledges & lower edges of the raised KODIAK letters!
fn car_snow_ledge(bp: vec3f, bn: vec3f, snow_amt: f32, wear: f32, winter: f32) -> f32 {
  let snow_on = max(snow_amt, winter * smoothstep(0.45, 0.85, wear) * 0.55);
  if (snow_on <= 0.01) { return 0.0; }
  var cushion = 0.0;
  if (bn.y > 0.12) {
    let up_soft = smoothstep(0.14, 0.64, bn.y);
    let up_tight = smoothstep(0.32, 0.78, bn.y);
    // 1. Plump rounded snow cushion hugging the cab roof outer edges, drip channels, and rear/front brow
    let roof_ring = max(smoothstep(0.34, 0.66, abs(bp.x)), max(smoothstep(0.08, 0.36, bp.z), 1.0 - smoothstep(-0.68, -0.40, bp.z)));
    let roof_cush = smoothstep(1.80, 1.855, bp.y) * (0.45 + 0.55 * roof_ring) * up_soft;
    // 2. Plump rounded snow cushion along bed top rail caps & tubular steel rails
    let bed_rail = smoothstep(-3.08, -2.96, bp.z) * (1.0 - smoothstep(-0.82, -0.74, bp.z))
                 * smoothstep(0.75, 0.86, abs(bp.x)) * smoothstep(1.14, 1.18, bp.y) * up_soft;
    // 3. Plump rounded snow cushion sitting on the red rescue box & cross-bed toolbox in the bed
    let box_top = smoothstep(-2.42, -2.30, bp.z) * (1.0 - smoothstep(-1.66, -1.54, bp.z))
                * (1.0 - smoothstep(0.42, 0.52, abs(bp.x))) * smoothstep(1.08, 1.14, bp.y);
    let tool_top = smoothstep(-1.26, -1.18, bp.z) * (1.0 - smoothstep(-0.88, -0.80, bp.z))
                 * (1.0 - smoothstep(0.78, 0.85, abs(bp.x))) * smoothstep(1.07, 1.12, bp.y);
    let box_cush = box_top * (0.72 + 0.28 * smoothstep(0.10, 0.32, length(bp.xz - vec2f(0.0, -1.99)))) * up_soft;
    // 4. Crisp snow ridge on top of the rear step bumper deck & hood cowl trough
    let bumper_top = (1.0 - smoothstep(-3.04, -2.94, bp.z)) * smoothstep(0.57, 0.63, bp.y) * (1.0 - smoothstep(0.66, 0.70, bp.y)) * up_tight;
    let hood_cowl = smoothstep(0.98, 1.24, bp.z) * (1.0 - smoothstep(1.55, 2.05, bp.z)) * smoothstep(1.14, 1.20, bp.y) * up_tight;
    // 5. Fine powder gathered on tailgate ledges (upper handle lip, pressing ledge, and KODIAK letter edges!)
    let tail_ledge = (1.0 - smoothstep(-3.05, -2.98, bp.z)) * smoothstep(0.66, 0.72, bp.y) * (1.0 - smoothstep(1.14, 1.18, bp.y)) * up_tight;
    let zone = max(max(roof_cush, bed_rail), max(max(box_cush, tool_top * up_soft * 0.94), max(bumper_top, max(hood_cowl * 0.65, tail_ledge * 0.92))));
    // Only where snow can lie is it worth asking how it lies.
    if (zone > 0.004) {
      let drift = 0.62 * roll(bp * 7.5 + vec3f(41.0, 7.0, 19.0), 256) + 0.38 * roll(bp * 30.0 + vec3f(9.0, 53.0, 23.0), 512);
      cushion = zone * smoothstep(0.12, 0.56, snow_on * 1.22 + (drift - 0.5) * 0.44);
    }
  }

  // Extra fine white powder collected along the lower edges of the raised KODIAK letters & tailgate handle lip!
  if (bp.z < -3.055 && abs(bp.x) < 0.64 && bp.y > 0.855 && bp.y < 1.015) {
    let letter_ledge = smoothstep(0.15, 0.65, abs(bn.y)) * (0.65 + 0.35 * roll(bp * 30.0 + vec3f(9.0, 53.0, 23.0), 512)) * snow_on;
    cushion = max(cushion, letter_ledge * 0.90);
  }

  return saturate(cushion);
}

// Clean swept wiper arcs across the front windscreen (exact pivots matching trim_chassis.py!).
fn wiper_clean_mask(bp: vec3f) -> f32 {
  if (bp.z < 0.35 || bp.y < 1.14) { return 0.0; }
  let q_l = bp.xy - vec2f(-0.44, 1.14);
  let q_r = bp.xy - vec2f( 0.12, 1.14);
  let r_l = length(q_l);
  let r_r = length(q_r);
  let arc_l = smoothstep(0.14, 0.18, r_l) * (1.0 - smoothstep(0.64, 0.69, r_l)) * smoothstep(-0.08, 0.04, q_l.y);
  let arc_r = smoothstep(0.14, 0.18, r_r) * (1.0 - smoothstep(0.64, 0.69, r_r)) * smoothstep(-0.08, 0.04, q_r.y);
  return max(arc_l, arc_r);
}

@fragment fn fs_car_solid(in: CarLit) -> @location(0) vec4f {
  var paint = textureSample(color_map, skin, in.uv);
  var detail = textureSample(detail_map, skin, in.uv);
  let facing = normalize(in.normal);
  let dx_f = dpdx(facing);
  let dy_f = dpdy(facing);
  let bp = in.body_pos;
  let bp_fw = fwidth(bp.xy);
  let bn = normalize(in.body_n);

  let bump = detail.xy * 2.0 - 1.0;
  let across = cross(in.normal, in.tangent.xyz) * in.tangent.w;
  let n = normalize(in.tangent.xyz * bump.x + across * bump.y + facing * sqrt(max(1.0 - dot(bump, bump), 0.02)));

  let j = jets[in.jet];
  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let back = reflect(-v, n);

  let wear = j.up.w;
  let damage = j.coat.w;
  let wet = saturate(frame.road.x);
  let winter = saturate(frame.white.z);
  let snow_amt = saturate(max(j.air.z, max(frame.white.x * 160.0, winter * (frame.white.w * 1.4 + frame.shift.z * 0.7))));

  let is_skin = in.material == SKIN;
  let is_tyre = in.material == TYRE;
  let is_mirror = in.material == VISOR;
  let is_lamp = in.material == LIGHT_RED || in.material == LIGHT_WHITE || in.material == LIGHT_GREEN;

  // Recolour baked neutral `skin` by the player's chosen linear RGB body colour!
  var base_rgb = paint.rgb;
  var rough = clamp(paint.a, 0.05, 1.0);
  var metal = detail.w;
  let ao = detail.z;
  var f0_override = -1.0;

  if (is_skin) {
    let shade_var = clamp(dot(paint.rgb, vec3f(0.3333)) / 0.86, 0.25, 1.15);
    base_rgb = j.paint_light.rgb * shade_var;
    rough = 0.28;
    metal = 0.22;
  } else if (is_mirror) {
    base_rgb = vec3f(0.86, 0.90, 0.92);
    rough = 0.025;
    metal = 0.98;
  } else if (in.material == LIGHT_RED) {
    // Deep ruby-red optical polycarbonate reflector housing clearly red even by day!
    base_rgb = vec3f(0.46, 0.008, 0.005) * (0.68 + 0.32 * ao);
    rough = 0.14;
    metal = 0.10;
  } else if (in.material == LIGHT_GREEN) {
    base_rgb = vec3f(0.82, 0.22, 0.010) * (0.72 + 0.28 * ao);
    rough = 0.12;
    metal = 0.16;
  } else if (in.material == LIGHT_WHITE) {
    base_rgb = vec3f(0.82, 0.85, 0.88) * (0.72 + 0.28 * ao);
    rough = 0.06;
    metal = 0.80;
  } else if (is_tyre) {
    // Nearly black vulcanized carbon rubber (linear albedo ~0.016..0.024 -> rich black under sun, never pale beige!).
    // In winter: crisp snow packed inside deep tread grooves (low AO on tread) + light grey road film on the shoulder only.
    let abs_nx = abs(bn.x);
    let tread_mask = smoothstep(0.48, 0.84, 1.0 - abs_nx);
    let shoulder_mask = smoothstep(0.24, 0.54, abs_nx) * (1.0 - smoothstep(0.70, 0.90, abs_nx));
    let groove_mask = smoothstep(0.72, 0.34, ao);
    let pack_n = roll(bp * 26.0 + vec3f(7.0, 19.0, 3.0), 256);
    let sh_n = roll(bp * 16.0 + vec3f(31.0, 11.0, 5.0), 256);

    let rubber_base = vec3f(0.016, 0.017, 0.019) * (0.58 + 0.42 * ao) * mix(1.0, 0.72, wet);
    let groove_snow = tread_mask * groove_mask * winter * saturate(0.42 + 0.58 * snow_amt + 0.28 * wear) * smoothstep(0.24, 0.68, pack_n);
    let shoulder_film = shoulder_mask * winter * saturate(0.22 + 0.45 * wear + 0.40 * snow_amt) * (0.40 + 0.60 * sh_n) * 0.34;
    let summer_dust = tread_mask * groove_mask * (1.0 - winter) * wear * 0.28;

    var tyre_c = mix(rubber_base, vec3f(0.11, 0.09, 0.07), summer_dust);
    tyre_c = mix(tyre_c, vec3f(0.13, 0.145, 0.16), shoulder_film);
    tyre_c = mix(tyre_c, vec3f(0.68, 0.74, 0.82), groove_snow * 0.88);
    base_rgb = tyre_c;
    rough = mix(0.90, 0.46, wet * 0.65);
    metal = 0.0;
    // Matte carbon rubber has very low dielectric sheen when dry so direct sun never bleaches it beige!
    f0_override = mix(0.010, 0.032, wet);
  } else {
    // Wetness deepens matte plastics/rubber and makes glossy finishes sleeker.
    base_rgb *= mix(1.0, 0.80, wet * (1.0 - metal) * rough);
    rough = mix(rough, max(0.08, rough * 0.48), wet);
    // Keep ultra-dark shut-line cavities & matte black gaskets deep dark without grazing white flashes!
    if (metal < 0.15 && dot(base_rgb, vec3f(0.333)) < 0.015 && rough > 0.70) {
      f0_override = 0.008;
    }
  }

  // Subtle impact scuff marks along lower bumper corners & fender flares when damage > 0.
  var scuff = 0.0;
  if (damage > 0.01 && (is_skin || bp.y < 0.72)) {
    let corner = smoothstep(0.68, 0.96, abs(bp.x)) * (1.0 - smoothstep(0.68, 0.98, bp.y));
    let end_cap = max(smoothstep(2.10, 2.65, bp.z), 1.0 - smoothstep(-2.65, -3.10, bp.z));
    let scratch_n = roll(bp * vec3f(28.0, 42.0, 14.0) + vec3f(5.0, 13.0, 31.0), 512);
    scuff = saturate(damage * corner * end_cap * smoothstep(0.56, 0.82, scratch_n));
    base_rgb = mix(base_rgb, vec3f(0.28, 0.30, 0.33), scuff * 0.82);
    rough = mix(rough, 0.78, scuff);
    metal = mix(metal, 0.15, scuff);
  }

  // Thrown winter slush & fine rear powder dusting.
  var grime = vec2f(0.0);
  if (!is_mirror && !is_tyre) {
    grime = car_road_grime(bp, bn, wear, is_lamp, max(bp_fw.x, bp_fw.y));
  }
  let crust = smoothstep(0.45, 0.82, grime.y);
  // Lower wheel-thrown slush is darker wet grey-brown; upper fine winter powder is crisp pale frost!
  let low_slush_col = mix(vec3f(0.14, 0.15, 0.16), vec3f(0.44, 0.48, 0.52), crust);
  let tail_powder_col = mix(vec3f(0.62, 0.67, 0.74), vec3f(0.84, 0.88, 0.94), crust);
  let is_tail_powder = (1.0 - smoothstep(-3.04, -2.92, bp.z)) * smoothstep(0.66, 0.84, bp.y);
  let winter_grime = mix(low_slush_col, tail_powder_col, is_tail_powder * 0.75);
  let summer_mud = vec3f(0.19, 0.135, 0.088) * (0.65 + 0.55 * grime.y);
  let grime_col = mix(summer_mud, winter_grime, winter);

  // Rounded snow cushions on roof edges, bed rails, rescue box, bumper step, and letter ledges!
  var snow_c = 0.0;
  if (!is_mirror && !is_tyre && !is_lamp) {
    snow_c = car_snow_ledge(bp, bn, snow_amt, wear, winter);
  }

  let lit = sun_reaches(in.sun_at, j.sun_rect);
  let sun = in.sun * lit;
  let ndl = saturate(dot(n, frame.sun.xyz));
  let sky_amb = road_light(n, winter) * (0.32 + 0.68 * ao);

  var light = vec3f(0.0);
  if (is_skin) {
    // ---- Automotive 2-layer metallic clear coat ----
    let flop = mix(0.54, 1.18, pow(nv, 0.62));
    let flake_col = base_rgb * flop;
    let base_rough = steady(rough, dx_f, dy_f);
    let f0_base = mix(vec3f(0.04), base_rgb * 1.35 + vec3f(0.06), j.coat.z);
    let base_diff = flake_col * (1.0 - metal * 0.55) * (sun * ndl + sky_amb);
    let base_spec = gleam(shine(n, v, frame.sun.xyz, base_rough, f0_base)) * sun
                  + car_env_reflect(back, base_rough, in.sun) * sheen(f0_base, base_rough, nv) * (0.38 + 0.62 * ao);
    light = base_diff + base_spec;

    let coat_r = steady(mix(j.coat.y, 0.025, wet), dx_f, dy_f);
    let coat_f = j.coat.x + (1.0 - j.coat.x) * fifth(1.0 - nv);
    let coat_env = car_env_reflect(back, coat_r, in.sun);
    let coat_sun = gleam(shine(n, v, frame.sun.xyz, coat_r, vec3f(j.coat.x))) * sun * 1.35;
    let coat_w = (1.0 - scuff * 0.85);
    light = light * (1.0 - coat_f * coat_w) + (coat_env * (0.45 + 0.55 * ao) * coat_f + coat_sun) * coat_w;
  } else {
    let eff_r = steady(rough, dx_f, dy_f);
    let f0_die = select(0.04, f0_override, f0_override >= 0.0);
    let f0 = mix(vec3f(f0_die), base_rgb, metal);
    let matt = base_rgb * (1.0 - metal);
    let env = car_env_reflect(back, eff_r, in.sun);
    let sun_spec = gleam(shine(n, v, frame.sun.xyz, eff_r, f0)) * sun * select(1.0, 0.28, is_tyre && wet < 0.2);
    light = matt * (sun * ndl + sky_amb)
          + sun_spec
          + env * sheen(f0, eff_r, nv) * (0.30 + 0.70 * ao);
  }

  // Layer thrown winter slush / mud OVER paint and clear coat!
  if (grime.x > 0.001) {
    let grime_lit = grime_col * (sun * ndl + sky_amb);
    light = mix(light, grime_lit, grime.x);
    base_rgb = mix(base_rgb, grime_col, grime.x);
  }

  // Layer soft rounded snow cushions OVER roof edges, bed rails, rescue box, bumper deck & letter ledges!
  if (snow_c > 0.001) {
    // Subtle blue-shadowed cushion edge roll-off + fine snow crystal sparkle gives a plump 3D rounded feel!
    let cush_edge = smoothstep(0.04, 0.42, snow_c);
    let sparkle = smoothstep(0.74, 0.96, roll(bp * 85.0 + vec3f(3.0, 11.0, 17.0), 1024));
    let snow_albedo = mix(vec3f(0.72, 0.78, 0.87), vec3f(0.88, 0.91, 0.96), cush_edge);
    let snow_n = normalize(mix(n, vec3f(0.0, 1.0, 0.0), 0.35 * cush_edge));
    let snow_ndl = saturate(dot(snow_n, frame.sun.xyz));
    let snow_lit = snow_albedo * (sun * snow_ndl * (0.92 + 0.24 * sparkle) + sky_light(snow_n) * (0.76 + 0.24 * ao));
    light = mix(light, snow_lit, snow_c);
    base_rgb = mix(base_rgb, snow_albedo, snow_c);
  }

  // Night driving ambient fill + headlamps from other cars + drag strip floodlights!
  let night = driving_dark();
  if (night > 0.001) {
    let night_fill = headlamps(in.p);
    let night_dim = night * vec3f(0.018, 0.032, 0.063);
    let night_beam = max(night_fill - night_dim, vec3f(0.0));
    let night_diff = base_rgb * (1.0 - metal * 0.82);
    light += night_diff * (night_beam + night_dim * (0.35 + 0.65 * ao) + strip_light(in.p, n));
  }

  // ---- Live automotive lamps (tail, brake, CHMSL, turn, reverse, head, roof markers, plate lamps) ----
  let brake = j.readings.x;
  let rev = j.readings.y;
  let turn_l = j.readings.z;
  let turn_r = j.readings.w;
  let head_g = j.systems.x;
  let tail_g = j.systems.y;
  let occupied = j.air.y > 0.5;
  // Exposure guard keeps saturated red lamps strictly below the film LUT's highlight-bleaching knee at night!
  let red_guard = mix(1.0, 0.28, night);

  if (in.material == LIGHT_RED) {
    if (bp.y > 1.45) {
      // Third brake lamp (CHMSL) on cab roof: deep ruby red glass with 3 tiny hot bulb/LED cores!
      if (brake > 0.04) {
        let uc = bp.x / 0.100;
        let vc = (bp.y - 1.855) / 0.018;
        let edge_c = 1.0 - 0.45 * smoothstep(0.62, 1.05, max(abs(uc), abs(vc)));
        let d0 = bp.x / 0.022;
        let d1 = (abs(bp.x) - 0.056) / 0.020;
        let core_c = exp(-vc * vc * 7.5) * max(exp(-(d0 * d0)), exp(-(d1 * d1)));
        let chmsl_col = (vec3f(1.25, 0.0035, 0.0012) * (0.42 + 0.58 * edge_c) + vec3f(2.40, 0.16, 0.012) * core_c) * brake * red_guard;
        light = light * 0.45 + chmsl_col;
      }
    } else {
      // Main tail & brake chambers (upper pod y=1.024, lower pod y=0.748, |x|=0.905):
      // Small hot bulb core, deep saturated ruby red glass around it, optical flutes, NEVER washes out to pink!
      let is_upper = bp.y > 0.86;
      let cy = select(0.748, 1.024, is_upper);
      let hy = select(0.064, 0.118, is_upper);
      let u = (abs(bp.x) - 0.905) / 0.068;
      let v_l = (bp.y - cy) / hy;
      let r = length(vec2f(u, v_l * 0.92));
      let vis_y = 1.0 - smoothstep(0.004, 0.016, bp_fw.y);
      let vis_x = 1.0 - smoothstep(0.005, 0.018, bp_fw.x);
      let flute = 1.0 + 0.14 * cos(bp.y * 230.0) * vis_y + 0.08 * cos(bp.x * 190.0) * vis_x;
      let edge = 1.0 - 0.42 * smoothstep(0.60, 1.08, max(abs(u), abs(v_l)));
      let core = exp(-r * r * 14.0);
      let halo = (0.36 + 0.64 * exp(-r * r * 2.1)) * edge * flute;

      let run_on = select(0.0, max(tail_g, 0.14 * night), occupied);
      if (run_on > 0.01) {
        light += vec3f(0.24, 0.0010, 0.0004) * run_on * (0.45 + 0.55 * halo) * red_guard;
      }
      if (brake > 0.02) {
        let deep_red = vec3f(1.38, 0.0038, 0.0012) * halo;
        let hot_bulb = vec3f(2.65, 0.18, 0.014) * core;
        light = light * 0.45 + (deep_red + hot_bulb) * brake * red_guard;
      }
    }
  } else if (in.material == LIGHT_WHITE) {
    if (bp.z > 0.2) {
      light += vec3f(6.5, 6.0, 4.9) * head_g;
    } else if (bp.y > 1.55) {
      light += vec3f(2.6, 2.5, 2.2) * rev * night;
    } else if (bp.y > 0.66) {
      // Rear reverse lamps: bright cool white ONLY when in reverse!
      light += vec3f(5.8, 6.0, 6.4) * rev;
    } else {
      light += vec3f(2.4, 2.1, 1.6) * tail_g;
    }
  } else if (in.material == LIGHT_GREEN) {
    if (bp.y > 1.65) {
      light += vec3f(3.2, 1.05, 0.05) * tail_g;
    } else {
      let is_left = bp.x < 0.0;
      let sig = select(turn_r, turn_l, is_left);
      let marker = tail_g * 0.32;
      light += vec3f(4.4, 1.38, 0.06) * (sig + marker);
    }
  }

  // Deep red brake/tail bounce glow onto nearby rear bumper, tailgate corners, and cab roof lip below CHMSL!
  let tail_power = max(brake, select(0.0, tail_g * 0.18, occupied));
  if (!is_lamp && tail_power > 0.02) {
    // Bounce from left/right tail lamps onto chrome bumper top/corners & bed corner
    if (bp.z < -2.75 && bp.y < 1.25) {
      let lamp_p = vec3f(select(-0.905, 0.905, bp.x >= 0.0), 0.90, -3.11);
      let d_vec = lamp_p - bp;
      let d2 = dot(d_vec, d_vec);
      let d = sqrt(d2 + 1e-4);
      let face_w = 0.28 + 0.72 * saturate(dot(bn, d_vec / d));
      let falloff = (1.0 - smoothstep(0.14, 0.88, d)) / (0.045 + d2 * 9.0);
      let surf = base_rgb + vec3f(0.24) * metal;
      light += vec3f(0.85, 0.015, 0.004) * surf * tail_power * face_w * falloff * red_guard;
    }
    // Bounce from roof third brake lamp (CHMSL) onto exterior rear roof header ONLY (never inside cab!)
    if (brake > 0.02 && bp.y > 1.72 && bp.z < -0.63 && bp.z > -0.95 && abs(bp.x) < 0.42 && bn.z < 0.10) {
      let d_ch = vec3f(0.0, 1.855, -0.70) - bp;
      let d2 = dot(d_ch, d_ch);
      let d = sqrt(d2 + 1e-4);
      let falloff = (1.0 - smoothstep(0.06, 0.38, d)) / (0.035 + d2 * 14.0);
      light += vec3f(0.65, 0.012, 0.003) * (base_rgb + vec3f(0.08)) * brake * falloff * red_guard;
    }
  }

  return vec4f(through_air(light, in.p), 1.0);
}

// Glass tint pass (multiplicative FILTER blend): tinted glazing showing interior & driver through it,
// plus crystal-clear polycarbonate lamp covers!
@fragment fn fs_car_tint(in: CarLit) -> @location(0) vec4f {
  let n_raw = normalize(in.normal);
  let n = select(n_raw, -n_raw, dot(n_raw, in.p) > 0.0);
  let nv = saturate(dot(n, normalize(-in.p)));
  let is_lens = in.material == HUD_GLASS;

  if (is_lens) {
    // Crystal-clear outer headlamp & taillamp covers (let >92% of reflector glow through!)
    let refl = 0.05 + 0.35 * pow(1.0 - nv, 4.0);
    let through = vec3f(0.95, 0.96, 0.97) * (1.0 - refl);
    return vec4f(through, 1.0 - dot(through, vec3f(0.3, 0.6, 0.1)));
  }

  // Automotive cab glazing: lighter on windscreen (with upper blue-grey solar shade band),
  // medium privacy smoke tint on rear & side windows so interior & driver stay clearly visible!
  let bp = in.body_pos;
  let is_ws = bp.z > 0.32;
  var clear_col = select(vec3f(0.46, 0.52, 0.54), vec3f(0.76, 0.82, 0.84), is_ws);
  if (is_ws) {
    let header = smoothstep(1.66, 1.81, bp.y);
    clear_col = mix(clear_col, vec3f(0.28, 0.42, 0.52), header * 0.72);
  }
  let mirror = 0.07 + 0.56 * pow(1.0 - nv, 3.5);
  let through = pow(clear_col, vec3f(1.0 / max(nv, 0.34))) * (1.0 - mirror);
  return vec4f(through, 1.0 - dot(through, vec3f(0.3, 0.6, 0.1)));
}

// Glass reflection pass (additive ADD blend): sharp sky & horizon reflection + wiper-cleaned windscreen haze!
@fragment fn fs_car_glint(in: CarLit) -> @location(0) vec4f {
  let n_raw = normalize(in.normal);
  let n = select(n_raw, -n_raw, dot(n_raw, in.p) > 0.0);
  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let back = reflect(-v, n);
  let is_lens = in.material == HUD_GLASS;
  let j = jets[in.jet];

  let lit = sun_reaches(in.sun_at, j.sun_rect);
  let polish = steady(select(0.035, 0.055, is_lens), dpdx(n), dpdy(n));
  let fres = select(0.065 + 0.58 * pow(1.0 - nv, 3.5), 0.05 + 0.48 * pow(1.0 - nv, 4.0), is_lens);
  var refl = car_env_reflect(back, polish, in.sun) * fres;
  refl += min(shine(n, v, frame.sun.xyz, polish, vec3f(select(0.09, 0.06, is_lens))), vec3f(4.0)) * in.sun * lit;

  // Frost / road spray / snow film on outer unwiped corners of windscreen when wet or snowing,
  // leaving crisp clean patches where the wipers sweep!
  if (!is_lens) {
    let bp = in.body_pos;
    let wet = saturate(frame.road.x);
    let snow_amt = saturate(frame.white.z * (frame.white.w * 1.4 + frame.shift.z * 0.7));
    let haze_level = saturate(max(j.up.w * 0.35, max(wet * 0.30, snow_amt * 0.65)));
    if (bp.z > 0.32 && haze_level > 0.02) {
      let clean = wiper_clean_mask(bp);
      let film = haze_level * (1.0 - clean);
      let film_col = mix(vec3f(0.32, 0.34, 0.36), vec3f(0.75, 0.80, 0.86), frame.white.z);
      let amb = sky_light(n) + in.sun * lit * saturate(dot(n, frame.sun.xyz));
      refl += film_col * amb * film * 0.42;
    }
  }

  return vec4f(refl * past_near_air(in.p), 0.0);
}
