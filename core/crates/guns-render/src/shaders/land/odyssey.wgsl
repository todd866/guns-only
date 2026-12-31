fn rc_band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }
fn rc_thin(v: f32, half: f32, soft: f32) -> f32 { return rc_band(v, 0.0, half, soft) * min(1.0, 2.0 * half / soft); }
struct RcSurface { rgb: vec3f, paint: f32, slope: vec2f, polish: f32 }
fn rc_pavement(local: vec2f, soft: vec2f, across: vec2f, wide: f32, stain: vec2f, patchy: f32, under: vec4f) -> RcSurface {
  var c = under.rgb;
  var white = under.a;
  var slope_map = vec2f(0.);
  var polish = 0.;
  // The Vegas service bays sit outside the racing surface. Each tent faces
  // its own open pull-in, with a striped buffer separating it from the grid.
  let side_x = abs(local.x);
  // Sweep out from the driveway into each inner service bay. Filter in
  // the direction normal to the curve, including at shallow view angles.
  if (PACIFIC && side_x < 13. && local.y > -40. && local.y < -11.) {
    // Stay inside the sand-softened shoulder until the apron opens.
    let edge = 2.22;
    let sweep = 11. - edge;
    let u = clamp((local.y + 25.) / 12., 0., 1.);
    let axis = edge + sweep * u*u*(3.-2.*u);
    let slope = (6.*sweep/12.) * u*(1.-u);
    let normal = inverseSqrt(1. + slope*slope);
    let d = (side_x-axis)*normal;
    let aa = (soft.x + slope*soft.y)*normal;
    let length_mask = smoothstep(-39.,-35.,local.y) * (1.-smoothstep(-14.,-12.,local.y));
    let stripe = rc_thin(d,0.17,aa);
    let rim = rc_thin(abs(d)-0.235,0.041,aa);
    let team = select(vec3f(0.008,0.42,0.57),vec3f(0.75,0.081,0.021),local.x>0.);
    let wear = length_mask * (0.42+0.46*stain.g+0.10*patchy);
    c = mix(c,team,stripe*wear);
    c = mix(c,vec3f(0.74,0.70,0.61),rim*wear);
    white = max(white,max(stripe,rim)*wear);
  }
  if (PACIFIC && side_x > 6.5 && side_x < 19.5 && local.y > -15. && local.y < 0.) {
    let pad = rc_band(side_x,13.2,4.8,soft.x) * rc_band(local.y,-8.,6.0,soft.y);
    let bay = abs(side_x-13.2);
    let joint = max(rc_thin(bay,0.018,soft.x),rc_thin(local.y+8.,0.018,soft.y));
    let wear = rc_band(abs(bay-2.2),0.82,0.27,soft.x+0.24) * rc_band(local.y,-10.,3.6,soft.y);
    let slab = vec3f(0.29,0.275,0.24) * (0.78+0.39*stain.r+0.12*patchy-0.32*joint-0.18*wear);
    c = mix(c,slab,pad);
    let team = select(vec3f(0.008,0.42,0.57),vec3f(0.75,0.081,0.021),local.x>0.);
    let box = max(rc_thin(bay-4.4,0.08,soft.x),rc_thin(bay,0.06,soft.x));
    let line = max(box * rc_band(local.y,-10.,3.6,soft.y),rc_thin(local.y+6.4,0.19,soft.y));
    let buffer = rc_band(side_x,7.65,0.72,soft.x) * rc_band(local.y,-8.,5.9,soft.y);
    let diagonal = fract((side_x + local.y)/1.35)*1.35;
    let hatch = buffer * mix(rc_thin(diagonal-0.675,0.19,soft.x+soft.y),0.28,smoothstep(0.3,1.1,soft.x+soft.y));
    let mask = max(line*pad,hatch) * (0.54+0.42*stain.g);
    c = mix(c,select(team,vec3f(0.79,0.52,0.09),buffer>0.),mask);
    white = max(white,mask);
  }
  if (abs(local.x) < 17.0 && local.y > -13.0 && local.y < RC_GATES[3].y + 17.0) {
    var centre = RC_GATES[0].x;
    for (var i = 1u; i < 4u; i++) {
      let a = RC_GATES[i-1u];
      let b = RC_GATES[i];
      // Each gate faces straight down the strip. Match that tangent on
      // both sides so the kerbs and rubber sweep through the same apex.
      centre += (b.x-a.x) * smoothstep(a.y,b.y,local.y);
    }
    let lateral = local.x - centre;
    let d = abs(lateral);
    let aa = max(soft.x, 0.3*soft.y);
    let swept = (1.0-smoothstep(5.5, 6.7, d+0.35*stain.r)) *
        smoothstep(-12.0,-5.0,local.y) * (1.0-smoothstep(9.0,16.0,local.y-RC_GATES[3].y));
    let grit = textureSampleLevel(strokes, repeats, local*0.19, log2(max(1.0,wide*96.0))).r;
    // A pair of tyre paths in each starting lane. Let the line wander
    // through the bends, but keep the tread centred at the grid.
    let drift = (grit-0.5)*0.18*smoothstep(0.,8.,local.y);
    let track = abs(d-2.+drift);
    let rolling = rc_thin(track-0.235,0.095,aa+0.11);
    let rubber = rc_band(track,0.,0.54,aa+0.48) * 0.58 + rolling * (0.42+0.53*stain.g);
    polish = swept * rubber;
    let asphalt = vec3f(0.067,0.076,0.087) * (0.74+0.46*grit+0.21*patchy-0.16*rubber);
    let stripe = rc_thin(d-5.0,0.31,aa);
    let dash = rc_band(fract(local.y/3.0)*3.0,1.5,0.75,soft.y);
    let team = select(vec3f(0.008,0.49,0.68),vec3f(0.84,0.078,0.017),lateral>0.0);
    let enamel = mix(team,vec3f(0.77,0.75,0.65),mix(dash,0.5,smoothstep(0.6,2.4,soft.y)));
    let line = rc_thin(d-4.49,0.058,aa);
    // Paired, worn chevrons lead into each change of direction. They
    // follow the painted lane and fade before the shallow view aliases.
    let offset = local.y - select(RC_GATES[1].y, RC_GATES[2].y, local.y > RC_GATES[1].y);
    let run = rc_band(offset, -6.0, 3.9, soft.y);
    let fork = abs(d - 3.45);
    let phase = fract((offset + 0.9 * fork) / 2.6) * 2.6;
    let arrow = run * rc_thin(phase - 1.3, 0.145, soft.y + aa) * rc_band(fork, 0., 0.60, aa)
              * (1.0 - smoothstep(0.45, 1.35, soft.y));
    let edge = mix(asphalt,enamel*(0.76+0.3*grit),stripe);
    let painted = mix(mix(edge, team*(0.56+0.6*grit), arrow),vec3f(0.67),line);
    // Open-backed grid boxes, centred on the two starting positions.
    let side = abs(d - 2.);
    let rail = rc_thin(side - 1.27, 0.058, across.x) * rc_band(local.y, 0., 2.65, across.y);
    let nose = rc_thin(local.y - 2.6, 0.075, across.y) * rc_band(side, 0., 1.32, across.x);
    let grid = max(rail, nose) * smoothstep(0.10, 0.46, grit);
    let chalk = mix(painted, mix(team, vec3f(0.76,0.73,0.62), 0.78) * (0.61+0.49*grit), grid);
    // The timer scores from the gate plane through the next metre.
    // Two rows of 50 cm squares resolve to their mean at grazing angles.
    let finish = local - RC_GATES[3];
    let tape = rc_thin(finish.y - RC_DEPTH * 0.5, RC_DEPTH * 0.5, across.y) * rc_thin(finish.x, RC_HALF_WIDTH, across.x);
    let cell = abs(fract(finish + 0.25) - 0.5);
    let wave = clamp((cell - 0.25) * 2.0 / across, vec2f(-1.), vec2f(1.))
             * (1.0 - smoothstep(vec2f(0.22),vec2f(0.65),across));
    let check = 0.5 + 0.5 * wave.x * wave.y;
    let pigment = mix(0.016, 0.76, check) * (0.7 + 0.45 * grit);
    c = mix(mix(c,chalk,swept), vec3f(pigment), tape);
    white = mix(max(white,swept*max(grid,max(line,stripe))), check, tape);
    // Resolve individual chips only at buggy height. The height and
    // slope share a filtered sample, fading before the stones shimmer.
    if (wide < 0.042 && swept > 0.) {
      // 52 grains across the 512 texel sheet, about 11 mm each.
      let tile = 0.58;
      let chips = textureSampleLevel(tops,repeats,local/tile,log2(max(1.,wide*(512./tile))));
      let resolved = swept * (1.-smoothstep(0.006,0.042,wide));
      let bare = 1. - 0.58*white;
      let tooth = resolved * bare * (1.-0.46*rubber);
      slope_map = (1.-2.*chips.ba) * (0.15*tooth);
      c *= 1. + tooth * (0.47*(chips.g-0.5) + 0.24*(chips.r-0.54));
      let flake = smoothstep(0.65,0.90,0.76*chips.g + 0.24*grit);
      c = mix(c,asphalt,0.62*resolved*white*flake);
    }
    if (PACIFIC && finish.y > 1.5 && finish.y < 15.) {
      // Paired braking bars close up down the runoff. Leave both wheel
      // paths clear and feather the rubber streaks into the apron.
      let lane = abs(finish.x);
      let tyre = abs(abs(lane-2.)-0.235);
      let skid = rc_band(tyre,0.,0.085,aa+0.12) * smoothstep(2.,6.,finish.y)
               * (1.-smoothstep(10.,15.,finish.y)) * (0.1+0.31*grit);
      c *= 1.-skid;
      let early = max(rc_thin(finish.y-3.,0.16,soft.y),rc_thin(finish.y-6.5,0.20,soft.y));
      let late = max(rc_thin(finish.y-9.,0.24,soft.y),rc_thin(finish.y-10.5,0.28,soft.y));
      let bar = max(early,late) * rc_band(lane,3.72,0.66,aa) * (0.53+0.42*grit);
      c = mix(c,vec3f(0.80,0.48,0.062),bar);
      white = max(white,bar);
    }
  }

  return RcSurface(c, white, slope_map, polish);
}
