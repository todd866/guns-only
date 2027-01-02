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
  // Derby drivers seated in a machine (pose.y <= -2.0):
  // -2.5 seated, -3.5 astride, -4.5 standing RC operator;
  // -5.5/-6.5 seated/astride holding hat; -7.5/-8.5 seated/astride winner fist; -9.5 standing winner fist.
  // pose.x = steer (-1..1, also drives lateral rider lean), pose.z = fore-aft lean, pose.w = head look yaw (rad).
  if (pose.y <= -2.0) {
    let rc_hold = pose.y <= -4.0 && pose.y > -5.0;
    let stand_fist = pose.y <= -9.0;
    let hold_hat = pose.y <= -5.0 && pose.y > -7.0;
    let fist_up = pose.y <= -7.0 && !stand_fist;
    let astride = (pose.y <= -3.0 && pose.y > -4.0)
        || (pose.y <= -6.0 && pose.y > -7.0)
        || (pose.y <= -8.0 && pose.y > -9.0);
    var p = corner;
    var n = normal;
    if (rc_hold || stand_fist) {
      if (kind == 12u && abs(pose.w) > 0.001) {
        let head_w = smoothstep(1.42, 1.50, corner.y);
        let q = swung(p.xz, pose.w * head_w);
        p = vec3f(q.x, p.y, q.y);
        let qn = swung(n.xz, pose.w * head_w);
        n = normalize(vec3f(qn.x, n.y, qn.y));
      }
      if (rc_hold && (kind == 14u || kind == 15u)) {
        let elbow_y = pivot.y - 0.25;
        let below = 1.0 - smoothstep(elbow_y - 0.04, elbow_y + 0.05, p.y);
        let fold = 1.48 * below;
        let e = vec2f(0.0, elbow_y);
        let fore = e + swung(p.zy - e, fold);
        let raised = pivot.zy + swung(fore - pivot.zy, 0.22);
        p = vec3f(p.x * 0.78, raised.y, raised.x);
        let ax = swung(n.zy, 0.22 + fold);
        n = normalize(vec3f(n.x, ax.y, ax.x));
      } else if (stand_fist && kind == 14u) {
        let pump = 2.75 + 0.22 * sin(frame.sun.w * 7.5);
        let raised = pivot.zy + swung(p.zy - pivot.zy, pump);
        p = vec3f(p.x, raised.y, raised.x);
        let ax = swung(n.zy, pump);
        n = normalize(vec3f(n.x, ax.y, ax.x));
      }
      return Placed(p, n);
    }
    let seat_drop = 0.78;
    let hip = vec2f(0.0, 0.86 - seat_drop);
    if (kind == 13u) {
      let side = sign(pivot.x);
      let splay = select(0.04, 0.14, astride);
      let ankle = select(vec2f(0.46, -0.24), vec2f(0.16, -0.34), astride);
      let knee = select(vec2f(0.38, hip.y + 0.04), vec2f(0.28, hip.y - 0.04), astride);
      let thigh = knee - hip;
      let shin = ankle - knee;
      let lower_leg = 1.0 - smoothstep(0.44, 0.53, corner.y);
      let foot = 1.0 - smoothstep(0.13, 0.23, corner.y);
      let upper = hip + along_leg(corner.zy - vec2f(0.0, 0.86), thigh);
      let calf = knee + along_leg(corner.zy - vec2f(0.0, 0.485), shin);
      let boot = ankle + (corner.zy - vec2f(0.0, 0.11));
      let at = mix(mix(upper, calf, lower_leg), boot, foot);
      let axis = mix(mix(along_leg(n.zy, thigh), along_leg(n.zy, shin), lower_leg), n.zy, foot);
      // Keep top of thigh welded into pelvis (0 at hip y=0.86), splaying out toward knee.
      let out_k = splay * (1.0 - smoothstep(0.48, 0.84, corner.y));
      p = vec3f(corner.x + side * out_k, at.y, at.x);
      n = normalize(vec3f(n.x, axis.y, axis.x));
    } else {
      let arm = kind == 14u || kind == 15u;
      if (kind == 12u && abs(pose.w) > 0.001) {
        let head_w = smoothstep(1.42, 1.50, corner.y);
        let q = swung(p.xz, pose.w * head_w);
        p = vec3f(q.x, p.y, q.y);
        let qn = swung(n.xz, pose.w * head_w);
        n = normalize(vec3f(qn.x, n.y, qn.y));
      }
      if (arm) {
        let side = select(-1.0, 1.0, kind == 14u);
        let right_arm = kind == 14u;
        let steer = pose.x * 0.22 * side;
        var sleeve = select(0.76, 0.96, astride) + steer;
        var elbow_bend = select(0.46, 0.34, astride);
        var in_pull = select(0.085, -0.04, astride);
        if (right_arm && hold_hat) {
          sleeve = 2.05;
          elbow_bend = 1.25;
          in_pull = 0.15;
        } else if (right_arm && fist_up) {
          sleeve = 2.75 + 0.20 * sin(frame.sun.w * 8.0);
          elbow_bend = 0.16;
          in_pull = -0.04;
        }
        let elbow_y = pivot.y - 0.25;
        let bend = elbow_bend * (1.0 - smoothstep(elbow_y - 0.04, elbow_y + 0.05, p.y));
        let elbow = vec2f(0.0, elbow_y);
        let forearm = elbow + swung(p.zy - elbow, bend);
        let hand = pivot.zy + swung(forearm - pivot.zy, sleeve);
        let inward = in_pull * (1.0 - smoothstep(elbow_y - 0.04, pivot.y, p.y));
        p = vec3f(p.x - side * inward, hand.y, hand.x);
        let ax = swung(n.zy, sleeve + bend);
        n = normalize(vec3f(n.x, ax.y, ax.x));
      }
      let lean = select(0.06, -0.18, astride) + pose.z * 0.12;
      let spine = swung(vec2f(p.z, p.y - 0.86), lean);
      let lat_roll = -pose.x * select(0.11, 0.30, astride);
      let rolled = swung(vec2f(p.x, spine.y), lat_roll);
      p = vec3f(rolled.x, hip.y + rolled.y, spine.x);
      let sn = swung(vec2f(n.z, n.y), lean);
      let rn = swung(vec2f(n.x, sn.y), lat_roll);
      n = normalize(vec3f(rn.x, rn.y, sn.x));
    }
    return Placed(p, n);
  }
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

