// A hangar drawn simply, for several eyes at once. Goes with hall.rs. There is no sky, no land and no cloud here: what
// light there is was put into the colours when the hangar was made, and the rest is a sum of three terms for each corner.

struct Eye {
  // Hangar metres from the eye to the screen.
  view_proj: mat4x4f,
  // The eye's right, up and ahead; and right.w is the eye's own number and one more.
  right: vec4f,
  up: vec4f,
  forward: vec4f,
  // Where the eye is in the hangar.
  at: vec4f,
}

@group(0) @binding(0) var<uniform> eye: Eye;

// Tubes under the roof: a little warmer than the day.
const LAMPS: vec3f = vec3f(1.16, 1.13, 1.06);
// How many times its own colour a tube or the daylight through a door shows.
const GLOW: f32 = 2.6;

// Light indoors, as a share of the tubes: from above, from the big doors ahead, and from the small door on the right.
fn indoor(n: vec3f) -> f32 {
  let roof = max(n.y, 0.0);
  let under = min(n.y, 0.0);
  let doors = max(dot(n, normalize(vec3f(0.0, 0.22, 1.0))), 0.0);
  let side = max(dot(n, normalize(vec3f(0.9, 0.3, -0.2))), 0.0);
  return 0.50 + 0.34 * roof + 0.26 * doors + 0.10 * side + 0.10 * under;
}

