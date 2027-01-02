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
// Whether this program draws the trees of cut-out boughs, or everything else. What only the others need is left out of it
// altogether: a wood fills the picture many times over. Keep in step with `cutout` in kit.rs.
override CUTOUT: bool = false;
const LODGE_TRIM = 22u;
const DRIFT = 23u;
const ROOF = 24u;
const BOARDS = 20u;
const STONE = 21u;
const LODGE_GLASS = 19u;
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
const IMPOSTOR = 25u;
// Keep in step with broadleaf.rs.
const LEAF_TWIG = 26u;
const LEAF_IMPOSTOR = 27u;
const LEAF_BARK = 28u;

// Where each square of trees and group of buildings lies from the eye.
@group(1) @binding(12) var<uniform> origins: array<vec4f, 1024>;
// Baked conifer (layer 0) and broadleaf (layer 1) twig/bough & impostor atlases (tools/workshop/trees/).
@group(1) @binding(15) var tree_color: texture_2d_array<f32>;
@group(1) @binding(16) var tree_detail: texture_2d_array<f32>;
@group(1) @binding(17) var tree_snow: texture_2d_array<f32>;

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
  // Groomed snow and seasonal equipment share the permanent lodge batch.
  if (made_of == 18u || made_of == DRIFT) {
    if (land.look.w <= 0.0) {
      return V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), 0u, 0.0, vec2f(0.0), 0u);
    }
    made_of = select(WOOL,LODGE_TRIM,made_of == DRIFT);
  }
  // Under its snow the roof is green sheet metal, stored like every colour here as a square root.
  if (made_of == ROOF) {
    if (land.look.w <= 0.0) { color = vec4f(0.235, 0.330, 0.300, color.a); }
    made_of = LODGE_TRIM;
  }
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
  if (CUT_LEAVES && made_of != BOUGH && made_of != IMPOSTOR && made_of != LEAF_TWIG && made_of != LEAF_IMPOSTOR && made_of != LEAF_BARK) {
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
  let leafy = made_of == LEAVES || made_of == BOUGH || made_of == CORE || made_of == IMPOSTOR || made_of == LEAF_TWIG || made_of == LEAF_IMPOSTOR;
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
  if (made_of == LODGE_GLASS) {
    own = vec3f((color.r*255.-128.)/32.,color.g*255.,0.);
  }
  if (made_of >= LODGE_GLASS && made_of != IMPOSTOR && made_of != LEAF_TWIG && made_of != LEAF_IMPOSTOR && made_of != LEAF_BARK) {
    surface = vec2f(dot(corner.xz,vec2f(normal.z,-normal.x)),corner.y);
  }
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
  if (made_of == BOUGH || made_of == IMPOSTOR) {
    // Relative per-tree hue and brightness modulation around the standard Alaskan needle reflectance
    // so baked woody twigs, lichen, and needle tips keep their natural hues while trees vary.
    let tree_rgb = tint.rgb * tint.rgb;
    own = clamp(tree_rgb / vec3f(0.030, 0.052, 0.031), vec3f(0.60), vec3f(1.55));
    // The pictures are of needles in deep shade, which suits a wood under snow and frost. Without them a spruce sends
    // back about as much light as `NEEDLES` in plants.rs says.
    if (!PACIFIC) { own *= mix(vec3f(4.2, 3.2, 7.0), vec3f(1.0), winter_at(place_of(foot))); }
  } else if (made_of == LEAF_TWIG || made_of == LEAF_IMPOSTOR) {
    // Broadleaf sheets carry only unlit lightness & masks; the planted stand tint supplies the seasonal colour.
    own = tint.rgb * tint.rgb;
  } else if (made_of == LEAF_BARK) {
    // Broadleaf bark carries its own grey-brown / white-birch palette in the fragment shader, independent of leaf tint.
    own = vec3f(1.0);
    // Multiply arc-length UV by instance scale so bark furrow pitch stays constant in world metres.
    surface = vec2f(color_.g, color_.b * size);
  } else if (leafy || (PACIFIC && made_of == FROND)) {
    // Leaves store only how light each one is; the tree brings the colour.
    own = own.r * 4.0 * tint.rgb * tint.rgb;
  }
  // Charred standing trunks pass a tiny non-zero charcoal tint (normal bare/dead trees pass 0).
  let char_mark = max(tint.r, max(tint.g, tint.b));
  if (!leafy && char_mark > 0.004 && char_mark < 0.045) { own *= vec3f(0.04, 0.036, 0.034); }
  if (PACIFIC && (made_of == BOUGH || made_of == CORE || made_of == IMPOSTOR)) { own *= vec3f(1.25, 1.45, 1.15); }
  // Ground-contact ambient occlusion at the bottom of trunks, roots and low bush skirts so they settle into the soil.
  if (code != 127u) {
    let up_m = max(corner.y * size, 0.0);
    if (leafy) {
      color.a *= mix(0.42, 1.0, smoothstep(0.0, 0.72, up_m));
      own *= mix(0.70, 1.0, smoothstep(0.0, 0.42, up_m));
    } else if (made_of == LEAF_BARK) {
      color.a *= mix(0.58, 1.0, smoothstep(0.0, 0.95, up_m));
    } else {
      color.a *= mix(0.32, 1.0, smoothstep(0.0, 1.4, up_m));
      own *= mix(0.65, 1.0, smoothstep(0.0, 0.55, up_m));
    }
  }
  let lit = past_hills(outlook(place_of(foot)), height);
  // Pack per-tree snow/colour seed in high bits so neighbouring trees shed snow differently.
  let seed = u32((turn.x + 1.0) * 127.0) & 255u;
  let packed = u32(color_.r * 255.0 + 0.5);
  let is_baked = made_of == BOUGH || made_of == IMPOSTOR || made_of == LEAF_TWIG || made_of == LEAF_IMPOSTOR || made_of == LEAF_BARK;
  let which = select(packed, packed | (seed << 8u), is_baked);
  return V(frame.view_proj * vec4f(p, 1.0), p, n, vec4f(own, color.a), vec4f(open_sun_light(p) * lit, lit), made_of, changed, surface, which);
}

