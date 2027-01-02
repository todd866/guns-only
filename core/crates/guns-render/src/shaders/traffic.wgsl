// Instanced exterior shader for all six workshop traffic & parked vehicles (saloon, estate, SUV,
// work pickup with separate bed cap, delivery van, school bus).
// Shares one 1024x1024 CC0 trim-sheet PBR atlas (traffic_color.webp + traffic_detail.webp) and
// shares `road_grime_streaks` in `car_grime.wgsl` with the player's pickup (`car.wgsl`).
// All cars of one (kind, lod) draw in a single instanced draw call.
// Goes after frame, light, near_air, shine, material_constants(), and car_grime.wgsl.

struct Traffic {
  // Body to clip space.
  clip: mat4x4f,
  // Body to world, relative to the eye.
  world: mat3x4f,
  // rgb linear basecoat paint, w metallic flake share (0..1).
  paint: vec4f,
  // x: front_axle_z, y: windscreen_top_z, z: waist_y, w: roof_y (all body metres).
  geom: vec4f,
  // x: rocker_y, y: handle_y, z: tail_z, w: rear_axle_z (all body metres).
  bounds: vec4f,
  // x: head_glow, y: tail_run_glow, z: brake_glow, w: signed turn indicator (-1..+1).
  lamps: vec4f,
  // x: road_dirt (0..1), y: frost (0..1), z: scraped_windscreen (0..1), w: per_car_seed (0..1).
  wear: vec4f,
  // x: first_part, y: flags (1=bus, 2=snow_cap, 4=parked, 8=far_solid_glass), z: kind, w: pad.
  info: vec4u,
}

@group(1) @binding(0) var<storage, read> traffic: array<Traffic>;
@group(1) @binding(1) var<storage, read> traffic_parts: array<mat3x4f>;

@group(2) @binding(0) var color_map: texture_2d<f32>;
@group(2) @binding(1) var detail_map: texture_2d<f32>;
@group(2) @binding(2) var skin: sampler;

override RICH: bool = false;

struct Corner {
  @location(0) pos: vec3f,
  @location(1) owner: vec4u,
  @location(2) normal: vec4f,
  @location(3) tangent: vec4f,
  @location(4) uv: vec2f,
  @location(5) seen: vec4f,
  @location(6) second: vec4f,
}

struct TrafficLit {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) normal: vec3f,
  @location(2) tangent: vec4f,
  @location(3) uv: vec2f,
  @location(4) @interpolate(flat) car: u32,
  @location(5) @interpolate(flat) material: u32,
  @location(6) sun: vec3f,
  @location(7) body_pos: vec3f,
  @location(8) body_n: vec3f,
}

@vertex fn vs_traffic(c: Corner, @builtin(instance_index) i: u32) -> TrafficLit {
  let row = traffic[i];
  let part = traffic_parts[row.info.x + c.owner.x];
  let body = vec4f(c.pos, 1.0) * part;
  let bn = normalize(c.normal.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz) + vec3f(0.0, 1e-9, 0.0));
  let tangent = c.tangent.xyz * mat3x3f(part[0].xyz, part[1].xyz, part[2].xyz);
  let world = row.world;
  let turn = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz);
  var out: TrafficLit;
  out.clip = row.clip * vec4f(body, 1.0);
  out.p = vec4f(body, 1.0) * world;
  out.normal = bn * turn;
  out.tangent = vec4f(tangent * turn, c.normal.w);
  out.uv = c.uv;
  out.car = i;
  out.material = c.owner.y;
  out.sun = sun_light(out.p);
  out.body_pos = body;
  out.body_n = bn;
  return out;
}

fn traffic_gleam(shone: vec3f) -> vec3f {
  return shone / (1.0 + max(shone.r, max(shone.g, shone.b)) / 0.25);
}

