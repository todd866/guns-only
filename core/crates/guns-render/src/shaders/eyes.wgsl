// What load on the body does to sight. `pilot` is grey, tunnel, red, awake from PilotFrame and
// `at` runs -1..1 across the screen. It works on light, before the film curve, so bright things are
// the last to go, as they are in life. Anything else the pilot looks at, such as the HUD, should be
// drawn through it too.
fn eyesight(light: vec3f, at: vec2f, pilot: vec4f) -> vec3f {
  // Sight is wider than it is tall, and fails from the outside in.
  let out = length(at * vec2f(0.82, 0.95));
  let lost = max(pilot.y, 1.0 - pilot.w);
  let edge = mix(1.75, 0.02, sqrt(lost));
  let sight = 1.0 - smoothstep(edge - 0.5 * min(edge, 0.9), edge + 0.35, out);

  let grey = dot(light, vec3f(0.2126, 0.7152, 0.0722));
  // Colour goes first, soonest at the edges, and what is left looks thin and dim.
  let drained = clamp(pilot.x * (0.75 + 0.35 * out) + (1.0 - sight) * 0.8, 0.0, 1.0);
  var seen = mix(light, vec3f(grey) * vec3f(0.97, 1.0, 1.02), drained) * (1.0 - 0.45 * pilot.x);
  // Blood forced to the head reddens everything, without hiding shapes.
  seen = mix(seen, grey * vec3f(1.5, 0.34, 0.22), pilot.z * (0.55 + 0.3 * smoothstep(0.0, 1.2, out)));
  return seen * sight * sight * pilot.w;
}
