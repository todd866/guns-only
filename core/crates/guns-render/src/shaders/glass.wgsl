// Canopy glass, drawn after the sky with the vertex stage of jet.wgsl. Two draws: one dims and
// tints whatever is behind, the next adds what the glass reflects. Neither cares about order, so
// the near and far sides of the canopy need no sorting.

fn glass_facing(in: Lit) -> vec3f {
  let n = normalize(in.normal);
  return select(n, -n, dot(n, in.p) > 0.0);
}

// What the glass lets through, and how much it mirrors straight on. The flat glass of the head-up
// display is nearly clear, with the faint green of the coating that shows its symbols.
fn pane(in: Lit) -> vec4f {
  return select(jets[in.jet].glass, vec4f(0.90, 0.97, 0.92, 0.05), in.material == HUD_GLASS);
}

// How much of the light the glass turns back at this angle.
fn glass_mirror(nv: f32, straight_on: f32) -> f32 {
  return straight_on + (1.0 - straight_on) * fifth(1.0 - nv);
}

// Multiplies what is there by the colour. In the little picture of a far jet, alpha says how much
// of the sky behind still shows, so it is reduced to match.
@fragment fn fs_tint(in: Lit) -> @location(0) vec4f {
  let glass = pane(in);
  let nv = saturate(dot(glass_facing(in), normalize(-in.p)));
  // At a shallow angle light crosses more of the tinted layer.
  let through = pow(glass.rgb, vec3f(1.0 / max(nv, 0.25))) * (1.0 - glass_mirror(nv, glass.a));
  return vec4f(through, 1.0 - dot(through, vec3f(0.3, 0.6, 0.1)));
}

@fragment fn fs_glint(in: Lit) -> @location(0) vec4f {
  let glass = pane(in);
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

// The pilot's own canopy from inside. It takes a little light from the world, throws back a faint
// picture of the cockpit from below and of the sky from above, and its scratches and dust glow when
// they lie toward the sun.
@fragment fn fs_canopy(in: Lit) -> @location(0) vec4f {
  let n = glass_facing(in);
  let d = normalize(in.p);
  let mirror = glass_mirror(saturate(-dot(n, d)), 0.045);
  let back = reflect(d, n);
  let up = jets[in.jet].up.xyz;
  let sun = sun_light(vec3f(0.0));
  let toward = saturate(dot(d, frame.sun.xyz));
  // Seen in the glass, the cockpit is a dark blur, brighter where the sun is high enough to fill it.
  let cockpit = 0.05 * (sun * saturate(dot(up, frame.sun.xyz)) + sky_light(up));
  let sky = sky_mirror(back, 0.1) * 0.8;
  let seen = mix(cockpit, sky, smoothstep(-0.1, 0.35, dot(back, up)));
  let dust = sun * (0.012 * pow(toward, 24.0) + 0.10 * pow(toward, 700.0));
  return vec4f(seen * mirror * 0.7 + dust, 0.05 + mirror * 0.5);
}