// ---- Raiders (kinds 40..44; kept in one block so branches join cleanly) ----

fn bone_zy(p: vec2f, a0: vec2f, b0: vec2f, a: vec2f, b: vec2f) -> vec2f {
  let d0 = normalize(b0 - a0);
  let d1 = normalize(b - a);
  let q = p - a0;
  let along = dot(q, d0);
  let perp = q.x * (-d0.y) + q.y * d0.x;
  return a + d1 * along + vec2f(-d1.y, d1.x) * perp;
}

fn bone_n_zy(n: vec2f, a0: vec2f, b0: vec2f, a: vec2f, b: vec2f) -> vec2f {
  let d0 = normalize(b0 - a0);
  let d1 = normalize(b - a);
  let along = dot(n, d0);
  let perp = n.x * (-d0.y) + n.y * d0.x;
  return d1 * along + vec2f(-d1.y, d1.x) * perp;
}

const W_HIP0 = vec2f(0.10, 3.45);
const W_KNEE0 = vec2f(-0.82, 2.08);
const W_ANKLE0 = vec2f(0.15, 0.52);
const W_TORSO_C = vec3f(0.0, 3.45, 0.10);

fn raider_walker(corner: vec3f, normal: vec3f, pivot: vec3f, part: u32, pose: vec4f) -> Placed {
  let dmg = abs(pose.w);
  let fall_side = select(-1.0, 1.0, pose.w >= 0.0);
  var p = corner;
  var n = normal;
  if (part == 1u && dmg >= 0.04) {
    // Removable hit armour plate on the right side of the engine house.
    p = vec3f(0.0, 4.2, 0.0);
  } else {
    let crouch = clamp(-pose.y, 0.0, 1.0);
    let walk = clamp(pose.y, 0.0, 1.0);
    let turn_step = clamp(pose.y - 1.0, 0.0, 1.0);
    let moving = max(walk, turn_step);
    let stag = select(0.0, clamp((dmg - 0.05) / 0.45, 0.0, 1.0), dmg <= 0.99);
    let fall_raw = clamp(dmg - 1.0, 0.0, 1.0);
    let fall = fall_raw * fall_raw * (3.0 - 2.0 * fall_raw);

    // Heavy industrial walk rhythm: pelvis drops on foot strike and sways onto the planted foot.
    let bob = -0.26 * moving * abs(sin(pose.x));
    let sway_x = 0.24 * moving * sin(pose.x) * (1.0 - fall);
    let body_drop = bob - 1.02 * crouch - 0.32 * stag - 0.52 * fall;
    let body_pitch = 0.05 * walk + 0.035 * moving * cos(2.0 * pose.x) + 0.16 * crouch - 0.28 * stag;
    let body_roll = -0.055 * moving * sin(pose.x) + 0.22 * stag * fall_side;
    let body_twist = 0.09 * turn_step * sin(pose.x);

    if (part >= 5u && part <= 10u) {
      let l1 = 1.6502424;
      let l2 = 1.8369812;
      let is_right = part >= 8u;
      let side = select(-1.0, 1.0, is_right);
      let sub = select(part - 5u, part - 8u, is_right);
      // 56% planted stance (flat on ground, linear Z sweep = zero skate), 44% lifted swing.
      let u = fract(pose.x / 6.2831853 + select(0.5, 0.0, is_right));
      var step_z = 0.0;
      var lift = 0.0;
      var foot_pitch = 0.0;
      if (u < 0.56) {
        let s = u / 0.56;
        step_z = (0.5 - s) * 1.60 * walk;
      } else {
        let w = (u - 0.56) / 0.44;
        let ease = w * w * (3.0 - 2.0 * w);
        step_z = (-0.5 + ease) * 1.60 * walk;
        let arc = sin(w * 3.14159265);
        lift = arc * (0.68 * walk + 0.50 * turn_step);
        foot_pitch = -0.22 * arc * walk;
      }
      let crouch_z = 0.14 * crouch * side;
      let hip = vec2f(W_HIP0.x + 0.10 * crouch - 0.18 * stag, W_HIP0.y + body_drop);
      let ankle = vec2f(W_ANKLE0.x + step_z * (1.0 - fall) + crouch_z, W_ANKLE0.y + lift * (1.0 - fall));
      let span = ankle - hip;
      let raw_len = max(length(span), 0.001);
      let dist = clamp(raw_len, abs(l1 - l2) + 0.08, l1 + l2 - 0.03);
      let dir = span / raw_len;
      let along = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
      let h = sqrt(max(l1 * l1 - along * along, 0.0));
      // Backward-bending (-Z) knee pole.
      let pole = vec2f(dir.y, -dir.x);
      let knee = hip + dir * along + pole * h;

      if (sub == 0u) {
        let zy = bone_zy(p.zy, W_HIP0, W_KNEE0, hip, knee);
        let nzy = bone_n_zy(n.zy, W_HIP0, W_KNEE0, hip, knee);
        p = vec3f(p.x + sway_x * 0.65, zy.y, zy.x);
        n = normalize(vec3f(n.x, nzy.y, nzy.x));
      } else if (sub == 1u) {
        let zy = bone_zy(p.zy, W_KNEE0, W_ANKLE0, knee, ankle);
        let nzy = bone_n_zy(n.zy, W_KNEE0, W_ANKLE0, knee, ankle);
        p = vec3f(p.x + sway_x * 0.30, zy.y, zy.x);
        n = normalize(vec3f(n.x, nzy.y, nzy.x));
      } else {
        let q = swung(p.zy - W_ANKLE0, foot_pitch * (1.0 - fall));
        let m = swung(n.zy, foot_pitch * (1.0 - fall));
        p = vec3f(p.x, ankle.y + q.y, ankle.x + q.x);
        n = normalize(vec3f(n.x, m.y, m.x));
      }
    } else {
      // Upper assembly: head yaw, shoulder gun tracking, torso pitch/roll/sway.
      if (part == 2u) {
        let yaw = clamp(pose.z, -1.25, 1.25) * (1.0 - 0.6 * fall);
        let q = swung(p.xz - pivot.xz, yaw);
        p = vec3f(pivot.x + q.x, p.y, pivot.z + q.y);
        let m = swung(n.xz, yaw);
        n = vec3f(m.x, n.y, m.y);
      } else if (part == 3u || part == 4u) {
        let gun_yaw = clamp(pose.z, -1.0, 1.0) * 0.40 * (1.0 - fall);
        let gun_pitch = -0.10 * crouch + 0.14 * stag;
        let py = swung(p.zy - pivot.zy, gun_pitch);
        p = vec3f(p.x, pivot.y + py.y, pivot.z + py.x);
        let ny = swung(n.zy, gun_pitch);
        n = vec3f(n.x, ny.y, ny.x);
        let px = swung(p.xz - pivot.xz, gun_yaw);
        p = vec3f(pivot.x + px.x, p.y, pivot.z + px.y);
        let nx = swung(n.xz, gun_yaw);
        n = vec3f(nx.x, n.y, nx.y);
      }
      var q = p - W_TORSO_C;
      // Twist, pitch, then roll around hip centre.
      let tw = swung(q.xz, body_twist);
      q = vec3f(tw.x, q.y, tw.y);
      let ntw = swung(n.xz, body_twist);
      n = vec3f(ntw.x, n.y, ntw.y);
      let pi = swung(q.zy, body_pitch);
      q = vec3f(q.x, pi.y, pi.x);
      let npi = swung(n.zy, body_pitch);
      n = vec3f(n.x, npi.y, npi.x);
      let ro = swung(q.xy, body_roll);
      q = vec3f(ro.x, ro.y, q.z);
      let nro = swung(n.xy, body_roll);
      n = normalize(vec3f(nro.x, nro.y, n.z));
      p = vec3f(W_TORSO_C.x + q.x + sway_x, W_TORSO_C.y + q.y + body_drop, W_TORSO_C.z + q.z + 0.10 * crouch - 0.18 * stag);
    }

    // Full fall to either side ending solidly on the ground (y >= 0).
    if (fall > 0.001) {
      let edge = vec2f(fall_side * 1.48, 0.0);
      let ang = -fall_side * 1.50 * fall;
      let tip = swung(p.xy - edge, ang);
      p = vec3f(edge.x + tip.x, max(tip.y + 0.36 * fall, 0.0), p.z);
      let ntip = swung(n.xy, ang);
      n = normalize(vec3f(ntip.x, ntip.y, n.z));
    }
  }
  return Placed(p, n);
}