struct Twig {
  // Effective coverage (bare needles or bridging snow), snow fraction, baked AO, translucency,
  // base linear albedo, world-space perturbed normal, and whole-crown sun-side factor (1.0 for conifers).
  cover: f32,
  snow: f32,
  ao: f32,
  trans: f32,
  albedo: vec3f,
  normal: vec3f,
  crown_lit: f32,
}

// Sample one of the six Blender-baked spruce boughs and its 3D snow cushion.
fn sample_bough(in: V) -> Twig {
  let tile = in.which & 7u;
  let snow_load = f32((in.which >> 3u) & 31u) / 31.0;
  let tree_var = f32((in.which >> 8u) & 255u) / 255.0;
  let col = f32(tile & 3u);
  let row = f32((tile >> 2u) & 1u);
  let buv = clamp(in.bough, vec2f(0.015), vec2f(0.985));
  let uv = vec2f((col + buv.x) * 0.25, (row + (1.0 - buv.y)) * 0.25);
  let gx = clamp(dpdx(in.bough) * vec2f(0.25, -0.25), vec2f(-0.015), vec2f(0.015));
  let gy = clamp(dpdy(in.bough) * vec2f(0.25, -0.25), vec2f(-0.015), vec2f(0.015));

  let c_tex = textureSampleGrad(tree_color, spread, uv, 0u, gx, gy);
  let d_tex = textureSampleGrad(tree_detail, spread, uv, 0u, gx, gy);
  let s_tex = textureSampleGrad(tree_snow, spread, uv, 0u, gx, gy);

  let v = normalize(in.p);
  let crown_n = normalize(in.n);
  // Screen-space tangent frame for the bent/rolled bough card.
  let dp1 = dpdx(in.p);
  let dp2 = dpdy(in.p);
  let duv1 = dpdx(in.bough);
  let duv2 = dpdy(in.bough);
  var geom_n = cross(dp1, dp2);
  let gl = length(geom_n);
  geom_n = select(crown_n, geom_n / max(gl, 1e-6), gl > 1e-6);
  // Ensure geometric normal points generally upward/outward matching the crown normal.
  if (dot(geom_n, crown_n) < 0.0) { geom_n = -geom_n; }

  // Seen from underneath, a bough is dark and holds no snow on its underside.
  let under = smoothstep(0.06, 0.48, dot(geom_n, v));
  // Softly fade razor-edge-on cards (< 8 deg grazing) so crossing cards never draw 1-pixel hairline creases at 6 m.
  let edge_soft = smoothstep(0.03, 0.14, abs(dot(geom_n, v)));

  // Build world-space needle & snow normals blended with the outward-rounded whole-crown normal
  // so the spruce shades as one solid body with a lit side and a deep shaded side.
  let t_raw = dp1 * duv2.y - dp2 * duv1.y;
  let b_raw = dp2 * duv1.x - dp1 * duv2.x;
  let t_len = length(t_raw);
  let b_len = length(b_raw);
  let tang = select(normalize(cross(vec3f(0.0, 1.0, 0.0), crown_n) + vec3f(1e-4, 0.0, 0.0)), t_raw / max(t_len, 1e-6), t_len > 1e-5);
  let bitang = select(cross(crown_n, tang), b_raw / max(b_len, 1e-6), b_len > 1e-5);

  let dnx = d_tex.r * 2.0 - 1.0;
  let dny = d_tex.g * 2.0 - 1.0;
  let dnz = sqrt(max(0.0, 1.0 - dnx * dnx - dny * dny));
  let bough_n = normalize(tang * dnx + bitang * dny + geom_n * dnz);
  var n = normalize(mix(crown_n, bough_n, 0.34));

  var albedo = c_tex.rgb * c_tex.rgb * in.color.rgb;
  let winter = winter_at(place_of(in.p));
  var snow_mask = 0.0;
  if (winter > 0.0) {
    // Per-bough load varies from sheltered heavy cushions to wind-slipped patches.
    let load = saturate(0.20 + snow_load * (0.72 + 0.40 * tree_var));
    let keep = smoothstep(0.98 - load * 1.16, 1.08 - load * 0.72, s_tex.a);
    // A cushion closes over the needles under it: pinholes in the sheet are only how it was baked.
    snow_mask = winter * (1.0 - under) * smoothstep(0.10, 0.55, s_tex.r) * keep;
    if (snow_mask > 0.01) {
      let snx = s_tex.g * 2.0 - 1.0;
      let sny = s_tex.b * 2.0 - 1.0;
      let snz = sqrt(max(0.0, 1.0 - snx * snx - sny * sny));
      let cushion_n = normalize(tang * snx + bitang * sny + normalize(crown_n + vec3f(0.0, 0.65, 0.0)) * snz);
      n = normalize(mix(n, cushion_n, snow_mask * 0.78));
    }
  }
  let cover = max(c_tex.a, snow_mask * 0.96) * edge_soft;
  let ao = mix(0.36, 1.0, d_tex.b) * mix(1.0, 0.65, under);
  return Twig(cover, snow_mask, ao, d_tex.a, albedo, n, 1.0);
}

