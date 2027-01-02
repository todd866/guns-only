// Fire-fighting water: continuous hose and cannon ropes that break up into droplets and mist
// at their far end, splash bursts where water lands, falling curtains for aerial drops, and
// cold-air mist. Catches both sunlight and warm firelight. Goes after FRAME_WGSL and LIGHT_WGSL.

@group(1) @binding(0) var folds: texture_2d<f32>;
@group(1) @binding(1) var again: sampler;

fn water_light(p: vec3f, n: vec3f, view_d: vec3f, backlit: f32) -> vec3f {
  let sun = sun_light(p);
  let sky = sky_light(n);
  let fire = fire_light(p);
  let fwd = pow(max(dot(-view_d, frame.sun.xyz), 0.0), 5.0) * backlit;
  let ndl = 0.45 + 0.55 * max(dot(n, frame.sun.xyz), 0.0);
  // Crisp sparkling sunlit water + sky reflection + vivid warm orange firelight glint!
  let base = vec3f(0.80, 0.88, 0.95);
  return base * (sun * (ndl * 0.85 + fwd * 1.35) + sky * 0.88) + vec3f(1.0, 0.62, 0.28) * fire * 1.15;
}

// ---- Part 1: Continuous rope for hose and roof cannon ----

struct RopeV {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) side_n: vec3f,
  // x across (-1..1), y arc_length (m), z age (s), w cannon_flag
  @location(2) flow: vec4f,
  // x cold_mist (0..1), y radius (m), z spare, w spare
  @location(3) extra: vec4f,
}

@vertex fn vs_rope(
  // xyz eye-relative pos, w u (-1 or +1)
  @location(0) pos: vec4f,
  // x arc_length, y age, z radius, w cannon (0..1)
  @location(1) flow: vec4f,
  // xyz ribbon right vector, w cold_mist (0..1)
  @location(2) side: vec4f,
) -> RopeV {
  var p = pos.xyz;
  p.y -= fallen(p.xz);
  return RopeV(
    frame.view_proj * vec4f(p, 1.0),
    p,
    side.xyz,
    vec4f(pos.w, flow.x, flow.y, flow.w),
    vec4f(side.w, flow.z, 0.0, 0.0),
  );
}

@fragment fn fs_rope(in: RopeV) -> @location(0) vec4f {
  let u = in.flow.x;
  let arc = in.flow.y;
  let age = in.flow.z;
  let cannon = in.flow.w;
  let cold_mist = in.extra.x;
  let t = frame.sun.w;

  // Fast streaming motion along the water jet!
  let speed = mix(24.0, 32.0, cannon);
  let streak_uv = vec2f(u * 0.45 + 0.5, arc * 0.28 - t * speed * 0.28);
  let fine_uv = vec2f(u * 1.4 + 0.2, arc * 0.85 - t * speed * 0.52);
  let s1 = textureSample(folds, again, streak_uv);
  let s2 = textureSample(folds, again, fine_uv);

  // Breakup factor: 0 near nozzle (tight glassy rope), 1 at far end (broken droplets + frothy mist).
  let breakup = smoothstep(0.18, 0.85, age);
  let radial = abs(u);

  // Tight glossy core near nozzle, widening & tearing into filaments and drops further out.
  let core_w = mix(0.46, 0.82, breakup);
  let jitter = (s1.r - 0.5) * mix(0.18, 0.68, breakup);
  let rope_mask = 1.0 - smoothstep(core_w * 0.25, core_w + 0.10, radial + jitter);

  // Distinct sparkling water droplets tearing off the rope in the breakup zone.
  let drops = smoothstep(0.56, 0.82, s2.r) * (1.0 - smoothstep(0.35, 1.0, radial)) * breakup;

  // Cold-air mist envelope hugging the outer edge of the jet when air < 0 C.
  let mist_halo = (1.0 - radial * radial) * (0.14 + 0.22 * s1.r) * cold_mist * smoothstep(0.10, 0.50, age);

  let core_alpha = rope_mask * mix(0.52, 0.24, breakup) * (0.48 + 0.52 * s2.r);
  let alpha = clamp(max(core_alpha, drops * 0.58) + mist_halo * 0.20, 0.0, 0.74);
  if (alpha < 0.012) { discard; }

  let view_d = -normalize(in.p);
  let right = normalize(in.side_n + vec3f(0.0001, 0.0, 0.0));
  let bulge = sqrt(max(1.0 - clamp(u * u, 0.0, 1.0), 0.0));
  let n = normalize(right * u + view_d * bulge + vec3f(0.0, 0.25, 0.0) + vec3f(s2.g - 0.5, s2.b - 0.5, 0.0) * 0.45);

  var col = water_light(in.p, n, view_d, 0.9 + 0.5 * breakup);
  // Crisp bright specular sheen down the glassy core of the water rope!
  let h_vec = normalize(frame.sun.xyz + view_d);
  let spec = pow(max(dot(n, h_vec), 0.0), mix(54.0, 18.0, breakup));
  col += sun_light(in.p) * spec * mix(1.8, 0.7, breakup) * (0.6 + 0.4 * s2.r);
  // Sparkling glint on broken droplets.
  col *= 1.0 + drops * 0.45;
  // Slightly whiter/softer in cold-air mist regions.
  col = mix(col, col * vec3f(0.95, 0.98, 1.02), mist_halo);

  let out_c = through_air(col, in.p);
  return vec4f(out_c * alpha, alpha);
}

