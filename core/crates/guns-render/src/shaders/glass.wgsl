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
  light += min(shine(n, v, frame.sun.xyz, polish, vec3f(glass.a)), vec3f(4.0)) * in.sun * lit;
  return vec4f(light * past_near_air(in.p), 0.0);
}

// What the inside of the canopy mirrors, in body axes, as shares of the light that falls into the
// cockpit: the dark glare shield ahead, the pilot's own suit and hands below, and above the sills
// nothing, where the sky takes over.
fn cockpit_seen_in(b: vec3f) -> f32 {
  let ahead = smoothstep(0.15, 0.55, b.z) * smoothstep(0.75, 0.45, abs(b.x));
  let shield = 0.035 + 0.10 * smoothstep(-0.30, -0.12, b.y) * smoothstep(0.02, -0.08, b.y);
  let suit = 0.05 + 0.17 * smoothstep(0.65, 0.2, abs(b.x)) * smoothstep(0.0, -0.4, b.y);
  return mix(suit, shield, ahead);
}

// The pilot's own canopy from inside. It takes a little light from the world and throws back a faint
// picture of the cockpit and the sky. The sun leaves a warm streak on the far side of the glass, and
// the scratches and dust glow when they lie toward it.
@fragment fn fs_canopy(in: Lit) -> @location(0) vec4f {
  let n = glass_facing(in);
  let d = normalize(in.p);
  let mirror = glass_mirror(saturate(-dot(n, d)), 0.06);
  let back = reflect(d, n);
  let world = jets[in.jet].world;
  let b = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz) * back;
  let up = jets[in.jet].up.xyz;
  let sun = in.sun;
  let inside = (sun * saturate(dot(up, frame.sun.xyz)) + sky_light(up)) * cockpit_seen_in(b);
  // The bright rim of the sky just above the sills is what shows best.
  let seen = mix(inside, sky_mirror(back, 0.1), smoothstep(-0.06, 0.12, b.y));
  let streak = min(shine(n, -d, frame.sun.xyz, 0.24, vec3f(0.05)), vec3f(0.30)) * sun;
  let toward = saturate(dot(d, frame.sun.xyz));
  let dust = sun * (0.012 * pow(toward, 24.0) + 0.10 * pow(toward, 700.0));
  // The eye makes more of a reflection than a screen does, so it is drawn at twice its strength.
  return vec4f(seen * mirror * 2.0 + streak + dust, 0.05 + mirror * 0.8);
}
