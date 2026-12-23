// Where each corner of something alive is, once its parts have moved. Goes after frame.wgsl. Keep the
// kinds of joint in step with living/shape.rs in guns-models.

struct One {
  // From the eye, and its size.
  @location(5) at: vec4f,
  @location(6) turn: vec4f,
  @location(7) tint: vec4f,
  @location(8) pose: vec4f,
  // How far it has come since the last picture, and how much its wings have turned.
  @location(9) moved: vec4f,
}

struct Placed { p: vec3f, n: vec3f }

fn turned(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// Round the line of flight: the point at `at.xy` from a hinge.
fn swung(at: vec2f, angle: f32) -> vec2f {
  let c = cos(angle);
  let s = sin(angle);
  return vec2f(at.x * c - at.y * s, at.x * s + at.y * c);
}

fn posed(corner: vec3f, normal: vec3f, pivot: vec3f, joint: vec4u, one: One, before: f32) -> Placed {
  var p = corner;
  var n = normal;
  let kind = joint.x;
  if (kind == 1u || kind == 2u) {
    // Wings are worked out for the right side and mirrored for the left.
    let hand = sign(corner.x);
    let beat = one.pose.x - before * one.moved.w;
    let inner = one.pose.z + one.pose.y * sin(beat);
    // The outer half follows behind, and folds on the way up.
    let outer = one.pose.y * (0.95 * sin(beat - 1.0) - 0.18) - one.pose.z * 0.9;
    var q = vec2f(corner.x * hand - pivot.x, corner.y - pivot.y);
    var m = vec2f(0.0, 1.0);
    if (kind == 2u) {
      let elbow = pivot.z - pivot.x;
      q = vec2f(elbow, 0.0) + swung(q - vec2f(elbow, 0.0), outer);
      m = swung(m, outer);
    }
    q = swung(q, inner);
    m = swung(m, inner);
    p = vec3f((q.x + pivot.x) * hand, q.y + pivot.y, corner.z);
    n = normalize(vec3f(m.x * hand, m.y, normal.z));
    // The body rises as the wings go down.
    p.y -= 0.05 * one.pose.y * sin(beat);
  } else if (kind == 3u || kind == 4u || kind == 5u || kind == 6u) {
    // About an axis across the body.
    let stride = one.pose.x + f32(joint.z) / 255.0 * 6.2832 - before * one.moved.w * step(0.3, one.pose.y);
    var angle = one.pose.y * sin(stride);
    if (kind == 4u) { angle = one.pose.z - 0.12 * one.pose.y * sin(one.pose.x * 2.0); }
    if (kind == 5u) { angle = -one.pose.z; }
    if (kind == 6u) { angle = -one.pose.w; }
    let q = swung((corner - pivot).zy, -angle);
    p = vec3f(corner.x, pivot.y + q.y, pivot.z + q.x);
    let m = swung(normal.zy, -angle);
    n = vec3f(normal.x, m.y, m.x);
    // A raised hand waves from side to side.
    if (kind == 5u && one.pose.z > 2.4) {
      let lean = one.pose.y * sin(stride) - 0.2;
      p = vec3f(pivot.x + swung(p.xy - pivot.xy, lean), p.z);
    }
  } else if (kind == 7u) {
    let below = max(pivot.y - corner.y, 0.0);
    let ripple = sin(one.pose.x + corner.x * 2.1 + corner.y * 1.3) * 0.4 + 0.75;
    p.z += below * one.pose.y * ripple;
    p.y += below * one.pose.y * 0.45 * ripple;
    n = normalize(vec3f(0.25 * cos(one.pose.x + corner.x * 2.1), one.pose.y * 0.8, 1.0));
  } else if (kind == 8u) {
    p = vec3f(pivot.xy + swung(corner.xy - pivot.xy, fract(frame.sun.w * 7.3) * 6.2832), corner.z);
  } else if (kind == 9u) {
    let q = pivot.xz + swung(corner.xz - pivot.xz, fract(frame.sun.w * 5.7) * 6.2832);
    p = vec3f(q.x, corner.y, q.y);
  } else if (kind == 10u) {
    p = mix(corner, pivot, one.pose.y);
  }
  return Placed(one.at.xyz - one.moved.xyz * before + turned(one.turn, p * one.at.w), turned(one.turn, n));
}