// ---- Part 2: Splash bursts, broken far-end spray, falling curtains, and cold-air mist ----

struct DropV {
  @builtin(position) clip: vec4f,
  @location(0) q: vec2f,
  @location(1) p: vec3f,
  @location(2) uv: vec2f,
  // x opacity, y kind (0 mist, 1 splash burst, 2 falling curtain, 3 droplets), z seed, w age
  @location(3) @interpolate(flat) info: vec4f,
  @location(4) @interpolate(flat) lit: vec3f,
  @location(5) @interpolate(flat) through: vec3f,
  @location(6) @interpolate(flat) haze: vec3f,
}

@vertex fn vs_drop(
  @builtin(vertex_index) i: u32,
  // xyz eye-relative center, w radius
  @location(0) at: vec4f,
  // xyz stretch/fall axis (zero for round mist/splash), w opacity
  @location(1) axis: vec4f,
  // x kind (0 mist, 1 splash, 2 curtain, 3 drops), y seed, z age, w aspect_stretch
  @location(2) extra: vec4f,
) -> DropV {
  let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  var middle = at.xyz;
  middle.y -= fallen(middle.xz);
  let r = max(at.w, 0.08);
  let away = max(length(middle), 0.1);
  let d = middle / away;

  var right = normalize(cross(vec3f(0.0, 1.0, 0.0), d) + vec3f(0.0001, 0.0, 0.0));
  var up = cross(d, right);
  let stretch = max(extra.w, 1.0);
  if (dot(axis.xyz, axis.xyz) > 0.01) {
    let dir = normalize(axis.xyz);
    let proj = dir - d * dot(dir, d);
    if (dot(proj, proj) > 0.001) {
      up = normalize(proj);
      right = normalize(cross(up, d));
    }
  } else {
    let ang = extra.y * 6.283185 + extra.z * 0.5;
    let ca = cos(ang);
    let sa = sin(ang);
    let r0 = right;
    right = r0 * ca + up * sa;
    up = -r0 * sa + up * ca;
  }

  let p = middle + (right * q.x + up * (q.y * stretch)) * r;
  let uv = q * vec2f(0.42, 0.42 * min(stretch, 2.2)) + fract(vec2f(extra.y * 7.13, extra.y * 3.71)) + vec2f(0.0, extra.z * 0.65);

  let lit = water_light(middle, vec3f(0.0, 0.85, 0.0) - d * 0.45, -d, 1.15);
  let clear = through_air(vec3f(1.0), middle);
  let haze = through_air(vec3f(0.0), middle);
  let near = smoothstep(0.25 * r + 0.4, 1.4 * r + 1.8, away);
  return DropV(
    frame.view_proj * vec4f(p, 1.0),
    q,
    p,
    uv,
    vec4f(axis.w * near, extra.x, extra.y, extra.z),
    lit,
    clear - haze,
    haze,
  );
}

@fragment fn fs_drop(in: DropV) -> @location(0) vec4f {
  let rr = dot(in.q, in.q);
  if (rr >= 1.0) { discard; }

  let f1 = textureSample(folds, again, in.uv);
  let f2 = textureSample(folds, again, in.uv * 2.8 + vec2f(0.31, 0.57));
  let kind = u32(in.info.y + 0.5);
  let left = 1.0 - rr;
  var shape = 0.0;
  var sparkle = 0.0;

  if (kind == 0u) {
    // Soft cold-air mist hanging around the jet.
    let billow = f1.r * 0.65 + f2.r * 0.35;
    shape = left * left * smoothstep(0.18, 0.82, billow + left * 0.35);
  } else if (kind == 1u) {
    // Radial splash burst: exploding crown of sparkling droplets + frothy spray core!
    let r = sqrt(rr);
    let ang = atan2(in.q.y, in.q.x);
    let rays = 0.55 + 0.45 * sin(ang * 9.0 + in.info.z * 19.0 + f1.g * 3.0);
    let ring = smoothstep(0.05, 0.45, r) * (1.0 - smoothstep(0.55, 1.0, r));
    let fine_drops = smoothstep(0.54, 0.82, f2.r) * left;
    let foam_core = smoothstep(0.68, 0.0, r) * (0.55 + 0.45 * f1.r);
    shape = clamp(foam_core * 0.72 + ring * rays * 0.68 + fine_drops * 0.85, 0.0, 1.0);
    sparkle = fine_drops * 0.55;
  } else if (kind == 2u) {
    // Falling curtain for Bag / Bucket / Tank aerial drops: vertical streaming streaks & spreading spray.
    let streak = textureSample(folds, again, vec2f(in.uv.x * 2.4, in.uv.y * 0.55)).r;
    let sheet = (1.0 - abs(in.q.x)) * (1.0 - in.q.y * in.q.y);
    shape = sheet * smoothstep(0.18, 0.78, streak * 0.7 + f2.r * 0.3 + 0.22);
    sparkle = smoothstep(0.68, 0.90, f2.r) * sheet * 0.45;
  } else {
    // Sparkling far-end spray droplets tearing off the rope.
    let fine = smoothstep(0.52, 0.84, f2.r);
    shape = left * (0.28 * f1.r + 0.88 * fine);
    sparkle = fine * left * 0.65;
  }

  let alpha = clamp(in.info.x * shape, 0.0, 0.90);
  if (alpha < 0.008) { discard; }

  let col = in.lit * (0.86 + 0.26 * f1.r + sparkle);
  return vec4f((col * in.through + in.haze) * alpha, alpha);
}