fn raider_hull(corner: vec3f, normal: vec3f, pivot: vec3f, part: u32, pose: vec4f) -> Placed {
  var p = corner;
  var n = normal;
  if (part == 1u && pose.w >= 0.5) {
    // Removable starboard side armour plate.
    p = vec3f(0.0, 1.2, 0.0);
  } else if (part == 2u) {
    // Folding front bow ramp: 0 = upright in boat bow, 1 = folded flush onto ground (y = 0).
    let drop = clamp(pose.y, 0.0, 1.0);
    let ang = -1.86 * drop;
    let q = swung(p.zy - pivot.zy, ang);
    let m = swung(n.zy, ang);
    p = vec3f(p.x, max(pivot.y + q.y, 0.0), pivot.z + q.x);
    n = normalize(vec3f(n.x, m.y, m.x));
  } else if (part == 3u) {
    // Turning turret gun & narrow pale red light on the aft ring.
    let q = swung(p.xz - pivot.xz, pose.z);
    let m = swung(n.xz, pose.z);
    p = vec3f(pivot.x + q.x, p.y, pivot.z + q.y);
    n = normalize(vec3f(m.x, n.y, m.y));
  } else if (part == 4u) {
    // Animated track grouser cleats running around the closed stadium track loop.
    // Loop perimeter ~ 21.8 m: bottom run (0..0.42), front arc (0.42..0.50), top run (0.50..0.92), rear arc (0.92..1.0).
    let u = fract(pivot.y + pose.x * 0.046);
    var cz = 0.0;
    var cy = 0.045;
    var ang = 0.0;
    if (u < 0.42) {
      let t = u / 0.42;
      cz = mix(3.75, -4.65, t);
      cy = 0.045;
      ang = 3.14159265;
    } else if (u < 0.50) {
      let t = (u - 0.42) / 0.08;
      let a = -1.5707963 - t * 3.14159265;
      cz = -4.85 + 0.56 * cos(a);
      cy = 0.72 + 0.62 * sin(a);
      ang = a - 1.5707963;
    } else if (u < 0.92) {
      let t = (u - 0.50) / 0.42;
      cz = mix(-4.85, 4.05, t);
      cy = 1.36;
      ang = 0.0;
    } else {
      let t = (u - 0.92) / 0.08;
      let a = 1.5707963 - t * 3.14159265;
      cz = 4.05 + 0.58 * cos(a);
      cy = 0.74 + 0.64 * sin(a);
      ang = a - 1.5707963;
    }
    let q = swung(vec2f(p.z, p.y), ang);
    let m = swung(vec2f(n.z, n.y), ang);
    p = vec3f(p.x, max(cy + q.y, 0.0), cz + q.x);
    n = normalize(vec3f(n.x, m.y, m.x));
  }
  return Placed(p, n);
}

