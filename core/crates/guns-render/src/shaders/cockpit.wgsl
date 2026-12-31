// Lit exactly as in the world pass. The depth and the material derivatives
// now belong to the output pixels, independent of the terrain resolution.
@fragment fn fs_cockpit(in: Lit) -> @location(0) vec4f {
  let uv = in.clip.xy * finish.inverse_display;
  let ndc = (uv - 0.5) * vec2f(2.0,-2.0);
  let root = develop_light(painted(in).rgb, uv, ndc);
  return displayed(root, in.clip.xy);
}
