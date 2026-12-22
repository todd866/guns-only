// Whatever no solid thing covers: the sky, the sun, and the far ground beyond the edge of the
// terrain.
@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// The sun is far brighter than the picture can hold. This much is enough to glare.
const DISC = 1500.0;

fn sun_disc(d: vec3f) -> vec3f {
  let away = sqrt(max(0.0, 2.0 - 2.0 * dot(d, frame.sun.xyz)));
  let pixel = 2.0 * frame.lens.y * frame.size.w;
  let cover = 1.0 - smoothstep(air.sun.w - pixel, air.sun.w + pixel, away);
  // A soft bright ring close in, so that the shape of the glare never rests on a few pixels.
  let ring = 0.012 / (1.0 + pow(away / (1.6 * air.sun.w), 4.0));
  if (ring < 2e-6) { return vec3f(0.0); }
  // The rim is dimmer and redder: we see less deep into the sun there.
  let rim = sqrt(max(0.0, 1.0 - away * away / (air.sun.w * air.sun.w)));
  let shade = pow(vec3f(max(rim, 0.05)), vec3f(0.4, 0.5, 0.65));
  let h = eye_height();
  return air.sun.rgb * textureSampleLevel(transmittance, smooth_clamp, transmittance_uv(h, d.y), 0.0).rgb * (shade * cover + ring) * DISC;
}

fn random(cell: vec2f) -> f32 { return fract(sin(dot(cell, vec2f(127.1, 311.7))) * 43758.547); }

fn soft_noise(p: vec2f) -> f32 {
  let c = floor(p);
  let f = p - c;
  let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(random(c), random(c + vec2f(1.0, 0.0)), u.x), mix(random(c + vec2f(0.0, 1.0)), random(c + 1.0), u.x), u.y);
}

// Farmland and woods seen from a height, for land beyond the edge of the terrain. `size` is the
// smallest thing worth drawing, in metres; anything finer has already run together into its average.
fn far_land(at: vec2f, size: f32) -> vec3f {
  const AVERAGE = vec3f(0.115, 0.13, 0.06);
  // Fields lie in blocks, each turned its own way.
  let block = floor(at / 2600.0 + 0.6 * soft_noise(at / 1700.0));
  let turn = random(block) * 1.5;
  let turned = vec2f(at.x * cos(turn) + at.y * sin(turn), at.y * cos(turn) - at.x * sin(turn));
  let field = random(floor(turned / vec2f(520.0, 210.0)) + block * 17.0);
  let crop = mix(mix(vec3f(0.08, 0.11, 0.045), vec3f(0.165, 0.155, 0.08), smoothstep(0.35, 0.75, field)), vec3f(0.135, 0.115, 0.06), step(0.88, field));
  let wood = smoothstep(0.54, 0.63, 0.65 * soft_noise(at / 3100.0) + 0.35 * soft_noise(at / 700.0) + 0.07 * (field - 0.5));
  let land = mix(crop, vec3f(0.05, 0.066, 0.027), wood);
  return mix(land, AVERAGE, smoothstep(120.0, 900.0, size));
}

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let at = in.ndc - frame.shift.xy;
  let d = normalize(view_ray(at));
  let uv = vec2f(at.x, -at.y) * 0.5 + 0.5;
  let kept = textureSampleLevel(cloud_reach, smooth_clamp, uv, 0.0);
  let sky = clear_sky(d) * (1.0 - kept.z);
  let ground = to_ground(eye_height(), d.y);
  if (ground < 0.0) {
    let cloud = textureSampleLevel(cloud_layer, smooth_clamp, uv, 0.0);
    return vec4f(through_snow((sky + sun_disc(d)) * cloud.a + cloud.rgb, d * 60000.0), 1.0);
  }
  let away = ground * 1000.0;
  let p = d * away;
  let size = away * 2.0 * frame.lens.y * frame.size.w / max(-d.y, 0.02);
  let lit = far_land(frame.eye.xz + p.xz, size) * (sun_light(p) * max(frame.sun.y, 0.0) + sky_light(vec3f(0.0, 1.0, 0.0)));
  // The sky's table already holds the air as far as the ground.
  let seen = sky + lit * air_between(p).through * (1.0 - smoothstep(100.0, 400.0, ground));
  let cloud = cloud_before(uv, kept, away);
  return vec4f(through_snow(seen * cloud.a + cloud.rgb, p), 1.0);
}
