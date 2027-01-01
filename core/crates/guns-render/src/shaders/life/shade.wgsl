// The shadow something throws on the ground: that of one or two boxes the size of its parts, traced for
// each pixel, so that it is sharp at the wheels and soft at its far end.

struct V {
  @builtin(position) clip: vec4f,
  // On the ground, in the thing's own axes.
  @location(0) at: vec3f,
  @location(1) @interpolate(flat) sun: vec3f,
  @location(2) @interpolate(flat) one: vec4f,
  @location(3) @interpolate(flat) one_more: vec4f,
  @location(4) @interpolate(flat) two: vec4f,
  @location(5) @interpolate(flat) two_more: vec4f,
  // What is left of the light in full shade.
  @location(6) @interpolate(flat) left: vec3f,
  // From the eye.
  @location(7) p: vec3f,
}

fn turned(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
fn unturned(q: vec4f, v: vec3f) -> vec3f { return v - 2.0 * cross(q.xyz, q.w * v - cross(q.xyz, v)); }

@vertex fn vs(
  @builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) turn: vec4f,
  @location(2) one: vec4f, @location(3) one_more: vec4f, @location(4) two: vec4f, @location(5) two_more: vec4f,
) -> V {
  if (one_more.w > 3.5) {
    // A short line between two road contacts. Overlap by the width
    // of the end feather so a curved path has no open seams.
    let uv = vec2f(f32(i & 1u), f32(i >> 1u))*2.-1.;
    let g = uv * (one.xz + vec2f(0.,0.035));
    let local = vec3f(g.x,0.,g.y);
    let p = at.xyz + turned(turn,local);
    var clip = frame.view_proj * vec4f(p,1.);
    let height = max(abs(unturned(turn,at.xyz).y),0.65);
    // Snow lies in swells that the wheel's point of contact knows nothing of: its rut is drawn over those as well.
    clip.z *= 1. + select(min(0.045,0.036/height),min(0.11,0.17/height),one_more.z > 1.5);
    let fade = 1. - smoothstep(24.,55.,length(at.xyz));
    var left = vec3f(1.);
    if (one_more.z > 1.5) {
      // A rut in snow has walls, and one of them stands in its own shade.
      let up = turned(turn,vec3f(0.,1.,0.));
      let sky = sky_light(up);
      let lit = sun_light(at.xyz+vec3f(0.,0.3,0.))*max(dot(up,frame.sun.xyz),0.);
      left = mix(vec3f(1.),sky/max(sky+lit,vec3f(1e-4)),smoothstep(-0.01,0.035,frame.sun.y));
    }
    return V(clip,local,unturned(turn,frame.sun.xyz),one,one_more,two,vec4f(fade,0.,0.,0.),left,p);
  }
  let sun = unturned(turn, frame.sun.xyz);
  let size = at.w;
  let tall = max(one.w + one.y, two.w + two.y) + select(select(0.,0.08,two_more.w < 0.), 0.66, two_more.w > 1.0);
  let rise = max(sun.y, 0.06);
  // From the side away from the sun to where the shadow of the top ends.
  let way = select(vec2f(0.0, 1.0), -sun.xz / max(length(sun.xz), 1e-4), length(sun.xz) > 1e-4);
  // Leave room for the diffuse skirt outside the hard contact patch.
  let coach = one_more.w > 0.5 && one_more.w < 1.5;
  let margin = select(select(select(0.60, 0.25, one_more.z > 0.0), 0.82, one_more.w > 2.5), 0.52, coach);
  let round = max(length(one.xz), length(two.xz) + abs(two_more.x - one_more.x)) + margin;
  // A grazing sun can send a jumping car's shadow a hundred metres
  // beyond its four probes. Keep the quad local to the sampled slope.
  let projected = min(tall * length(sun.xz) / rise, select(14.0,17.0,coach) * tall);
  let far = select(projected, min(projected, 20.), coach);
  let q = vec2f(f32(i & 1u), f32(i >> 1u) * 2.0 - 1.0);
  let middle = vec2f(0.0, one_more.x);
  let g = middle + way * (q.x * (far + 2.0 * round) - round) + vec2f(-way.y, way.x) * q.y * round;
  var lift = 0.02;
  // The compliant tyre follows the supported road and supplies its actual
  // contact point. Keep its shadow low and let the sidewall occlude it.
  if (one_more.w > 2.5) {
    lift = 0.025;
  } else if (one_more.w > 1.5) {
    // Paving is quantised in sixteenths of a metre. Give the soft patch
    // some thickness when viewed edge-on so the tread meets both sides
    // of a height step. Keep the overhead footprint and its centre fixed.
    let view = unturned(turn, at.xyz) / max(length(at.xyz), 0.001);
    let bevel = 0.25 * (1.0 - smoothstep(0.12, 0.42, abs(view.y)));
    lift = min(0.09, 0.034 / max(size, 0.001)) + bevel * dot(g, view.xz);
  }
  let local = vec3f(g.x, lift, g.y);
  let p = at.xyz + turned(turn, local * size);
  // A hair nearer than the ground it lies on.
  var clip = frame.view_proj * vec4f(p, 1.0);
  clip.z *= 1.0 + 0.0009 + 0.00002 * length(p);
  let up = turned(turn, vec3f(0.0, 1.0, 0.0));
  // The transparent paving can sit above the physical contact. It leaves
  // tyre depth behind, cutting a bright crescent out of a ground shadow.
  // Pull only the small contact decal forward in depth, never in screen
  // space. Limit the bias at grazing angles so it cannot cross the car.
  if (one_more.w > 1.5) {
    // Cover the half-step left by rounded paving heights. The loaded tyre
    // needs no extra allowance for the old difference in road profiles.
    let clearance = select(min(0.11, 0.29 * size), 0.023, one_more.w > 2.5);
    let view_height = max(abs(dot(at.xyz, up)), 0.55);
    clip.z *= 1.0 + min(0.16, clearance / view_height);
  }
  if (one_more.w <= 0.5 && one_more.z == 0.0) {
    // A car park or an apron is a sheet that lies up to seven centimetres over the ground something stands on.
    clip.z *= 1.0 + min(0.05, 0.075 / max(abs(dot(at.xyz, up)), 0.65));
  }
  if (coach) {
    // A bank can curve away from the four points of support. Leave room
    // for the road mesh between them without moving the shadow on screen.
    let height = max(abs(dot(at.xyz, up)), 0.55);
    // A wheel straddling a raised road and its verge tilts the fitted
    // plane into the soil beyond the axle. Reserve extra depth there
    // for the chase view, keeping distant bumpers and low views clear.
    let near = (1. - smoothstep(10., 16., length(at.xyz))) * smoothstep(1., 2., height);
    let crossfall = turned(turn, vec3f(1., 0., 0.)).y;
    let drop = clamp(-crossfall * g.x, 0., 0.24);
    let allowance = mix(0.024, 0.155, q.x) + near * drop;
    clip.z *= 1.0 + min(0.095, allowance / height);
  }
  let sky = road_light(up, frame.white.z);
  let lit = sun_light(at.xyz + vec3f(0.0, 0.3, 0.0)) * max(dot(up, frame.sun.xyz), 0.0);
  let clear = air_between(p).through;
  // With no direct sun there is no projected solar shadow. Keep the separate
  // contact below the chassis, without blacking out the car's own headlights.
  let direct = smoothstep(-0.01,0.035,frame.sun.y);
  let left = mix(vec3f(1.0), sky / max(sky + lit, vec3f(1e-4)), clear * direct);
  return V(clip, local, sun, one, one_more, two, two_more, left, p);
}