// Crisp automotive reflection: sky above, horizon band, darker asphalt/snow street below.
fn traffic_env(ray: vec3f, rough: f32, sun: vec3f) -> vec3f {
  let sky = sky_mirror(ray, rough);
  let winter = frame.white.z;
  let sky_up = sky_light(vec3f(0.0, 1.0, 0.0));
  let road_col = mix(vec3f(0.024, 0.027, 0.032), vec3f(0.062, 0.074, 0.094), winter * 0.65) * (sky_up + sun * 0.14);
  let verge = smoothstep(0.28, 0.78, abs(ray.x)) * winter * 0.45;
  let ground = road_col * (1.0 + verge);
  let sharp = mix(1.0, 0.24, rough);
  let below = smoothstep(0.020 * (2.0 - sharp), -0.040 * (2.0 - sharp), ray.y);
  let horiz_glow = exp(-abs(ray.y) * mix(26.0, 5.5, rough)) * 0.18 * (1.0 - rough * 0.60);
  return mix(sky, ground, below) + sky_light(normalize(vec3f(ray.x, 0.05, ray.z))) * horiz_glow;
}

// Thin fine-streak road film via shared `road_grime_streaks` in `car_grime.wgsl`:
// thickest behind front & rear wheels and along the sills, strictly ending below the door handles!
fn traffic_grime(bp: vec3f, bn: vec3f, geom: vec4f, bounds: vec4f, wear: f32, seed: f32, is_lamp: bool, dot_wide: f32) -> vec2f {
  if (wear <= 0.005) { return vec2f(0.0); }
  let front_z = geom.x;
  let rear_z = bounds.w;
  let rocker_y = bounds.x;
  let handle_y = bounds.y;
  let tail_z = bounds.z;

  // Spray wakes strictly behind the front wheel arch and behind the rear wheel arch.
  let front_wake = smoothstep(front_z - 1.10, front_z - 0.45, bp.z) * (1.0 - smoothstep(front_z - 0.18, front_z + 0.05, bp.z));
  let rear_wake = 1.0 - smoothstep(rear_z - 0.30, rear_z + 0.08, bp.z);
  let side_mask = smoothstep(0.45, 0.85, abs(bn.x));
  let tail_face = smoothstep(-0.38, -0.78, bn.z) * (1.0 - smoothstep(tail_z - 0.05, tail_z + 0.35, bp.z));

  let low_y0 = rocker_y + 0.04;
  let low_y1 = mix(rocker_y, handle_y, 0.42);
  let arch_boost = max(rear_wake, front_wake * 0.90) * side_mask;
  // Strictly below door handle height on flanks!
  let reach_y = min(handle_y - 0.18, low_y1 + 0.18 * arch_boost + 0.08 * wear);
  let tail_top_y = mix(handle_y, geom.z, 0.65);

  let seed_shift = vec3f(seed * 37.0, seed * 13.0, seed * 53.0);
  let base = road_grime_streaks(
    bp, bn, rear_wake, front_wake, side_mask, tail_face,
    low_y0, low_y1, reach_y, tail_top_y, wear, seed_shift, dot_wide,
  );
  if (base.x <= 0.0005) { return vec2f(0.0); }

  // Enforce clean cutoff strictly below door handles on flanks (rear face keeps subtle fine mist).
  let below_handles = 1.0 - smoothstep(handle_y - 0.16, handle_y - 0.02, bp.y);
  let height_guard = max(below_handles, tail_face * (1.0 - smoothstep(geom.z - 0.08, geom.z + 0.08, bp.y)) * 0.55);
  let lamp_guard = select(1.0, 0.18, is_lamp);
  // Thin translucent salt/dust film (strongest near sill, fine wispy streaks tapering out below handles).
  let amount = saturate(sqrt(wear) * 0.48 * base.x * height_guard * lamp_guard);
  return vec2f(amount, base.y);
}