// Sample one of the eight azimuth views of a distant white or black spruce impostor.
fn sample_impostor(in: V) -> Twig {
  let row = f32(2u + (in.which & 1u));
  let front_v = (in.which >> 1u) & 7u;
  let back_v = (in.which >> 4u) & 7u;
  let tree_var = f32((in.which >> 8u) & 255u) / 255.0;

  let v = normalize(in.p);
  let card_n = normalize(vec3f(in.n.x, 0.0, in.n.z) + vec3f(0.0, 0.0, 1e-5));
  let facing = dot(card_n, -v);
  let use_back = facing < 0.0;
  let view_k = select(front_v, back_v, use_back);
  let u = clamp(select(in.bough.x, 1.0 - in.bough.x, use_back), 0.03, 0.97);
  let iv = clamp(in.bough.y, 0.015, 0.985);
  let n_face = select(card_n, -card_n, use_back);
  let card_right = vec3f(n_face.z, 0.0, -n_face.x);

  let uv = vec2f((f32(view_k) + u) * 0.125, (row + (1.0 - iv)) * 0.25);
  // Clamp mip gradients to stay inside the 8x16+ per-cell mip levels (mip <= 5) so distant 500 m
  // woods never bleed across adjacent rows or vanish into tiny merged mips.
  let gx = clamp(dpdx(in.bough) * vec2f(select(0.125, -0.125, use_back), -0.25), vec2f(-0.015), vec2f(0.015));
  let gy = clamp(dpdy(in.bough) * vec2f(select(0.125, -0.125, use_back), -0.25), vec2f(-0.015), vec2f(0.015));
  let c_tex = textureSampleGrad(tree_color, spread, uv, 0u, gx, gy);
  let d_tex = textureSampleGrad(tree_detail, spread, uv, 0u, gx, gy);
  let s_tex = textureSampleGrad(tree_snow, spread, uv, 0u, gx, gy);

  // Fade out cards viewed nearly edge-on so crossed quads never leave a dark vertical seam.
  let edge_fade = smoothstep(0.07, 0.28, abs(facing));

  let nx = d_tex.r * 2.0 - 1.0;
  let ny = d_tex.g * 2.0 - 1.0;
  let nz = sqrt(max(0.0, 1.0 - nx * nx - ny * ny));
  var n = normalize(card_right * nx + vec3f(0.0, 1.0, 0.0) * ny + n_face * nz);

  let winter = winter_at(place_of(in.p));
  let snow_mask = winter * saturate(s_tex.r * (0.82 + 0.36 * tree_var));
  if (snow_mask > 0.01) {
    let snx = s_tex.g * 2.0 - 1.0;
    let sny = s_tex.b * 2.0 - 1.0;
    let snz = sqrt(max(0.0, 1.0 - snx * snx - sny * sny));
    let sn_n = normalize(card_right * snx + vec3f(0.0, 1.0, 0.0) * sny + n_face * snz);
    n = normalize(mix(n, sn_n, snow_mask * 0.72));
  }
  // The far pictures hold their colour as it is, the boughs its root.
  let albedo = c_tex.rgb * in.color.rgb;
  let cover = max(c_tex.a, snow_mask * 0.90) * edge_fade;
  let ao = mix(0.46, 1.0, d_tex.b);
  return Twig(cover, snow_mask, ao, d_tex.a, albedo, n, 1.0);
}

// Compute within-crown autumn/summer leaf colour, woody twig colour, and winter bare/rime state for a broadleaf sample.
fn shade_broadleaf_attrs(
  base_tint: vec3f,
  luma_sqrt: f32,
  wood_mask: f32,
  turn_bias: f32,
  full_cov: f32,
  w_tex: vec4f,
  n: vec3f,
  crown_lit: f32,
  winter: f32,
  tree_var: f32,
  turn_zone: f32,
  card_warm: f32,
  marcescent: bool,
  pale_bark: bool,
  ao_in: f32,
  trans_in: f32,
) -> Twig {
  let luma = luma_sqrt * luma_sqrt;
  let autumn = land.season.y;
  // Within one crown, top/outer cards and per-card variation differ slightly in lightness and how far they have turned,
  // while keeping green left in the shaded interior and preserving each stand's own hue!
  let sun_side = saturate(dot(n, frame.sun.xyz) * 0.5 + 0.5);
  let further = saturate(0.36 * turn_zone + 0.36 * turn_bias + 0.16 * sun_side + (card_warm - 0.5) * 0.22);
  let is_green = smoothstep(0.014, -0.010, base_tint.r - base_tint.g);
  let is_russet = smoothstep(0.055, 0.095, base_tint.r - base_tint.g);
  // Shaded inside retains subtle olive-green undertone; outer turned tips move toward straw/dull yellow (or muted rust).
  let inner_col = mix(base_tint * vec3f(0.68, 0.80, 0.78), vec3f(0.032, 0.052, 0.025), 0.22 * (1.0 - is_russet));
  let tip_target = mix(
    mix(base_tint * vec3f(1.16, 1.13, 0.90), vec3f(0.118, 0.112, 0.038), is_green * 0.28),
    base_tint * vec3f(1.18, 0.98, 0.84),
    is_russet * 0.45,
  );
  let autumn_col = mix(inner_col, tip_target, further);
  // Real June summer leaves: darker, greyer, bluer — NEVER neon yellow-green (sunlit glow comes only from translucency!).
  let summer_col = mix(
    base_tint * vec3f(0.64, 0.76, 0.88),
    base_tint * vec3f(0.95, 1.05, 0.96),
    further,
  );
  let leaf_col = mix(summer_col, autumn_col, autumn);

  // Strong leaf-to-leaf bright/dark contrast (speckling of individual leaves) + subtle per-card lightness difference.
  let card_mul = mix(0.91, 1.09, card_warm);
  let leaf_spec = (0.28 + 1.48 * luma) * card_mul;
  // Woody twigs match our grey-brown (or pale white birch) bark strips.
  let bark_col = select(vec3f(0.135, 0.114, 0.094), vec3f(0.44, 0.42, 0.39), pale_bark);
  var albedo = mix(leaf_col * leaf_spec, bark_col * (0.48 + 0.82 * luma), smoothstep(0.25, 0.75, wood_mask));
  var cover = full_cov;
  var snow_mask = 0.0;
  var trans = trans_in * (1.0 - smoothstep(0.25, 0.75, wood_mask));
  var ao = ao_in;

  if (winter > 0.02) {
    let leaf_drop = saturate((winter - select(0.06, 0.22, marcescent)) * 2.2);
    let sparse_cov = mix(full_cov, w_tex.g, saturate(leaf_drop * 1.6));
    let bare_cov = mix(sparse_cov, w_tex.r, saturate((leaf_drop - select(0.28, 0.62, marcescent)) * 1.8));
    let twig_haze = select(vec3f(0.140, 0.122, 0.126), vec3f(0.24, 0.22, 0.21), pale_bark);
    let dry_leaf = vec3f(0.112, 0.072, 0.036) * (0.60 + 0.75 * luma);
    let is_twig = smoothstep(0.15, 0.55, w_tex.r / max(bare_cov, 0.05));
    let bare_col = mix(dry_leaf, twig_haze * (0.78 + 0.50 * tree_var), is_twig);
    albedo = mix(albedo, bare_col, leaf_drop);

    let frost_load = saturate((winter - 0.20) * 1.55 * (0.78 + 0.44 * tree_var));
    let rime_keep = smoothstep(0.76 - frost_load * 0.90, 0.96 - frost_load * 0.52, w_tex.a);
    snow_mask = saturate(w_tex.b * frost_load * rime_keep * 1.25);
    cover = max(bare_cov, snow_mask * 0.92);
    trans *= (1.0 - leaf_drop * 0.90);
    ao = mix(ao, max(ao, 0.72), leaf_drop * 0.55);
  }
  return Twig(cover, snow_mask, ao, trans, albedo, n, crown_lit);
}

