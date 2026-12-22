// Canopy glass, drawn after the sky with the vertex stage of jet.wgsl. Two draws: one dims and
// tints whatever is behind, the next adds what the glass reflects. Neither cares about order, so
// the near and far sides of the canopy need no sorting.

fn glass_facing(in: Lit) -> vec3f {
  let n = normalize(in.normal);
  return select(n, -n, dot(n, in.p) > 0.0);
}

// How much of the light the glass turns back at this angle.
fn glass_mirror(nv: f32, straight_on: f32) -> f32 {
  return straight_on + (1.0 - straight_on) * fifth(1.0 - nv);
}

// Multiplies what is there by the colour. In the little picture of a far jet, alpha says how much
// of the sky behind still shows, so it is reduced to match.
@fragment fn fs_tint(in: Lit) -> @location(0) vec4f {
  let glass = jets[in.jet].glass;
  let nv = saturate(dot(glass_facing(in), normalize(-in.p)));
  // At a shallow angle light crosses more of the tinted layer.
  let through = pow(glass.rgb, vec3f(1.0 / max(nv, 0.25))) * (1.0 - glass_mirror(nv, glass.a));
  return vec4f(through, 1.0 - dot(through, vec3f(0.3, 0.6, 0.1)));
}

@fragment fn fs_glint(in: Lit) -> @location(0) vec4f {
  let glass = jets[in.jet].glass;
  let n = glass_facing(in);
  let v = normalize(-in.p);
  let mirror = glass_mirror(saturate(dot(n, v)), glass.a);
  // The coating that tints the glass also colours its reflection.
  let tone = mix(vec3f(1.0), glass.rgb * 1.3, 0.5);
  var light = sky_mirror(reflect(-v, n), 0.04) * tone * mirror;
  let lit = sun_reaches(in.sun_at, jets[in.jet].sun_rect);
  let polish = steady(0.10, dpdx(n), dpdy(n));
  light += min(shine(n, v, frame.sun.xyz, polish, vec3f(glass.a)), vec3f(4.0)) * sun_light(in.p) * lit;
  // Only the part of the air's effect that dims: the haze itself was added to what is behind.
  return vec4f(through_air(light, in.p) - through_air(vec3f(0.0), in.p), 0.0);
}
