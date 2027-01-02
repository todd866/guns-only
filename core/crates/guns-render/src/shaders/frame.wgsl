// Shared by every shader. Keep in step with FrameUniforms in camera.rs.
struct Frame {
  view_proj: mat4x4f,
  right: vec4f,
  up: vec4f,
  forward: vec4f,
  eye: vec4f,
  sun: vec4f,
  size: vec4f,
  lens: vec4f,
  plume: vec4f,
  plume_look: vec4f,
  // xy: how far the whole picture is shifted for the scaler, in halves of the screen with y up.
  // z snow depth, w submarine cutaway for this pane only.
  shift: vec4f,
  snow: vec4f,
  white: vec4f,
  craft: vec4f,
  road: vec4f,
  headlights: array<vec4f, 2>,
  stops: array<vec4f, 2>,
  floods: array<vec4f,5>,
  lamp_turns: array<vec4f, 2>,
  fires: array<vec4f, 4>,
  hearths: array<vec4f, 4>,
}
@group(0) @binding(0) var<uniform> frame: Frame;

struct FullScreen {
  @builtin(position) clip: vec4f,
  // -1..1, y up
  @location(0) ndc: vec2f,
}

fn full_screen(i: u32, depth: f32) -> FullScreen {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  return FullScreen(vec4f(p, depth, 1.0), p);
}

// World direction through a point on the screen. Not normalised: its length along the view axis is 1.
fn view_ray(ndc: vec2f) -> vec3f {
  return frame.forward.xyz + frame.right.xyz * (ndc.x * frame.lens.x) + frame.up.xyz * (ndc.y * frame.lens.y);
}

// The sky and night exposure remain continuous when either driver gets out.
fn driving_dark() -> f32 {
  return frame.road.y * (1.0 - smoothstep(-0.025,0.09,frame.sun.y));
}
