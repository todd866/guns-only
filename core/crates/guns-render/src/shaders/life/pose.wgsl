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

// The two explorers share this rig but carry separate phase, gait, run and turn.
// Coordinates below are (forward, height), measured from the walking surface.
fn along_leg(v: vec2f, bone: vec2f) -> vec2f {
  let axis = normalize(bone);
  return vec2f(-axis.y*v.x-axis.x*v.y, axis.x*v.x-axis.y*v.y);
}

fn trail_pose(corner: vec3f, normal: vec3f, pivot: vec3f, kind: u32, pose: vec4f, stance: f32) -> Placed {
  // Somebody who hangs from a canopy: knees a little up, both hands on the risers.
  let hang = pose.y < 0. && pose.y > -1.5;
  let stride = select(pose.x,0.,hang);
  let wide = max(pose.y,0.);
  let run = pose.z * smoothstep(0.22,0.65,wide);
  let phase = sin(stride);
  let wave = wide * phase;
  let moving = smoothstep(0.,0.29,wide);
  // Opposite resting sides for the two team colours. Ease the loaded hip
  // back to centre before the full stride takes over. Both boots stay flat.
  let rest = 1.-moving;
  let weight_shift = 0.038*stance*rest;
  // As the foot moves away from the hip the pelvis descends. Between
  // running contacts the pelvis travels up and the recovering leg folds.
  let lower = 0.009*rest + moving*(0.015 + 0.42*wide*wide*phase*phase*(1.-0.46*run));
  let hip = vec2f(0.,0.86-lower+run*(0.16*phase*phase-0.074));
  var p = corner;
  var n = normal;
  if (kind == 13u) {
    let cycle = fract(stride/6.2831853 + select(0.5,1.,pivot.x>0.))-0.5;
    let duty = mix(0.50,0.245,run);
    // One cycle travels two steps. Match Person's distance-based stride.
    let travel = 2.*0.88*sin(wide)*(1.+0.30*pose.z);
    // Linear travel through stance cancels the walker's ground speed.
    let swing = saturate((abs(cycle)-0.5*duty)/(0.5-0.5*duty));
    let leave = smoothstep(0.,1.,swing);
    let z = -0.062*rest*stance*sign(pivot.x) - 2.*travel*clamp(cycle,-0.5*duty,0.5*duty)*(1.-leave);
    let flight = select(1.-0.5*swing,0.5*swing,cycle>0.);
    let lift = moving*(0.114+0.19*run)*sin(1.5707963*swing)*(1.+0.3*cos(3.141593*flight));
    let ankle = select(vec2f(z,max(0.11+lift,hip.y-sqrt(max(0.01,0.75*0.75-z*z)))),
      vec2f(0.03+0.05*sign(pivot.x)-0.5*pose.x,0.17),hang);
    let span = ankle-hip;
    let pole = normalize(vec2f(-span.y,span.x));
    let knee = (ankle+hip)*0.5 + pole*sqrt(max(0.,0.375*0.375-dot(span,span)*0.25));
    let thigh = knee-hip;
    let shin = ankle-knee;
    let lower_leg = 1.-smoothstep(0.44,0.53,corner.y);
    let foot = 1.-smoothstep(0.13,0.23,corner.y);
    let toe = select(-lift*(1.1+1.25*cos(3.141593*flight)),-0.45,hang);
    let upper = hip + along_leg(corner.zy-vec2f(0.,0.86),thigh);
    let calf = knee + along_leg(corner.zy-vec2f(0.,0.485),shin);
    let boot = ankle + swung(corner.zy-vec2f(0.,0.11),toe);
    let at = mix(mix(upper,calf,lower_leg),boot,foot);
    let axis = mix(mix(along_leg(n.zy,thigh),along_leg(n.zy,shin),lower_leg),swung(n.zy,toe),foot);
    let side = sign(pivot.x);
    let ground = 1.-smoothstep(0.14,0.84,corner.y);
    let yaw = -0.22*side*rest*ground;
    let sole = swung(vec2f(corner.x-pivot.x,at.x-z),yaw);
    let spread = mix(weight_shift,0.055*side*rest,ground);
    p = vec3f(pivot.x+sole.x+spread,at.y,z+sole.y);
    let facing = swung(vec2f(n.x,axis.x),yaw);
    n = normalize(vec3f(facing.x,axis.y,facing.y));
  } else {
    let arm = kind == 14u || kind == 15u;
    if (arm) {
      let reach = select(wave,-wave,kind==15u);
      let sleeve = select(-0.095 + 0.105*rest*stance*sign(pivot.x) + reach*(0.65+0.20*run) - run*0.30,2.45,hang);
      let bend = select(1.,2.6,hang)*(0.23+0.11*rest+0.21*moving+0.67*run+0.19*reach)*(1.-smoothstep(1.105,1.205,p.y));
      let elbow = vec2f(-0.035,1.155);
      let forearm = elbow + swung(p.zy-elbow,bend);
      let hand = pivot.zy + swung(forearm-pivot.zy,sleeve);
      p = vec3f(p.x,hand.y,hand.x);
      let axis = swung(n.zy,sleeve+bend);
      n = vec3f(n.x,axis.y,axis.x);
    }
    let weight = select(smoothstep(0.79,1.28,p.y),1.,arm);
    let gaze = 1.-0.74*smoothstep(1.48,1.64,p.y);
    let twist = -0.24*wave*weight*gaze;
    let lean = -(0.045*moving+0.17*run);
    let roll = (pose.w+0.041*wave+0.055*stance*rest)*weight;
    let chest = swung(p.xz,twist);
    let spine = swung(vec2f(chest.y,p.y-0.86),lean);
    p = vec3f(swung(vec2f(chest.x,spine.y),roll)+vec2f(weight_shift,hip.y),spine.x);
    let a = swung(n.xz,twist);
    let b = swung(vec2f(a.y,n.y),lean);
    n = vec3f(swung(vec2f(a.x,b.y),roll),b.x);
  }
  return Placed(p,n);
}