const D_CENTRE = vec3f(0.0, 1.06, 0.0);

fn raider_drone(corner: vec3f, normal: vec3f, pivot: vec3f, part: u32, pose: vec4f) -> Placed {
  var p = corner;
  var n = normal;
  if (part == 1u && pose.w >= 0.5) {
    // Removable starboard thorax cowling plate.
    p = vec3f(0.0, 0.58, 0.22);
  } else {
    if (part == 2u) {
      // Eye visor & underslung chin gun track horizontally.
      let yaw = clamp(pose.z, -1.25, 1.25);
      let q = swung(p.xz - pivot.xz, yaw);
      let m = swung(n.xz, yaw);
      p = vec3f(pivot.x + q.x, p.y, pivot.z + q.y);
      n = normalize(vec3f(m.x, n.y, m.y));
    } else if (part == 3u) {
      // High-speed continuous rotor blade spin inside each ducted ring.
      let spin = fract(frame.sun.w * 9.5 + pivot.x * 0.37) * 6.2831853;
      let q = swung(p.xz - pivot.xz, spin);
      let m = swung(n.xz, spin);
      p = vec3f(pivot.x + q.x, p.y, pivot.z + q.y);
      n = normalize(vec3f(m.x, n.y, m.y));
    }
    // Lean into forward flight (positive pose.x pitches nose DOWN) and turns (pose.y roll).
    let pitch = clamp(pose.x, -0.55, 0.55);
    let roll = clamp(pose.y, -0.60, 0.60);
    var q = p - D_CENTRE;
    let pi = swung(q.zy, -pitch);
    q = vec3f(q.x, pi.y, pi.x);
    let npi = swung(n.zy, -pitch);
    n = vec3f(n.x, npi.y, npi.x);
    let ro = swung(q.xy, roll);
    q = vec3f(ro.x, ro.y, q.z);
    let nro = swung(n.xy, roll);
    n = normalize(vec3f(nro.x, nro.y, n.z));
    p = D_CENTRE + q;
  }
  return Placed(p, n);
}