// What is left of the light where the thing hides the sun. Under a tree or beside a house most of the sun is gone already, and
// taking it away twice would leave a hole, bright blue at dusk.
fn still_lit(left: vec3f, p: vec3f) -> vec3f {
  let sun = 1. - street_shade(p);
  return left / max(left + sun * (1. - left), vec3f(1e-4));
}

// How much of the sun a box hides from g. `more`: how far forward its middle is, how solid it is, and whether it is a pole.
fn hidden(g: vec3f, sun: vec3f, box: vec4f, more: vec4f) -> f32 {
  let to = vec3f(0.0, box.w, more.x) - g;
  let s = select(sun, vec3f(1e-4), abs(sun) < vec3f(1e-4));
  let a = (to - box.xyz) / s;
  let b = (to + box.xyz) / s;
  let enter = max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z));
  let leave = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z));
  // A pole would be lost in an edge as soft as a car's, so its own is about what the sun makes it.
  let soft = 0.10 + select(0.05, 0.010, more.z > 0.0) * max(leave, 0.0);
  return smoothstep(-0.3 * soft, soft, leave - max(enter, 0.0)) * more.y;
}

// Project a rounded footprint along the sun. Test the two ground axes and
// the normal to the sweep, keeping the penumbra in metres even at grazing angles.
fn coach_shadow(g: vec2f, slope: vec2f, box: vec4f, more: vec4f) -> f32 {
  let offset = g - vec2f(0.0, more.x) + slope * (box.w - 0.02);
  let side = vec2f(-slope.y, slope.x) / max(length(slope), 0.0001);
  let radius = min(0.24, box.x * 0.43);
  let extent = box.xz - radius;
  let d = abs(offset) - extent - abs(slope) * box.y;
  let edge = abs(dot(side, offset)) - dot(abs(side), extent);
  let corner = length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0);
  let dist = max(corner, edge) - radius;
  let blur = 0.045 + box.w * (0.07 + 0.024 * min(length(slope), 6.0));
  return more.y * (1.0 - smoothstep(-blur, blur, dist));
}