// Parked window frost and hand-scraped clear windscreen patch on some parked cars.
fn window_frost_cover(bp: vec3f, bn: vec3f, geom: vec4f, frost: f32, scraped: f32, seed: f32) -> f32 {
  if (frost <= 0.01) { return 0.0; }
  let shift = vec3f(seed * 41.0, seed * 19.0, seed * 67.0);
  let crystal_a = roll(bp * vec3f(14.0, 14.0, 14.0) + shift, 256);
  let crystal_b = roll(bp * vec3f(36.0, 36.0, 36.0) + shift * 2.1, 512);
  let rim = smoothstep(0.05, 0.45, abs(bp.y - 0.5 * (geom.z + geom.w)) / max(0.5 * (geom.w - geom.z), 0.18));
  var cover = saturate(frost * (0.68 + 0.32 * rim + 0.24 * (crystal_a - 0.5) + 0.14 * (crystal_b - 0.5)));

  // Hand-scraped clear patch on the driver's side of the front windscreen (and a small passenger swipe).
  let on_ws = (bp.z > geom.y - 0.08) && (bn.z > 0.32);
  if (scraped > 0.05 && on_ws) {
    let mid_y = mix(geom.z, geom.w, 0.48);
    let span_y = max(geom.w - geom.z, 0.35) * 0.42;
    let streak = (roll(bp * vec3f(28.0, 4.5, 18.0) + shift, 256) - 0.5) * 0.08;
    let drv_dx = (bp.x + 0.34) / 0.34;
    let drv_dy = (bp.y - mid_y + streak) / span_y;
    let drv_r = sqrt(drv_dx * drv_dx * 0.85 + drv_dy * drv_dy);
    let drv_clear = 1.0 - smoothstep(0.72, 1.02, drv_r);
    let pax_dx = (bp.x - 0.30) / 0.26;
    let pax_dy = (bp.y - mid_y - streak) / (span_y * 0.82);
    let pax_r = sqrt(pax_dx * pax_dx + pax_dy * pax_dy);
    let pax_clear = (1.0 - smoothstep(0.65, 0.96, pax_r)) * smoothstep(0.45, 0.75, scraped);
    let cleared = max(drv_clear, pax_clear) * scraped;
    cover *= (1.0 - cleared * 0.94);
  }
  return cover;
}

