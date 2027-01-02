// Canopy glass, drawn after the sky with the vertex stage of jet.wgsl. Two draws: one dims and
// tints whatever is behind, the next adds what the glass reflects. Neither cares about order, so
// the near and far sides of the canopy need no sorting.

fn glass_facing(in: Lit) -> vec3f {
  let n = normalize(in.normal);
  return select(n, -n, dot(n, in.p) > 0.0);
}

struct Pane {
  // What it lets through, straight on, of light that is not turned back.
  clear: vec3f,
  // Colour of what it reflects, and how much of that straight on and at the shallowest angle.
  tone: vec3f,
  least: f32,
  most: f32,
}

// The combiner reflects the projector band back to the pilot. The same band is
// missing from transmitted daylight. Its normal-incidence loss is already in COMBINER_PASS.
fn pane(in: Lit) -> Pane {
  if (in.material == HUD_GLASS) { return Pane(COMBINER_PASS, PHOSPHOR, 0.05, 0.30); }
  let glass = jets[in.jet].glass;
  let gold = jets[in.jet].coat.w;
  return Pane(glass.rgb, mix(vec3f(1.0), vec3f(1.0, 0.80, 0.46), gold), glass.a, mix(1.0, 0.85, gold));
}

// The film turns light back at steeper angles than bare glass does.
fn pane_mirror(nv: f32, p: Pane) -> f32 {
  return p.least + (p.most - p.least) * pow(1.0 - nv, 2.6);
}

// How much of the light the glass turns back at this angle.
fn glass_mirror(nv: f32, straight_on: f32) -> f32 {
  return straight_on + (1.0 - straight_on) * fifth(1.0 - nv);
}

// Multiplies what is there by the colour. In the little picture of a far jet, alpha says how much
// of the sky behind still shows, so it is reduced to match.
@fragment fn fs_tint(in: Lit) -> @location(0) vec4f {
  let p = pane(in);
  let nv = saturate(dot(glass_facing(in), normalize(-in.p)));
  // At a shallow angle light crosses more of the tinted layer.
  let reference = select(1.0, 1.0 - p.least, in.material == HUD_GLASS);
  let through = pow(p.clear, vec3f(1.0 / max(nv, 0.25))) * ((1.0 - pane_mirror(nv, p)) / reference);
  return vec4f(through, 1.0 - dot(through, vec3f(0.3, 0.6, 0.1)));
}

@fragment fn fs_glint(in: Lit) -> @location(0) vec4f {
  let p = pane(in);
  let n = glass_facing(in);
  let v = normalize(-in.p);
  let nv = saturate(dot(n, v));
  // Shift the reflected gold toward copper as the coated canopy turns away from the eye.
  let film = jets[in.jet].coat.w * (1.0 - nv);
  let tint = mix(p.tone, vec3f(1.0, 0.54, 0.22), film);
  let back = reflect(-v, n);
  var seen = sky_mirror(back, 0.02);
  if (in.material == HUD_GLASS) {
    // This pane leans toward the seat: what it throws back to the eye is the pilot and the headrest. Sky shows above them only.
    let world = jets[in.jet].world;
    let b = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz) * back;
    let up = jets[in.jet].up.xyz;
    let inside = (in.sun * saturate(dot(up, frame.sun.xyz)) + sky_light(up)) * 0.05;
    seen = mix(inside, seen, max(smoothstep(0.35, 0.65, b.y), smoothstep(0.0, 0.3, b.z)));
  }
  var light = seen * tint * pane_mirror(nv, p);
  let lit = sun_reaches(in.sun_at, jets[in.jet].sun_rect);
  let polish = steady(0.10, dpdx(n), dpdy(n));
  light += min(shine(n, v, frame.sun.xyz, polish, p.tone * p.least), vec3f(4.0)) * in.sun * lit;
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
  let mirror = glass_mirror(max(saturate(-dot(n, d)), 0.24), 0.055);
  let back = reflect(d, n);
  let world = jets[in.jet].world;
  let b = mat3x3f(world[0].xyz, world[1].xyz, world[2].xyz) * back;
  let up = jets[in.jet].up.xyz;
  let sun = in.sun;
  let inside = (sun * saturate(dot(up, frame.sun.xyz)) + sky_light(up)) * cockpit_seen_in(b);
  // The bright rim of the sky just above the sills is what shows best.
  let seen = mix(inside, sky_mirror(back, 0.1), smoothstep(-0.06, 0.12, b.y));
  // A small bright sun in the glass, and round it the haze of fine scratches, which ends softly.
  let haze = shine(n, -d, frame.sun.xyz, 0.30, vec3f(0.05)).g;
  let spark = shine(n, -d, frame.sun.xyz, 0.11, vec3f(0.05)).g;
  let streak = (0.13 * haze / (haze + 0.35) + 0.9 * spark / (spark + 4.0)) * sun;
  let toward = saturate(dot(d, frame.sun.xyz));
  // Keep the forward windscreen clear of grazing nose-tip artifacts while preserving side sill edge dust.
  let low_nose = smoothstep(-0.01, -0.09, b.y) * smoothstep(0.42, 0.16, abs(b.x)) * smoothstep(0.55, 0.85, b.z);
  let edge_band = smoothstep(0.24, -0.02, b.y) * smoothstep(0.32, 0.72, abs(b.x)) * smoothstep(0.90, 0.55, abs(b.z));
  let dust = sun * (0.012 * pow(toward, 24.0) + 0.10 * pow(toward, 700.0))
           + (sun * 0.016 + sky_light(up) * 0.014) * edge_band;
  let fade = 1.0 - 0.85 * low_nose;
  // The eye makes more of a reflection than a screen does, so it is drawn at twice its strength.
  return vec4f((seen * mirror * 2.0 + streak + dust) * fade, (0.05 + mirror * 0.8 + edge_band * 0.018) * fade);
}