// Distance to the projected length of a cage rail. Use a finite
// penumbra even when looking straight along the rail.
fn rail(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let v = b - a;
  let t = clamp(dot(p-a, v) / max(dot(v,v), 0.00001), 0., 1.);
  return 0.62 * (1. - smoothstep(0.012, 0.082, length(p-a-v*t)));
}

// Project the pickup's beltline and roof from driven::truck. The hull
// of their two rounded rectangles includes the sloping windscreen even
// with the sun along the doors. Work in the receiver frame so suspension
// movement does not drag the shadow's base across a bank.
fn pickup_cab(g: vec2f, slope: vec2f, lean: vec2f, cab: vec4f, more: vec4f) -> f32 {
  let p = g - vec2f(0.,more.x+0.05) + slope*(cab.w-0.02) - lean*1.5;
  let ray = lean-slope;
  let belt = vec2f(0.,0.14) - ray*0.36;
  let roof = vec2f(0.,-0.13) + ray*0.35;
  let radius = 0.145;
  let low = vec2f(0.90,0.88)-radius;
  let high = vec2f(0.71,0.54)-radius;
  let lo = min(belt-low,roof-high);
  let hi = max(belt+low,roof+high);
  let d = max(lo-p,p-hi);
  var dist = length(max(d,vec2f(0.))) + min(max(d.x,d.y),0.);
  // Each corresponding corner pair supplies a possible supporting edge.
  // Parallel or coincident corners add no constraint beyond the bounds.
  for (var i=0u; i<4u; i++) {
    let hand = vec2f(f32(i&1u),f32(i>>1u))*2.-1.;
    let span = roof-belt + hand*(high-low);
    let side = vec2f(-span.y,span.x)*inverseSqrt(max(dot(span,span),1e-7));
    let n = side*sign(dot(side,hand));
    let edge = max(dot(n,belt)+dot(abs(n),low), dot(n,roof)+dot(abs(n),high));
    dist = max(dist,dot(n,p)-edge);
  }
  let blur = 0.075 + 0.035*min(length(slope),6.);
  let shade = 1.-smoothstep(radius-blur,radius+blur,dist);
  // Project each mounting arm and the vertical extent of its mirror.
  var mirrors = 0.;
  for (var i=0u; i<2u; i++) {
    let h = 2.*f32(i)-1.;
    let arm = rail(p, vec2f(0.87*h,0.84)-ray*0.36, vec2f(1.16*h,0.79)-ray*0.235);
    let delta = p - vec2f(h*1.166,0.79) + ray*0.21;
    let t = clamp(dot(delta,ray)/max(dot(ray,ray),0.0001),-0.133,0.133);
    let cap = 0.86*(1.-smoothstep(0.046,0.152,length((delta-ray*t)*vec2f(0.81,1.27))));
    mirrors = max(mirrors,max(arm,cap));
  }
  return more.y*max(shade,mirrors);
}

