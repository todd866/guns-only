// How much of the sky each spot is kept from by what stands close to it, at half the size of the scene. See contact.rs,
// which says what kind of texture `scene_depth` is.

// Beyond this nothing is worked out, metres.
const REACH = 220.0;
const TAPS = 14;
// Turns of the spiral the taps lie on: no two of them in line.
const TURNS = 5.0;

// What `copy_depth` made: one spot in four, small enough that scattered taps lie close together in the card's memory.
@group(0) @binding(2) var metres: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// Metres ahead of the eye.
fn ahead(px: vec2i) -> f32 {
  return min(frame.lens.z / max(textureLoad(scene_depth, px, 0), 1e-7), 1e5);
}

@fragment fn copy_depth(in: FullScreen) -> @location(0) f32 { return ahead(vec2i(in.clip.xy) * 2); }

fn spot(at: vec2i) -> vec3f {
  let px = clamp(at, vec2i(0), vec2i(frame.size.xy) - 1);
  return position(px, ahead(px));
}

// Right, up and ahead of the eye, metres.
fn position(px: vec2i, depth: f32) -> vec3f {
  let ndc = ((vec2f(px) + 0.5) * frame.size.zw * 2.0 - 1.0) * vec2f(1.0, -1.0);
  return vec3f(ndc * frame.lens.xy, 1.0) * depth;
}

@fragment fn find(in: FullScreen) -> @location(0) vec4f {
  let at = vec2i(in.clip.xy) * 2;
  let p = spot(at);
  if (p.z > REACH) { return vec4f(1.0, REACH, 0.0, 0.0); }
  // The way the surface faces, from whichever neighbours lie on it.
  let r = spot(at + vec2i(1, 0)) - p; let l = p - spot(at - vec2i(1, 0));
  let d = spot(at + vec2i(0, 1)) - p; let u = p - spot(at - vec2i(0, 1));
  // A clamped neighbour at a pane boundary is the centre itself. It
  // always wins the depth test, but its zero tangent has no normal.
  let end = vec2i(frame.size.xy)-1;
  let right = at.x == 0 || (at.x < end.x && abs(r.z) < abs(l.z));
  let below = at.y == 0 || (at.y < end.y && abs(d.z) < abs(u.z));
  let axis = cross(select(l,r,right),select(u,d,below));
  let n = axis * inverseSqrt(max(dot(axis,axis),1e-30));
  // As far as a person's reach close to, and more further off, where less would be lost between two pixels.
  let pixels = 0.5 * frame.size.y / (frame.lens.y * p.z);
  let widest = 0.11 * frame.size.y;
  let across = min((1.15 + 0.030 * p.z) * pixels, widest);
  if (across < 2.0) { return vec4f(1.0, p.z, 0.0, 0.0); }
  let reach = across / pixels;
  // Another turn of the spiral at each pixel of a square of four by four, which the smoothing then averages.
  let turn = fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2f(0.06711056, 0.00583715)))) * 6.2831853;
  let last = vec2i(textureDimensions(metres)) - 1;
  let step_ = TURNS * 6.2831853 / f32(TAPS);
  let on = mat2x2f(cos(step_), sin(step_), -sin(step_), cos(step_));
  var toward = vec2f(cos(turn + 0.5 * step_), sin(turn + 0.5 * step_));
  var kept = 0.0;
  for (var i = 0; i < TAPS; i++) {
    let far = (f32(i) + 0.5) / f32(TAPS);
    let tap = clamp(vec2i(round(in.clip.xy - 0.5 + toward * (across * far * 0.5))), vec2i(0), last);
    toward = on * toward;
    let v = position(tap * 2, textureLoad(metres, tap, 0).r) - p;
    let long = dot(v, v);
    // What rises above the surface, less the more it is out of reach; and never the surface itself seen edge on.
    let rise = max(dot(v, n) - 0.012 - 0.0016 * p.z, 0.0) / sqrt(long + 1e-4);
    let near = saturate(1.0 - long / (reach * reach));
    kept += rise * near;
  }
  let open = pow(saturate(1.0 - 2.4 * kept / f32(TAPS)), 3.0);
  return vec4f(mix(open, 1.0, smoothstep(REACH * 0.55, REACH, p.z)), p.z, 0.0, 0.0);
}
