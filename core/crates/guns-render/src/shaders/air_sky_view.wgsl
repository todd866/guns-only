// The clear sky all the way round, seen from the height of the eye.
@group(1) @binding(3) var out: texture_storage_2d<rgba16float, write>;

const STEPS = 32;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
  // Undo sky_view_uv, with the sun taken to stand over +z of its own azimuth.
  let h = eye_height();
  let half_rows = SKY_VIEW_SIZE.y * 0.5;
  let horizon = acos(clamp(-horizon_dip(h), -1.0, 1.0));
  let row = f32(id.y);
  let above = row < half_rows;
  let v = select(row - half_rows, row, above) / (half_rows - 1.0);
  let angle = select(horizon + (PI - horizon) * v * v, horizon * (1.0 - (1.0 - v) * (1.0 - v)), above);
  let u = f32(id.x) / (SKY_VIEW_SIZE.x - 1.0);
  let turn = acos(clamp(1.0 - 2.0 * u * u, -1.0, 1.0));
  let flat_sun = normalize(select(vec2f(0.0, 1.0), frame.sun.xz, dot(frame.sun.xz, frame.sun.xz) > 1e-10));
  let flat_d = flat_sun * cos(turn) + vec2f(-flat_sun.y, flat_sun.x) * sin(turn);
  let d = vec3f(flat_d.x * sin(angle), cos(angle), flat_d.y * sin(angle));

  let ground = to_ground(h, d.y);
  let far = select(ground, to_space(h, d.y), ground < 0.0 || above);
  var s = Sight(vec3f(0.0), vec3f(1.0));
  var before = 0.0;
  for (var i = 0; i < STEPS; i++) {
    // Short steps near the eye, where the air is thickest.
    let x = f32(i + 1) / f32(STEPS);
    let after = far * x * x;
    s = add_air(s, h, d, (before + after) * 0.5, after - before);
    before = after;
  }
  textureStore(out, id.xy, vec4f(s.light * air.sun.rgb * PI, 1.0));
}