fn turned(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// ---- What stands there for good: the hangar's own faces and the boxes put into it.

struct Lit {
  @builtin(position) clip: vec4f,
  @location(0) light: vec3f,
}

// `stuff` 7 is a tube or the daylight: it shows by itself. `solid` is how much of it there is.
fn shade(albedo: vec3f, open: f32, n: vec3f, stuff: u32, solid: f32) -> vec3f {
  return select(albedo * open * indoor(n), albedo * GLOW, stuff == 7u) * LAMPS * solid;
}

// The static mesh reuses the unused joint pivot for signed box coordinates.
struct Room {
  @builtin(position) clip: vec4f,
  @location(0) light: vec3f,
  @location(1) p: vec3f,
  @location(2) n: vec3f,
  @location(3) local: vec3f,
  @location(4) @interpolate(flat) kind: u32,
}

@vertex fn vs_room(@location(0) at: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f,
                   @location(3) local: vec3f) -> Room {
  let kind = u32(normal.w * 127.0 + 0.5);
  let n = normalize(normal.xyz);
  return Room(eye.view_proj * vec4f(at - eye.at.xyz, 1.0), shade(color.rgb * color.rgb, color.a, n, kind, 1.0),
              at, n, local, kind);
}

fn grain(p: vec2f) -> f32 {
  var a = fract(p.xyx * vec3f(.1031,.103,.0973));
  a += dot(a, a.yzx + 33.33);
  return fract((a.x + a.y) * a.z);
}

fn joint(x: f32, width: f32, pixel: f32) -> f32 {
  return (1. - smoothstep(width, width + pixel, abs(x))) * width / (width + pixel * .5);
}

@fragment fn fs_room(i: Room) -> @location(0) vec4f {
  let p = i.p;
  let pixel = max(.001, length(fwidth(p)) * .55);
  let fine = 1. - smoothstep(.012,.065,pixel);
  let lamp = cos(p.xz * 1.0472) + 1.;
  let pool = 1. / (1. + dot(lamp, vec2f(1.3,.65)));
  let gap = vec2f(p.x,14.-p.z);
  let day = vec3f(.34,.55,.88) / (1. + dot(gap,gap)*.13);
  var c = i.light * (vec3f(.45,.5,.59) + vec3f(1.12,1.,.79)*pool + day);
  if i.kind == 7u { return vec4f(i.light,1.); }
  if i.kind >= 20u {
    let uv = select(select(i.local.xy,i.local.zy,abs(i.n.x)>.5),i.local.xz,abs(i.n.y)>.5);
    let edge = 1. - abs(uv);
    let rim = min(edge.x,edge.y);
    let strip = fract((uv.y+1.)*3.);
    let seam = joint(min(strip,1.-strip),.035,pixel*4.);
    let batten = 1.-smoothstep(.105,.12,rim);
    let nail = joint(length(vec2f(edge.x-.06,strip-.5)*vec2f(1.,.33)),.017,pixel);
    if i.kind == 20u {
      let wood = grain(floor(uv*vec2f(7.,58.)));
      c *= .82 + .25*wood*fine + .16*fract(floor(uv.y*3.)*.63);
      c *= mix(1.-seam*.85,1.24,batten);
      c *= 1.-.6*joint(rim-.12,.009,pixel)-.8*nail;
    } else if i.kind == 21u && abs(i.n.y)<.5 {
      let handle = joint(strip-.68,.073,pixel*3.) * (1.-smoothstep(.4,.42,abs(uv.x)));
      c = mix(c*(1.-.84*seam-.36*batten),vec3f(.52,.54,.53),handle);
    } else if i.kind == 22u {
      let net = abs(fract(vec2f(uv.x+uv.y,uv.x-uv.y)*3.)-.5);
      c *= (.87+.12*sin(uv.y*9.42)+.09*cos(uv.x*6.28))*(1.-.78*joint(min(net.x,net.y),.034,pixel*5.));
      if i.n.y<.5 && i.local.y< -.8 { c = vec3f(.17,.095,.042)*(1.-seam); }
    } else {
      c *= 1.-.46*batten-.46*nail;
      c += vec3f(.2)*joint(rim-.12,.008,pixel);
    }
    c *= smoothstep(-1.3,-.56,i.local.y)*.52+.48;
  } else if abs(p.y-.06)<.001 && i.n.y>.99 {
    let slab = abs(fract(p.xz*.25+.5)-.5)*4.;
    let grit = grain(floor(p.xz*32.))-.5;
    let tracks = abs(abs(p.x-.55*sin(.24*p.z))-1.6);
    let walk = min(abs(abs(p.x)-8.), abs(abs(p.z+1.)-11.));
    let oil = length((p.xz-vec2f(1.,-6.))*vec2f(.83,1.2))+.17*sin(p.x*7.)+.08*sin(p.z*8.);
    c *= vec3f(.75,.82,.9)*(.93 + .22*grit*fine - .46*joint(min(slab.x,slab.y),.012,pixel));
    c *= 1.-.26*joint(tracks,.125,pixel)-.49*(1.-smoothstep(.72,1.1,oil));
    c = mix(c,vec3f(.63,.37,.025)*(.6+pool),joint(walk,.076,pixel)*(.86+.26*grit*fine));
    // Intersect the mirrored sightline with the plane of the tubes.
    let ray = p-eye.at.xyz;
    let hit = p.xz + ray.xz * (7.32/max(.1,-ray.y));
    let d = cos(hit*1.0472)+1.;
    let fade = 1.-smoothstep(10.,15.,max(abs(hit.x),abs(hit.y)));
    c += vec3f(.19,.17,.13)*fade/(1.+dot(d,vec2f(6.,1.5)));
  } else if abs(abs(p.x)-14.)<.001 || abs(abs(p.z+1.)-15.)<.001 {
    let u = select(p.x,p.z,abs(i.n.x)>.5);
    let rib = fract(u*3.);
    c *= .82+.21*smoothstep(.04,.18,rib)-.31*joint(rib-.84,.07,pixel*3.);
    if p.y<1.6 { c *= vec3f(.22,.41,.53); }
    if abs(p.y-1.74)<.055 { c *= vec3f(1.5,.84,.12); }
    if p.z>13.99 { c *= .72-.45*joint(fract(p.y*.8)-.5,.025,pixel); }
  }
  return vec4f(c,1.);
}

@fragment fn fs_lit(in: Lit) -> @location(0) vec4f { return vec4f(in.light, 1.0); }

// ---- A box that moves: a limb, a gun, something to pick up.

struct One {
  // Where its middle is, in the hangar; and an eye that does not see it, as its number and one more. 0 is everybody.
  @location(0) at: vec4f,
  @location(1) turn: vec4f,
  // Half of it each way; and how many times its own colour it shows, when it shines by itself.
  @location(2) half: vec4f,
  // Its colour, and how much of it there is: 1 altogether.
  @location(3) tint: vec4f,
}

@vertex fn vs_box(@location(4) corner: vec3f, @location(5) face: vec3f, one: One) -> Lit {
  let n = turned(one.turn, face);
  var clip = eye.view_proj * vec4f(one.at.xyz + turned(one.turn, corner * one.half.xyz) - eye.at.xyz, 1.0);
  // Somebody else's gun, or the body of whoever looks: out of the picture altogether.
  if (one.at.w > 0.5 && u32(one.at.w + 0.5) == u32(eye.right.w)) {
    clip = vec4f(4.0, 4.0, 4.0, 1.0);
  }
  return Lit(clip, shade(one.tint.rgb, 1.0, n, select(6u, 7u, one.half.w > 0.0), one.tint.a));
}

// ---- Flat things: a shadow on the floor, a mark where something hit, the line of a shot, a spark.

struct Flat {
  // Its middle in the hangar, and its size in metres.
  @location(0) at: vec4f,
  // The way it faces; and what it is: 0 a disc, 1 something that turns to face the eye, 2 a line.
  @location(1) way: vec4f,
  // The line's other end, then its half width.
  @location(2) side: vec4f,
  // Its colour, then how strong it is.
  @location(3) tint: vec4f,
}

struct FlatV {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) @interpolate(flat) kind: u32,
  @location(2) @interpolate(flat) tint: vec4f,
}