// The short roof, open uprights and exposed tyres break the silhouette
// beyond the tub. Combine coverage before blending so overlap stays lit
// by the same skylight as the rest of the shadow.
fn jackrabbit(g: vec2f, slope: vec2f, lean: vec2f, height: f32) -> f32 {
  let ray = lean - slope;
  let p = g + slope * (height - 0.59 - 0.02);
  let roof = abs(p - (vec2f(0.,-0.39) + ray * 1.90)) - vec2f(0.51,0.21);
  var shade = 1. - smoothstep(-0.06,0.14,length(max(roof,vec2f(0.))) + min(max(roof.x,roof.y),0.));
  let brow = vec2f(0.,0.08) + ray * 1.82;
  shade = max(shade, rail(p,brow-vec2f(0.52,0.),brow+vec2f(0.52,0.)));
  for (var i=0; i<2; i++) {
    let h = f32(i)*2.-1.;
    let front = brow + vec2f(0.52*h,0.);
    let rear = vec2f(0.54*h,-0.62) + ray * 1.86;
    shade = max(shade, rail(p,front,rear));
    shade = max(shade, rail(p,front,vec2f(0.58*h,0.6)+ray*1.10));
    shade = max(shade, rail(p,rear,vec2f(0.46*h,-1.64)+ray*0.96));
    shade = max(shade, rail(p,rear,vec2f(0.64*h,-0.68)+ray*0.84));
  }
  // Project the two axles together. Shear each sidewall along the
  // sun before folding left and right, keeping long shadows continuous.
  let centre = g + slope*0.38;
  let dz = vec2f(centre.y) - vec2f(1.18,-1.26);
  let span = 1. + slope.y*slope.y;
  let along = dz * (inverseSqrt(span)/0.4);
  let dx = abs(vec2f(centre.x) - slope.x*slope.y*dz/span) - vec2f(0.87);
  let across = dx / (0.17 + 0.4*abs(slope.x)*inverseSqrt(span));
  let d2 = across*across + along*along;
  let wheel = 1. - smoothstep(0.78,1.12,sqrt(min(d2.x,d2.y)));
  return max(shade, wheel);
}

// How deep a wheel presses into loose snow, m, for the shade in the rut. (judgement)
const RUT = 0.075;