// Sample one of the six Blender-baked broadleaf twigs (4 side + 2 from above) from Layer 1.
fn sample_leaf_twig(in: V) -> Twig {
  let tile = in.which & 7u;
  let turn_zone = f32((in.which >> 3u) & 3u) / 3.0;
  let marcescent = ((in.which >> 5u) & 1u) != 0u;
  let pale_bark = ((in.which >> 6u) & 1u) != 0u;
  let card_warm = f32((in.which >> 7u) & 1u);
  let tree_var = f32((in.which >> 8u) & 255u) / 255.0;

  let col = f32(tile & 3u);
  let row = f32((tile >> 2u) & 1u);
  let buv = clamp(in.bough, vec2f(0.015), vec2f(0.985));
  let uv = vec2f((col + buv.x) * 0.25, (row + (1.0 - buv.y)) * 0.25);
  let gx = clamp(dpdx(in.bough) * vec2f(0.25, -0.25), vec2f(-0.015), vec2f(0.015));
  let gy = clamp(dpdy(in.bough) * vec2f(0.25, -0.25), vec2f(-0.015), vec2f(0.015));

  let c_tex = textureSampleGrad(tree_color, spread, uv, 1u, gx, gy);
  let d_tex = textureSampleGrad(tree_detail, spread, uv, 1u, gx, gy);
  let w_tex = textureSampleGrad(tree_snow, spread, uv, 1u, gx, gy);

  let v = normalize(in.p);
  let crown_n = normalize(in.n);
  let dp1 = dpdx(in.p);
  let dp2 = dpdy(in.p);
  let duv1 = dpdx(in.bough);
  let duv2 = dpdy(in.bough);
  var geom_n = cross(dp1, dp2);
  let gl = length(geom_n);
  geom_n = select(crown_n, geom_n / max(gl, 1e-6), gl > 1e-6);
  if (dot(geom_n, crown_n) < 0.0) { geom_n = -geom_n; }

  // Softly fade grazing cards so oblique cards never draw sharp streaks or winter brown bars.
  let edge_soft = smoothstep(0.09, 0.26, abs(dot(geom_n, v)));

  let t_raw = dp1 * duv2.y - dp2 * duv1.y;
  let b_raw = dp2 * duv1.x - dp1 * duv2.x;
  let t_len = length(t_raw);
  let b_len = length(b_raw);
  let tang = select(normalize(cross(vec3f(0.0, 1.0, 0.0), crown_n) + vec3f(1e-4, 0.0, 0.0)), t_raw / max(t_len, 1e-6), t_len > 1e-5);
  let bitang = select(cross(crown_n, tang), b_raw / max(b_len, 1e-6), b_len > 1e-5);

  let dnx = d_tex.r * 2.0 - 1.0;
  let dny = d_tex.g * 2.0 - 1.0;
  let dnz = sqrt(max(0.0, 1.0 - dnx * dnx - dny * dny));
  let twig_n = normalize(tang * dnx + bitang * dny + geom_n * dnz);
  // Broad lit-vs-shaded crown shape comes from crown_n (passed via crown_lit), while individual leaves
  // carry strong 3D normal variation so thousands of sunlit and shaded flecks sparkle across the crown!
  let crown_lit = smoothstep(-0.38, 0.56, dot(crown_n, frame.sun.xyz));
  let n = normalize(mix(crown_n, twig_n, 0.52));

  let winter = winter_at(place_of(in.p));
  let ao = mix(0.32, 1.0, d_tex.b);
  var res = shade_broadleaf_attrs(
    in.color.rgb, c_tex.r, c_tex.g, c_tex.b, c_tex.a, w_tex, n, crown_lit,
    winter, tree_var, turn_zone, card_warm, marcescent, pale_bark, ao, d_tex.a,
  );
  res.cover *= edge_soft;
  return res;
}

