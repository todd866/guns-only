// What is left of sunlight at each height and sun angle. Computed when the air changes.
@group(1) @binding(0) var out: texture_storage_2d<rgba16float, write>;

const STEPS = 40;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
  let u = from_texels((f32(id.x) + 0.5) / TRANSMITTANCE_SIZE.x, TRANSMITTANCE_SIZE.x);
  let v = from_texels((f32(id.y) + 0.5) / TRANSMITTANCE_SIZE.y, TRANSMITTANCE_SIZE.y);
  // Undo transmittance_uv.
  let span = sqrt(AIR_TOP * (2.0 * PLANET + AIR_TOP));
  let rho = span * v;
  let r = sqrt(rho * rho + PLANET * PLANET);
  let h = rho * rho / (r + PLANET);
  let near = AIR_TOP - h;
  let d = near + u * (rho + span - near);
  let mu = select(clamp((span * span - rho * rho - d * d) / (2.0 * r * d), -1.0, 1.0), 1.0, d <= 0.0);

  var depth = vec3f(0.0);
  let dt = d / f32(STEPS);
  for (var i = 0; i < STEPS; i++) {
    depth += medium(max(0.0, height_along(h, mu, (f32(i) + 0.5) * dt))).loss * dt;
  }
  textureStore(out, id.xy, vec4f(exp(-depth), 1.0));
}