@fragment fn fs_traffic_solid(in: TrafficLit) -> @location(0) vec4f {
  // Sample textures and compute screen-space derivatives in uniform control flow.
  let paint_tex = textureSample(color_map, skin, in.uv);
  let detail_tex = textureSample(detail_map, skin, in.uv);
  let facing = normalize(in.normal);
  let dx_f = dpdx(facing);
  let dy_f = dpdy(facing);
  let bp = in.body_pos;
  let bp_fw = fwidth(bp);
  let bn = normalize(in.body_n);

  let bump = detail_tex.xy * 2.0 - 1.0;
  let across = cross(in.normal, in.tangent.xyz) * in.tangent.w;
  let n = normalize(in.tangent.xyz * bump.x + across * bump.y + facing * sqrt(max(1.0 - dot(bump, bump), 0.02)));

  let t = traffic[in.car];
  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let back = reflect(-v, n);

  let flags = t.info.y;
  let is_bus = (flags & 1u) != 0u;
  let is_parked = (flags & 4u) != 0u;
  let is_far_glass = (flags & 8u) != 0u;

  let dirt = t.wear.x;
  let frost = t.wear.y;
  let scraped = t.wear.z;
  let seed = t.wear.w;
  let wet = saturate(frame.road.x);
  let winter = saturate(frame.white.z);

  let is_skin = in.material == SKIN;
  let is_tyre = in.material == TYRE;
  let is_snow_cap = in.material == SEAT;
  let is_visor = in.material == VISOR;
  let is_lamp = (in.material == LIGHT_RED) || (in.material == LIGHT_WHITE) || (in.material == LIGHT_GREEN);

  let ao = detail_tex.z;
  let sun = in.sun * 0.88;
  let ndl = saturate(dot(n, frame.sun.xyz));
  let sky_amb = road_light(n, winter) * (0.34 + 0.66 * ao);

  // ---- Thick rounded 10-20 cm snow lid with broken edge on roof, bonnet & boot ----
  if (is_snow_cap) {
    let grain = roll(bp * 28.0 + vec3f(seed * 31.0, 5.0, seed * 17.0), 512);
    let sparkle = smoothstep(0.76, 0.96, roll(bp * 82.0 + vec3f(seed * 19.0, 11.0, 7.0), 1024));
    let soft_edge = smoothstep(0.05, 0.58, bn.y);
    // Blue-shadowed curved snow underside/lip rolling smoothly into bright cold snow crown
    let snow_col = mix(vec3f(0.68, 0.75, 0.86), vec3f(0.89, 0.92, 0.97), 0.45 + 0.55 * soft_edge) * (0.94 + 0.12 * grain);
    let rim = pow(1.0 - nv, 2.2) * 0.14 * (0.4 + 0.6 * soft_edge);
    var snow_lit = snow_col * (sun * (ndl * (0.92 + 0.22 * sparkle) + 0.08 * soft_edge)
                             + sky_light(n) * (0.76 + 0.24 * soft_edge)
                             + sky_light(vec3f(0.0, 1.0, 0.0)) * rim);
    let night = driving_dark();
    if (night > 0.001) {
      snow_lit += snow_col * (headlamps(in.p) + strip_light(in.p, n));
    }
    return vec4f(through_air(snow_lit, in.p), 1.0);
  }

  // ---- LOD2/LOD3 opaque dark reflective glass (matches LOD0/1 glazing with zero extra draw call!) ----
  if (is_visor && is_far_glass) {
    let polish = steady(0.045, dx_f, dy_f);
    let fres = 0.075 + 0.56 * fifth(1.0 - nv);
    let dark_cabin = vec3f(0.016, 0.020, 0.024) * (sun * ndl * 0.25 + sky_amb);
    var glass_lit = dark_cabin * (1.0 - fres)
                  + traffic_env(back, polish, in.sun) * fres
                  + traffic_gleam(shine(n, v, frame.sun.xyz, polish, vec3f(0.08))) * sun;
    let is_ws = (bp.z > t.geom.y - 0.08) && (bn.z > 0.30);
    let cover = window_frost_cover(bp, bn, t.geom, frost, scraped, seed);
    if (cover > 0.01) {
      // Windscreen frost stays bright crisp frost; side/rear frost is grey and half clear!
      let frost_col = select(vec3f(0.46, 0.50, 0.55), vec3f(0.76, 0.82, 0.89), is_ws);
      let frost_w = select(0.44, 0.78, is_ws);
      let frost_lit = frost_col * (sun * ndl + sky_light(n) * 0.82);
      glass_lit = mix(glass_lit, frost_lit, cover * frost_w);
    }
    let night = driving_dark();
    if (night > 0.001) {
      glass_lit += vec3f(0.04, 0.05, 0.06) * (headlamps(in.p) + strip_light(in.p, n));
    }
    return vec4f(through_air(glass_lit, in.p), 1.0);
  }

  var base_rgb = paint_tex.rgb;
  var rough = clamp(paint_tex.a, 0.05, 1.0);
  var metal = detail_tex.w;

  if (is_skin) {
    let shade_var = clamp(dot(paint_tex.rgb, vec3f(0.3333)) / 0.86, 0.35, 1.12);
    base_rgb = t.paint.rgb * shade_var;
    rough = 0.24;
    metal = 0.18 + 0.22 * t.paint.w;
  } else if (is_visor) {
    // Wing mirror chrome glass on LOD0/LOD1.
    base_rgb = vec3f(0.86, 0.90, 0.92);
    rough = 0.025;
    metal = 0.98;
  } else if (in.material == LIGHT_RED) {
    base_rgb = vec3f(0.54, 0.014, 0.010) * (0.72 + 0.28 * ao);
    rough = 0.12;
    metal = 0.14;
  } else if (in.material == LIGHT_GREEN) {
    base_rgb = vec3f(0.82, 0.24, 0.014) * (0.72 + 0.28 * ao);
    rough = 0.12;
    metal = 0.16;
  } else if (in.material == LIGHT_WHITE) {
    base_rgb = vec3f(0.82, 0.85, 0.88) * (0.72 + 0.28 * ao);
    rough = 0.06;
    metal = 0.82;
  } else if (is_tyre) {
    let tread_mask = smoothstep(0.42, 0.80, 1.0 - abs(bn.x));
    let dust_n = roll(bp * 22.0 + vec3f(seed * 19.0, 0.0, 7.0), 256);
    let tread_dust = saturate(dirt * 0.60 + winter * 0.32) * (0.35 + 0.65 * dust_n) * (0.16 + 0.84 * tread_mask);
    let dust_c = mix(vec3f(0.18, 0.15, 0.11), vec3f(0.40, 0.43, 0.47), winter);
    let rubber_base = vec3f(0.018, 0.020, 0.023) * (0.55 + 0.45 * ao);
    base_rgb = mix(rubber_base * mix(1.0, 0.74, wet), dust_c, tread_dust * 0.42);
    rough = mix(0.84, 0.46, wet * 0.65);
    metal = 0.0;
  } else {
    // Plain trim (bumpers, grille, cladding, chrome, plates, interior, driver/passenger, roof rack).
    base_rgb *= mix(1.0, 0.82, wet * (1.0 - metal) * rough);
    rough = mix(rough, max(0.08, rough * 0.52), wet);
  }

  // Fine-streak thin road film: cool grey-white salt in winter, pale brown dust in summer, strictly below handles!
  var grime = vec2f(0.0);
  if (!is_visor && !is_tyre) {
    grime = traffic_grime(bp, bn, t.geom, t.bounds, dirt, seed, is_lamp, max(bp_fw.y, bp_fw.z) * 0.55);
  }
  let crust = smoothstep(0.42, 0.84, grime.y);
  let winter_salt = mix(vec3f(0.20, 0.22, 0.24), vec3f(0.48, 0.51, 0.55), crust);
  let summer_dust = vec3f(0.27, 0.22, 0.16) * (0.76 + 0.36 * grime.y);
  let grime_col = mix(summer_dust, winter_salt, winter);

  // Subtle winter powder feather on horizontal upper ledges of snowy parked cars.
  var ledge_snow = 0.0;
  if (is_parked && (winter > 0.25) && (frost > 0.20) && !is_visor && !is_tyre && !is_lamp && (bn.y > 0.60)) {
    let n_ledge = roll(bp * 8.0 + vec3f(seed * 23.0, 3.0, 11.0), 256);
    let high = smoothstep(t.geom.z * 0.74, t.geom.z * 0.98, bp.y);
    ledge_snow = saturate(smoothstep(0.62, 0.90, bn.y) * high * frost * (0.35 + 0.65 * n_ledge) * 0.55);
  }

  var light = vec3f(0.0);
  if (is_skin) {
    // Two-layer automotive clear coat over metallic basecoat.
    let flop = mix(0.56, 1.16, pow(nv, 0.62));
    let flake_col = base_rgb * flop;
    let base_r = steady(rough, dx_f, dy_f);
    let f0_base = mix(vec3f(0.04), base_rgb * 1.32 + vec3f(0.05), t.paint.w);
    let base_diff = flake_col * (1.0 - metal * 0.50) * (sun * ndl + sky_amb);
    let base_spec = traffic_gleam(shine(n, v, frame.sun.xyz, base_r, f0_base)) * sun
                  + traffic_env(back, base_r, in.sun) * sheen(f0_base, base_r, nv) * (0.40 + 0.60 * ao);
    light = base_diff + base_spec;

    // Clear coat mirroring sky & street.
    let coat_r = steady(mix(0.048, 0.024, wet), dx_f, dy_f);
    let coat_f = 0.045 + 0.955 * fifth(1.0 - nv);
    let coat_env = traffic_env(back, coat_r, in.sun);
    let coat_sun = traffic_gleam(shine(n, v, frame.sun.xyz, coat_r, vec3f(0.045))) * sun * 1.35;
    light = light * (1.0 - coat_f) + coat_env * (0.48 + 0.52 * ao) * coat_f + coat_sun;
  } else {
    let eff_r = steady(rough, dx_f, dy_f);
    let f0 = mix(vec3f(0.04), base_rgb, metal);
    let matt = base_rgb * (1.0 - metal);
    let env = traffic_env(back, eff_r, in.sun);
    light = matt * (sun * ndl + sky_amb)
          + traffic_gleam(shine(n, v, frame.sun.xyz, eff_r, f0)) * sun
          + env * sheen(f0, eff_r, nv) * (0.32 + 0.68 * ao);
    // Gentle daylight fill on seated driver/passenger faces inside the greenhouse so faces read behind dark tint!
    let in_driver_face_uv = (in.uv.x > 0.745) && (in.uv.x < 0.880) && (in.uv.y > 0.870);
    if (in_driver_face_uv) {
      light += matt * sky_light(vec3f(0.0, 0.6, 0.8)) * 0.52;
    }
  }

  // Layer thin fine-streak winter salt / summer dust film over paint & clear coat.
  if (grime.x > 0.002) {
    let grime_lit = grime_col * (sun * ndl + sky_amb);
    light = mix(light, grime_lit, grime.x);
    base_rgb = mix(base_rgb, grime_col, grime.x);
  }

  // Layer subtle horizontal ledge powder snow on snowy parked cars.
  if (ledge_snow > 0.002) {
    let snow_albedo = vec3f(0.84, 0.88, 0.94);
    let snow_lit = snow_albedo * (sun * ndl + sky_light(n) * 0.85);
    light = mix(light, snow_lit, ledge_snow);
    base_rgb = mix(base_rgb, snow_albedo, ledge_snow);
  }

  // Night ambient fill + player headlights + strip floodlights.
  let night = driving_dark();
  if (night > 0.001) {
    let night_fill = headlamps(in.p);
    let night_dim = night * vec3f(0.018, 0.032, 0.063);
    let night_beam = max(night_fill - night_dim, vec3f(0.0));
    let night_diff = base_rgb * (1.0 - metal * 0.80);
    light += night_diff * (night_beam + night_dim * (0.38 + 0.62 * ao) + strip_light(in.p, n));
  }

  // ---- Live automotive lamps (head, tail, brake, CHMSL, turn indicators, bus markers) ----
  let head_g = t.lamps.x;
  let tail_g = t.lamps.y;
  let brake = t.lamps.z;
  let turn_sig = t.lamps.w;

  if (in.material == LIGHT_WHITE) {
    if (bp.z > 0.0) {
      light += vec3f(6.8, 6.2, 5.0) * head_g;
    } else {
      light += vec3f(2.4, 2.1, 1.6) * tail_g;
    }
  } else if (in.material == LIGHT_RED) {
    let high_lamp = bp.y > (t.geom.z + 0.28);
    if (is_bus && (bp.y > t.geom.w - 0.42)) {
      light += vec3f(2.8, 0.05, 0.02) * max(tail_g * 0.55, brake * 0.85);
    } else if (!is_bus && high_lamp) {
      if (brake > 0.04) {
        light += vec3f(4.2, 0.035, 0.012) * brake;
      }
    } else {
      if (tail_g > 0.01) {
        light += vec3f(0.32, 0.004, 0.002) * tail_g;
      }
      if (brake > 0.02) {
        light += vec3f(5.5, 0.045, 0.015) * brake;
      }
    }
  } else if (in.material == LIGHT_GREEN) {
    if (is_bus && (bp.y > t.geom.w - 0.42)) {
      light += vec3f(3.8, 1.25, 0.06) * max(tail_g * 0.75, abs(turn_sig) * 0.9);
    } else {
      let is_left = bp.x < 0.0;
      let sig = select(max(turn_sig, 0.0), max(-turn_sig, 0.0), is_left);
      let marker = tail_g * 0.30;
      light += vec3f(5.0, 1.50, 0.06) * (sig + marker);
    }
  }

  return vec4f(through_air(light, in.p), 1.0);
}

