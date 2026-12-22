// The air between the eye and everything it can see: light added in rgb, and in a the share of green
// light let through. Slices are spaced by the square of distance.
@group(1) @binding(3) var out: texture_storage_3d<rgba16float, write>;

const STEPS_PER_SLICE = 2;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = vec3f(textureDimensions(out));
  let uv = (vec2f(id.xy) + 0.5) / size.xy;
  let d = normalize(view_ray(vec2f(uv.x, 1.0 - uv.y) * 2.0 - 1.0));
  let h = eye_height();
  let ground = to_ground(h, d.y);
  let far = select(ground, AIR_REACH, ground < 0.0);
  var s = Sight(vec3f(0.0), vec3f(1.0));
  var before = 0.0;
  for (var z = 0u; z < u32(size.z); z++) {
    for (var k = 0; k < STEPS_PER_SLICE; k++) {
      let w = (f32(z) + 0.5 - 1.0 + f32(k + 1) / f32(STEPS_PER_SLICE)) / size.z;
      let after = min(far, AIR_REACH * w * abs(w));
      if (after > before) {
        s = add_air(s, h, d, (before + after) * 0.5, after - before);
        before = after;
      }
    }
    textureStore(out, vec3u(id.xy, z), vec4f(s.light * air.sun.rgb * PI, s.through.g));
  }
}
