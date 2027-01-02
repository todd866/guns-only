// A burning shed or house: upright boards with gaps, ribbed corrugated roof on rafters,
// door, window, firewood lean-to, chimney pipe, and melting roof snow.
// Goes after FRAME_WGSL and LIGHT_WGSL.

const KIND_WALL = 0u;
const KIND_FRAME = 1u;
const KIND_ROOF = 2u;
const KIND_SNOW = 3u;
const KIND_DOOR = 4u;
const KIND_WINDOW = 5u;
const KIND_FIREWOOD = 6u;
const KIND_CHIMNEY = 7u;
const KIND_FOUNDATION = 8u;
const KIND_SIDING = 9u;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  @location(2) uv: vec2f,
  // x char, y wet, z ice, w hot/coals
  @location(3) state: vec4f,
  // x gone (0..1), y melt or local interior glow, z sky openness, w local flame
  @location(4) extra: vec4f,
  @location(5) @interpolate(flat) kind: u32,
  @location(6) @interpolate(flat) seed: f32,
}

fn h21(p: vec2f) -> f32 {
  var q = fract(p * vec2f(123.34, 456.21));
  q += dot(q, q + 45.32);
  return fract(q.x * q.y);
}

fn n2(p: vec2f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let a = h21(i);
  let b = h21(i + vec2f(1.0, 0.0));
  let c = h21(i + vec2f(0.0, 1.0));
  let d = h21(i + vec2f(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p: vec2f) -> f32 {
  return n2(p) * 0.55 + n2(p * 2.13 + vec2f(7.1, 3.4)) * 0.30 + n2(p * 4.47 + vec2f(1.9, 9.2)) * 0.15;
}

@vertex fn vs(
  @location(0) pos: vec3f,
  @location(1) kind: f32,
  @location(2) norm: vec3f,
  @location(3) seed: f32,
  @location(4) uv: vec2f,
  @location(5) state: vec4f,
  @location(6) extra: vec4f,
) -> V {
  var p = pos;
  p.y -= fallen(p.xz);
  let clip = frame.view_proj * vec4f(p, 1.0);
  return V(clip, p, norm, uv, state, extra, u32(kind + 0.5), seed);
}

@fragment fn fs(in: V, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  // Derivatives in uniform control flow before any discard or branch.
  let wide = max(max(length(dpdx(in.p)), length(dpdy(in.p))), 0.004);
  let t = frame.sun.w;
  // Exposure balance keeps night emissives & bounce light rich amber-red instead of clipped white.
  let night_exp = mix(0.14, 0.85, smoothstep(-0.04, 0.22, frame.sun.y));
  let emit_exp = mix(0.32, 1.0, smoothstep(-0.04, 0.22, frame.sun.y));

  let char_v = clamp(in.state.x, 0.0, 1.0);
  let wet = clamp(in.state.y, 0.0, 1.0);
  let ice = clamp(in.state.z, 0.0, 1.0);
  let hot = clamp(in.state.w, 0.0, 1.0);
  let gone = clamp(in.extra.x, 0.0, 1.0);
  let melt = clamp(in.extra.y, 0.0, 1.0);
  let open = clamp(in.extra.z, 0.25, 1.0);
  let flame = clamp(in.extra.w, 0.0, 1.0);

  let raw_n = normalize(in.n);
  var n = select(-raw_n, raw_n, front);
  let v = normalize(in.p);
  let inside_face = !front;

  // Snow on the roof: absent in summer, melts away organically from heat downward.
  if (in.kind == KIND_SNOW) {
    if (frame.white.z < 0.05) { discard; }
    let blot = fbm2(in.uv * 0.85 + vec2f(in.seed * 5.3, 1.7));
    let front_edge = melt + (blot - 0.5) * 0.36;
    if (front_edge > 0.54) { discard; }
    let slush = smoothstep(0.30, 0.54, front_edge);
    let crust = n2(in.uv * 2.4) - 0.5;
    n = normalize(n + vec3f(crust * 0.14, 0.0, (n2(in.uv * 2.4 + 3.1) - 0.5) * 0.14));
    let snow_col = vec3f(0.84, 0.87, 0.91) * (0.94 + 0.06 * crust);
    let albedo = mix(snow_col, vec3f(0.38, 0.43, 0.50), slush * 0.65);
    let sun = sun_light(in.p);
    var color = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open + headlamps(in.p));
    let flicker = 0.88 + 0.12 * sin(t * 11.0 + in.uv.x * 2.0);
    color += albedo * vec3f(1.4, 0.36, 0.04) * (flame * 0.85 + hot * 0.30) * flicker * night_exp;
    let h_vec = normalize(frame.sun.xyz - v);
    color += sun * pow(max(dot(n, h_vec), 0.0), 48.0) * slush * 0.45;
    return vec4f(through_air(color, in.p), 1.0);
  }

  let burn_noise = fbm2(in.uv * vec2f(1.3, 0.9) + vec2f(in.seed * 3.7, 0.0));
  // Subtle wood-grain ember checks (tiny sporadic glowing pinpoints & grain splits, NEVER spaghetti loops!).
  let split_g = n2(in.uv * vec2f(42.0, 7.5)) * n2(in.uv * vec2f(11.0, 19.0) + vec2f(3.1, 7.4));
  let crack_vein = smoothstep(0.56, 0.80, split_g) * smoothstep(0.45, 0.82, n2(in.uv * 2.8 + vec2f(1.7, 4.2)));
  let grain = n2(in.uv * vec2f(24.0, 2.4) + vec2f(in.seed * 11.0, 0.0));
  var albedo = vec3f(0.20, 0.135, 0.082);
  var rough = 0.84;
  var metal = 0.0;
  var emissive = vec3f(0.0);

  if (in.kind == KIND_WALL) {
    let board_w = 0.19;
    let bx = in.uv.x / board_w;
    let b_id = floor(bx);
    let bf = fract(bx);
    let bv = h21(vec2f(b_id, in.seed * 17.0));
    let bv2 = h21(vec2f(b_id + 31.0, in.seed * 11.0));
    let hole_v = gone + (burn_noise - 0.5) * 0.42 + (bv - 0.5) * 0.24;
    if (hole_v > 0.55) { discard; }
    let edge_glow = smoothstep(0.40, 0.55, hole_v) * max(hot, flame * 0.8);
    let seam_dist = min(bf, 1.0 - bf);
    let gap_cut = smoothstep(0.0, 0.058 + wide * 1.6, seam_dist);
    if (seam_dist < 0.022 && wide < 0.045) { discard; }
    // Weathered Alaskan barn timber: silvered grey-brown spruce & muted cedar planks.
    let warm_wood = mix(vec3f(0.22, 0.145, 0.088), vec3f(0.145, 0.105, 0.072), bv);
    let weathered = mix(warm_wood, vec3f(0.185, 0.175, 0.160), bv2 * 0.58);
    let knot = 1.0 - 0.24 * smoothstep(0.75, 0.92, n2(vec2f(bx * 0.9, in.uv.y * 1.4 + bv * 9.0)));
    let streaks = 0.80 + 0.36 * grain;
    albedo = weathered * streaks * knot * mix(0.24, 1.0, gap_cut);
    if (inside_face) { albedo *= 0.52; }
    albedo *= mix(0.68, 1.0, smoothstep(0.0, 0.55, in.uv.y));
    let pulse = 0.84 + 0.16 * sin(t * 8.5 + in.uv.x * 4.3 + in.uv.y * 3.1);
    emissive += vec3f(4.6, 0.95, 0.08) * edge_glow * edge_glow * pulse * emit_exp;
    emissive += vec3f(1.8, 0.32, 0.03) * (1.0 - gap_cut) * melt * 0.75 * pulse * emit_exp;
  } else if (in.kind == KIND_SIDING) {
    let course = in.uv.y / 0.16;
    let cf = fract(course);
    let cv = h21(vec2f(floor(course), in.seed * 7.0));
    let hole_v = gone + (burn_noise - 0.5) * 0.44;
    if (hole_v > 0.56) { discard; }
    let edge_glow = smoothstep(0.40, 0.56, hole_v) * max(hot, flame * 0.8);
    let lap = smoothstep(0.0, 0.15 + wide * 2.0, cf);
    let base_col = mix(vec3f(0.15, 0.20, 0.24), vec3f(0.19, 0.24, 0.27), cv);
    albedo = base_col * (0.86 + 0.22 * grain) * mix(0.38, 1.0, lap);
    if (inside_face) { albedo = vec3f(0.14, 0.10, 0.07) * (0.7 + 0.3 * grain); }
    let pulse = 0.85 + 0.15 * sin(t * 8.7 + in.uv.x * 3.5);
    emissive += vec3f(4.4, 0.90, 0.08) * edge_glow * edge_glow * pulse * emit_exp;
  } else if (in.kind == KIND_FRAME) {
    let beam_grain = n2(vec2f(in.uv.x * 16.0, in.uv.y * 2.5));
    // Two-story house painted cream trim (seed >= 50.0) vs raw dark weathered timber posts & rafters.
    if (in.seed >= 50.0) {
      albedo = vec3f(0.62, 0.60, 0.56) * (0.90 + 0.16 * beam_grain);
    } else {
      albedo = vec3f(0.14, 0.095, 0.060) * (0.78 + 0.38 * beam_grain);
    }
    rough = 0.86;
  } else if (in.kind == KIND_ROOF) {
    let hole_v = gone + (burn_noise - 0.5) * 0.38;
    if (hole_v > 0.58) { discard; }
    let edge_glow = smoothstep(0.45, 0.58, hole_v) * max(hot, flame * 0.7);
    let rib_phase = in.uv.x * 39.27;
    let rib = sin(rib_phase);
    let rib_fade = 1.0 - smoothstep(0.03, 0.14, wide);
    let t_approx = normalize(cross(n, vec3f(0.0, 1.0, 0.01)));
    n = normalize(n + t_approx * (cos(rib_phase) * 0.36 * rib_fade));
    let rust_mask = smoothstep(0.56, 0.84, fbm2(in.uv * 0.75 + vec2f(2.1, 4.7)));
    let galv = vec3f(0.27, 0.29, 0.31) * (0.86 + 0.20 * rib * rib_fade + 0.10 * grain);
    albedo = mix(galv, vec3f(0.18, 0.085, 0.042), rust_mask * 0.58);
    if (inside_face) { albedo *= 0.42; }
    rough = mix(0.32, 0.68, rust_mask);
    metal = mix(0.74, 0.18, rust_mask);
    let heat_tint = smoothstep(0.45, 0.95, hot);
    albedo = mix(albedo, vec3f(0.06, 0.058, 0.075), heat_tint * 0.68);
    emissive += vec3f(3.0, 0.55, 0.05) * edge_glow * edge_glow * emit_exp;
  } else if (in.kind == KIND_DOOR) {
    // Weathered faded barn-red plank door with Z-brace timber trim and dark wrought-iron hinges.
    let hole_v = gone + (burn_noise - 0.5) * 0.40;
    if (hole_v > 0.62) { discard; }
    let edge_glow = smoothstep(0.46, 0.62, hole_v) * max(hot, flame * 0.8);
    let u = in.uv.x;
    let v_d = in.uv.y;
    let plank_id = floor(u * 6.0);
    let plank = fract(u * 6.0);
    let pv = h21(vec2f(plank_id, in.seed * 9.0));
    let seam = smoothstep(0.0, 0.07 + wide * 2.0, min(plank, 1.0 - plank));
    let frame_bar = max(
      max(step(u, 0.10), step(0.90, u)),
      max(max(step(v_d, 0.08), step(0.92, v_d)), 1.0 - smoothstep(0.038, 0.055, abs(v_d - 0.50))),
    );
    let diag = (1.0 - smoothstep(0.042, 0.060, abs((u - 0.5) * 0.85 - (v_d - 0.5) * 0.42))) * step(0.08, v_d) * step(v_d, 0.92);
    let brace = clamp(frame_bar + diag, 0.0, 1.0);
    let strap = (1.0 - smoothstep(0.018, 0.028, abs(v_d - 0.22)) + 1.0 - smoothstep(0.018, 0.028, abs(v_d - 0.78))) * step(u, 0.42);
    let latch = (1.0 - smoothstep(0.025, 0.035, abs(u - 0.86))) * (1.0 - smoothstep(0.05, 0.07, abs(v_d - 0.48)));
    let iron = clamp(strap + latch, 0.0, 1.0);
    let barn_red = mix(vec3f(0.18, 0.044, 0.026), vec3f(0.13, 0.034, 0.022), pv) * (0.80 + 0.34 * grain);
    albedo = mix(barn_red * mix(0.38, 1.0, seam), barn_red * 0.72, brace * 0.65);
    albedo = mix(albedo, vec3f(0.028, 0.030, 0.034), iron);
    metal = iron * 0.78;
    rough = mix(0.82, 0.36, iron);
    emissive += vec3f(4.0, 0.80, 0.07) * edge_glow * edge_glow * emit_exp;
  } else if (in.kind == KIND_WINDOW) {
    let u = in.uv.x;
    let v_w = in.uv.y;
    let muntin = max(
      1.0 - smoothstep(0.035, 0.055, abs(u - 0.5)),
      1.0 - smoothstep(0.035, 0.055, abs(v_w - 0.5)),
    );
    let outer = step(u, 0.06) + step(0.94, u) + step(v_w, 0.06) + step(0.94, v_w);
    let bar = clamp(muntin + outer, 0.0, 1.0);
    if (bar < 0.5 && (hot > 0.62 || gone > 0.35)) { discard; }
    if (bar >= 0.5) {
      albedo = vec3f(0.28, 0.25, 0.22) * (0.85 + 0.2 * grain);
      rough = 0.78;
    } else {
      let refl = sky_mirror(reflect(v, n), 0.07);
      let fres = 0.08 + 0.74 * pow(1.0 - max(-dot(n, v), 0.0), 4.0);
      let flicker = 0.80 + 0.20 * sin(t * 13.0 + in.seed * 7.0);
      let inside_fire = vec3f(3.2, 0.78, 0.09) * smoothstep(0.08, 0.95, melt) * flicker * emit_exp;
      let dark_room = vec3f(0.012, 0.016, 0.022) * sky_light(n);
      let pane = mix(dark_room + inside_fire, refl, fres * (1.0 - 0.45 * clamp(melt, 0.0, 1.0)));
      return vec4f(through_air(pane, in.p), 1.0);
    }
  } else if (in.kind == KIND_FIREWOOD) {
    // Tightly packed stacked split birch & spruce firewood (no wide black voids, no cartoon bullseyes).
    if (in.seed < 0.5) {
      let row_h = 0.135;
      let row_i = floor(in.uv.y / row_h);
      let row_rnd = h21(vec2f(row_i, 13.7));
      let x_shift = row_rnd * 0.25;
      let col_w = 0.145 + 0.045 * h21(vec2f(row_i, 5.1));
      let cx = (in.uv.x + x_shift) / col_w;
      let cell = vec2f(floor(cx), row_i);
      let local = vec2f(fract(cx), fract(in.uv.y / row_h)) - 0.5;
      let r1 = h21(cell);
      let r2 = h21(cell + vec2f(17.3, 9.1));
      let r3 = h21(cell + vec2f(41.9, 23.4));
      let ang = (r1 - 0.5) * 1.4;
      let rot = vec2f(local.x * cos(ang) - local.y * sin(ang), local.x * sin(ang) + local.y * cos(ang));
      // Tightly packed rounded-rect / split-log cross-section filling ~88% of each cell.
      let box_d = max(abs(rot.x) * 0.96, abs(rot.y) * 1.02);
      let round_d = length(rot) * 0.98;
      let shape_d = mix(box_d, round_d, 0.35 + 0.35 * r2);
      let grain_w = n2(rot * vec2f(18.0, 5.0) + vec2f(r1 * 9.0, r2 * 7.0));
      let split_col = mix(vec3f(0.32, 0.23, 0.145), vec3f(0.21, 0.165, 0.12), r2) * (0.82 + 0.30 * grain_w);
      let bark = vec3f(0.095, 0.075, 0.058) * (0.80 + 0.35 * r3);
      let crevice = vec3f(0.018, 0.014, 0.012);
      albedo = mix(split_col, bark, smoothstep(0.37, 0.44, shape_d));
      albedo = mix(albedo, crevice, smoothstep(0.45, 0.51, shape_d));
      albedo *= mix(0.68, 0.96, smoothstep(1.35, 0.25, in.uv.y));
    } else {
      let bark_grain = n2(in.uv * vec2f(5.0, 22.0));
      albedo = mix(vec3f(0.11, 0.085, 0.062), vec3f(0.18, 0.15, 0.12), bark_grain * 0.55);
    }
    rough = 0.92;
  } else if (in.kind == KIND_CHIMNEY) {
    let soot = smoothstep(0.65, 1.0, in.uv.y) * 0.58;
    albedo = mix(vec3f(0.14, 0.15, 0.16), vec3f(0.025, 0.025, 0.028), soot);
    rough = 0.36;
    metal = 0.78;
    emissive += vec3f(1.2, 0.18, 0.015) * smoothstep(0.68, 1.0, hot) * (1.0 - in.uv.y) * emit_exp;
  } else if (in.kind == KIND_FOUNDATION) {
    if (in.seed > 0.5) {
      // Interior charred floor / ash & fine glowing ember bed.
      let ash = fbm2(in.uv * 1.6);
      albedo = mix(vec3f(0.022, 0.020, 0.018), vec3f(0.095, 0.092, 0.090), ash * char_v * 0.7);
      let pulse = 0.80 + 0.20 * sin(t * 5.8 + in.uv.x * 2.7 - in.uv.y * 2.1);
      let coal_vein = crack_vein * smoothstep(0.18, 0.88, hot);
      let bed_glow = smoothstep(0.55, 0.98, hot) * 0.22 * ash;
      emissive += vec3f(3.2, 0.45, 0.03) * (coal_vein * 1.15 + bed_glow) * pulse * emit_exp;
      rough = 0.94;
    } else {
      albedo = vec3f(0.24, 0.235, 0.225) * (0.85 + 0.24 * burn_noise);
      rough = 0.88;
    }
  }

  // Deep matte velvet-black charring on burnt timber & sooty roof.
  let char_strength = select(char_v, char_v * 0.75, in.kind == KIND_ROOF || in.kind == KIND_CHIMNEY || in.kind == KIND_FOUNDATION);
  let charcoal = vec3f(0.012, 0.010, 0.010) * (0.80 + 0.35 * grain);
  let scorch = albedo * vec3f(0.38, 0.22, 0.12);
  let mid_char = mix(albedo, scorch, smoothstep(0.0, 0.38, char_strength));
  albedo = mix(mid_char, charcoal, smoothstep(0.24, 0.82, char_strength));
  rough = mix(rough, 0.94, smoothstep(0.25, 0.85, char_strength) * (1.0 - metal * 0.5));

  // Sparse deep glowing ember checks inside intensely hot velvet-black char (never bright spaghetti lines!).
  if (in.kind != KIND_CHIMNEY && in.kind != KIND_ROOF && in.kind != KIND_FOUNDATION && in.kind != KIND_FIREWOOD && hot > 0.38 && char_v > 0.42) {
    let pulse = 0.80 + 0.20 * sin(t * 6.5 + in.uv.x * 3.7 + in.uv.y * 2.9);
    let fissure = crack_vein * smoothstep(0.38, 0.92, hot) * smoothstep(0.42, 0.85, char_v);
    emissive += vec3f(2.6, 0.32, 0.020) * fissure * pulse * emit_exp;
    if (in.kind == KIND_FRAME) {
      let beam_glow = smoothstep(0.55, 0.98, hot) * crack_vein;
      emissive += vec3f(2.0, 0.26, 0.015) * beam_glow * pulse * emit_exp;
    }
  }

  // Wetness darkens porous wood & adds glossy specular sheen (rough enough not to mirror a sharp horizon line!).
  albedo *= 1.0 - 0.48 * wet * (1.0 - metal * 0.6);
  rough = mix(rough, 0.30, wet * 0.85);

  // Translucent dark-clear ice glaze on eaves/boards without turning vertical planks into a flat mirror.
  if (ice > 0.04) {
    let glaze = smoothstep(0.04, 0.75, ice);
    albedo = mix(albedo, albedo * vec3f(0.72, 0.80, 0.88) + vec3f(0.03, 0.045, 0.06), glaze * 0.42);
    rough = mix(rough, 0.24, glaze * 0.85);
  }

  let sun = sun_light(in.p);
  let ndl = max(dot(n, frame.sun.xyz), 0.0);
  let sky = sky_light(n) * open;
  let local_flicker = 0.88 + 0.12 * sin(t * 11.3 + in.p.x * 1.3 + in.p.z * 1.7);
  let fire_bounce = vec3f(1.55, 0.40, 0.045) * (flame * 1.05 + hot * 0.32) * local_flicker * night_exp;
  let diff_light = sun * ndl + sky + headlamps(in.p) + fire_bounce;

  var color = albedo * (1.0 - metal * 0.65) * diff_light;

  let h_vec = normalize(frame.sun.xyz - v);
  let ndh = max(dot(n, h_vec), 0.0);
  let ndv = max(-dot(n, v), 0.0);
  let f0 = mix(vec3f(0.04), albedo, metal);
  let fres = f0 + (vec3f(1.0) - f0) * pow(1.0 - ndv, 5.0);
  let spec_pow = mix(128.0, 10.0, rough * rough);
  let env = sky_mirror(reflect(v, n), max(rough, select(0.68, rough, metal > 0.25)));
  let spec_w = max(metal, max(wet * 0.78, ice * 0.92));
  color += fres * env * spec_w * open * 0.85;
  color += (sun * pow(ndh, spec_pow) * (spec_pow * 0.04 + 0.4)) * fres * spec_w;
  color += vec3f(1.5, 0.42, 0.06) * fres * (wet * 0.65 + ice * 0.85) * (flame + hot * 0.45) * local_flicker * night_exp;

  color += emissive;
  return vec4f(through_air(color, in.p), 1.0);
}