const CORNERS: array<vec2f, 6> = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
const LINE_ENDS: array<vec2f, 6> = array<vec2f, 6>(vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, 1.0));

@vertex fn vs_flat(@builtin(vertex_index) i: u32, f: Flat) -> FlatV {
  let kind = u32(f.way.w + 0.5);
  var p = vec3f(0.0);
  var uv = vec2f(0.0);
  if (kind == 2u) {
    // A line that turns to face whoever sees it, so that it is never seen end on.
    let q = LINE_ENDS[i];
    let along = f.side.xyz - f.at.xyz;
    var across = cross(along, f.at.xyz + along * q.x - eye.at.xyz);
    if (dot(across, across) < 1e-9 * max(dot(along, along), 1e-9)) {
      across = cross(along, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(along.y) > 0.9 * length(along)));
    }
    p = f.at.xyz + along * q.x + normalize(across) * q.y * f.side.w;
    uv = vec2f(q.x, q.y);
  } else {
    // A disc on a surface, or something that faces the eye.
    let q = CORNERS[i];
    let n = normalize(select(f.way.xyz, f.at.xyz - eye.at.xyz, kind == 1u));
    let along = select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let r = normalize(cross(n, along));
    let u = cross(n, r);
    p = f.at.xyz + (r * q.x + u * q.y) * f.at.w;
    uv = q;
  }
  return FlatV(eye.view_proj * vec4f(p - eye.at.xyz, 1.0), uv, kind, f.tint);
}

// What lies under it keeps this much of its light: a shadow or a mark takes the rest away.
@fragment fn fs_dark(in: FlatV) -> @location(0) vec4f {
  let cover = (1.0 - smoothstep(0.45, 1.0, length(in.uv))) * in.tint.a;
  return vec4f(vec3f(1.0) - in.tint.rgb * cover, 1.0);
}

// What is added: a spark, a flash, the line of a shot.
@fragment fn fs_bright(in: FlatV) -> @location(0) vec4f {
  var fall = 0.0;
  if (in.kind == 2u) {
    let across = 1.0 - abs(in.uv.y);
    fall = across * across * (1.0 - in.uv.x * in.uv.x);
  } else {
    let near = 1.0 - smoothstep(0.0, 1.0, length(in.uv));
    fall = near * near;
  }
  return vec4f(in.tint.rgb * fall * in.tint.a, 0.0);
}
