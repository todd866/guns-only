// Trees and buildings: whole models, not cut out with transparency, so that a tiled graphics card can throw
// away what is hidden before shading it. Only the few trees closest to the eye are, by fs_near.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // w is openness to the sky.
  @location(2) color: vec4f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(3) sun: vec4f,
  @location(4) @interpolate(flat) made_of: u32,
  // Leaf fill on the close model, or progress through the model change.
  @location(5) @interpolate(flat) changed: f32,
  // Where on a bough it is: out from the rib and along it, 0..1. And a number of its own.
  @location(6) bough: vec2f,
  @location(7) @interpolate(flat) which: u32,
}

const LEAVES = 0u;
// Keep in step with crowd.rs.
const LEAFY = 95.0;
override CUT_LEAVES: bool = false;
const METAL = 6u;
const GLASS = 7u;
// Keep in step with company.rs. Canvas and flags store how many metres they give where others store openness.
const WOOL = 2u;
const CLOTH = 8u;
const FLYING = 9u;
const TURNING = 10u;
const HUB = 14.5;
// Keep in step with conifer.rs.
const BOUGH = 11u;
const CORE = 12u;
const REDWOOD = 13u; // kit.rs
const YUCCA = 14u;
const FROND = 15u;
const PALM_BARK = 16u;

// Where each square of trees and group of buildings lies from the eye.
@group(1) @binding(12) var<uniform> origins: array<vec4f, 1024>;

// Keep in step with plants.rs, and BAND with crowd.rs.
const DENSE = 0.3;
const BAND = 0.15;