fn raider_tower(corner: vec3f, normal: vec3f, pivot: vec3f, part: u32, pose: vec4f) -> Placed {
  var p = corner;
  var n = normal;
  let lift = clamp(pose.x, 0.0, 1.0);
  if (part == 1u && pose.w >= 0.5) {
    // Removable front base shroud plate.
    p = vec3f(0.0, 3.2, 0.0);
  } else if (part == 2u) {
    // Stage 2 telescoping mast rises +3.60 m (overlaps Stage 1 cleanly by 0.40 m).
    p.y += 3.60 * lift;
  } else if (part == 3u) {
    // Stage 3 telescoping mast rises +7.20 m (overlaps Stage 2 cleanly by 0.45 m).
    p.y += 7.20 * lift;
  } else if (part == 4u) {
    // Turning head + dish + narrow pale-red light.
    let q = swung(p.xz, pose.y);
    let m = swung(n.xz, pose.y);
    p = vec3f(q.x, p.y + 7.20 * lift, q.y);
    n = normalize(vec3f(m.x, n.y, m.y));
  } else if (part == 5u) {
    // Twin long barrels pitch up/down around trunnion, yaw with head, and telescope up.
    let elev = clamp(pose.z, -0.25, 1.25);
    let pe = swung(p.zy - pivot.zy, elev);
    let ne = swung(n.zy, elev);
    p = vec3f(p.x, pivot.y + pe.y, pivot.z + pe.x);
    n = vec3f(n.x, ne.y, ne.x);
    let q = swung(p.xz, pose.y);
    let m = swung(n.xz, pose.y);
    p = vec3f(q.x, p.y + 7.20 * lift, q.y);
    n = normalize(vec3f(m.x, n.y, m.y));
  }
  return Placed(p, n);
}