fn posed(corner: vec3f, normal: vec3f, pivot: vec3f, joint: vec4u, one: One, before: f32) -> Placed {
  var p = corner;
  var n = normal;
  let kind = joint.x;
  // Street clothes share the Person batch. Negative widths below -4 carry
  // walk, hood, shopping bag, shovel and upward gaze bits from townsfolk.rs.
  let town = one.pose.y <= -4.;
  if (kind == 23u || (town && (kind == 3u || kind == 5u || kind == 6u))) {
    let part = select(0u,joint.z,kind == 23u);
    let flags = u32(max(0.,-one.pose.y-4.));
    let walk = (flags & 1u) != 0u;
    let bag = (flags & 4u) != 0u;
    let dig = (flags & 8u) != 0u;
    let right = kind == 5u || (part == 3u && corner.x > 0.);
    let arm = kind == 5u || kind == 6u || part == 3u;
    if ((!town && part != 0u) || (part == 2u && (flags & 2u) == 0u)
        || (part == 6u && (one.tint.r < one.tint.b || (flags & 2u) != 0u))
        || (part == 4u && !bag) || (part == 5u && !dig)) {
      p = vec3f(0.,1.,0.);
    } else if (town) {
      if ((flags & 16u) != 0u && corner.y > 1.53 && !arm) {
        let q = swung(corner.zy-vec2f(0.,1.54),0.48);
        p = vec3f(p.x,q.y+1.54,q.x);
      }
      if (walk && !(right && one.pose.z > 1.5) && !(bag && (part == 4u || (arm && !right)))) {
        let bone = select(select(12u,13u,kind == 3u),select(14u,15u,right),arm);
        let hinge = select(pivot,vec3f(sign(corner.x)*0.21,1.4,0.),arm);
        let local = trail_pose(p,n,hinge,bone,vec4f(one.pose.x,0.38,0.,0.),0.);
        p = local.p;
        n = local.n;
      } else if (arm) {
        let angle = select(one.pose.w,one.pose.z,right);
        let q = swung(p.zy-vec2f(0.,1.4),angle);
        p = vec3f(p.x,q.y+1.4,q.x);
        let axis = swung(n.zy,angle);
        n = vec3f(n.x,axis.y,axis.x);
      } else if (part == 5u) {
        let q = swung(p.zy-vec2f(0.5,1.2),0.32*one.pose.x);
        p = vec3f(p.x,q.y+1.2,q.x+0.5);
      }
    }
  } else if (kind >= 12u && kind <= 15u) {
    let local = trail_pose(corner,normal,pivot,kind,one.pose,select(-1.,1.,one.tint.r > one.tint.b));
    p = local.p;
    n = local.n;
  } else if (kind == 1u || kind == 2u) {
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
    if (kind == 3u && one.pose.z > 2.4) { angle = 0.0; }
    if (kind == 4u) { angle = one.pose.z - 0.12 * one.pose.y * sin(one.pose.x * 2.0); }
    if (kind == 5u) { angle = -one.pose.z; }
    if (kind == 6u) { angle = -one.pose.w; }
    // Knee flexion on the swing phase for legs, and natural elbow bend on walking/running arms.
    var local = corner;
    var local_n = normal;
    if (kind == 3u && one.pose.y > 0.01 && one.pose.z <= 2.4 && pivot.y > 0.2) {
      let knee_y = pivot.y * 0.52;
      let below = clamp((knee_y + 0.03 - local.y) / 0.06, 0.0, 1.0);
      if (below > 0.0) {
        let swing = max(0.0, -cos(stride - 0.35));
        let knee = one.pose.y * (1.25 * swing + 0.15 * max(0.0, sin(stride))) * below;
        let k = swung(vec2f(local.z - pivot.z, local.y - knee_y), -knee);
        local = vec3f(local.x, knee_y + k.y, pivot.z + k.x);
        let kn = swung(local_n.zy, -knee);
        local_n = vec3f(local_n.x, kn.y, kn.x);
      }
    } else if ((kind == 5u || kind == 6u) && one.pose.y > 0.01 && one.pose.z <= 2.4) {
      let elbow_y = pivot.y - 0.24;
      let below = clamp((elbow_y + 0.03 - local.y) / 0.06, 0.0, 1.0);
      if (below > 0.0) {
        // Forearm bends forward more on the forward swing and opens slightly on the backswing.
        let arm_fwd = select(one.pose.w, one.pose.z, kind == 5u);
        let bend = clamp(0.18 + 0.65 * one.pose.y + 0.28 * arm_fwd, 0.10, 0.95);
        let elbow = -bend * below;
        let e = swung(vec2f(local.z - pivot.z, local.y - elbow_y), -elbow);
        local = vec3f(local.x, elbow_y + e.y, pivot.z + e.x);
        let en = swung(local_n.zy, -elbow);
        local_n = vec3f(local_n.x, en.y, en.x);
      }
    }
    let q = swung((local - pivot).zy, -angle);
    p = vec3f(local.x, pivot.y + q.y, pivot.z + q.x);
    let m = swung(local_n.zy, -angle);
    n = vec3f(local_n.x, m.y, m.x);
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
  } else if (kind == 25u) {
    let ends = one.tint.rgb*one.tint.rgb;
    let width = mix(one.pose.x,ends.x,corner.z+0.5);
    p = vec3f(corner.x*width+corner.z*one.pose.w,corner.y*one.pose.y,corner.z*one.pose.z);
    let at = (one.at.xz+(frame.eye.xz+vec2f(36500.,24750.)))+turned(one.turn,p).xz;
    let roll = sin(dot(at,vec2f(1.34,0.93)))+0.6*sin(dot(at,vec2f(-2.17,1.53)));
    let bank = one.pose.y>0.3;
    let verge = select(ends.y,ends.z,corner.x>0.);
    if (bank) {
      // The top crumbles into a narrow, uneven crest. Carry its foot far
      // enough down the slope to bury the join with the next lump.
      let lump = sin(dot(at,vec2f(5.37,7.23)));
      if (corner.y>0.) {
        p.x += corner.x*(0.15-width)+0.065*lump;
        p.y += 0.075*lump;
      } else {
        p.z += corner.z*0.23;
      }

    }
    // A soft lip above a wider foot. Share the displacement between
    // faces and sample it in street coordinates so the snow stays put.
    let clod = sin(dot(at,vec2f(4.3,-5.7)))+0.48*sin(dot(at,vec2f(9.7,7.1)));
    if (!bank) {
      let inset = min(0.09,width*0.23);
      p.x += sign(corner.x)*select(0.10+0.043*clod,-inset*(1.+0.52*clod),corner.y>0.);
      if (corner.y>0.) { p.y += 0.023*clod; }
    }
    if (abs(normal.y)<0.5) {
      n=normalize(vec3f(normal.x,select(0.52,0.94,bank)+0.21*clod,normal.z));
    }
    if (abs(normal.x)>0.5 && verge>0.) {
      n = normalize(vec3f(sign(corner.x)*0.18,1.,0.));
    }
    if (corner.y>0.) {
      p.y += select(0.026*roll,0.066*sin(dot(at,vec2f(12.,17.)))+0.05*roll,bank);
      p.x += sign(corner.x)*select(verge*(0.43+0.19*roll),0.065*roll,bank);
    } else {
      p.x += sign(corner.x)*(verge*(1.94+0.58*roll)+select(0.,0.12,bank));
      p.y -= verge*0.32;
    }
  } else if (kind == 22u) {
    // A gust bows the free edge and a shorter wave follows it. Differentiate
    // the displacement so the light follows the folds on both faces.
    let seconds = frame.sun.w - before * max(0.,one.moved.w) / 18.;
    let gust = seconds*1.8 + one.pose.x - p.x*1.6 + p.y*0.8;
    let fold = seconds*5.4 + one.pose.x - p.x*3.8 - p.y*2.7;
    let wave = 0.14*sin(gust) + 0.065*sin(fold);
    let a = 0.14*p.x*cos(gust);
    let b = 0.065*p.x*cos(fold);
    p.z += p.x*wave;
    n = normalize(vec3f(1.6*a+3.8*b-wave,2.7*b-0.8*a,1.));
  } else if (kind == 20u || kind == 21u) {
    // Rim and spokes rotate. A gondola only translates as its pin turns.
    // moved.w carries 18 radians per second for the wingbeat clock.
    let angle = one.pose.x - before * one.moved.w * (one.pose.z / 18.0);
    if (kind == 20u) {
      p = vec3f(pivot.xy + swung(corner.xy - pivot.xy, angle), corner.z);
      n = vec3f(swung(normal.xy, angle), normal.z);
    } else {
      let arm = pivot.xy - vec2f(0., one.pose.y);
      p = vec3f(corner.xy + (swung(arm, angle) - arm), corner.z);
    }
  } else if (kind == 19u) {
    // The rubber streams aft under air and gravel pressure. Both
    // sides of the sheet rotate together about the same fixed rail.
    let angle = select(one.pose.z,one.pose.x,pivot.z>0.);
    p = vec3f(corner.x,pivot.yz+swung(corner.yz-pivot.yz,angle));
    n = vec3f(normal.x,swung(normal.yz,angle));
  } else if (kind == 18u) {
    // Rotate in the tilted radiator plane. Park both fans with the engine off.
    let axis = vec3f(0.0,0.6,-0.8);
    let a = sign(pivot.x)*one.pose.x*fract(frame.sun.w*1.9)*6.2831853;
    let d = p-pivot;
    p = pivot+d*cos(a)+cross(axis,d)*sin(a)+axis*dot(axis,d)*(1.0-cos(a));
    n = n*cos(a)+cross(axis,n)*sin(a)+axis*dot(axis,n)*(1.0-cos(a));
  } else if (kind == 17u) {
    // One end of each link rides with the chassis, the other with the upright.
    p += one.pose.xyz * (f32(joint.z) / 255.0);
  } else if (kind == 16u && one.pose.z > 0.0) {
    // Undo the spin to find the loaded sector. The tyre rolls through the
    // patch while the patch itself stays directly below the upright.
    let down = vec3f(0.0, -cos(one.pose.x), -sin(one.pose.x));
    let depth = dot(p,down);
    let give = one.pose.z;
    let flat = max(0.0,depth - (1.0-give));
    p -= flat * down;
    let side = smoothstep(0.62,0.86,depth) * (1.0-smoothstep(0.91,1.0,depth));
    p.x += sign(p.x) * side * give * 0.55;
    n = normalize(mix(n,down,smoothstep(0.0,0.024,flat)*0.85));
  }
  return Placed(one.at.xyz - one.moved.xyz * before + turned(one.turn, p * one.at.w), turned(one.turn, n));
}