@vertex fn vs(
  @location(0) corner_: vec3f, @location(1) normal_: vec4f, @location(2) color_: vec4f,
  @location(3) at: vec4f, @location(4) turn: vec2f, @location(5) tint: vec4f,
  @location(6) tall: f32, @location(7) origin: u32,
) -> V {
  var corner = corner_;
  var normal = normal_;
  var color = color_;
  var made_of = u32(normal.w * 127.0 + 0.5);
  if (made_of >= CLOTH && made_of <= TURNING) {
    let time = frame.sun.w;
    if (made_of == TURNING) {
      // Once round in fifty seconds.
      let s = sin(time * 0.126);
      let c = cos(time * 0.126);
      let y = corner.y - HUB;
      corner = vec3f(corner.x, HUB + y * c - corner.z * s, y * s + corner.z * c);
      normal = vec4f(normal.x, normal.y * c - normal.z * s, normal.y * s + normal.z * c, normal.w);
    } else {
      // A light wind, and then the noise of two jets. Both sides of a sheet go the same way.
      let noise = land.rotor.w;
      let side = select(-1.0, 1.0, dot(normal.xyz, vec3f(1.0, 0.9, 0.7)) > 0.0);
      let phase = dot(corner, vec3f(0.6, 0.5, 0.8));
      let calm = select(0.05, 0.45, made_of == FLYING);
      let slow = time * 2.6 - phase;
      let fast = time * 21.0 - phase * 1.7;
      let wave = calm * sin(slow) + noise * (0.5 * sin(fast) + 0.3 * sin(fast * 1.63 + 1.0) - 0.35);
      let slope = calm * cos(slow) + noise * (0.8 * cos(fast) + 0.5 * cos(fast * 1.63 + 1.0));
      // A flag is in strips that face a little apart, and must not come apart.
      let out = select(normal.xyz * side, vec3f(1.0, 0.0, 0.0), made_of == FLYING);
      corner += out * (wave * color.a);
      normal = vec4f(normalize(normal.xyz + vec3f(0.6, 0.5, 0.8) * (side * slope * color.a * 0.7)), normal.w);
      color.a = 0.92;
    }
    made_of = WOOL;
  }
  var foot = at.xyz + origins[origin].xyz;
  var size = at.w;
  // How far off it is still drawn, in 120ths of the greatest distance; 127 is always, and 128 more
  // marks part of a wood.
  let away = length(foot);
  let ends = select(land.trees.z, land.trees.y, away <= land.trees.y);
  var changed = saturate((away / ends - 1.0 + BAND) / BAND);
  if (CUT_LEAVES) {
    // Close the gaps before the earlier of the two cutoffs. Measure to
    // the same foot as the CPU so even the nearest projecting tip agrees.
    let cutoff = min(LEAFY, land.trees.y * (1.0 - BAND));
    changed = smoothstep(cutoff * 0.75, cutoff * 0.98, away);
  }
  let code = u32(tint.a * 255.0 + 0.5);
  if (code != 127u) {
    let far = f32(code & 127u) / 120.0;
    let share = away * land.trees.x;
    // A wood thins out with distance while its trees grow wider and their tops keep their height.
    let wider = select(1.0, 1.0 + 0.95 * saturate((share - DENSE) / (1.0 - DENSE)), code > 127u);
    // Each tree sinks into the ground over the last tenth of its range.
    let grown = saturate((far - share) / (0.1 * far));
    if (grown <= 0.0) { return V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), 0u, 0.0, vec2f(0.0), 0u); }
    foot.y -= tall * ((wider - 1.0) * 0.9 + wider * (1.0 - grown));
    size *= wider;
  }
  // Bare in winter: see `gold` in plants.rs.
  if (winter_at(place_of(foot)) > 0.0 && made_of == LEAVES && max(tint.r, max(tint.g, tint.b)) < 0.01) { return V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), 0u, 0.0, vec2f(0.0), 0u); }
  let leafy = made_of == LEAVES || made_of == BOUGH || made_of == CORE;
  let height = foot.y + frame.eye.y + corner.y * size;
  foot.y -= fallen(foot.xz);
  let turned = vec3f(corner.x * turn.y + corner.z * turn.x, corner.y, corner.z * turn.y - corner.x * turn.x);
  // The horizontal transform includes crown width. Apply its inverse
  // transpose up to a common factor, normalized in the fragment.
  let n = vec3f(normal.x * turn.y + normal.z * turn.x, normal.y * dot(turn, turn), normal.z * turn.y - normal.x * turn.x);
  var p = foot + turned * size;
  // Skip the distance and flutter calculations across the entire
  // forest when there is no rotor wash in the scene.
  if (land.rotor.z > 0. && leafy) {
    let push = blown(p.xz) * saturate(corner.y * 0.12);
    p += vec3f(push.x, 0.0, push.y) * (0.45 + 0.35 * sin(frame.sun.w * 11.0 + corner.x * 3.0 + corner.y * 2.0 + corner.z * 4.0));
  }
  if (land.trees.w > 1.0 && away < 700.0 && code != 127u) {
    // The top of a tree goes farthest, and its leaves shake.
    let share = corner.y * size / max(tall, 0.5);
    let push = washed(foot.xz) * share * share * min(tall, 14.0) * 0.16;
    p += vec3f(push.x, 0.0, push.y) * (1.0 + 0.5 * sin(frame.sun.w * 31.0 + corner.x * 9.0 + corner.z * 7.0));
  }
  var own = color.rgb * color.rgb;
  var surface = color_.gb;
  if (PACIFIC && made_of == REDWOOD) {
    own = own.r * vec3f(1.0,0.49,0.28);
    // Carry the local height and circumference through all three models.
    surface = vec2f(color_.g,corner.y) + vec2f(turn.x,turn.y*5.);
  }
  if (PACIFIC && made_of == PALM_BARK) {
    own = own.r * vec3f(0.84,0.57,0.35);
    surface = vec2f(corner.y,turn.x);
  }
  // Yucca has solid blades. Preserve their dry rims and use the planted
  // tint for sun bleaching, then shade as matte rather than cutout leaves.
  if (PACIFIC && made_of == YUCCA) {
    own *= tint.rgb * tint.rgb * vec3f(5.2, 3.6, 14.0);
    made_of = 1u;
  }
  if (made_of == BOUGH) {
    // Red stays constant for the twig and snow pattern. Recover needle
    // brightness at the root, bend (also the short bough base), and tip.
    let station = select(select(0.34, 0.46, color_.b > 0.0), 0.60, color_.b > 0.7);
    let light = station * (0.90 + 0.20 * color_.r);
    own.r = light * light;
  }
  // Leaves store only how light each one is; the tree brings the colour.
  if (leafy || (PACIFIC && made_of == FROND)) { own = own.r * 4.0 * tint.rgb * tint.rgb; }
  if (PACIFIC && (made_of == BOUGH || made_of == CORE)) { own *= vec3f(1.35, 1.65, 1.25); }
  // Ground-contact ambient occlusion at the bottom of trunks, roots and low bush skirts so they settle into the soil.
  if (code != 127u) {
    let up_m = max(corner.y * size, 0.0);
    if (leafy) {
      color.a *= mix(0.42, 1.0, smoothstep(0.0, 0.72, up_m));
      own *= mix(0.70, 1.0, smoothstep(0.0, 0.42, up_m));
    } else {
      color.a *= mix(0.32, 1.0, smoothstep(0.0, 1.4, up_m));
      own *= mix(0.65, 1.0, smoothstep(0.0, 0.55, up_m));
    }
  }
  let lit = past_hills(outlook(place_of(foot)), height);
  // A stable per-tree offset keeps neighbouring boughs from sharing snow patterns.
  let seed = select(0u, u32((turn.x + 1.0) * 127.0), made_of == BOUGH);
  return V(frame.view_proj * vec4f(p, 1.0), p, n, vec4f(own, color.a), vec4f(open_sun_light(p) * lit, lit), made_of, changed, surface, u32(color_.r * 255.0 + 0.5) + seed);
}