// Sample one of the 8 side views or overhead views of a distant broadleaf tree (Layer 1).
fn sample_leaf_impostor(in: V) -> Twig {
  let species = in.which & 3u;
  let view_idx = (in.which >> 2u) & 7u;
  let overhead = ((in.which >> 5u) & 1u) != 0u;
  let marcescent = ((in.which >> 6u) & 1u) != 0u;
  let pale_bark = ((in.which >> 7u) & 1u) != 0u;
  let tree_var = f32((in.which >> 8u) & 255u) / 255.0;

  let v = normalize(in.p);
  let card_n = normalize(in.n);
  let facing = dot(card_n, -v);
  let use_back = !overhead && (facing < 0.0);
  let view_k = select(view_idx, (view_idx + 4u) & 7u, use_back);
  let u = clamp(select(in.bough.x, 1.0 - in.bough.x, use_back), 0.025, 0.975);
  let iv = clamp(in.bough.y, 0.025, 0.975);

  let side_col = f32(view_k);
  let side_row = f32(4u + species);
  // Birch (species=2) and bush (species=3) always use overhead view 0 because (5,3) and (7,3) store bark strips!
  let top_v = select(view_idx & 1u, 0u, species >= 2u);
  let top_col = f32(4u + (species & 1u) * 2u + top_v);
  let top_row = f32(2u + (species >> 1u));
  let cell_col = select(side_col, top_col, overhead);
  let cell_row = select(side_row, top_row, overhead);

  let uv = vec2f((cell_col + u) * 0.125, (cell_row + (1.0 - iv)) * 0.125);
  let gx = clamp(dpdx(in.bough) * vec2f(select(0.125, -0.125, use_back), -0.125), vec2f(-0.014), vec2f(0.014));
  let gy = clamp(dpdy(in.bough) * vec2f(select(0.125, -0.125, use_back), -0.125), vec2f(-0.014), vec2f(0.014));

  let c_tex = textureSampleGrad(tree_color, spread, uv, 1u, gx, gy);
  let d_tex = textureSampleGrad(tree_detail, spread, uv, 1u, gx, gy);
  let w_tex = textureSampleGrad(tree_snow, spread, uv, 1u, gx, gy);

  let edge_fade = select(
    smoothstep(0.12, 0.34, abs(facing)),
    smoothstep(0.08, 0.30, abs(facing)),
    overhead,
  );

  let n_face = select(card_n, -card_n, use_back);
  let side_right = normalize(vec3f(n_face.z, 0.0, -n_face.x) + vec3f(1e-5, 0.0, 0.0));
  let card_right = select(side_right, normalize(cross(vec3f(0.0, 0.0, 1.0), n_face) + vec3f(1e-4, 0.0, 0.0)), overhead);
  let card_up = select(vec3f(0.0, 1.0, 0.0), normalize(cross(n_face, card_right)), overhead);

  let nx = d_tex.r * 2.0 - 1.0;
  let ny = d_tex.g * 2.0 - 1.0;
  let nz = sqrt(max(0.0, 1.0 - nx * nx - ny * ny));
  let n = normalize(card_right * nx + card_up * ny + n_face * nz);
  let crown_lit = smoothstep(-0.35, 0.58, dot(n, frame.sun.xyz));

  let winter = winter_at(place_of(in.p));
  let turn_zone = select(saturate(iv * 1.1), 0.85, overhead);
  let ao = mix(0.36, 1.0, d_tex.b);
  var res = shade_broadleaf_attrs(
    in.color.rgb, c_tex.r, c_tex.g, c_tex.b, c_tex.a, w_tex, n, crown_lit,
    winter, tree_var, turn_zone, 0.5, marcescent, pale_bark, ao, d_tex.a,
  );
  res.cover *= edge_fade;
  return res;
}

// Sample seamless furrowed (cell 5,3) or white paper birch (cell 7,3) bark from Layer 1.
fn sample_leaf_bark(in: V) -> Twig {
  let is_birch = (in.which & 1u) != 0u;
  let base_dark = f32((in.which >> 1u) & 15u) / 15.0;
  let is_oak = ((in.which >> 5u) & 1u) != 0u;
  let scale_band = (in.which >> 6u) & 3u;
  let tree_var = f32((in.which >> 8u) & 255u) / 255.0;

  let u_reps = select(select(2.0, 1.0, scale_band >= 1u), select(1.4, 1.0, scale_band >= 1u), is_birch);
  let v_scale = select(select(9.2, 13.5, scale_band >= 1u), select(8.5, 11.5, scale_band >= 1u), is_birch);
  let u_cont = in.bough.x * u_reps + tree_var * 2.0;
  let v_cont = in.bough.y * v_scale + tree_var * 3.1;

  // Inner 224/256 = 0.875 period with 16 px wrap border on all 4 sides -> seam-free hardware bilinear & mipping!
  let cell_col = select(5.0, 7.0, is_birch);
  let cell_row = 3.0;
  let lu = 0.0625 + fract(u_cont) * 0.875;
  let lv = 0.0625 + fract(v_cont) * 0.875;
  let uv = vec2f((cell_col + lu) * 0.125, (cell_row + (1.0 - lv)) * 0.125);
  let gscale = 0.875 * 0.125;
  let gx = clamp(dpdx(vec2f(u_cont, -v_cont)) * gscale, vec2f(-0.011), vec2f(0.011));
  let gy = clamp(dpdy(vec2f(u_cont, -v_cont)) * gscale, vec2f(-0.011), vec2f(0.011));

  let c_tex = textureSampleGrad(tree_color, spread, uv, 1u, gx, gy);
  let d_tex = textureSampleGrad(tree_detail, spread, uv, 1u, gx, gy);
  let w_tex = textureSampleGrad(tree_snow, spread, uv, 1u, gx, gy);

  let base_n = normalize(in.n);
  let tang = normalize(vec3f(base_n.z, 0.0, -base_n.x) + vec3f(1e-4, 0.0, 0.0));
  let bitang = normalize(cross(base_n, tang));
  let dnx = d_tex.r * 2.0 - 1.0;
  let dny = d_tex.g * 2.0 - 1.0;
  let relief = select(0.95, 0.65, is_birch);
  let bark_n = normalize(base_n + tang * (dnx * relief) + bitang * (dny * relief * 0.8));

  let luma = c_tex.r * c_tex.r;
  let furrow = c_tex.g;
  let patch_v = c_tex.b;

  // Smoothly interpolated height along the main trunk (metres) so the dark fissured birch base feathers
  // organically into white papery bark instead of snapping flat per triangle!
  let trunk_m = in.bough.y * 22.0;
  let foot_grad = select(0.0, 1.0 - smoothstep(0.15, select(1.4, 2.9, is_birch), trunk_m), scale_band == 0u);
  let foot_dark = max(foot_grad, base_dark * 0.25);

  var albedo: vec3f;
  if (is_birch) {
    // Crisp chalk-white papery birch bark with dark horizontal lenticel dashes & rough bands,
    // feathering organically into dark fissured charcoal-brown bark at the trunk foot.
    let paper = mix(vec3f(0.66, 0.64, 0.59), vec3f(0.54, 0.47, 0.39), patch_v * 0.36);
    let band = vec3f(0.068, 0.058, 0.052);
    albedo = mix(paper, band, furrow) * (0.38 + 0.74 * luma);
    let foot = vec3f(0.082, 0.072, 0.064) * (0.58 + 0.58 * luma);
    let foot_mix = smoothstep(0.18, 0.85, foot_dark + (furrow * 0.36 + patch_v * 0.28 - 0.24));
    albedo = mix(albedo, foot, foot_mix);
  } else {
    // Deeply furrowed grey-brown cottonwood & oak bark: rich weathered grey-brown ridges and dark shadow crevices.
    let ridge = select(vec3f(0.172, 0.148, 0.122), vec3f(0.136, 0.112, 0.090), is_oak)
      * mix(vec3f(0.90, 0.93, 0.96), vec3f(1.08, 1.02, 0.94), patch_v);
    let fissure = vec3f(0.036, 0.030, 0.024);
    albedo = mix(ridge, fissure, furrow) * (0.42 + 0.86 * luma) * (1.0 - 0.24 * foot_dark);
  }

  let winter = winter_at(place_of(in.p));
  let limb_frost = select(0.75, 1.0, scale_band >= 1u);
  let snow_mask = winter * saturate(w_tex.b * smoothstep(0.05, 0.72, bark_n.y + 0.34) * limb_frost);
  let ao = mix(0.32, 1.0, d_tex.b);
  return Twig(1.0, snow_mask, ao, 0.0, albedo, bark_n, 1.0);
}

