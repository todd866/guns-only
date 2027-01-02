// Volumetric flames raymarched inside a box per Flame: no cards, nothing that turns with the eye.
// The box stands upright and is sheared with the flame's lean, so its floor stays on the ground and its tip
// goes with the wind. Density is nought before any wall of the box, fades where it meets what it burns on
// (the ground or a wall, given as a plane), and is read from noise anchored in the world, so that boxes
// standing side by side show one fire and not a row of balloons.
//
// Two kinds. On a wall or roof: a body that rises, curls and tears off at the top. On open ground: a low
// layer whose height is a field of tongues, thin and ragged towards its rim, licking up out of the grass.
//
// No jitter: nothing in this game blends one picture with the next, so a dither would stay on the screen
// as a net of dots. The samples sit in the middle of equal steps instead, and the field is smooth enough
// that STEPS of them do not show as layers. Goes after FRAME_WGSL and LIGHT_WGSL.

override STEPS: i32 = 16;

struct V {
  @builtin(position) clip: vec4f,
  // Position on the box, local metres from the foot, before the lean is taken out.
  @location(0) q: vec3f,
  @location(1) @interpolate(flat) eye_loc: vec3f,
  // x half_width, y height, z strength, w seed
  @location(2) @interpolate(flat) size: vec4f,
  // x time (s), y wind x, z wind z, w day_gain
  @location(3) @interpolate(flat) anim: vec4f,
  @location(4) @interpolate(flat) through: vec3f,
  // xyz normal of what it stands on, w how far the foot is above it (metres)
  @location(5) @interpolate(flat) solid: vec4f,
  // xyz the foot in the world, wrapped; w 1 on open ground
  @location(6) @interpolate(flat) anchor: vec4f,
  // xy lean (horizontal metres per metre up), z box floor, w box top (metres)
  @location(7) @interpolate(flat) box: vec4f,
}

fn h31(p: vec3f) -> f32 {
  var q = fract(p * vec3f(0.1031, 0.1030, 0.0973));
  q += dot(q, q.yxz + 33.33);
  return fract((q.x + q.y) * q.z);
}

fn n3(p: vec3f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let n000 = h31(i);
  let n100 = h31(i + vec3f(1.0, 0.0, 0.0));
  let n010 = h31(i + vec3f(0.0, 1.0, 0.0));
  let n110 = h31(i + vec3f(1.0, 1.0, 0.0));
  let n001 = h31(i + vec3f(0.0, 0.0, 1.0));
  let n101 = h31(i + vec3f(1.0, 0.0, 1.0));
  let n011 = h31(i + vec3f(0.0, 1.0, 1.0));
  let n111 = h31(i + vec3f(1.0, 1.0, 1.0));
  let nx00 = mix(n000, n100, u.x);
  let nx10 = mix(n010, n110, u.x);
  let nx01 = mix(n001, n101, u.x);
  let nx11 = mix(n011, n111, u.x);
  return mix(mix(nx00, nx10, u.y), mix(nx01, nx11, u.y), u.z);
}

fn flame_color(temp: f32) -> vec3f {
  let soot = vec3f(0.18, 0.018, 0.004);
  let crimson = vec3f(2.9, 0.22, 0.010);
  let orange = vec3f(8.4, 1.85, 0.09);
  let gold = vec3f(13.5, 7.6, 1.95);
  var c = mix(soot, crimson, smoothstep(0.04, 0.24, temp));
  c = mix(c, orange, smoothstep(0.22, 0.54, temp));
  c = mix(c, gold, smoothstep(0.52, 0.88, temp));
  return c;
}

