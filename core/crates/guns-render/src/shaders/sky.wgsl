// Whatever no solid thing covers: the sky, the sun, and the far ground beyond the edge of the
// terrain.
@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// The sun is far brighter than the picture can hold. This much is enough to glare.
const DISC = 1500.0;

fn sun_disc(d: vec3f) -> vec3f {
  let away = sqrt(max(0.0, 2.0 - 2.0 * dot(d, frame.sun.xyz)));
  let pixel = 2.0 * frame.lens.y * frame.size.w;
  let cover = smoothstep(air.sun.w + pixel, air.sun.w - pixel, away);
  if (cover <= 0.0) { return vec3f(0.0); }
  // The rim is dimmer and redder: we see less deep into the sun there.
  let rim = sqrt(max(0.0, 1.0 - away * away / (air.sun.w * air.sun.w)));
  let shade = pow(vec3f(max(rim, 0.05)), vec3f(0.4, 0.5, 0.65));
  let h = eye_height();
  return air.sun.rgb * textureSampleLevel(transmittance, smooth_clamp, transmittance_uv(h, d.y), 0.0).rgb * shade * (cover * DISC);
}

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let d = normalize(view_ray(in.ndc));
  let sky = clear_sky(d);
  let ground = to_ground(eye_height(), d.y);
  let uv = vec2f(in.ndc.x, -in.ndc.y) * 0.5 + 0.5;
  if (ground < 0.0) {
    let cloud = textureSampleLevel(cloud_layer, smooth_clamp, uv, 0.0);
    return vec4f((sky + sun_disc(d)) * cloud.a + cloud.rgb, 1.0);
  }

  let p = d * ground * 1000.0;
  let at = frame.eye.xz + p.xz;
  let grid = step(vec2f(0.5), fract(at / 2000.0));
  let color = mix(vec3f(0.08, 0.11, 0.045), vec3f(0.14, 0.14, 0.07), abs(grid.x - grid.y));
  let lit = color * (sun_light(p) * max(frame.sun.y, 0.0) + sky_light(vec3f(0.0, 1.0, 0.0)));
  // The sky's table already holds the air as far as the ground.
  let seen = sky + lit * air_between(p).through * smoothstep(400.0, 100.0, ground);
  let cloud = cloud_before(uv, ground * 1000.0);
  return vec4f(seen * cloud.a + cloud.rgb, 1.0);
}