// The front layer carries the guests. Pendant lamps hang farther back.
fn lodge_window(at: vec2f, pane: vec2f, n: vec3f, v: vec3f, sun: vec3f, wide: f32) -> vec3f {
  let ray = vec2f(dot(v.xz,vec2f(n.z,-n.x)),v.y)/max(0.18,-dot(v,n));
  let detail = 1.-smoothstep(0.045,0.28,wide);
  let floor_y = select(0.,2.7,at.y>2.7);
  let back = at + ray*1.35;
  let front = at + ray*0.68;
  let room = vec2i(round(vec2f(pane.y,floor_y)));
  let light = chance(mixed(room,734u));
  let lamp = vec2f(fract(back.x/3.2)*3.2-1.6,back.y-floor_y-2.18);
  let shade = 1.-smoothstep(0.15-wide,0.15+wide,length(lamp*vec2f(1.,1.5)));
  let guest = chance(mixed(vec2i(floor(vec2f(front.x/1.6,floor_y))),742u));
  let p = vec2f(fract(front.x/1.6)*1.6-0.8,front.y-floor_y-1.42-0.26*guest);
  let silhouette = min(length(p)-0.125,length(vec2f(p.x,max(p.y+0.36,0.)))-0.27);
  let person = step(0.66,guest)*(1.-smoothstep(-wide,wide,silhouette));
  let pool = 0.13+0.32/(1.+dot(lamp,lamp));
  let cord = (1.-smoothstep(0.012,0.012+wide,abs(lamp.x)))*step(0.1,lamp.y);
  let power = select(0.04,0.12+light*light,light>0.34);
  // Across the lot a whole room still spans several pixels after its
  // occupants, pendant and glazing bars have become too small to see.
  let room_light = mix(0.13,power*0.25,1.-smoothstep(0.33,1.15,wide));
  let glow = mix(room_light,(pool+shade)*power*(1.-0.94*max(person,cord)),detail);
  let warm = vec3f(1.35,0.88,0.38);
  let inside = window_room(n,warm*glow*0.26,warm,glow*evening());
  let bar = (1.-smoothstep(0.047-wide,0.047+wide,abs(pane.x)))*detail;
  return mix(inside+window_sky(n,v,sun,0.05,at,734,wide),sky_light(n)*vec3f(0.04,0.02,0.01),bar);
}

fn siding(uv: vec2f, pixel: f32, wood: vec3f) -> vec3f {
  let board = uv.x/0.205;
  let tone = chance(mixed(vec2i(i32(floor(board)),0),741u));
  let edge = (0.5-abs(fract(board)-0.5))*0.205;
  let detail = 1.-smoothstep(0.026,0.105,pixel);
  let split = 1.-smoothstep(0.006-pixel,0.006+pixel,edge);
  let grain = sin(board*21.+0.55*sin(uv.y*3.+tone*12.))*(1.-smoothstep(0.009,0.031,pixel));
  let worn = 1.-smoothstep(0.58,1.63,uv.y+detail*(tone-0.5)*0.43);
  let stain = mix(wood,vec3f(0.107,0.074,0.052),worn);
  return stain*(1.+detail*(0.39*(tone-0.5)-0.77*split+0.07*grain));
}

fn fieldstone(uv: vec2f, pixel: f32, rock: vec3f, winter_at_lodge: f32) -> vec3f {
  let row = floor(uv.y/0.33);
  let seed = chance(mixed(vec2i(i32(row),1),746u));
  let pitch = 0.61+seed*0.46;
  let grid = vec2f(uv.x/pitch+seed*4.,uv.y/0.33);
  let tone = chance(mixed(vec2i(floor(grid)),735u));
  let edge = (0.5-abs(fract(grid)-0.5))*vec2f(pitch,0.33);
  let grit = chance(mixed(vec2i(floor(uv*31.)),717u))-0.5;
  let rough = grit*(1.-smoothstep(0.01,0.045,pixel));
  let seam = min(edge.x,edge.y)+0.018*rough;
  let joint = smoothstep(0.016-pixel,0.016+pixel,seam);
  let face = rock*vec3f(0.64+tone*0.58,0.61+tone*0.45,0.64+tone*0.32)*(1.+0.35*rough);
  let lip = smoothstep(0.85,0.98,fract(grid.y))*joint*winter_at_lodge;
  let stone = mix(rock*0.14,face,joint)+SNOW*lip*0.4;
  return mix(stone,rock*0.74,smoothstep(0.032,0.18,pixel));
}