@vertex fn vs(
  @builtin(vertex_index) k: u32,
  @location(0) foot: vec4f,
  @location(1) up_v: vec4f,
  @location(2) wind_v: vec4f,
  @location(3) timing: vec4f,
  @location(4) solid: vec4f,
  @location(5) anchor: vec4f,
) -> V {
  var faces = array<vec3u, 12>(
    vec3u(0u, 2u, 1u), vec3u(1u, 2u, 3u), vec3u(4u, 5u, 6u), vec3u(5u, 7u, 6u),
    vec3u(0u, 1u, 4u), vec3u(1u, 5u, 4u), vec3u(2u, 6u, 3u), vec3u(3u, 6u, 7u),
    vec3u(0u, 4u, 2u), vec3u(2u, 4u, 6u), vec3u(1u, 3u, 5u), vec3u(3u, 7u, 5u),
  );
  let c = faces[k / 3u][k % 3u];
  let corner = vec3f(f32(c & 1u) * 2.0 - 1.0, f32((c >> 1u) & 1u), f32(c >> 2u) * 2.0 - 1.0);

  let tall = max(up_v.y, 0.3);
  let h = max(length(up_v.xyz), 0.35);
  let lean = up_v.xz / tall;
  let half_w = max(foot.w, 0.38);
  let wild = anchor.w > 0.5;
  // On a slope the ground under the box's corners lies above or below its foot: reach down to the lowest and
  // up over the highest, so that the floor of the box is never seen.
  let n = normalize(solid.xyz);
  let slope = select(0.0, length(n.xz) / max(n.y, 0.3), wild);
  let dip = slope * half_w * 1.42;
  let y_min = select(-0.05, -dip - 0.6 - 0.1 * half_w, wild);
  let y_max = select(1.36 * h, 1.30 * h + dip, wild);
  let q = vec3f(corner.x * half_w, mix(y_min, y_max, corner.y), corner.z * half_w);

  var world_p = foot.xyz + vec3f(q.x + lean.x * q.y, q.y, q.z + lean.y * q.y);
  world_p.y -= fallen(world_p.xz);
  let clip = frame.view_proj * vec4f(world_p, 1.0);

  let day_gain = mix(0.24, 0.96, smoothstep(-0.04, 0.24, frame.sun.y));
  let through = air_lets_through(foot.xyz + vec3f(0.0, h * 0.4, 0.0));

  return V(
    clip,
    vec3f(q.x + lean.x * q.y, q.y, q.z + lean.y * q.y),
    -foot.xyz,
    vec4f(half_w, h, up_v.w, wind_v.w),
    vec4f(timing.x, wind_v.x, wind_v.z, day_gain),
    through,
    vec4f(n, solid.w),
    anchor,
    vec4f(lean, y_min, y_max),
  );
}