// A wheel's rut in snow: the wall on the sun's side shades the floor, the other one catches the light, and the edges crumble.
fn rut(in: V, pixel: vec2f) -> vec3f {
  let lateral = in.at.x/in.one.x;
  let soft = min(pixel.x/in.one.x,0.5);
  let place = frame.eye.xz+in.p.xz;
  let crumbs = sin(place.x*9.1+2.3*sin(place.y*6.7))*sin(place.y*8.3+2.1*sin(place.x*5.9))
    + 0.6*(1.-smoothstep(0.02,0.07,max(pixel.x,pixel.y)))*sin(place.x*37.+1.7*sin(place.y*29.))*sin(place.y*33.+1.9*sin(place.x*23.));
  let out = abs(lateral)+0.09*crumbs;
  let inside = 1.-smoothstep(0.64-0.5*soft,0.84+0.5*soft,out);
  let slope = in.sun.x/max(in.sun.y,0.10);
  let sunward = lateral*sign(slope)+0.05*crumbs;
  let belt = in.one_more.z > 2.5;
  let depth = select(RUT,in.two.z,belt);
  let reach = min(abs(slope)*depth/in.one.x,1.7);
  let shade = smoothstep(0.52-reach-soft,0.78-reach+soft,sunward)*inside*smoothstep(0.05,0.5,abs(slope));
  let bright = (1.-smoothstep(-0.74,-0.52,sunward))*(1.-smoothstep(0.86,1.,out))*min(0.10*abs(slope),0.26)*(1.-shade);
  // The blocks of the tread, pressed a little deeper, while a pixel is smaller than one.
  let rate = in.two.y;
  let clear = (1.-smoothstep(0.18,0.55,abs(rate)*pixel.y+soft))*smoothstep(1.,7.,abs(rate));
  let phase = in.two.x+rate*in.at.z+select(0.98,0.22,belt)*abs(lateral);
  let block = smoothstep(0.12,0.26,abs(fract(phase+0.5)-0.5))*smoothstep(0.02,0.10,abs(abs(lateral)-0.28));
  let floor = inside*(0.09+0.13*(block-0.5)*clear);
  return mix(vec3f(1.),in.left,0.82*shade)*(1.+bright)*(1.-floor*vec3f(1.,0.93,0.80));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let ground_pixel = fwidth(in.at.xz);
  if (in.one_more.w > 3.5) {
    // Multiply the road beneath the track, preserving stones and paint.
    let x = abs(in.at.x)/in.one.x;
    let end = 1.-smoothstep(in.one.z-0.035,in.one.z+0.035,abs(in.at.z));
    if (in.one_more.z > 1.5) {
      return vec4f(mix(vec3f(1.),rut(in,ground_pixel),end*in.two_more.x*in.one_more.y),1.);
    }
    let loose = in.one_more.z;
    let edge = 1.-smoothstep(mix(0.67,0.32,loose),1.,x);
    let ribs = 1.-0.36*(1.-smoothstep(0.01,0.16,abs(x-0.41)));
    var impression = edge*ribs;
    if (loose > 0.5) {
      // A rolling tyre stamps individual lugs. A locked tyre ploughs a
      // continuous furrow. Fade lugs before a pixel spans half a block.
      let rate = in.two.y;
      let sweep = in.two.z;
      // Offset the shoulder blocks from the centre rows. The recess
      // between them leaves a thin ribbon of uncompressed stones.
      let shoulder = smoothstep(0.35,0.48,x);
      let phase = in.two.x+rate*in.at.z+0.98*x-0.44*shoulder;
      let pixel = abs(rate)*ground_pixel.y+ground_pixel.x/in.one.x;
      let clarity = (1.-smoothstep(0.18,0.55,pixel))*smoothstep(1.,7.,abs(rate))*(1.-abs(sweep));
      let groove = 1.-smoothstep(0.09,0.22,abs(fract(phase+0.5)-0.5));
      let channel = smoothstep(0.017,0.092,abs(x-0.41));
      let block = (1.-groove)*channel*(1.-smoothstep(0.71,0.96,x));
      // Loose gravel already varies strongly over the width of a lug.
      // Keep a crisp compressed face at walking distance, bounded even
      // at peak wheel load. The coarse pass stays unchanged at speed.
      let pressed = mix(edge*ribs,0.08*edge+1.56*block,clarity);
      let lateral = in.at.x/in.one.x;
      let bank = 1.-smoothstep(0.045,0.21,abs(lateral-sign(sweep)*0.79));
      let scraped = 1.-smoothstep(0.48,0.96,x);
      impression = mix(pressed,scraped*0.91+0.48*bank,abs(sweep));
    }
    let depth = end * impression * in.two_more.x * in.one_more.y;
    return vec4f(vec3f(1.) - depth*mix(vec3f(1.),vec3f(0.84,0.95,1.),loose),1.);
  }
  if (in.one_more.w > 1.5) {
    let d = length(in.at.xz / in.one.xz);
    let contact = (1.0 - smoothstep(0.57, 1.0, d)) * in.one_more.y;
    // The tyre also blocks sky beyond the footprint. Work in wheel
    // radii and fade with load so an inside wheel can lift cleanly.
    let offset = in.at.xz / vec2f(1.05,1.43);
    let skirt = 1.0 - smoothstep(0.04,1.0,dot(offset,offset));
    let ambient = select(0.,0.53 * skirt * in.one_more.y,in.one_more.w > 2.5);
    return vec4f(vec3f((1.0 - 0.94 * contact) * (1.0 - ambient)), 1.0);
  }
  if (in.one_more.w > 0.5) {
    let slope = in.sun.xz / max(in.sun.y, 0.06);
    let body = coach_shadow(in.at.xz, slope, in.one, in.one_more);
    var cab = coach_shadow(in.at.xz, slope, in.two, in.two_more);
    if (in.two_more.w < 0.) {
      let lean = vec2f(in.one_more.z, in.two_more.z);
      cab = mix(cab, pickup_cab(in.at.xz,slope,lean,in.two,in.two_more), -in.two_more.w);
    } else if (in.two_more.w > 1.0) {
      let lean = vec2f(in.one_more.z, in.two_more.z);
      cab = max(cab, (in.two_more.w - 1.) * jackrabbit(in.at.xz, slope, lean, in.one.w));
    }
    // Approximate the sky blocked by the underbody as two crossing
    // strips. Each strip spans half the difference of the sines of the
    // angles to its edges. A lifted axle softens the footprint, while
    // the small RC chassis casts a correspondingly small contact patch.
    let offset = abs(in.at.xz - vec2f(0.,in.one_more.x));
    let gap = max(0.06 * in.one.x, in.one.w - in.one.y);
    let ends = vec4f(in.one.xz - offset, in.one.xz + offset);
    let rays = ends * inverseSqrt(ends * ends + vec4f(gap * gap));
    let span = 0.5 * (rays.xy + rays.zw);
    // Fade the tails inside the vertex pass's half-metre guard band.
    let outside = max(offset - in.one.xz, vec2f(0.));
    let skirt = 1. - smoothstep(0.18,0.51,length(outside));
    let occlusion = 0.86 * span.x * span.y * skirt;
    let confidence = saturate((in.one_more.w - 0.625) / 0.375);
    let reach = 1. - smoothstep(12.,20.,length(in.at.xz-vec2f(0.,in.one_more.x)));
    let shadow = mix(vec3f(1.), still_lit(in.left, in.p), max(body, cab) * reach) * (1. - occlusion);
    return vec4f(mix(vec3f(1.),shadow,confidence), 1.);
  }
  let a = hidden(in.at, in.sun, in.one, in.one_more);
  let b = hidden(in.at, in.sun, in.two, in.two_more);
  // Diffuse sky is occluded under a chassis even on the sunlit side.
  // As for a car above: how much of the sky the floor hides, by its size and by how high it is.
  let offset = abs(in.at.xz - vec2f(0.0, in.one_more.x));
  let gap = max(0.10 * in.one.x, in.one.w - in.one.y);
  let ends = vec4f(in.one.xz - offset, in.one.xz + offset);
  let rays = ends * inverseSqrt(ends * ends + vec4f(gap * gap));
  let span = max(0.5 * (rays.xy + rays.zw), vec2f(0.0));
  let skirt = 1.0 - smoothstep(0.05, 0.58, length(max(offset - in.one.xz, vec2f(0.0))));
  let occlusion = select(0.0, 0.84 * span.x * span.y * skirt, in.one_more.z == 0.0) * in.one_more.y;
  return vec4f(mix(vec3f(1.0), still_lit(in.left, in.p), max(a, b)) * (1.0-occlusion), 1.0);
}