// Single-pass premultiplied-alpha glazing (LOD0 & LOD1 only; LOD2 & LOD3 use solid VISOR).
// Dark glossy tint showing the dark seated driver + light face (+ passenger in some cars) behind it,
// bright frost + scraped patch on parked windscreens, and grey half-clear frost on parked side windows!
@fragment fn fs_traffic_glass(in: TrafficLit) -> @location(0) vec4f {
  let n_raw = normalize(in.normal);
  let dx_n = dpdx(n_raw);
  let dy_n = dpdy(n_raw);

  let n = select(n_raw, -n_raw, dot(n_raw, in.p) > 0.0);
  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  let back = reflect(-v, n);
  let t = traffic[in.car];
  let bp = in.body_pos;
  let bn = normalize(in.body_n);
  let is_lens = in.material == HUD_GLASS;

  let polish = steady(select(0.032, 0.055, is_lens), dx_n, dy_n);

  if (is_lens) {
    // Clear polycarbonate headlamp & taillamp outer lens: lets >90% of lamp glow pass cleanly.
    let fres = 0.05 + 0.42 * fifth(1.0 - nv);
    let refl = traffic_env(back, polish, in.sun) * fres
             + min(shine(n, v, frame.sun.xyz, polish, vec3f(0.06)), vec3f(3.0)) * in.sun * 0.85;
    let alpha = saturate(0.08 + fres * 0.65);
    return vec4f(refl * past_near_air(in.p), alpha);
  }

  // Automotive dark tint glass: windscreen clearer so driver + wheel + light face read clearly;
  // side & rear windows carry rich dark tint (still clearly letting driver/passenger silhouettes read!).
  let is_ws = (bp.z > t.geom.y - 0.08) && (bn.z > 0.30);
  let base_pass = select(0.44, 0.64, is_ws);
  let fres = 0.070 + 0.54 * fifth(1.0 - nv);
  var refl = traffic_env(back, polish, in.sun) * fres
           + min(shine(n, v, frame.sun.xyz, polish, vec3f(0.09)), vec3f(3.6)) * in.sun * 0.85;

  // Dark green-smoke glass tint + Fresnel opacity (premultiplied: dst * (1 - alpha) + src.rgb).
  var transmittance = pow(base_pass, 1.0 / max(nv, 0.42)) * (1.0 - fres);

  // Winter frost on parked vehicles:
  // - Front windscreen: bright icy frost with hand-scraped clear driver patch (kept!)
  // - Side & rear windows: translucent cool grey and half clear (never solid white!)
  let cover = window_frost_cover(bp, bn, t.geom, t.wear.y, t.wear.z, t.wear.w);
  if (cover > 0.01) {
    let ndl = saturate(dot(n, frame.sun.xyz));
    let frost_col = select(vec3f(0.46, 0.50, 0.55), vec3f(0.76, 0.82, 0.89), is_ws);
    let frost_lit = frost_col * (in.sun * 0.82 * ndl + sky_light(n) * 0.84);
    let frost_a = cover * select(0.44, 0.80, is_ws);
    refl = refl * (1.0 - frost_a * 0.68) + frost_lit * frost_a;
    transmittance *= (1.0 - frost_a);
  }

  let night = driving_dark();
  if (night > 0.001) {
    refl += vec3f(0.03, 0.04, 0.05) * (headlamps(in.p) + strip_light(in.p, n)) * (0.25 + 0.75 * cover);
  }

  let alpha = saturate(1.0 - transmittance);
  return vec4f(refl * past_near_air(in.p), alpha);
}