const C_HIP_RY = vec2f(6.942622, 17.0);
const C_KNEE_RY = vec2f(12.021647, 9.4);
const C_FOOT_RY = vec2f(11.030866, 0.65);
const C_BOOM_TIP_V = vec3f(0.0, 30.0, 24.4);
const C_DECK_PIV = vec3f(0.0, 18.4, 0.0);

fn crane_leg_dir(idx: u32) -> vec2f {
  let sx = select(-1.0, 1.0, (idx & 1u) != 0u);
  let sz = select(1.0, -1.0, idx >= 2u);
  return vec2f(sx * 0.70710678, sz * 0.70710678);
}

fn raider_crane(corner: vec3f, normal: vec3f, pivot: vec3f, part: u32, pose: vec4f) -> Placed {
  var p = corner;
  var n = normal;
  // Base-3 decode of the four knee states: 0=whole, 1=hit, 2=broken (FL, FR, RL, RR).
  let code = u32(max(pose.y, 0.0) + 0.5);
  let k0 = code % 3u;
  let k1 = (code / 3u) % 3u;
  let k2 = (code / 9u) % 3u;
  let k3 = (code / 27u) % 3u;
  let broken = u32(k0 == 2u) + u32(k1 == 2u) + u32(k2 == 2u) + u32(k3 == 2u);
  let any_dmg = (k0 + k1 + k2 + k3) > 0u;

  let kneel = select(0.0, 1.0, broken >= 2u);
  let down_raw = max(select(0.0, 1.0, broken >= 4u), clamp(pose.w, 0.0, 1.0));
  let down = down_raw * down_raw * (3.0 - 2.0 * down_raw);
  let alive = 1.0 - down;
  let walk_amp = alive * (1.0 - 0.75 * kneel);

  // Subtle tilt toward broken knees when limping/kneeling, heavy forward slam when all 4 break.
  let left_b = f32(u32(k0 == 2u) + u32(k2 == 2u));
  let right_b = f32(u32(k1 == 2u) + u32(k3 == 2u));
  let front_b = f32(u32(k0 == 2u) + u32(k1 == 2u));
  let rear_b = f32(u32(k2 == 2u) + u32(k3 == 2u));
  let deck_drop = -6.8 * kneel * alive - 13.0 * down - 0.35 * walk_amp * abs(sin(pose.x * 2.0));
  let deck_roll = (left_b - right_b) * 0.065 * alive + 0.028 * walk_amp * sin(pose.x);
  let deck_pitch = (front_b - rear_b) * 0.055 * alive + 0.50 * down;

  if (part == 4u && any_dmg) {
    // Starboard deck hit plate blown off when any knee is hit or broken.
    p = vec3f(0.0, 18.0, 0.0);
  } else if (part >= 10u && part <= 29u) {
    // Four articulated legs and their 3-state glowing/hit/broken knee cores.
    var leg = 0u;
    var role = 0u; // 0=upper, 1=lower, 2=whole_knee, 3=hit_knee, 4=broken_knee
    if (part < 14u) {
      leg = part - 10u;
      role = 0u;
    } else if (part < 18u) {
      leg = part - 14u;
      role = 1u;
    } else if (part < 22u) {
      leg = part - 18u;
      role = 2u;
    } else if (part < 26u) {
      leg = part - 22u;
      role = 3u;
    } else {
      leg = part - 26u;
      role = 4u;
    }
    var state = k0;
    if (leg == 1u) { state = k1; }
    else if (leg == 2u) { state = k2; }
    else if (leg == 3u) { state = k3; }

    // Hide inactive knee state geometry cleanly.
    if ((role == 2u && state != 0u) || (role == 3u && state != 1u) || (role == 4u && state != 2u)) {
      p = vec3f(0.0, 9.0, 0.0);
    } else {
      // 4-beat crawl: FL (0.0), RR (0.25), FR (0.50), RL (0.75) lift one leg at a time.
      var slot = 0.0;
      if (leg == 3u) { slot = 0.25; }
      else if (leg == 1u) { slot = 0.50; }
      else if (leg == 2u) { slot = 0.75; }
      let u = fract(pose.x / 6.2831853 - slot);
      var step_z = 0.0;
      var lift = 0.0;
      if (u < 0.25) {
        let w = u / 0.25;
        let ease = w * w * (3.0 - 2.0 * w);
        step_z = (-0.5 + ease) * 2.8 * walk_amp;
        lift = sin(w * 3.14159265) * 2.2 * walk_amp;
      } else {
        let s = (u - 0.25) / 0.75;
        step_z = (0.5 - s) * 2.8 * walk_amp;
      }

      let rad = crane_leg_dir(leg);
      let tan_d = vec2f(-rad.y, rad.x);
      let l1 = 9.14089;
      let l2 = 8.85559;
      let sx = select(-1.0, 1.0, (leg & 1u) != 0u);
      let sz = select(1.0, -1.0, leg >= 2u);
      let hip_tilt = sz * (-4.5 * sin(deck_pitch)) - sx * (4.0 * sin(deck_roll));
      let hip_ry = vec2f(C_HIP_RY.x + 1.8 * down, max(C_HIP_RY.y + deck_drop + hip_tilt, 2.8));
      let foot_r = C_FOOT_RY.x + step_z * rad.y + 3.2 * down;
      let foot_ry = vec2f(foot_r, C_FOOT_RY.y + lift);

      // 2-bone IK in the leg's diagonal (radial, up) plane with outward (+radial) knee pole.
      let span = foot_ry - hip_ry;
      let raw_len = max(length(span), 0.01);
      let dist = clamp(raw_len, abs(l1 - l2) + 0.3, l1 + l2 - 0.15);
      let dir = span / raw_len;
      let along = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
      let h = sqrt(max(l1 * l1 - along * along, 0.0));
      let pole = vec2f(-dir.y, dir.x);
      let knee_ry = hip_ry + dir * along + pole * h;

      // Project vertex into leg's (radial, up, tangent) coordinates.
      let r_in = dot(p.xz, rad);
      let t_in = dot(p.xz, tan_d);
      let nr_in = dot(n.xz, rad);
      let nt_in = dot(n.xz, tan_d);

      var out_ry = vec2f(r_in, p.y);
      var out_nry = vec2f(nr_in, n.y);
      if (role == 0u) {
        out_ry = bone_zy(vec2f(r_in, p.y), C_HIP_RY, C_KNEE_RY, hip_ry, knee_ry);
        out_nry = bone_n_zy(vec2f(nr_in, n.y), C_HIP_RY, C_KNEE_RY, hip_ry, knee_ry);
      } else if (role == 1u) {
        out_ry = bone_zy(vec2f(r_in, p.y), C_KNEE_RY, C_FOOT_RY, knee_ry, foot_ry);
        out_nry = bone_n_zy(vec2f(nr_in, n.y), C_KNEE_RY, C_FOOT_RY, knee_ry, foot_ry);
      } else {
        // Glowing/hit/broken knee core rides rigidly on the live knee pivot; hit core pulses subtly.
        let pulse = select(1.0, 0.85 + 0.15 * sin(frame.sun.w * 14.0 + f32(leg) * 1.7), role == 3u);
        let d_ry = (vec2f(r_in, p.y) - C_KNEE_RY) * pulse;
        out_ry = knee_ry + d_ry;
      }
      let out_xz = rad * out_ry.x + tan_d * t_in + vec2f(0.0, step_z * (1.0 - abs(rad.y)));
      let out_nxz = rad * out_nry.x + tan_d * nt_in;
      p = vec3f(out_xz.x, max(out_ry.y, 0.0), out_xz.y);
      n = normalize(vec3f(out_nxz.x, out_nry.y, out_nxz.y));
    }
  } else {
    // Portal (1), Slewing deck + wheelhouse + A-frame + boom (2), and swinging grab (3).
    if (part == 3u) {
      // Pendulum swing of hoist cables and heavy 4-jaw grab hanging from boom tip; settles beside boom when collapsed.
      let swing_z = (0.12 * sin(frame.sun.w * 1.45) + 0.08 * walk_amp * sin(pose.x)) * alive;
      let swing_x = (0.09 * cos(frame.sun.w * 1.15) + 0.06 * walk_amp * cos(pose.x)) * alive;
      let rel = p - C_BOOM_TIP_V;
      let scaled_rel = vec3f(rel.x, rel.y * (1.0 - 0.80 * down), rel.z);
      let qz = swung(scaled_rel.zy, swing_z);
      p = vec3f(C_BOOM_TIP_V.x + scaled_rel.x, C_BOOM_TIP_V.y + qz.y, C_BOOM_TIP_V.z + qz.x);
      let qx = swung(p.xy - C_BOOM_TIP_V.xy, swing_x);
      p = vec3f(C_BOOM_TIP_V.x + qx.x, C_BOOM_TIP_V.y + qx.y, p.z);
    }
    if (part == 2u || part == 3u || part == 4u) {
      // Slew upper crane deck, boom and grab on the turntable ring.
      let yaw = pose.z * alive;
      let q = swung(p.xz, yaw);
      let m = swung(n.xz, yaw);
      p = vec3f(q.x, p.y, q.y);
      n = vec3f(m.x, n.y, m.y);
    }
    // Apply kneel/collapse drop and forward boom-across-the-road slam!
    var q = p - C_DECK_PIV;
    let pi = swung(q.zy, -deck_pitch);
    q = vec3f(q.x, pi.y, pi.x);
    let npi = swung(n.zy, -deck_pitch);
    n = vec3f(n.x, npi.y, npi.x);
    let ro = swung(q.xy, deck_roll);
    q = vec3f(ro.x, ro.y, q.z);
    let nro = swung(n.xy, deck_roll);
    n = normalize(vec3f(nro.x, nro.y, n.z));
    p = vec3f(C_DECK_PIV.x + q.x, max(C_DECK_PIV.y + q.y + deck_drop, 0.04), C_DECK_PIV.z + q.z);
  }
  return Placed(p, n);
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
  } else if (kind == 26u) {
    let mode = joint.z;
    let w = f32(joint.w) / 255.0;
    let act = clamp(one.pose.x, 0.0, 1.0);
    if (mode == 0u) {
      // Chaser boxing glove & helical spring extending forward along +Z.
      p.z += act * 0.58 * w;
    } else if (mode == 1u) {
      // Splatter paint bucket tipping forward around local X at pivot.
      let angle = act * 2.15;
      let q = swung((p - pivot).zy, -angle);
      p = vec3f(p.x, pivot.y + q.y, pivot.z + q.x);
      let mn = swung(n.zy, -angle);
      n = normalize(vec3f(n.x, mn.y, mn.x));
    } else if (mode == 2u) {
      // Tow winch cable & big hook dropping along -Y.
      p.y -= act * 1.35 * w;
    } else if (mode == 3u) {
      // Umbrella canopy opening from closed (act=0) to full garden umbrella (act=1).
      let rad = p.xz - pivot.xz;
      let dist = length(rad);
      let spread = mix(0.16, 1.0, act);
      p.x = pivot.x + rad.x * spread;
      p.z = pivot.z + rad.y * spread;
      p.y -= (1.0 - act) * dist * 0.72;
    } else if (mode == 4u) {
      // Blinking beacon bulb on Chaser drone.
      let lit = step(0.35, fract(frame.sun.w * 2.5));
      p = mix(pivot, p, lit);
    } else if (mode == 5u) {
      // Winter snow cap on barn/walls; hidden in summer when pose.y > 0.5.
      if (one.pose.y > 0.5) { p = pivot; }
    } else if (mode == 6u) {
      // Fast spinning rotor blades / blur spokes around local Y at pivot.
      let spin = fract(frame.sun.w * 19.0 + w * 0.7) * 6.2831853;
      let q = pivot.xz + swung(p.xz - pivot.xz, spin);
      p = vec3f(q.x, p.y, q.y);
      let mn = swung(n.xz, spin);
      n = normalize(vec3f(mn.x, n.y, mn.y));
    }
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
  } else if (kind == 40u) {
    let local = raider_walker(corner, normal, pivot, joint.z, one.pose);
    p = local.p;
    n = local.n;
  } else if (kind == 41u) {
    let local = raider_hull(corner, normal, pivot, joint.z, one.pose);
    p = local.p;
    n = local.n;
  } else if (kind == 42u) {
    let local = raider_drone(corner, normal, pivot, joint.z, one.pose);
    p = local.p;
    n = local.n;
  } else if (kind == 43u) {
    let local = raider_tower(corner, normal, pivot, joint.z, one.pose);
    p = local.p;
    n = local.n;
  } else if (kind == 44u) {
    let local = raider_crane(corner, normal, pivot, joint.z, one.pose);
    p = local.p;
    n = local.n;
  }
  return Placed(one.at.xyz - one.moved.xyz * before + turned(one.turn, p * one.at.w), turned(one.turn, n));
}