// Takes the lean out: the box is upright in these coordinates.
fn upright(p: vec3f, lean: vec2f) -> vec3f {
  return vec3f(p.x - lean.x * p.y, p.y, p.z - lean.y * p.y);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let half_w = in.size.x;
  let h = in.size.y;
  let strength = in.size.z;
  let seed = in.size.w;
  let t = in.anim.x;
  let wind_xz = in.anim.yz;
  let day_gain = in.anim.w;
  let lean = in.box.xy;
  let wild = in.anchor.w > 0.5;
  let n = in.solid.xyz;

  // March in upright coordinates: the shear is linear, so a ray stays a ray.
  let eye_u = upright(in.eye_loc, lean);
  let ray = normalize(upright(in.q, lean) - eye_u);
  let bmin = vec3f(-half_w, in.box.z, -half_w);
  let bmax = vec3f(half_w, in.box.w, half_w);
  let inv = 1.0 / select(ray, vec3f(1e-5), abs(ray) < vec3f(1e-5));
  let t0 = (bmin - eye_u) * inv;
  let t1 = (bmax - eye_u) * inv;
  let entry = max(max(min(t0.x, t1.x), max(min(t0.y, t1.y), min(t0.z, t1.z))), 0.0);
  let leave = min(max(t0.x, t1.x), min(max(t0.y, t1.y), max(t0.z, t1.z)));
  let span = leave - entry;
  if (span <= 0.005) { discard; }

  let ds = span / f32(STEPS);
  var ray_t = entry + ds * 0.5;
  let rise_t = t * (2.4 + 1.0 * strength);

  var acc = vec3f(0.0);
  var trans = 1.0;

  for (var i = 0; i < STEPS; i++) {
    let pu = eye_u + ray * ray_t;
    // Where the sample really is (lean put back), for the plane it stands on.
    let p = vec3f(pu.x + lean.x * pu.y, pu.y, pu.z + lean.y * pu.y);
    // The same place for every box near it: noise read here joins neighbouring flames into one fire.
    let w = in.anchor.xyz + p;
    let above = dot(n, p) + in.solid.w;
    // Nought before any wall of the box, whatever the noise does.
    let wall = 1.0 - smoothstep(0.62, 0.90, max(abs(pu.x), abs(pu.z)) / half_w);
    let roof = (1.0 - smoothstep(0.80, 1.0, (pu.y - in.box.z) / max(in.box.w - in.box.z, 0.1)))
      * smoothstep(0.0, 0.5, pu.y - in.box.z);

    var dens = 0.0;
    var temp = 0.0;
    if (wild) {
      // Height above the ground under this very sample, not above the foot.
      let hs = above / max(n.y, 0.3);
      let drift = wind_xz * (0.06 * max(hs, 0.0));
      let g = w.xz - drift;
      // Tongues: a field over the ground that says how high the fire licks here.
      let big = n3(vec3f(g * 0.30, rise_t * 0.12 + seed * 7.0));
      let fine = n3(vec3f(g * 0.85 + vec2f(3.1, 8.7), rise_t * 0.36));
      let tongue = smoothstep(0.22, 0.92, big * 0.66 + fine * 0.34);
      let r = length(pu.xz) / half_w;
      let rim = 1.0 - smoothstep(0.30, 0.78, r + (fine - 0.5) * 0.32);
      let reach = h * (0.22 + 0.9 * tongue) * rim * (0.55 + 0.45 * strength);
      // Inside a tongue: rising wisps that tear off near its top.
      let wisp = n3(vec3f(g.x * 1.4, hs * 1.3 - rise_t * 1.0, g.y * 1.4));
      let body = (reach - hs) / max(h * 0.35, 0.2) + (wisp - 0.5) * 0.3 * smoothstep(0.2, 0.9, hs / max(reach, 0.2));
      // Out of the grass: thin at the very ground, ragged with the wisps.
      let foot_in = smoothstep(-0.05, 0.32, hs + (wisp - 0.5) * 0.22);
      dens = smoothstep(0.0, 0.35, body) * foot_in * smoothstep(0.02, 0.2, rim);
      temp = clamp(1.05 - hs / max(reach, 0.15) * 0.95, 0.0, 1.0) * (0.72 + 0.28 * strength) + (wisp - 0.5) * 0.3;
    } else {
      let v = pu.y / h;
      let curl_drift = wind_xz * (0.055 * v * v * h);
      let raw_xz = (pu.xz - curl_drift) / half_w;
      let np = vec3f(w.x * 0.95, v * 2.0 - rise_t * 0.78, w.z * 0.95) + vec3f(seed * 0.3);
      let f1 = n3(np);
      let f2 = n3(np * 2.35 + vec3f(4.1, -rise_t * 1.15, 7.3));
      let ridge = 1.0 - abs(f2 * 2.0 - 1.0);
      let turb = f1 * 0.50 + f2 * 0.28 + ridge * 0.22;
      let sway = vec2f(f1 - 0.5, f2 - 0.5) * 0.9 * smoothstep(0.04, 1.15, v);
      let r = length(raw_xz + sway);
      let envelope = mix(0.50, 0.80, smoothstep(0.0, 0.28, v)) * mix(1.0, 0.04, smoothstep(0.22, 1.10, v));
      let body = envelope - r + (turb - 0.48) * mix(0.36, 0.95, smoothstep(0.08, 1.05, v));
      let detach_band = smoothstep(0.60, 0.92, v) * (1.0 - smoothstep(1.02, 1.30, v));
      let lick = (turb - 0.60 - r * 0.82) * 1.85 * detach_band;
      dens = smoothstep(0.04, 0.30, max(body, lick));
      temp = clamp((1.0 - r * 0.98 - v * 0.68) * (0.78 + 0.32 * strength) + (ridge - 0.48) * 0.44, 0.0, 1.0);
    }
    // Where it meets what it burns on it thins out instead of being cut off by it.
    dens *= wall * roof * select(smoothstep(0.10, 0.95, above), smoothstep(0.0, 0.30, above), wild);

    if (dens > 0.004) {
      let emit = flame_color(clamp(temp, 0.0, 1.0)) * (0.74 + 0.48 * strength) * day_gain;
      let sigma = dens * select((3.1 + 1.3 * strength) / max(half_w * 0.85, 0.3), 2.6 + 1.4 * strength, wild);
      let step_a = 1.0 - exp(-sigma * ds);
      acc += trans * emit * step_a;
      trans *= 1.0 - step_a;
      if (trans < 0.03) { break; }
    }
    ray_t += ds;
  }

  let alpha = 1.0 - trans;
  if (alpha < 0.004) { discard; }
  return vec4f(acc * in.through, alpha);
}
