// A clear sky from single scattering, cheap enough to evaluate per pixel. The full atmosphere
// replaces this; it is here so that every other pass has light and a horizon to work against.
@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

fn clear_sky(d: vec3f) -> vec3f {
  let mu = max(dot(d, frame.sun.xyz), 0.0);
  let up = max(d.y, 0.0);
  let zenith = vec3f(0.10, 0.23, 0.52);
  let horizon = vec3f(0.62, 0.74, 0.86);
  let warm = vec3f(1.0, 0.62, 0.32) * pow(mu, 6.0) * (1.0 - up) * 0.5;
  let disc = vec3f(30.0) * smoothstep(0.99996, 0.99999, mu);
  return mix(horizon, zenith, pow(up, 0.42)) + warm + disc;
}

@fragment fn fs(in: FullScreen) -> @location(0) vec4f {
  let d = normalize(view_ray(in.ndc));
  if (d.y < 0.0) {
    // Flat ground at sea level until the terrain arrives, with kilometre squares for scale.
    let t = frame.eye.w / -d.y;
    let p = frame.eye.xz + d.xz * t;
    let grid = step(vec2f(0.5), fract(p / 2000.0));
    var ground = mix(vec3f(0.16, 0.22, 0.09), vec3f(0.24, 0.27, 0.12), abs(grid.x - grid.y));
    let haze = 1.0 - exp(-t / 45000.0);
    ground *= mix(0.45, 1.0, jet_shadow(d * t));
    return vec4f(mix(ground, clear_sky(vec3f(d.x, 0.0, d.z)), haze), 1.0);
  }
  return vec4f(clear_sky(d), 1.0);
}
