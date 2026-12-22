// Trees and buildings: whole models, never cut out with transparency, so that a tiled graphics card
// can throw away what is hidden before shading it.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // w is openness to the sky.
  @location(2) color: vec4f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(3) sun: vec4f,
  @location(4) @interpolate(flat) made_of: u32,
}

const LEAVES = 0u;
const METAL = 6u;
const GLASS = 7u;

@vertex fn vs(
  @location(0) corner: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f,
  @location(3) at: vec4f, @location(4) turn: vec2f, @location(5) tint: vec4f,
) -> V {
  let turned = vec3f(corner.x * turn.y + corner.z * turn.x, corner.y, corner.z * turn.y - corner.x * turn.x);
  let n = vec3f(normal.x * turn.y + normal.z * turn.x, normal.y, normal.z * turn.y - normal.x * turn.x);
  let p = at.xyz + turned * at.w;
  let made_of = u32(normal.w * 127.0 + 0.5);
  var own = color.rgb * color.rgb;
  // Leaves store only how light each one is; the tree brings the colour.
  if (made_of == LEAVES) { own = own.r * 4.0 * tint.rgb * tint.rgb; }
  let place = place_of(at.xyz);
  let lit = past_hills(outlook(place), p.y + frame.eye.y);
  return V(frame.view_proj * vec4f(p, 1.0), p, n, vec4f(own, color.a), vec4f(sun_light(p) * lit, lit), made_of);
}

@fragment fn fs(in: V, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let v = normalize(in.p);
  var n = normalize(in.n);
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  var albedo = in.color.rgb;
  var color = vec3f(0.0);
  if (in.made_of == LEAVES) {
    // Light and dark sprays of leaves, finer than the model has.
    let spray = textureSample(strokes, repeats, place / 9.0 + height / 13.0).r;
    n = normalize(n + (spray - 0.5) * 0.7);
    // The inside of a crown is shaded by the rest of it.
    let deep = mix(0.45, 1.0, in.color.a);
    color = shown(albedo * (0.65 + 0.7 * spray), n, v, in.sun.rgb * deep, 0.55, in.color.a);
  } else {
    color = shown(albedo, n, v, in.sun.rgb * mix(0.6, 1.0, in.color.a), 0.0, in.color.a);
    if (in.made_of >= METAL) {
      if (dot(n, v) > 0.0) { n = -n; }
      let sharp = select(0.45, 0.08, in.made_of == GLASS);
      let glancing = select(0.25, 0.04, in.made_of == GLASS) + 0.6 * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
      let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
      color += sky_mirror(reflect(v, n), sharp) * glancing * in.color.a + in.sun.rgb * pow(h, 2.0 / (sharp * sharp)) * glancing;
    }
  }
  let o = outlook(place);
  color = misty(color, in.p, place, height, o, in.sun.rgb, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}