struct Twig {
  // How much of the pixel is twig or snow, how much of that is snow, and how round it is there, 0..1.
  cover: f32,
  snow: f32,
  round: f32,
  own: f32,
}

// Twigs leave the rib of a bough on both sides and sweep forward to its tip, each a little longer or shorter than the
// next, with needles along it. Snow fills in between them near the rib.
fn twigs(in: V) -> Twig {
  let x = in.bough.x;
  // Fan out from the rib and bend toward the tip. Different boughs
  // carry different numbers of shoots even on the same tree.
  let bits = hashed(vec3i(i32(in.which), 3, 9));
  let load = f32((bits >> 8u) & 255u) / 255.0;
  let along = in.bough.y;
  let count = select(11.0, 13.0, RICH) + f32(bits & 7u);
  let sweep = (1.5 + 2.2 * along + 1.4 * x) * select(1.0, 1.3, RICH);
  let at = along * (count + 3.0 * (1.0 - along)) - x * sweep;
  let step = fwidth(at);
  let which = floor(at);
  // Filter the reach, lighting and normals as well as coverage. Otherwise
  // single-pixel twigs flash dark stripes while the camera moves.
  let blurred = smoothstep(select(0.35, 0.28, RICH), select(0.9, 0.70, RICH), step);
  let own = mix(f32(hashed(vec3i(i32(which), i32(in.which), 5)) & 255u) / 255.0, 0.5, blurred);
  let reach = mix(select(0.66, 0.30, RICH), 1.0, own);
  let share = saturate(x / reach);
  // Once a pixel spans the whole side of a bough, shade it with the
  // average snow cover from rib to edge. Keep each branch's own load.
  let across = fwidth(x);
  let unresolved = smoothstep(0.25, 1.0, across);
  let winter = winter_at(place_of(in.p));
  if (!RICH) {
    // Keep the swept tips and filtered gaps. Snow follows the rib in broad bands.
    let half_wide = mix(0.47, 0.12, share * share);
    let off = abs(fract(at) - 0.5 + (own - 0.5) * 0.32 * share);
    let sharp = saturate((half_wide - off) / max(step, 0.02) + 0.5);
    let ends = saturate((reach - x) / max(across, 0.01) + 0.5);
    let cover = mix(sharp, 2.0 * half_wide, blurred);
    if (winter <= 0.0) { return Twig(cover * ends, 0.0, 0.5, own); }
    let extent = mix(0.02, 0.72, sqrt(load));
    // Integral of the quarter-width ramp, including a partly bare rib.
    let average = select(2.0 * extent * extent, extent - 0.125, extent >= 0.25);
    let snow = winter * mix(saturate((extent - x) * 4.0), average, unresolved);
    return Twig(max(cover, saturate(snow * 1.6)) * ends, snow, 0.5, own);
  }
  let off = abs(fract(at) - 0.5 + (own - 0.5) * 0.32 * share);
  // Needles: a fringe on each side that sweeps forward, as long as it can be told apart. The twigs are close enough
  // together by the rib to hide what is behind them, and part toward their ends.
  let fine = x * 41.0 - off * 5.0 + own * 9.0;
  let fringe = mix(abs(fract(fine) * 2.0 - 1.0), 0.5, smoothstep(0.25, 0.6, fwidth(fine)));
  let half_wide = mix(0.62, 0.13, smoothstep(0.12, 1.0, share)) * (0.80 + 0.40 * fringe);
  let sharp = saturate((half_wide - off) / max(step, 0.02) + 0.5);
  // Shoots too fine to tell apart fade out as their many lengths would.
  let ends = mix(saturate((reach - x) / max(across, 0.01) + 0.5), saturate((1.0 - x) / 0.70), blurred);
  var cover = mix(sharp, saturate(2.0 * half_wide), blurred) * ends;
  let roundness = mix(saturate(1.0 - 2.0 * off), 0.5, blurred);
  if (winter <= 0.0) { return Twig(cover, 0.0, roundness, own); }
  // One bough carries a heavy load and the next has just dropped it. What is left lies in lumps along the rib.
  let phase = vec2f(along * 17.0, along * 7.3 + x * 5.0);
  // Suppress each ripple independently as its period approaches two pixels.
  let resolved = 1.0 - smoothstep(vec2f(1.0), vec2f(3.14159), fwidth(phase));
  let lump = dot(sin(phase + f32(in.which) * vec2f(1.0, 1.7)), resolved) * 0.5;
  let depth = mix(0.09, 0.62, sqrt(load)) + 0.19 * lump - 0.19 * along * along;
  let local = smoothstep(0.0, 1.0, (depth - x * x) * 2.1);
  // Integrate the cap at four midpoints across its width, using x squared.
  let x2 = vec4f(0.015625, 0.140625, 0.390625, 0.765625);
  let bands = smoothstep(vec4f(0.0), vec4f(1.0), (depth - x2) * 2.1);
  let snow = winter * mix(local, dot(bands, vec4f(0.25)), unresolved);
  cover = max(cover, saturate(snow * 1.6) * ends);
  return Twig(cover, snow, roundness, own);
}