fn lit_scenery(in: V, twig: Twig, pixel: f32) -> vec4f {
  let v = normalize(in.p);
  let sun = in.sun.rgb * jet_shadow(in.p);
  var n = normalize(in.n);
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  var albedo = in.color.rgb;
  var color = vec3f(0.0);
  if ((!CUTOUT || PACIFIC) && in.made_of == LEAVES) {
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
  } else if (PACIFIC && !CUTOUT && in.made_of == PALM_BARK) {
    let ring = in.bough.x * 4.7 + in.bough.y * 2. + n.x*0.27 + n.z*0.16;
    let fine = 1. - smoothstep(0.24,0.82,fwidth(ring));
    let scar = 1.-smoothstep(0.04,0.24,abs(fract(ring)-0.5));
    albedo *= 1. - 0.47*scar*fine;
    n = normalize(n + vec3f(0.,(fract(ring)-0.5)*0.56*fine,0.));
    color = shown(albedo,n,v,sun,0.,in.color.a);
  } else if (PACIFIC && !CUTOUT && in.made_of == FROND) {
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
  } else if (CUTOUT && in.made_of == LEAF_BARK) {
    n = twig.normal;
    albedo = mix(twig.albedo, SNOW * 0.94, twig.snow * 0.90);
    let ao_use = mix(twig.ao, max(twig.ao, 0.85), twig.snow);
    let bark_sky = in.color.a * mix(0.48, 1.0, ao_use);
    let bark_sun = mix(0.32, 1.0, in.color.a) * mix(0.42, 1.0, ao_use);
    color = shown(albedo, n, v, sun * bark_sun, 0.0, bark_sky) + albedo * sky_light(vec3f(0.0, 1.0, 0.0)) * 0.14 * bark_sky;
  } else if (CUTOUT && (in.made_of == BOUGH || in.made_of == IMPOSTOR || in.made_of == LEAF_TWIG || in.made_of == LEAF_IMPOSTOR)) {
    n = twig.normal;
    let is_broadleaf = in.made_of == LEAF_TWIG || in.made_of == LEAF_IMPOSTOR;
    let cold = winter_at(place);
    let foliage = select(
      mix(twig.albedo, vec3f(0.30, 0.34, 0.36), 0.10 * cold),
      twig.albedo,
      is_broadleaf,
    );
    albedo = mix(foliage, SNOW * 0.95, twig.snow * 0.94);
    let ao_use = mix(twig.ao, max(twig.ao, 0.84), twig.snow);
    if (is_broadleaf) {
      // Whole-crown volumetric depth & height darkening: deepest inside and underneath the crown,
      // bright sunlit flecks on the outer sunlit shell, cool sky-lit dull shade when turned away from the sun.
      let depth = smoothstep(0.05, 0.95, in.color.a);
      let sky_open = mix(0.22, 1.0, depth) * mix(0.42, 1.0, ao_use);
      let sun_open = mix(0.10, 1.0, depth * mix(0.38, 1.0, ao_use)) * mix(0.24, 1.0, twig.crown_lit);
      // Leaves between the eye and the sun glow warmly (and summer June leaves shift warmer ONLY where sunlit through);
      // leaves turned away from the sun receive no artificial backlight and go naturally dull.
      let between_eye_sun = pow(saturate(dot(v, frame.sun.xyz)), 2.8);
      let back_tint = mix(vec3f(1.38, 1.68, 0.40), vec3f(1.62, 1.34, 0.42), land.season.y);
      let backlit = foliage * back_tint * sun * between_eye_sun * twig.trans * (1.0 - twig.snow * 0.85) * smoothstep(0.18, 0.94, in.color.a) * 1.50;
      let within = albedo * sky_light(vec3f(0.0, 1.0, 0.0)) * (0.26 + 0.38 * cold) * sky_open;
      color = shown(albedo, n, v, sun * sun_open, 0.38, sky_open) + backlit + within;
    } else {
      let sky_open = in.color.a * mix(0.46, 1.0, ao_use);
      let sun_open = mix(0.42, 1.0, saturate(in.color.a * 0.65 + ao_use * 0.55));
      let forward_sun = pow(max(dot(v, frame.sun.xyz), 0.0), 3.4) * 0.72 + max(-dot(n, frame.sun.xyz), 0.0) * 0.28;
      let backlit = foliage * vec3f(1.45, 1.35, 0.42) * sun * forward_sun * twig.trans * (1.0 - twig.snow * 0.85) * in.color.a * 0.88;
      let within = albedo * sky_light(vec3f(0.0, 1.0, 0.0)) * (0.35 + 0.45 * cold) * in.color.a;
      color = shown(albedo, n, v, sun * sun_open, 0.36, sky_open) + backlit + within;
    }
  } else if (CUTOUT && in.made_of == CORE) {
    // The small boughs near the trunk, seen between the others in the shade.
    let cold = winter_at(place);
    let twigs = mix(albedo * vec3f(1.15, 1.15, 0.95), vec3f(0.30, 0.33, 0.35), 0.14 * cold);
    color = shown(twigs, n, v, sun * 0.34, 0.0, in.color.a + 0.12 + 0.30 * cold);
  } else {
    if (!CUTOUT && in.made_of == BOARDS) { albedo = siding(in.bough,pixel,albedo); }
    if (!CUTOUT && in.made_of == STONE) { albedo = fieldstone(in.bough,pixel,albedo,winter_at(place)); }
    albedo = snowed(albedo, n.y, 0.9 * select(1.0, coast_cold(place), PACIFIC));
    color = shown(albedo, n, v, sun * mix(0.6, 1.0, in.color.a), 0.0, in.color.a);
    if (!CUTOUT && in.made_of >= BOARDS) {
      // The mountain screens the sun. Keep the sky hemisphere open above
      // the roof, with little of it visible below the soffit and deck.
      let y = in.bough.y;
      let eave = select(5.,7.,in.p.x+frame.eye.x>0.);
      let cover = (1.-max(0.,n.y))*smoothstep(eave-1.8,eave-0.65,y)*(1.-smoothstep(eave-0.3,eave+0.3,y));
      let contact = 1.-smoothstep(0.,0.85,y+1.62);
      let under = select(0.,smoothstep(-1.,-0.19,y),y<0. && in.made_of == STONE);
      color *= (0.78+0.34*n.y)*(1.-0.45*cover-0.32*contact-0.34*under);
    }
    if (!CUTOUT && in.made_of == LODGE_GLASS) {
      color = lodge_window(in.bough,in.color.rg,n,v,sun,pixel);
      albedo = vec3f(0.04);
    } else if (!CUTOUT && in.made_of == 17u) {
      color += in.color.rgb * (0.32 + 1.4 * (1.0 - smoothstep(-0.15, 0.18, frame.sun.y)));
    } else if (!CUTOUT && in.made_of >= METAL && in.made_of < LODGE_GLASS) {
      if (dot(n, v) > 0.0) { n = -n; }
      let sharp = select(0.45, 0.08, in.made_of == GLASS);
      let glancing = select(0.25, 0.04, in.made_of == GLASS) + 0.6 * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
      let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
      color += sky_mirror(reflect(v, n), sharp) * glancing * in.color.a + sun * pow(h, 2.0 / (sharp * sharp)) * glancing;
    }
  }
  if (PACIFIC && (in.made_of == BOUGH || in.made_of == CORE || in.made_of == LEAVES || in.made_of == IMPOSTOR || in.made_of == LEAF_TWIG || in.made_of == LEAF_IMPOSTOR)) {
    let light = sky_light(vec3f(0.0, 1.0, 0.0));
    color += albedo * light * (0.75 + 0.5 * in.color.a);
  }
  let o = outlook(place);
  color += albedo * headlamps(in.p);
  color = misty(color, in.p, place, height, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}

fn eval_twig(in: V) -> Twig {
  if (CUTOUT && in.made_of == BOUGH) { return sample_bough(in); }
  if (CUTOUT && in.made_of == IMPOSTOR) { return sample_impostor(in); }
  if (CUTOUT && in.made_of == LEAF_TWIG) { return sample_leaf_twig(in); }
  if (CUTOUT && in.made_of == LEAF_IMPOSTOR) { return sample_leaf_impostor(in); }
  if (CUTOUT && in.made_of == LEAF_BARK) { return sample_leaf_bark(in); }
  return Twig(1.0, 0.0, 1.0, 0.0, vec3f(0.0), vec3f(0.0, 1.0, 0.0), 1.0);
}

fn seen(in: V, pixel: f32) -> vec4f {
  return lit_scenery(in, eval_twig(in), pixel);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let pixel = max(max(length(dpdx(in.p)),length(dpdy(in.p))),0.01);
  return seen(in,pixel);
}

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

// Alpha-to-coverage cutout pass: soft twig edges with 4x MSAA without sorting or sample-bit collisions.
override A2C: bool = false;

@fragment fn fs_near(in: V) -> @location(0) vec4f {
  let pixel = max(max(length(dpdx(in.p)),length(dpdy(in.p))),0.01);
  let away = length(in.p);
  if (PACIFIC && !CUTOUT && in.made_of == FROND) {
    let edge = abs(in.bough.x*2.-1.);
    let row = in.bough.y*24. - edge*2.4;
    let resolved = (1.-smoothstep(0.26,0.92,fwidth(row))) * (1.-in.changed);
    let cut = smoothstep(0.15,0.97,edge) * smoothstep(0.20,0.46,abs(fract(row)-0.5));
    let cov = saturate(1.0 - cut * resolved);
    let color = seen(in, pixel);
    if (cov < select(0.45, 0.06, A2C)) { discard; }
    return vec4f(color.rgb, select(1.0, cov, A2C));
  }
  if (CUTOUT && (in.made_of == BOUGH || in.made_of == IMPOSTOR || in.made_of == LEAF_TWIG || in.made_of == LEAF_IMPOSTOR)) {
    let twig = eval_twig(in);
    let thin = select(1.0, mix(0.62, 1.0, smoothstep(1.5, 5.5, away)), in.made_of == BOUGH || in.made_of == LEAF_TWIG);
    let raw_cov = twig.cover * thin;
    if (raw_cov < select(0.42, 0.11, A2C)) { discard; }
    let cov = saturate((raw_cov - 0.11) / 0.84);
    let color = lit_scenery(in, twig, pixel);
    return vec4f(color.rgb, select(1.0, cov, A2C));
  }
  // Trunks and inner crowns are solid. Only broadleaf sprays need
  // the two procedural leaf grids. Keep lighting derivatives intact.
  let color = seen(in, pixel);
  if ((CUTOUT && !PACIFIC) || in.made_of != LEAVES) { return vec4f(color.rgb, 1.0); }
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
  let blend = fract(coarse);
  if (blend > 0.) {
    made = mix(made, leaves(uv, size * 0.5, wide, room), blend);
  }
  let cov = saturate(made.x);
  if (cov < select(0.45, 0.06, A2C)) { discard; }
  let shade = (0.74 + 0.52 * made.z) * (1.12 - 0.30 * min(made.y, 1.0));
  return vec4f(color.rgb * mix(shade, 1.0, filled), select(1.0, cov, A2C));
}

// Set for the simpler of the two models a changing tree is drawn with.
override RICH: bool = false;
override COMING: bool = false;

struct Some {
  @location(0) color: vec4f,
  @builtin(sample_mask) mask: u32,
}

// Part of a pixel's samples, in a pattern that differs from pixel to pixel. The other model takes
// exactly the rest, so that the two together leave no holes. Cutout boughs and impostors keep their
// silhouette coverage through the crossfade so no card rectangle ever flashes.
@fragment fn fs_changing(in: V) -> Some {
  let pixel = max(max(length(dpdx(in.p)),length(dpdy(in.p))),0.01);
  let twig = eval_twig(in);
  let is_cut = in.made_of == BOUGH || in.made_of == IMPOSTOR || in.made_of == LEAF_TWIG || in.made_of == LEAF_IMPOSTOR;
  let cov = select(1.0, saturate((twig.cover - 0.11) / 0.84), is_cut);
  let start = fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))));
  let cov_start = fract(start + 0.37 * f32(in.which & 7u));
  var mask = 0u;
  for (var i = 0u; i < 4u; i++) {
    let comes = fract(start + f32(i) * 0.25) < in.changed;
    let covered = fract(cov_start + f32(i) * 0.25) < cov;
    if (comes == COMING && covered) { mask |= 1u << i; }
  }
  if (mask == 0u) { discard; }
  return Some(lit_scenery(in, twig, pixel), mask);
}