fn lit_scenery(in: V, twig: Twig) -> vec4f {
  let v = normalize(in.p);
  let sun = in.sun.rgb * jet_shadow(in.p);
  var n = normalize(in.n);
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  var albedo = in.color.rgb;
  var color = vec3f(0.0);
  if (in.made_of == LEAVES) {
    // Clumps and sprays of leaves, finer than the model has. They are laid on from whichever side the
    // surface faces most, so that they never stretch.
    let side = abs(n);
    var uv = in.p.xz + frame.eye.xz;
    if (side.x > side.y && side.x >= side.z) { uv = vec2f(place.y, height); }
    else if (side.z > side.y) { uv = vec2f(place.x, height); }
    let dx = dpdx(in.p);
    let dy = dpdy(in.p);
    let wide = max(length(dx), length(dy));
    let clump = textureSampleLevel(tops, repeats, uv / 58.0, log2(max(wide * 8.8, 1.0)));
    let spray = textureSampleLevel(tops, repeats, uv.yx / 17.0 + 0.4, log2(max(wide * 30.0, 1.0)));
    let near = smoothstep(0.45, 0.08, wide);
    let lean = (clump.ba - 0.5) * 1.5 + (spray.ba - 0.5) * 1.2 * near;
    n = normalize(n + vec3f(lean.x, lean.y, lean.y - lean.x) * 0.75);
    // Between the clumps one sees into the dark of the crown.
    let depth = mix(0.38, 1.18, clump.r) * mix(1.0, mix(0.55, 1.25, spray.r), near);
    albedo *= depth * mix(vec3f(0.90, 1.02, 0.86), vec3f(1.10, 0.98, 1.05), clump.g);
    // Snow sits on top of the boughs, in clumps, and the wind has had most of it: the needles stay dark.
    if (PACIFIC) {
      albedo = mix(albedo, SNOW, winter_at(place) * smoothstep(-0.2, 0.55, n.y + clump.r - 0.5));
    }
    albedo = snowed(albedo, normalize(in.n).y + (clump.r - 0.5) * 1.5 + (spray.r - 0.5) * 1.3 * near - 0.74, 0.72 * select(1.0, coast_cold(place), PACIFIC));
    let open = in.color.a * mix(0.7, 1.0, clump.r);
    // Light that comes through leaves from behind is warmer than what they send back.
    let behind = max(-dot(n, frame.sun.xyz), 0.0) * 0.30 * mix(0.4, 1.0, in.color.a);
    color = shown(albedo, n, v, sun * mix(0.25, 1.0, open), 0.45, open) + albedo * vec3f(1.25, 1.05, 0.55) * sun * behind;
  } else if (PACIFIC && in.made_of == PALM_BARK) {
    let ring = in.bough.x * 4.7 + in.bough.y * 2. + n.x*0.27 + n.z*0.16;
    let fine = 1. - smoothstep(0.24,0.82,fwidth(ring));
    let scar = 1.-smoothstep(0.04,0.24,abs(fract(ring)-0.5));
    albedo *= 1. - 0.47*scar*fine;
    n = normalize(n + vec3f(0.,(fract(ring)-0.5)*0.56*fine,0.));
    color = shown(albedo,n,v,sun,0.,in.color.a);
  } else if (PACIFIC && in.made_of == FROND) {
    let edge = abs(in.bough.x*2.-1.);
    let rib = 1.-smoothstep(0.,0.13,edge);
    albedo *= mix(vec3f(1.06,1.,0.84),vec3f(0.79,0.92,0.83),edge) + rib*0.27;
    let back = max(-dot(n,frame.sun.xyz),0.);
    color = shown(albedo,n,v,sun,0.38,in.color.a) + albedo*sun*back*vec3f(0.43,0.39,0.18);
  } else if (PACIFIC && in.made_of == REDWOOD) {
    // Stretch filtered relief along the grain. Integer repeats around the
    // trunk close the seam even as its radius tapers and the roots flare.
    let uv = in.bough * vec2f(2.,0.029);
    let grain = textureSampleGrad(tops,repeats,uv,dpdx(uv),dpdy(uv));
    let coarse = textureSampleGrad(strokes,repeats,uv*0.5,dpdx(uv)*0.5,dpdy(uv)*0.5).rg;
    let tangent = normalize(vec3f(n.z,0.,-n.x));
    n = normalize(n + tangent*(grain.b-0.5)*1.35);
    let groove = smoothstep(0.14,0.70,grain.r);
    albedo *= (0.51 + 0.81*groove) * (0.63 + 0.76*coarse.r);
    albedo *= mix(vec3f(0.84,0.96,1.08),vec3f(1.16,1.02,0.88),coarse.g);
    color = shown(albedo,n,v,sun,0.0,in.color.a) + albedo*sky_light(vec3f(0.,1.,0.))*0.24*in.color.a;
  } else if (in.made_of == BOUGH) {
    // Seen from below a bough is dark, and has no snow on it.
    let under = smoothstep(0.02, 0.45, dot(n, v));
    if (dot(n, v) > 0.0) { n = normalize(n - 1.6 * dot(n, v) * v); }
    let snow = twig.snow * (1.0 - under);
    // Dark between the twigs, and paler toward their ends.
    albedo *= mix(0.56, 1.0, twig.cover) * mix(0.86, 1.14, twig.own) * mix(0.72, 1.28, in.bough.x);
    albedo = mix(albedo, SNOW * 0.92, snow * 0.94);
    // Snow lies in cushions, each with a side toward the light.
    n = normalize(n + vec3f(0.0, 0.23 * snow, 0.0) + (vec3f(twig.own, twig.round, 1.0 - twig.own) - 0.5) * 0.31);
    let open = in.color.a * mix(1.0, 0.68, under) * mix(0.8, 1.0, twig.cover);
    let behind = max(-dot(n, frame.sun.xyz), 0.0) * 0.22 * in.color.a;
    color = shown(albedo, n, v, sun * mix(0.30, 1.0, open), 0.40, open) + albedo * vec3f(1.15, 1.05, 0.70) * sun * behind;
  } else if (in.made_of == CORE) {
    // The small boughs near the trunk, seen between the others in the shade.
    color = shown(albedo * vec3f(1.45, 1.40, 1.05), n, v, sun * 0.40, 0.0, in.color.a + 0.16);
  } else {
    albedo = snowed(albedo, n.y, 0.9 * select(1.0, coast_cold(place), PACIFIC));
    color = shown(albedo, n, v, sun * mix(0.6, 1.0, in.color.a), 0.0, in.color.a);
    if (in.made_of >= METAL) {
      if (dot(n, v) > 0.0) { n = -n; }
      let sharp = select(0.45, 0.08, in.made_of == GLASS);
      let glancing = select(0.25, 0.04, in.made_of == GLASS) + 0.6 * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
      let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
      color += sky_mirror(reflect(v, n), sharp) * glancing * in.color.a + sun * pow(h, 2.0 / (sharp * sharp)) * glancing;
    }
  }
  if (PACIFIC && (in.made_of == BOUGH || in.made_of == CORE || in.made_of == LEAVES)) {
    let light = sky_light(vec3f(0.0, 1.0, 0.0));
    color += albedo * light * (0.75 + 0.5 * in.color.a);
  }
  let o = outlook(place);
  color += albedo * headlamps(in.p);
  color = misty(color, in.p, place, height, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}

fn seen(in: V) -> vec4f {
  var twig: Twig;
  if (in.made_of == BOUGH) { twig = twigs(in); }
  return lit_scenery(in, twig);
}

@fragment fn fs(in: V) -> @location(0) vec4f { return seen(in); }

// A leaf in each square of a grid, a long oval lying any way round. Below 1 is inside it. The second number is
// the leaf's own, 0..1.
fn leaf(uv: vec2f, salt: i32) -> vec2f {
  let cell = floor(uv);
  let own = hashed(vec3i(vec2i(cell), salt));
  let off = uv - cell - 0.5 - (vec2f(f32(own & 255u), f32((own >> 8u) & 255u)) / 255.0 - 0.5) * 0.24;
  let turn = f32((own >> 16u) & 255u) / 255.0 * 6.2832;
  let along = vec2f(cos(turn), sin(turn));
  let across = dot(off, vec2f(-along.y, along.x)) / 0.27;
  return vec2f(length(vec2f(dot(off, along) / 0.52, across)), f32(own >> 24u) / 255.0);
}

fn hashed(v: vec3i) -> u32 {
  var h = (u32(v.x) * 0x9E3779B1u) ^ (u32(v.y) * 0x85EBCA77u) ^ (u32(v.z) * 0xC2B2AE3Du);
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
  h = (h ^ (h >> 12u)) * 0x297A2D39u;
  return h ^ (h >> 15u);
}

// How much of a pixel the leaves of one size cover, and which leaf it is. `size` is in leaves to a metre, and
// `wide` the metres in a pixel.
fn leaves(uv: vec2f, size: f32, wide: f32, room: f32) -> vec3f {
  let low = leaf(uv * size, 1);
  let high = leaf(uv.yx * size * 1.15 + 0.37, 2);
  let nearest = select(low, high, high.x < low.x);
  // One pixel's step across the leaf, so that its edge is smooth.
  let edge = max(wide * size / 0.27, 0.001);
  return vec3f(saturate((room - nearest.x) / edge + 0.5), nearest);
}

// Close to, the models' sprays of leaves are flat shards a metre long. Leaves are cut out of them here, so that
// their outlines break up. With distance the leaves double in size, again and again, so that one is never as small
// as a pixel; then they fill in. Right in front of the eye they thin out, where they would only be in the way.
@fragment fn fs_near(in: V) -> Some {
  let away = length(in.p);
  if (PACIFIC && in.made_of == FROND) {
    // The leaflets sweep out from a continuous rib. Close their gaps
    // when the spacing drops below a pixel or the next model takes over.
    let edge = abs(in.bough.x*2.-1.);
    let row = in.bough.y*24. - edge*2.4;
    let resolved = (1.-smoothstep(0.26,0.92,fwidth(row))) * (1.-in.changed);
    let cut = smoothstep(0.15,0.97,edge) * smoothstep(0.20,0.46,abs(fract(row)-0.5));
    let color = seen(in);
    let mask = u32(4.5-4.*cut*resolved);
    if (mask == 0u) { discard; }
    return Some(color,(1u << mask)-1u);
  }
  if (in.made_of == BOUGH) {
    let twig = twigs(in);
    let thin = mix(0.45, 1.0, smoothstep(2.0, 7.0, away));
    let mask = u32(mix(twig.cover * thin, 1.0, in.changed) * 4.0 + 0.5);
    if (mask == 0u) { discard; }
    return Some(lit_scenery(in, twig), (1u << mask) - 1u);
  }
  // Trunks and inner crowns are solid. Only broadleaf sprays need
  // the two procedural leaf grids. Keep lighting derivatives intact.
  let color = seen(in);
  if (in.made_of != LEAVES) { return Some(color, 15u); }
  let wide = max(length(dpdx(in.p)), length(dpdy(in.p)));
  let place = vec3f(place_of(in.p).x, in.p.y + frame.eye.y, place_of(in.p).y);
  let side = abs(normalize(in.n));
  var uv = place.xz;
  if (side.x > side.y && side.x >= side.z) { uv = place.zy; } else if (side.z > side.y) { uv = place.xy; }
  let coarse = clamp(log2(wide / 0.016), 0.0, 2.0);
  let filled = in.changed;
  let room = mix(0.25, 1.0, smoothstep(3.0, 11.0, away)) + 3.0 * filled;
  let size = 4.6 * exp2(-floor(coarse));
  var made = leaves(uv, size, wide, room);
  // At both clamped ends the adjacent grid has zero weight.
  let blend = fract(coarse);
  if (blend > 0.) {
    made = mix(made, leaves(uv, size * 0.5, wide, room), blend);
  }
  // As many of the pixel's four samples as the leaves cover.
  let mask = u32(made.x * 4.0 + 0.5);
  if (mask == 0u) { discard; }
  // Each leaf has its own shade, and curls from the rib down to its edge.
  let shade = (0.74 + 0.52 * made.z) * (1.12 - 0.30 * min(made.y, 1.0));
  return Some(vec4f(color.rgb * mix(shade, 1.0, filled), color.a), (1u << mask) - 1u);
}

// Set for the simpler of the two models a changing tree is drawn with.
override RICH: bool = false;
override COMING: bool = false;

struct Some {
  @location(0) color: vec4f,
  @builtin(sample_mask) mask: u32,
}

// Part of a pixel's samples, in a pattern that differs from pixel to pixel. The other model takes
// exactly the rest, so that the two together leave no holes.
@fragment fn fs_changing(in: V) -> Some {
  let start = fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))));
  var mask = 0u;
  for (var i = 0u; i < 4u; i++) {
    let comes = fract(start + f32(i) * 0.25) < in.changed;
    if (comes == COMING) { mask |= 1u << i; }
  }
  if (mask == 0u) { discard; }
  return Some(seen(in), mask);
}
