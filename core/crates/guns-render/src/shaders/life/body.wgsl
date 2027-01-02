// Vehicles, birds, animals and people, lit as everything else on the land is.

override RICH: bool = false;
override ULTRA: bool = false;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  @location(2) color: vec4f,
  @location(3) sun: vec3f,
  @location(4) @interpolate(flat) stuff: u32,
  @location(5) @interpolate(flat) lamps: f32,
  @location(6) local: vec3f,
  @location(7) @interpolate(flat) cutout: f32,
}

const PAINT = 0u;
const DULL = 1u;
const GLASS = 2u;
const LAMP = 3u;
const TAIL_LAMP = 4u;
const FEATHER = 5u;
const INSIDE = 6u;
const TUBE = 7u;
const SHELL = 8u;
const ENAMEL = 9u;
const CLEARCOAT = 10u;
const BRUSHED = 11u;
const STOP_LENS = 12u;
const REVERSE_LENS = 13u;
const AMBER_LENS = 14u;
const TREAD = 15u;
const BACKUP_LAMP = 16u;
const STOP_STRIP = 17u;
const RUNNING_STRIP = 18u;
const HEAD_LENS = 19u;
const SPOT_LENS = 20u;
const STAGE_PANEL = 21u;
const SILVERED = 22u;
const SUEDE = 23u;
const FASCIA = 24u;
const DIAL = 25u;
const ROTOR_FACE = 26u;
const FORGING = 27u;
const STONE_GUARD = 28u;
const SPOKE = 29u;
const GAUNTLET = 30u;
const CUFF = 31u;
const DOOR_PAD = 32u;
const LOUVRE = 33u;
const BEZEL = 34u;
const BANNER = 35u;
const ARCH_FABRIC = 36u;
const CHEQUERS = 37u;
const CREEK = 38u;
const SHINGLE = 39u;
const MUD = 40u;
const PUDDLE = 41u;
const DRIFTWOOD = 42u;

@vertex fn vs(@location(0) corner: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f, @location(3) pivot: vec3f, @location(4) joint: vec4u, one: One) -> V {
  let placed = posed(corner, normal.xyz, pivot, joint, one, 0.0);
  var p = placed.p;
  p.y -= fallen(p.xz);
  var dye = one.tint.rgb * one.tint.rgb;
  // Street knitwear shares the coat dye, lightened with cream yarn.
  if (joint.x == 23u && joint.z == 1u) { dye = mix(dye,vec3f(0.85,0.76,0.63),0.22); }
  let own = color.rgb * color.rgb * mix(vec3f(1.0), dye, f32(joint.y) / 255.0);
  var clip = frame.view_proj * vec4f(p, 1.0);
  // What lies on the ground is a hair nearer than the ground.
  if (joint.x == 11u) { clip.z *= 1.0 + 0.0012 + 0.00003 * length(p); }
  if (one.tint.w < 0.) {
    return V(clip,p,placed.n,vec4f(own,color.a),vec3f(0.),255u,-one.tint.w,corner,0.);
  }
  let material = u32(normal.w * 127.0 + 0.5);
  let braking = smoothstep(0.01, 0.18, -one.pose.z);
  let stop = select(0.0, braking, material == TAIL_LAMP || material == STOP_LENS);
  // The near shell carries dim running lights beneath the brighter brake signal.
  let a = frame.headlights[0];
  let b = frame.headlights[1];
  let local = (a.w > 0.0 && distance(one.at.xyz, a.xyz) < 1.3) ||
              (b.w > 0.0 && distance(one.at.xyz, b.xyz) < 1.3);
  let running = select(0.0, driving_dark() * 0.16, local && (material == LAMP || material == HEAD_LENS || material == SPOT_LENS || material == TAIL_LAMP || material == STOP_LENS || material == RUNNING_STRIP));
  let rear = select(max(one.pose.w,running) + stop * 2.6, braking, material == STOP_STRIP || material == GLASS);
  let signal = select(rear, one.pose.x, material == REVERSE_LENS || material == BACKUP_LAMP || material == ROTOR_FACE || (material == GLASS && one.pose.x < -1.));
  // A fixed window can use its pivot for sheet UV and a pane number.
  let oval = material == SILVERED && pivot.z == -1.;
  var coords = select(corner,pivot,joint.x == 0u && (material == GLASS || oval || (material == FASCIA && pivot.z > 0.)));
  // Keep the grain of the snow fixed to the street as a strip splits under the blade.
  if (joint.x == 25u) { coords = vec3f(p.x+(frame.eye.x+36500.),-10.-one.pose.y+0.045*(1.-corner.y),p.z+(frame.eye.z+24750.)); }
  let finish = select(signal, one.tint.w, (material == CLEARCOAT || material == STAGE_PANEL) && signal >= 0.);
  // Shell has no lamps. Reuse the flat channel for the sleeve joint so
  // tape can't spill across the chest when the arms swing in front of it.
  let sleeve = select(0.,1.,joint.x == 14u || joint.x == 15u);
  // A chase camera looks almost straight into the towing mirrors. Aim their
  // reflected field down the lane, in cab axes, even when the truck turns.
  var direction = placed.n;
  if (material == SILVERED && !oval && abs(corner.x) > 1.05) {
    let high = corner.y>2.;
    let centre = select(vec2f(1.166,1.29),vec2f(1.34,2.27),high);
    let extent = select(vec2f(0.089,0.119),vec2f(0.103,0.212),high);
    let uv = (corner.xy-centre*vec2f(sign(corner.x),1.))/extent;
    direction = turned(one.turn,vec3f(0.33*uv.x-0.12*sign(corner.x),0.42*uv.y-0.12,-1.));
  }
  return V(clip, p, direction, vec4f(own, color.a), sun_light(p), material, select(finish,sleeve,material == SHELL), coords, max(0.,-one.moved.w));
}

// Front elevation in metres, matching driven/seven.rs. Fold the two
// halves together and filter the small fittings over the reflected pixel.
fn reflected_seven(x: f32, y: f32, px: f32, base: vec3f, light: vec3f, sky: vec3f) -> vec4f {
  let blue = vec3f(0.009,0.053,0.199)*light;
  let red = vec3f(0.87,0.082,0.019)*light;
  let dark = vec3f(0.013,0.017,0.024)*sky;
  let panel = 1.-smoothstep(0.48-px,0.48+px,y);
  var paint = mix(base,blue,panel);
  let bonnet = smoothstep(0.71-px,0.71+px,y);
  let stripe = 1.-smoothstep(0.323-px,0.323+px,x);
  let border = 1.-smoothstep(0.369-px,0.369+px,x);
  paint = mix(paint,blue,bonnet*stripe) + (red-base)*bonnet*(border-stripe);
  let ducts = max(min(x-0.52,0.72-x),0.425-x);
  let air = smoothstep(-px,px,min(ducts,0.085-abs(y-0.38)));
  let grille = smoothstep(-px,px,0.078-abs(y-0.598));
  paint = mix(paint,dark,max(air,grille));
  let spot = length(vec2f(min(abs(x-0.104),abs(x-0.302)),y-0.598));
  let head = max(abs(x-0.54)-0.13,abs(y-0.598)-0.066);
  // Beyond the point where a pixel can distinguish adjacent spots,
  // integrate the four discs over the centre of the grille. Their
  // combined area divided by the 0.8 m row width is 0.049 m.
  let lamps = 1.-smoothstep(-px,px,min(spot-0.056,head));
  let row = saturate(0.5+(0.40-x)/(2.*px))*saturate((px+0.025-abs(y-0.598))/(2.*px));
  let average = row*min(1.,0.049/px);
  let lens = mix(lamps,max(average,1.-smoothstep(-px,px,head)),smoothstep(0.058,0.108,px));
  let amber = 1.-smoothstep(-px,px,max(abs(x-0.715)-0.038,abs(y-0.598)-0.066));
  paint = mix(paint,light*vec3f(0.94,0.29,0.018),amber);
  let glass = sky*vec3f(0.65,0.73,0.82)*(0.65+0.67*smoothstep(0.55,0.64,y));
  return vec4f(mix(paint,glass,lens),lens);
}

// A short ray into the traffic around the driver. Test in each car's
// frame so a reflection slides over the panels as either vehicle moves.
fn passing_car(p: vec3f, ray: vec3f, behind: vec3f, sun: vec3f, blur: f32, mirror: bool) -> vec3f {
  var best = 20.0;
  var result = behind;
  var contact = 0.;
  let up = sky_light(vec3f(0.,1.,0.));
  for (var i = 0u; i < u32(road_view.header.y); i++) {
    let car = road_view.cars[i];
    let delta = car.centre.xyz - p;
    let along = dot(delta,ray);
    let radius = length(car.extent.xyz);
    if (along < 0.0 || dot(delta,delta)-along*along > radius*radius) { continue; }
    let start = turned(car.inverse, -delta);
    let dir = turned(car.inverse, ray);
    let box = car.extent.xz;
    // A mirror sees underneath a bumper. Catch the shadow on the
    // tyre plane even when the ray misses the metal entirely.
    if (mirror && dir.y < -0.01 && start.y > 0.) {
      let floor_at = start.xz-dir.xz*(start.y/dir.y);
      let under = abs(floor_at)/box;
      let shade = 1.-smoothstep(0.76,1.26,max(under.x,under.y));
      contact = max(contact,shade*car.paint.a);
    }
    let safe = select(vec2f(-1.),vec2f(1.),dir.xz>=vec2f(0.))*max(abs(dir.xz),vec2f(0.0001));
    let a = (-box-start.xz)/safe;
    let b = (box-start.xz)/safe;
    let enter = min(a,b);
    let leave = max(a,b);
    var t = max(enter.x,enter.y);
    // Inside the box is the reflecting car itself. Never mirror it.
    if (t <= 0.08 || t >= best || t > min(leave.x,leave.y)) { continue; }
    var hit = (start+t*dir)/car.extent.xyz;
    var side = enter.x > enter.y;
    // Above the belt line, clip against both sloping screens. A ray
    // pointing down can hit the bonnet before reaching the glass.
    if (mirror && hit.y > 0.56) {
      let step = dir/car.extent.xyz;
      let slope = vec2f(step.y+step.z,step.y-step.z);
      let gap = hit.y-1.24+vec2f(hit.z+0.11,-hit.z-0.11);
      let entry = max(gap,vec2f(0.))/max(-slope,vec2f(0.00001));
      let flank = (abs(hit.x)+0.46*(hit.y-0.56)-1.)/max(-sign(hit.x)*step.x-0.46*step.y,0.00001);
      let screen = max(entry.x,entry.y);
      let advance = min(max(screen,flank),(hit.y-0.56)/max(-step.y,0.00001));
      side = flank > screen;
      t += advance;
      if (t >= best || t > min(leave.x,leave.y)) { continue; }
      hit += advance*step;
      if (abs(hit.x)+0.46*(hit.y-0.56)>1.001 || (abs(hit.z+0.11)+hit.y>1.241 && hit.y>0.561)) { continue; }
    }
    let z = abs(hit.z+0.11);
    let cabin = 1.0-smoothstep(0.30,0.70,z);
    var roof = 0.62+0.38*cabin-0.10*smoothstep(0.80,1.0,abs(hit.z));
    if (mirror) { roof = select(1.,0.59,z > 0.681); }

    let edge = select(abs(hit.x),abs(hit.z),side);
    let soft = clamp(blur*t*0.42,0.018,0.19);
    let wheel = select(1.0,length(vec2f((abs(hit.z)-0.614)*1.53,hit.y-0.222)),side);
    var mask = (1.0-smoothstep(roof-soft,roof+soft,hit.y)) *
        smoothstep(0.095-soft,0.15+soft,hit.y) * (1.0-smoothstep(1.0-soft,1.0,edge));
    if (mirror) {
      // Test the tyres at their axle, not at the bumper. Looking
      // obliquely across the nose must not grow two extra wheels.
      let axle = (start+dir*((sign(start.z)*0.614*box.y-start.z) /
        (select(-1.,1.,dir.z>=0.)*max(abs(dir.z),0.0001)))) / car.extent.xyz;
      let front = (1.-smoothstep(0.10,0.15,abs(abs(axle.x)-0.81)))
        * smoothstep(-0.01,0.035,axle.y)*(1.-smoothstep(0.41,0.46,axle.y));
      let tyre = select(front,1.-smoothstep(0.20,0.24,wheel),side);
      let base = 0.155+0.05*smoothstep(0.76,1.,edge);
      mask = (1.-smoothstep(roof-soft,roof+soft,hit.y)) * (1.-smoothstep(1.-soft,1.,edge))
        * max(tyre,smoothstep(base-soft*0.5,base+soft*0.5,hit.y));
    }
    if (mask <= 0.) { continue; }
    let light = turned(car.inverse,frame.sun.xyz);
    let facing = select(light.z*sign(hit.z),light.x*sign(hit.x),side);
    let illumination = up*0.82 + sun*max(0.,facing);
    var window = smoothstep(0.59-soft,0.66+soft,hit.y) * (1.-smoothstep(roof-0.08,roof,hit.y))
        * smoothstep(0.018,0.065,abs(hit.z+0.18));
    if (mirror && !side) {
      window = smoothstep(0.56,0.64,hit.y)*(1.-smoothstep(0.90,0.98,hit.y))
        * (1.-smoothstep(0.77,0.92,edge+0.22*(hit.y-0.56)));
    }
    let body = car.paint.rgb * illumination * (0.6+0.4*smoothstep(0.16,0.61,hit.y));
    var shade = mix(body,up*vec3f(0.073,0.11,0.15),window);
    shade = mix(up*mix(0.021,0.19,1.-smoothstep(0.10,0.15,wheel)),shade,smoothstep(0.20,0.25,wheel));
    if (mirror) {
      shade = mix(up*0.013,shade,smoothstep(0.16,0.235,hit.y));
      shade *= 1.-0.28*smoothstep(0.78,1.,edge);
    }
    var lamp = 1.-smoothstep(0.085,0.13+soft,length(vec2f((abs(hit.x)-0.71)*0.52,hit.y-0.45)));
    if (!side) {
      if (mirror && road_view.rally[i] != 0u && hit.z > 0. && hit.y <= 0.561) {
        let face = reflected_seven(edge*0.88,hit.y*1.44,clamp(max(blur*0.5,select(0.010,0.005,RICH))*t,0.012,0.14),
            body,illumination,up);
        shade = mix(up*0.013,face.rgb,smoothstep(0.14,0.18,hit.y));
        lamp = face.a;
      } else if (mirror) {
        let intake = 1.-smoothstep(0.074,0.11,max(edge*0.145,abs(hit.y-0.31)));
        lamp = 1.-smoothstep(0.032,0.069,max(abs(edge-0.7)*0.23,abs(hit.y-0.455-0.08*(edge-0.7))));
        // Reflected sky at the top of the screen, dash shadow below,
        // paired seats and a stamped ridge along either side of the hood.
        let seats = 1.-smoothstep(0.11,0.21,length(vec2f(edge-0.39,hit.y-0.64)));
        let glass = vec3f(0.18,0.30,0.41)*smoothstep(0.56,0.93,hit.y)*(1.-0.85*seats);
        let crease = 1.-smoothstep(0.,0.065+soft,abs(edge-0.61+0.5*(hit.y-0.5)));
        shade += up*(glass*window+vec3f(0.21*crease*smoothstep(0.42,0.53,hit.y)*(1.-window)));
        shade = mix(shade,up*0.032,intake);
        let plate = 1.-smoothstep(0.03,0.05,max(edge*0.17,abs(hit.y-0.33)));
        shade = mix(shade,up*0.72,max(lamp,plate));
        shade += up*(0.25*window*smoothstep(0.6,0.95,hit.y)+0.08*(1.-smoothstep(0.,0.04,abs(hit.y-0.55))));
      }
      shade += lamp*select(vec3f(1.3,0.02,0.01)*(car.extent.w+0.2*car.centre.w),vec3f(7.,6.5,5.4)*car.centre.w,hit.z>0.);
    }
    best = t;
    result = mix(behind,shade,mask*car.paint.a*(1.-smoothstep(12.,20.,t)));
  }
  return result * (1.-select(0.,contact*0.65,best == 20.));
}

// Parallax from the panel or mirror itself. Intersect only the fronts
// selected for this driver, then shade the closest finite wall once.
fn street_return(p: vec3f, ray: vec3f, behind: vec3f, sun: vec3f, blur: f32) -> vec3f {
  if (road_view.header.w < 1. || dot(p,p) >= 529. || ray.y < -0.55) { return behind; }
  var nearest = 125.;
  var hit = vec2f(0.);
  var wall: Front;
  var coverage = 0.;
  for (var i=0u; i<u32(road_view.header.w); i++) {
    let w = road_view.walls[i];
    let facing = -dot(ray.xz,w.face.xy);
    if (facing < 0.015) { continue; }
    let offset = p-w.centre.xyz;
    let t = dot(offset.xz,w.face.xy)/facing;
    if (t <= 0. || t >= nearest) { continue; }
    let q = offset+t*ray;
    let uv = vec2f(dot(q.xz,vec2f(w.face.y,-w.face.x)),q.y);
    let edge = min(w.centre.w-abs(uv.x),min(uv.y,w.face.z-uv.y));
    let soft = max(0.055,blur*t);
    if (edge < -soft) { continue; }
    coverage = smoothstep(-soft,soft,edge);
    nearest = t;
    wall = w;
    hit = uv;
  }
  if (coverage <= 0.) { return behind; }
  let light = max(0.,dot(wall.face.xy,frame.sun.xz));
  let sky = sky_light(vec3f(wall.face.x,0.,wall.face.y));
  let glass = wall.face.w < 0.;
  let stone = select(vec3f(0.32,0.29,0.25),vec3f(0.11,0.16,0.22),glass);
  let pane = sky*vec3f(0.14,0.22,0.31) + sun*light*0.025;
  let grid = abs(fract(hit/vec2f(2.8,3.5))-0.5);
  let detail = 1.-smoothstep(0.22,1.48,blur*nearest);
  let window = 1.-smoothstep(0.29,0.43,max(grid.x,grid.y));
  let facade = mix(stone*(sky+sun*light),pane,mix(0.51,window,detail));
  let fade = (1.-smoothstep(14.,23.,length(p)))*(1.-smoothstep(88.,125.,nearest));
  return mix(behind,facade,coverage*fade*abs(wall.face.w));
}

fn roadside(ray: vec3f, sky: vec3f, blur: f32, distance: f32, mirror: bool) -> vec3f {
  let up = sky_light(vec3f(0.0, 1.0, 0.0));
  let white = frame.white.z;
  let ground = mix(mix(ambient[9].rgb, up * vec3f(0.053,0.064,0.082), 0.56 + 0.38 * frame.road.x), up * vec3f(0.80,0.84,0.90), 0.85 * white);
  var ridge = 0.045;
  var shoulder = 0.;
  var trees = vec2f(0.0);
  if (road_view.header.x > 0.0 && distance < 23.0 && abs(ray.y) < 0.9999) {
    let f = atan2(ray.x, ray.z) * 40.743665 + 256.0;
    let i = u32(f);
    // Smooth over three bearings: hills have no steps in them.
    let part = fract(f);
    let line = mix(road_view.skyline[i & 255u], road_view.skyline[(i + 1u) & 255u], 0.25 + 0.5 * part) * 0.5
      + mix(road_view.skyline[(i + 255u) & 255u], road_view.skyline[(i + 2u) & 255u], part) * 0.5;
    let near = 1.0 - smoothstep(14.0, 23.0, distance);
    ridge = mix(ridge, max(line.x,0.), near);
    shoulder = line.w;
    trees = vec2f(line.y * near, line.z);
  }
  if (mirror && road_view.header.x > 0. && abs(ray.y) < 0.9999) {
    // The distant range rises behind a nearer shoulder. Do not grow a
    // forest to the horizon in bins that have no tree at all.
    let soft = max(0.003,blur*0.76);
    let f = atan2(ray.x,ray.z)*10.185916+64.;
    let i = u32(f);
    let band = mix(road_view.snow_line[i&63u],road_view.snow_line[(i+1u)&63u],fract(f));
    // Sample in world directions, continuous across north. Fade detail
    // before a reflected pixel covers several branches.
    let folds = grit(ray.xz*23.+ray.y*vec2f(13.,5.));
    var needles = 0.;
    if (RICH) { needles = (grit(ray.xz*87.+ray.y*vec2f(65.,-42.))-0.5)*(1.-smoothstep(0.009,0.033,blur)); }
    let breakup = 0.044*(folds-0.5)+0.021*needles;
    let haze = 1.-smoothstep(0.,0.23,ridge-ray.y);
    let light = up+driving_dark()*vec3f(0.048,0.075,0.14);
    let snow = smoothstep(band.xy-0.025,band.xy+0.025,vec2f(ray.y+breakup));
    let stone = mix(vec3f(0.14,0.149,0.17),vec3f(0.38,0.44,0.52),haze);
    let ice = vec3f(0.78,0.87,0.99)*(0.65+0.67*folds+0.14*needles);
    let peaks = light*mix(stone*(0.72+0.54*folds),ice,max(snow.x,white*smoothstep(0.30,0.62,folds)));
    let range = mix(peaks,sky,smoothstep(ridge-soft,ridge+soft,ray.y));
    let heath = mix(vec3f(0.101,0.168,0.055),vec3f(0.364,0.182,0.042),band.z);
    let slope = mix(heath*(0.61+0.78*folds+0.22*needles),ice,max(max(snow.y,band.w),0.88*white));
    let hill = mix(light*slope,range,smoothstep(shoulder-soft,shoulder+soft,ray.y));
    let tint = mix(vec3f(0.032,0.081,0.053),vec3f(0.47,0.19,0.019),saturate(trees.y));
    let leaf = tint*(0.55+folds+0.56*needles+0.48*smoothstep(0.,0.3,ray.y));
    let forest = light*mix(leaf,ice,max(band.w,white)*0.38);
    let crown = smoothstep(0.,soft,trees.x)*smoothstep(-soft,soft,trees.x+0.035*needles-ray.y);
    let valley = mix(hill,forest,crown);
    let verge = mix(ground,light*slope,0.78);
    return mix(verge,valley,smoothstep(-0.19,-0.014,ray.y));
  }
  let hills = mix(up * vec3f(0.095,0.148,0.173), sky, 0.12);
  let leaves = up * mix(vec3f(0.033,0.068,0.058), vec3f(0.24,0.104,0.021), clamp(trees.y,0.0,1.0));
  let view = mix(hills, sky, smoothstep(ridge-blur, ridge+blur, ray.y));
  let woods = mix(view, leaves, smoothstep(-blur, blur, trees.x-ray.y));
  return mix(ground, woods, smoothstep(-0.16,0.015,ray.y));
}

// Signed distance to the nearest cell edge on each axis. Average toward
// equal black and white as one pixel grows wider than a check.
fn stage_checks(xy: vec2f, pixel: vec2f) -> f32 {
  let cells = vec2f(26./8.2, 2./0.56);
  let uv = (xy-vec2f(-4.1,3.5))*cells;
  let span = max(vec2f(0.001),pixel*cells);
  let wave = abs(fract(uv*0.5+0.25)*2.-1.)-0.5;
  let sign = clamp(2.*wave/span,vec2f(-1.),vec2f(1.));
  let detail = 1.-smoothstep(0.7,1.65,max(span.x,span.y));
  return 0.5-0.5*sign.x*sign.y*detail;
}

// Dye in unstretched cloth coordinates. The mirror intersects the same
// print from the back, including the dark reinforced head and tack.
fn flag_print(x: f32, y: f32, px: f32, dye: vec3f) -> vec3f {
  let d = abs(y-2.54);
  let arm = min(d,abs(d-0.92));
  let inside = min(min(x-0.07,0.84-x),min(0.61*(x-0.07)-arm,arm-0.49*(x-0.39)));
  let mark = smoothstep(-0.55*px,0.55*px,inside)*(1.-smoothstep(1.38,1.38+px,d));
  let print = mix(mark,0.21,smoothstep(0.14,0.45,px));
  let end = min(y-0.65-0.448*x,4.8-y-max(0.236*x,1.545*x-0.943));
  let hem = min(min(x,1.05-x),end);
  let navy = vec3f(0.009,0.025,0.044);
  let paper = vec3f(0.72,0.71,0.65);
  let field = mix(dye*0.49,dye,smoothstep(0.,0.62,x));
  let reinforcement = 1.-smoothstep(0.32-0.5*px,0.32+0.5*px,end);
  var ink = mix(field,navy,reinforcement);
  ink = mix(ink,paper,stage_stripe(end-0.23,0.046,px));
  ink = mix(ink,paper,print);
  let trim = 1.-smoothstep(0.04-0.5*px,0.04+0.5*px,hem);
  return mix(ink,navy,trim*(1.-smoothstep(0.08,0.32,px)));
}

// Trace the backs of the rally arch and flag cloth in the mirror only.
// Dimensions follow stage_arch and stage_flag. Average checks and chevrons
// once their period falls below a pair of reflected pixels.
fn race_return(p: vec3f, ray: vec3f, behind: vec3f, sun: vec3f, blur: f32) -> vec3f {
  var result = behind;
  var closest = 82.;
  for (var i = 0u; i < 7u; i++) {
    let m = road_view.markers[i];
    if (m.foot.w == 0.) { break; }
    let n = m.axis.xy;
    let facing = dot(ray.xz,n);
    if (abs(facing) < 0.04) { continue; }
    let start = p-m.foot.xyz;
    let t = -dot(start.xz,n)/facing;
    if (t <= 0. || t >= closest) { continue; }
    let q = (start+t*ray)/m.foot.w;
    let x = dot(q.xz,vec2f(n.y,-n.x));
    let y = q.y;
    let pixel = max(0.016,t*blur/m.foot.w);
    var dye = m.tint.rgb;
    var edge = 0.;
    if (m.axis.z > 0.) {
      // Rounded shoulders, weighted sleeves and the suspended board.
      let corner = max(vec2f(abs(x)-4.15,y-3.45),vec2f(0.));
      let tube = 0.42-abs(length(corner)-1.05);
      let board = min(4.1-abs(x),0.28-abs(y-3.78));
      edge = min(y,max(tube,board));
      if (board > tube) {
        let white = stage_checks(vec2f(x,y),vec2f(pixel));
        dye = vec3f(0.02+0.82*white);
      } else {
        dye *= 0.58+0.68*smoothstep(0.,0.39,tube);
        if (y < 0.82) { dye = vec3f(0.021); }
      }
    } else {
      let cloth = min(min(x,1.05-x),min(y-0.65-0.45*x,4.8-y-max(0.23*x,1.55*x-0.95)));
      edge = max(cloth,min(0.052-abs(x),min(y,4.8-y)));
      dye = flag_print(x,y,pixel,dye);
      if (x < 0.03) { dye = vec3f(0.018); }
    }
    let cover = saturate(0.5+edge/pixel)*m.axis.w;
    if (cover <= 0.) { continue; }
    let normal = vec3f(n.x,0.,n.y)*-sign(facing);
    let lit = sky_light(normal)+sun*(0.22+0.78*max(0.,dot(normal,frame.sun.xyz)));
    result = mix(behind,dye*lit,cover);
    closest = t;
  }
  return result;
}

// The mirror covers only a few dozen pixels from the seat. Intersect
// the actual road cuts, then filter paint and wheel paths to that scale.
fn mirror_road(p: vec3f, ray: vec3f, behind: vec3f, sun: vec3f, blur: f32) -> vec3f {
  var best = 80.;
  var hit = vec3f(0.);
  var index = 0u;
  for (var i = 0u; i < u32(road_view.header.z); i++) {
    let bed = road_view.beds[i];
    let n = bed.plane.xyz;
    let down = -dot(n,ray);
    if (down < 0.012) { continue; }
    let origin = p-bed.start.xyz;
    let t = dot(n,origin)/down;
    if (t <= 0. || t >= min(best,52.)) { continue; }
    let q = origin.xz + ray.xz*t;
    let along = dot(q,bed.axis.xy);
    let x = dot(q,vec2f(bed.axis.y,-bed.axis.x));
    let end = max(0.,max(-along,along-bed.axis.z));
    let beyond = max(0.,abs(x)-bed.start.w);
    // Prefer actual pavement to a neighbouring verge or the overlap
    // that closes the outside of a bend.
    if (end > 0.2+0.27*abs(x) || beyond > 2.4) { continue; }
    let score = t+9.*end+12.*beyond;
    if (score < best) {
      best = score;
      index = i;
      hit = vec3f(x,along,t);
    }
  }
  if (hit.z == 0.) { return behind; }
  let bed = road_view.beds[index];
  let n = bed.plane.xyz;
  let w = bed.start.w;
  let pixel = clamp(hit.z*blur,0.045,1.);
  let lanes = max(abs(bed.plane.w),1.);
  let spacing = clamp((2.*w-0.5)/lanes,0.1,3.65);
  let lane = hit.x/spacing+0.5*lanes;
  let tyre = abs(fract(lane)-0.5)*spacing;
  var track = 1.-smoothstep(0.12,0.45+pixel,abs(tyre-0.79));
  let loose = bed.axis.w < 0.;
  if (loose) { track = gravel_coverage(w,hit.x,pixel); }
  var color = select(vec3f(0.068,0.071,0.079),vec3f(0.25,0.182,0.119),loose);
  // Anchor gravel and patches to the world. Suppress small stones as
  // the reflected pixel spans more of the road near the vanishing point.
  let pos = frame.eye.xz + (p.xz + hit.z*ray.xz);
  let patches = grit(pos*0.64)-0.5;
  var stones = 0.;
  if (RICH) { stones = (grit(pos*3.8)-0.5)*(1.-smoothstep(0.055,0.26,pixel)); }
  color *= 1.+select(0.15,0.41,loose)*patches+0.34*stones;
  color *= 1.-track*select(0.16,0.39,loose);
  // A ploughed road keeps a grey film of snow, worn away where the wheels run.
  let white = frame.white.z;
  color = mix(color,vec3f(0.47,0.49,0.52),white*saturate(0.60-0.50*track+0.55*patches));
  if (loose) {
    let lip = smoothstep(w-0.64-pixel,w,abs(hit.x));
    color = mix(color,vec3f(0.145,0.096,0.048)*(1.+patches*0.7),lip);
  }
  if (!loose && bed.plane.w != 0.) {
    let line = 0.5*spacing*lanes+0.1;
    let outer = 1.-smoothstep(0.,0.08+pixel,abs(abs(hit.x)-line));
    let one_way = bed.plane.w < 0.;
    let middle = !one_way && lanes > 1. && abs(round(lane)*2.-lanes)<0.6;
    let hash = abs(fract((bed.axis.w+hit.y-1.5)/12.)-0.5);
    let dash = smoothstep(0.375-min(pixel,0.12),0.375+min(pixel,0.12),hash);
    let inner = !middle && round(lane)>0.5 && round(lane)<lanes-0.5;
    let divider = dash*(1.-smoothstep(0.,0.07+pixel,abs(lane-round(lane))*spacing));
    let centre = 1.-smoothstep(0.,0.06+pixel,abs(abs(hit.x)-0.14));
    let yellow = select(select(0.,centre,middle),outer,one_way && hit.x<0.);
    let white = max(select(outer,0.,one_way && hit.x<0.),select(0.,divider,inner));
    let strength = min(1.,0.14/pixel);
    color = mix(color,vec3f(0.58,0.57,0.53),white*strength);
    color = mix(color,vec3f(0.52,0.34,0.05),yellow*strength);
  }
  let verge = smoothstep(w-0.1-pixel,w+pixel,abs(hit.x));
  // Preserve paint and tyre paths in the moonlit mirror.
  let moon = driving_dark()*vec3f(0.075,0.105,0.16);
  let light = max(moon,sky_light(n))+sun*max(0.,dot(n,frame.sun.xyz));
  var lit = light*color;
  let rain = select(0.,frame.road.x,loose);
  if (rain > 0.001) {
    let film = rain*rain*(0.013+0.074*track)*(1.+patches*0.54);
    lit = mix(lit*gravel_absorption(rain,track,patches),sky_light(reflect(ray,n)),film);
  }
  // Break the hard cut at the edge with a rubbed gravel shoulder.
  // Its texture follows the same plane as the actual lane.
  let gap = abs(hit.x)-w;
  let dirt = mix(mix(vec3f(0.113,0.089,0.061),vec3f(0.29,0.201,0.095),0.5+patches),vec3f(0.74,0.77,0.81),0.9*white);
  let bank = light*dirt*(1.+0.52*stones)*(1.-0.41*rain);
  let grass = smoothstep(0.13,1.45+pixel,gap+patches*0.68);
  let edge = mix(bank,behind,grass);
  return mix(mix(lit,edge,verge),behind,smoothstep(25.,52.,hit.z));
}

// The clear face reflects the landscape. Flutes and reflector bowls lie behind it.
// Filter each axis independently so ribs disappear before they can strobe in motion.
fn optics(in: V, footprint: vec2f, base: vec3f) -> vec3f {
  let red = in.stuff == STOP_LENS;
  let white = in.stuff == REVERSE_LENS;
  let xy = vec2f(abs(in.local.x), in.local.y);
  let centre = select(select(0.6975,0.2505,white),0.4675,red);
  let half_width = select(select(0.0515,0.0365,white),0.1695,red);
  // The pickup's square reversing bowl sits above a narrow amber marker.
  // Its tail lies a metre behind the stage car's horizontal lamp cluster.
  let pickup = in.local.z < -3.0;
  let origin = select(vec2f(centre,0.7805), vec2f(0.885,select(0.768,0.821,white)), pickup);
  let radius = select(vec2f(half_width,0.0675), vec2f(0.034,select(0.0115,0.034,white)), pickup);
  let uv = (xy - origin) / radius;
  let pixel = footprint / radius;
  let rim = max(0.06,min(0.32,max(pixel.x,pixel.y)*0.5));
  let corner = max(abs(uv)-vec2f(0.87,0.74),vec2f(0.));
  let edge = length(corner*vec2f(2.,1.));
  let seal = 1. - smoothstep(0.22-rim,0.22+rim,edge);
  let freq = vec2f(64.0,96.0);
  let visible = 1.0 - smoothstep(vec2f(0.16),vec2f(0.48),footprint*freq);
  let ribs = cos(xy * freq * 6.2831853) * visible;
  let flute = 1.0 + 0.19*ribs.x + 0.12*ribs.y;

  // Three stamped reflector cups under each red cover. Filter the
  // bright rim and bulb separately from the outer moulded flutes.
  let cell = vec2f(select(uv.x,fract(uv.x*1.5+0.5)*2.0-1.0,red),uv.y);
  let r = length(cell*vec2f(1.,1.17));
  let span = max(pixel.x*select(1.,3.,red),pixel.y);
  let detail = 1.-smoothstep(0.19,0.72,span);
  let ring = 1.-smoothstep(0.038,0.116+0.25*span,abs(r-0.73));
  let cap = 1.-smoothstep(0.12,0.22+0.20*span,r);
  let bowl = exp(-3.9*r*r);
  let focus = 0.5 + 0.5*cell.y;
  let reflector = 0.26 + bowl + ring*(0.64+1.8*focus) + 1.7*cap;
  let housing = mix(0.86,reflector,detail);
  // Broad reflected sky on the upper arc and the polished return under
  // the bulb retain a sense of depth even with the brake released.
  let arc = stage_stripe(uv.y-0.50+0.13*cell.x*cell.x,0.075,pixel.y+0.26*span);
  let crescent = ring*saturate(-cell.y)*detail;
  let catchlight = (arc*0.19+0.24*crescent)*seal*detail;
  let band = select(0.,1.-smoothstep(0.04,0.16+0.25*span,abs(abs(uv.y)-0.61)),red);
  let light = select(vec3f(2.6,0.023,0.006),vec3f(5.6,6.1,6.4),white);
  let glow = select(light * min(in.lamps,1.15),vec3f(0.),in.stuff == AMBER_LENS);
  // A smaller bulb leaves the outer reflector visible under exposure.
  let power = select(1., 0.36, pickup);
  let emitter = mix(0.92,0.26 + 1.15*ring + 1.3*bowl + 0.95*band,detail);
  return base*(0.12+seal*flute*housing) + glow*power*seal*flute*emitter + catchlight*mix(vec3f(0.21),sqrt(base),0.67);
}

// Four grille spots and two pairs of rectangular reflectors. The seal
// and bulb are fixed to the housing. The bright crescent moves with the eye.
fn driving_lens(in: V, pixel: vec2f, base: vec3f, ray: vec3f, nv: f32) -> vec3f {
  let spot = in.stuff == SPOT_LENS;
  let xy = vec2f(abs(in.local.x),in.local.y);
  let x = select(select(0.47475,0.60425,xy.x>0.5395),select(0.104,0.302,xy.x>0.203),spot);
  let uv = (xy-vec2f(x,0.598)) / select(vec2f(0.06475,0.063),vec2f(0.056),spot);
  let r = length(uv);
  let edge = select(max(abs(uv.x),abs(uv.y)),r,spot);
  let seal = 1.-smoothstep(0.82,0.99,edge);
  let pitch = vec2f(78.,46.);
  let fade = 1.-smoothstep(vec2f(0.14),vec2f(0.48),pixel*pitch);
  let ribs = cos(xy*6.2831853*pitch)*fade;
  let glass = 1.+dot(ribs,vec2f(0.21,0.10));
  let bulb = exp(-18.*r*r);
  let crescent = smoothstep(0.10,0.56,ray.y-uv.y)*(1.-smoothstep(0.63,0.88,r));
  let lip = 1.-smoothstep(0.018,0.08+pixel.y*4.,abs(r-0.76));
  let core = 1.-smoothstep(0.10,0.18,r);
  let bowl = base*(0.08+seal*glass*(0.24+1.65*crescent+0.48*bulb+0.81*lip-0.50*core));
  let beam = vec3f(9.,8.4,7.)*in.lamps*nv;
  return bowl + beam*seal*glass*(0.45+bulb*1.65+0.4*crescent);
}

// Gravel blocks and moulded rings follow the uncompressed, rotating rubber.
// Keep the fine sipes below Nyquist even on a sharply steered wheel.
fn rubber(p: vec3f, pixel: vec3f) -> f32 {
  let r = length(p.yz);
  let across = abs(p.x);
  let angle = atan2(p.z,p.y);
  let visible = 1.0 - smoothstep(0.026,0.086,length(pixel.yz));
  let cut = abs(fract(angle * 6.3661977 + across*3.3 + 0.5)-0.5);
  let groove = 1.0-smoothstep(0.012,0.033,abs(across-0.122));
  let blocks = 0.38 + 0.96*smoothstep(0.07,0.19,cut)*(1.0-0.79*groove);
  let beads = smoothstep(0.004,0.021,min(abs(r-0.72),abs(r-0.912)));
  let band = smoothstep(0.765,0.79,r)*(1.0-smoothstep(0.844,0.86,r));
  let ribs = cos(angle*92.0)*(1.0-smoothstep(0.009,0.033,length(pixel.yz)));
  let wall = 0.59 + 0.37*beads + band*(0.23+0.18*ribs);
  return mix(0.96,mix(wall,blocks,smoothstep(0.922,0.975,r)),visible);
}

// Gravel adheres in streaks behind the arches and collects across the
// low-pressure tail. Filter the grains before they shrink below a pixel.
fn grit(uv: vec2f) -> f32 {
  let cell = floor(uv);
  let f = fract(uv);
  let w = f*f*(3.-2.*f);
  let cells = cell.xxyy + vec4f(0.,1.,0.,1.);
  let h = fract(cells.xyxy * 0.1031 + cells.zzww * 0.3717 + cells.xyxy*cells.zzww*0.0193);
  let grain = fract((h+33.33)*h*(h+7.31));
  return mix(mix(grain.x,grain.y,w.x),mix(grain.z,grain.w,w.x),w.y);
}

fn gravel_film(p: vec3f, pixel: vec3f, wear: f32) -> vec2f {
  let side = abs(p.x);
  let tail = 1.-smoothstep(-1.91,-1.43,p.z);
  let flank = smoothstep(0.49,0.78,side);
  let wake = max(tail*flank, flank*(1.-smoothstep(0.1,1.55,abs(p.z-0.32))));
  let sweep = max(0.,p.z+1.82)*flank;
  let uv = vec2f(p.x + select(-sweep,sweep,p.x>0.),p.y+0.19*sweep);
  let span = max(pixel.x+pixel.z, pixel.y);
  // Long rivulets pull down through the dirty wake. Offset the finer
  // spray with those runs so the two scales never line up in rows.
  let runs = vec2f(uv.x + 0.13 * uv.y, uv.y - 0.17 * uv.x);
  let clump = mix(grit(runs*vec2f(14.,6.)),0.5,smoothstep(0.022,0.09,span));
  let spray = vec2f(0.80*uv.x - 0.60*uv.y, 0.60*uv.x + 0.80*uv.y);
  let speck = mix(grit(spray*vec2f(61.,76.) + vec2f(1.8,-1.3)*clump),0.5,smoothstep(0.004,0.021,span));
  let reach = 0.35 + 0.23*wake + 0.09*tail + 0.18*wear + 0.21*(clump-0.5) + 0.15*(speck-0.5);
  let powder = 1.-smoothstep(reach-0.19,reach+0.18,p.y);
  let mist = (0.11+0.20*tail)*(1.-smoothstep(0.53,1.11,p.y));
  let amount = saturate(1.8*sqrt(wear))*(0.65+0.35*speck)*mix(mist,0.94,powder);
  return vec2f(amount,0.56+0.49*clump+0.32*speck);
}

// Winter salt spray and vertical meltwater streaks behind the three axles of the fire engine.
// Returns (salt_cover, melt_streak) in 0..1; filtered against pixel footprint so zero shimmer.
fn rig_road_film(p: vec3f, pixel: vec3f, wear: f32) -> vec3f {
  let side = abs(p.x);
  let flank = smoothstep(1.06, 1.21, side);
  let rear = 1.0 - smoothstep(-4.58, -4.32, p.z);
  // Diagonal spray plumes rising behind the front axle (z = +2.45) and tandem rear axles (z = -1.35, -2.70).
  let front_wake = smoothstep(2.42, 2.02, p.z) * smoothstep(0.32, 1.25, p.z) * flank;
  let rear_wake = smoothstep(-1.15, -1.75, p.z) * smoothstep(-4.60, -3.95, p.z) * flank;
  let behind_tail = smoothstep(-3.20, -3.65, p.z) * flank;
  let wake = max(max(front_wake * 0.92, rear_wake), max(behind_tail * 0.95, rear * 0.85));
  let sweep_z = select(p.z, p.x * 1.4, rear > 0.5);
  let uv = vec2f(sweep_z, p.y - 0.16 * sweep_z);
  let span = max(pixel.x + pixel.z, pixel.y);
  let runs = vec2f(uv.x * 3.8 + 0.12 * uv.y, uv.y * 2.2 - 0.18 * uv.x);
  let clump = mix(grit(runs), 0.5, smoothstep(0.03, 0.12, span));
  let spray = vec2f(uv.x * 14.0 - uv.y * 9.0, uv.x * 9.0 + uv.y * 14.0);
  let speck = mix(grit(spray + vec2f(1.4, -1.1) * clump), 0.5, smoothstep(0.008, 0.035, span));
  // Fine vertical meltwater drip streaks running down from panel seams & shutter sills.
  let drip_uv = vec2f(sweep_z * 11.5, p.y * 1.35);
  let drip_n = mix(grit(drip_uv), 0.5, smoothstep(0.012, 0.055, span));
  let drip_fine = mix(grit(vec2f(sweep_z * 26.0 + 3.1, p.y * 2.4)), 0.5, smoothstep(0.006, 0.025, span));
  let melt = smoothstep(0.56, 0.86, drip_n * 0.65 + drip_fine * 0.35) * (1.0 - smoothstep(1.25, 1.92, p.y)) * max(flank, rear);
  let reach = 0.88 + 0.52 * wake + 0.24 * (clump - 0.5) + 0.18 * (speck - 0.5);
  let salt_band = 1.0 - smoothstep(reach - 0.28, reach + 0.26, p.y);
  let mist = (0.14 + 0.28 * wake) * (1.0 - smoothstep(1.28, 1.88, p.y));
  let amount = saturate(1.25 * sqrt(wear)) * (0.58 + 0.42 * speck) * mix(mist, 0.86, salt_band) * max(wake, 0.18 * max(flank, rear));
  let crust = 0.48 + 0.55 * clump + 0.36 * speck;
  return vec3f(amount, crust, melt * saturate(1.1 * sqrt(wear)) * 0.55);
}

// Paint is cut at the panel gaps. Keep the raised edge on the light
// side of each fold and integrate the line over the pixel footprint.
fn joint_light(d: f32, width: f32) -> f32 {
  let w = max(width,0.001);
  let reveal = saturate(0.5 + (0.004-abs(d))/w)*min(1.,0.008/w);
  let lip = saturate(0.5 + (0.003-abs(d-0.008))/w)*min(1.,0.006/w);
  return 1. - 0.84*reveal + 0.26*lip;
}

// Coverage of a strip in panel coordinates, including subpixel paint.
fn stage_stripe(d: f32, half_span: f32, px: f32) -> f32 {
  let w = max(px,0.0003);
  return saturate(0.5+(half_span-abs(d))/w)*min(1.,2.*half_span/w);
}

// Paint one continuous sweep across the flares, returns and curved
// door. Only the race number reverses its axis on the opposite side.
fn stage_vinyl(p: vec3f, pixel: vec3f, base: vec3f) -> vec3f {
  let blue = vec3f(0.009,0.053,0.199);
  let red = vec3f(0.87,0.082,0.019);
  let paper = vec3f(0.82,0.82,0.775);
  let ink = vec3f(0.004,0.007,0.014);
  // Turn the stripe down over the rear haunch, ending in a tapered
  // return before the tail lights. The other end dies in the wheel well.
  // Amber repeater set in a rubber seal on the front wing.
  if (p.z>1.1) {
    let d = abs(p.zy-vec2f(1.594,0.685))-vec2f(0.046,0.007);
    let rim = length(max(d,vec2f(0.)))+min(max(d.x,d.y),0.)-0.009;
    let w = max(0.001,max(pixel.z,pixel.y));
    let gasket = mix(base,ink,saturate(0.5+(0.006-rim)/w)*min(1.,0.045/w));
    return mix(gasket,vec3f(0.86,0.248,0.013),saturate(0.5-rim/w)*min(1.,0.032/w));
  }
  let line = p.y+0.188*p.z+0.39*max(0.,-p.z-1.04);
  let px = pixel.y+0.188*pixel.z;
  let bottom = smoothstep(0.333,0.347,p.y);
  // The rear wrap narrows to a spear above the arch. Finish the
  // blue underlay sooner, leaving a white reveal behind the red tip.
  let tip = saturate((p.z+1.80)*3.25);
  let reach = saturate(0.5+(p.z+1.80-0.53*max(0.,0.68-line))/max(pixel.z+0.53*px,0.001));
  var c = mix(base,blue,bottom*saturate(0.5+(0.639-line)/max(px,0.001)));
  c = mix(c,red,stage_stripe(line-0.681,0.024*tip,px)*bottom);
  c = mix(c,blue,stage_stripe(line-0.711,0.004*tip,px)*bottom);
  // Round-corner number board with a narrow contrasting keyline.
  let q = vec2f((p.z+0.038)*sign(p.x),p.y-0.624);
  let d = abs(q)-vec2f(0.207,0.171);
  let edge = length(max(d,vec2f(0.)))+min(max(d.x,d.y),0.)-0.024;
  let w = max(0.001,max(pixel.y,pixel.z));
  c = mix(c,ink,saturate(0.5+(0.009-edge)/w));
  c = mix(c,paper,saturate(0.5-edge/w));
  let top = min(stage_stripe(q.x,0.131,pixel.z),stage_stripe(q.y-0.108,0.034,pixel.y));
  let leg = min(stage_stripe(q.x-0.615*q.y-0.035,0.048,pixel.z+0.615*pixel.y),
                stage_stripe(q.y+0.019,0.121,pixel.y));
  c = mix(c,ink,min(max(top,leg),saturate(0.5+(0.131-q.x)/max(0.001,pixel.z))));
  return mix(base,c,reach);
}

// Chugach's two peaks recur on the enamel plate, wing tips and valance.
// Filter each cut independently so the slashes hold up at chase distance.
fn stage_tail(p: vec3f, pixel: vec3f, base: vec3f) -> vec3f {
  let blue = vec3f(0.009,0.053,0.199);
  let red = vec3f(0.87,0.082,0.019);
  let paper = vec3f(0.87,0.87,0.81);
  let x = abs(p.x);
  let y = p.y;
  if (y>1.13) {
    // Keep the middle third clear of the stanchions. Roll the colour
    // over the trailing edge instead of sticking a flat card behind it.
    if (x>0.811) {
      let diagonal = p.z-0.62*(y-1.19);
      let w = pixel.z+0.62*pixel.y;
      let c = mix(red,paper,stage_stripe(diagonal+1.855,0.044,w));
      return mix(c,blue,stage_stripe(diagonal+1.908,0.012,w));
    }
    let u = x + (p.z+1.98)*0.46;
    let w = pixel.x+0.46*pixel.z;
    let sweep = stage_stripe(u-0.648,0.129,w);
    let accent = stage_stripe(u-0.488,0.014,w);
    let tip = stage_stripe(u-0.735,0.042,w);
    return mix(mix(base,paper,sweep),red,max(accent,tip));
  }
  if (y>0.887 && x<0.64) {
    let stripe = x-0.342-0.19*(0.975-y);
    let w = pixel.x+pixel.y*0.19;
    let centre = saturate(0.5-(stripe+0.022)/max(w,0.001));
    return mix(mix(base,blue,centre),red,stage_stripe(stripe,0.022,w));
  }
  if (y>0.528 && y<0.681) {
    // A pair of pressed pockets surrounds the existing marker lenses.
    let d = abs(vec2f(x-0.568,y-0.566))-vec2f(0.094,0.012);
    let rim = length(max(d,vec2f(0.)))+min(max(d.x,d.y),0.)-0.014;
    let w = max(0.001,max(pixel.x,pixel.y));
    var c = mix(base,vec3f(0.007,0.009,0.015),saturate(0.5-rim/w));
    if (base.r>base.g*2.) {
      c = mix(c,vec3f(0.62,0.013,0.006),stage_stripe(y-0.564,0.012,pixel.y));
    }
    let bolt = length(vec2f(x-0.285,y-0.608));
    c = mix(c,vec3f(0.028),stage_stripe(bolt,0.015,w));
    return mix(c,vec3f(0.47),stage_stripe(bolt,0.008,w));
  }
  if (y<0.298 || y>0.514) { return base; }
  let q = x - (y-0.40)*0.61;
  let w = pixel.x+0.61*pixel.y;
  let cut = stage_stripe(q-0.69,0.122,w);
  let dash = stage_stripe(q-0.532,0.016,w);
  let line = stage_stripe(y-0.4195,0.009,pixel.y);
  var c = mix(blue,paper,cut);
  c = mix(c,red,max(dash,line*stage_stripe(x-0.362,0.135,pixel.x)));
  // Rolled slot at either side of the diffuser, recessed vanes and a
  // bright upper return. Fade the internal detail before it shimmers.
  let d = abs(vec2f(q-0.377,y-0.357))-vec2f(0.126,0.021);
  let slot = length(max(d,vec2f(0.)))+min(max(d.x,d.y),0.)-0.011;
  let detail = 1.-smoothstep(0.009,0.038,w);
  let blade = stage_stripe(y-0.358,0.004,pixel.y);
  let vertical = stage_stripe(q-0.377,0.007,w);
  let edge = stage_stripe(slot,0.004,max(w,pixel.y));
  let grille = vec3f(0.003,0.005,0.009)+vec3f(0.05,0.066,0.084)*max(blade,vertical)*detail;
  c = mix(c,grille,saturate(0.5-slot/max(w,0.001)));
  return c+vec3f(0.08,0.10,0.12)*edge*detail;
}

fn stage_pressing(p: vec3f, pixel: vec3f) -> f32 {
  let x = abs(p.x);
  var light = 1.;
  if (x > 0.78 && abs(p.z)<1.82 && p.y < 0.94) {
    // Recess the handle, flare the wheel openings and fold the sill.
    let axle = select(1.20,-1.34,p.z < 0.);
    let radius = length(vec2f(p.z-axle,max(0.,p.y-0.33)));
    let span = max(pixel.y,pixel.z);
    light *= joint_light(radius-0.484,span);
    if (abs(p.z+0.07)<0.77) {
      light *= joint_light(p.y-0.34,pixel.y);
      let shut = min(abs(p.z+0.468),abs(p.z-0.646));
      light *= joint_light(shut,pixel.z);
      let fold = p.y+0.034*p.z-0.748;
      light *= 0.86+0.14*smoothstep(-0.055,0.002,fold)+0.14*smoothstep(0.,0.012,fold)*(1.-smoothstep(0.012,0.045,fold));
      let pull = length((p.zy-vec2f(-0.37,0.802))/vec2f(0.095,0.045));
      light *= 0.56 + 0.44*smoothstep(0.45,1.12,pull);
    }
    // Three rear-facing vents punched behind the front wheel opening.
    if (p.z > 0.33 && p.z < 0.64 && p.y > 0.55 && p.y < 0.81) {
      let z = p.z-0.502-0.25*(p.y-0.708);
      let louvre = stage_stripe(z,0.098,pixel.z+0.25*pixel.y);
      let rib = clamp(round((p.y-0.708)/0.042),-1.,1.);
      let t = p.y-0.708-rib*0.042;
      light *= 1.+louvre*(0.38*stage_stripe(t-0.014,0.004,pixel.y)-0.89*stage_stripe(t,0.009,pixel.y));
    }
    if (p.z>1.58 && p.y<0.525) {
      light *= joint_light(p.y-0.476,pixel.y);
    }
    if (p.x > 0. && p.z < -0.55 && p.z > -1.1) {
      let cap = length(p.zy-vec2f(-0.771,0.797));
      light *= joint_light(cap-0.072,span);
      light *= 0.86 + 0.14*smoothstep(0.061,0.074,cap);
    }
    let crease = p.y - (0.85-0.034*p.z);
    light *= 1. + 0.10*smoothstep(0.,0.023,crease)*(1.-smoothstep(0.024,0.058,crease));
  } else if (p.z < -1.50 && p.y < 1.04 && p.y > 0.32) {
    let edge = 0.654 - 0.13*max(0.,0.92-p.y);
    if (p.y > 0.884) { light *= joint_light(edge-x,pixel.x); }
    if (p.z < -1.85 && p.y < 0.691) {
      let pocket = abs(vec2f(p.x,p.y-0.598))-vec2f(0.205,0.056);
      let d = length(max(pocket,vec2f(0.))) + min(max(pocket.x,pocket.y),0.) - 0.016;
      light *= 0.47 + 0.53*smoothstep(-0.013,0.014,d);
      light *= joint_light(p.y-0.509,pixel.y);
      light *= 1. - 0.32*smoothstep(0.64,0.685,p.y);
    }
  } else if (p.z>1.88 && p.y>0.66 && p.y<0.78) {
    // Recess below the bonnet return and a soft shadow above the lamps.
    light *= joint_light(p.y-0.759,pixel.y);
    light *= 0.61+0.39*smoothstep(0.666,0.700,p.y);
  } else if (p.z>0.85 && p.z<1.91 && x<0.776 && p.y>0.78) {
    let hood = 0.692 - 0.38*pow(max(0.,p.z-1.5),2.);
    light *= joint_light(hood-x,pixel.x);
  }
  return light;
}

fn tape_coverage(y: f32, radius: f32, half_px: f32) -> f32 {
  return max(0.,min(y+half_px,radius)-max(y-half_px,-radius))/(2.*half_px);
}

// Recessed vents are less than a hundred pixels wide from the seat.
// Integrate the rounded bezel and slats over the footprint of this pane.
// Twin demister ducts in the dash roll. Use the surface footprint along
// each axis separately: the screen foreshortens the depth of the recess.
fn demister(p: vec3f, footprint: vec3f, base: vec3f, cabin: vec3f) -> vec3f {
  let x = abs(p.x)-0.337;
  let z = p.z-0.756+0.10*x;
  let px = clamp(footprint.x,0.0003,0.014);
  let pz = clamp(footprint.z+0.1*px,0.0005,0.028);
  let d = vec2f(abs(x)-0.221,abs(z)-0.023);
  let edge = length(max(d,vec2f(0.)))+min(max(d.x,d.y),0.)-0.014;
  let aa = mix(pz,px,smoothstep(-0.007,0.007,d.x-d.y))*0.58;
  let outer = 1.-smoothstep(0.004-aa,0.004+aa,edge);
  let inner = 1.-smoothstep(-0.005-aa,-0.005+aa,edge);
  let lip = 1.-smoothstep(0.0006,0.002+aa,abs(edge));
  let bevel = (0.50+0.48*tanh(z*95.))*lip;
  let ribs = 1.-smoothstep(0.001-px*0.5,0.0018+px*0.5,abs(fract(x*50.+0.5)-0.5)*0.02);
  let fin = 1.-smoothstep(0.001,0.002+pz*0.5,abs(z+0.005));
  let cut = smoothstep(-0.028,0.022,z);
  let vane = mix(ribs,0.14,smoothstep(0.004,0.014,px))*cut;
  let duct = vec3f(0.006,0.009,0.014)+vec3f(0.054,0.069,0.085)*(vane+0.66*fin);
  let trim = vec3f(0.02,0.026,0.033)+vec3f(0.12,0.147,0.169)*bevel;
  return mix(base,cabin*mix(trim,duct,inner),outer);
}

fn vent(p: vec3f, footprint: vec3f, view: vec3f) -> vec3f {
  let x = select(select(-0.631,-0.041,p.x > -0.3),select(0.09,0.618,p.x > 0.3),p.x > 0.025);
  let q = vec2f(p.x-x,p.y-0.806);
  let px = clamp(max(footprint.x,footprint.y),0.0003,0.008);
  let d = abs(q)-vec2f(0.039,0.023);
  let edge = 0.010-length(max(d,vec2f(0.)))-min(max(d.x,d.y),0.);
  let rim = 1.-smoothstep(0.,0.002+px,abs(edge-0.0026));
  let well = smoothstep(0.004-px,0.005+px,edge);
  let aperture = smoothstep(0.005,0.014,edge+0.004*view.x*sign(q.x));
  let pitch = fract((q.y+0.004*view.y)*100.+0.5)-0.5;
  let vane = 1.-smoothstep(0.14,0.26+35.*px,abs(pitch));
  let glint = smoothstep(-0.12,0.22,pitch);
  let fins = mix(0.038,vane*(0.029+0.112*glint),1.-smoothstep(0.002,0.005,px));
  let frame_light = 0.046+rim*(0.102+1.8*q.y);
  return vec3f(0.82,0.92,1.)*mix(frame_light,0.007+aperture*fins,well);
}

// The same shallow-water Fresnel and sky as the inlet. Keep the stream bed still while the
// ripples pass over it. In the wheel hollows only the open sky moves.
fn crossing(in: V, v: vec3f, n: vec3f, pixel: vec3f) -> vec3f {
  let p = in.local.xz;
  let cold = frame.white.z;
  let px = max(pixel.x,pixel.z);
  let detail = 1.-smoothstep(0.035,0.22,px);
  let stone = mix(0.5,grit(p*6.),detail);
  let sand = mix(0.5,grit(p*32.),1.-smoothstep(0.01,0.06,px));
  let grain = 0.42+stone*0.66+sand*0.45;
  let light = in.sun*max(0.,dot(n,frame.sun.xyz))*(1.-street_shade(in.p))+sky_light(n)+headlamps(in.p);
  if (in.stuff == DRIFTWOOD) {
    let board = p.y+in.local.y*0.61;
    let streak = grit(vec2f(p.x*1.6,board*34.));
    let fibre = mix(0.5,streak,1.-smoothstep(0.015,0.09,px));
    return in.color.rgb*light*(0.62+0.52*fibre+0.24*sand);
  }
  if (in.stuff == SHINGLE && in.local.y < -10.12) {
    let wind = grit(vec2f(p.x*0.34+p.y*0.19,p.y*0.73-p.x*0.18));
    let bank = in.local.y < -10.27;
    let snow = mix(vec3f(0.69,0.79,0.93),vec3f(0.96,0.98,1.),wind);
    // Turn the flank up at the crest and scatter its normal with
    // the same clods on both sides of each section boundary.
    let clods = vec2f(grit(p*2.7),grit(p.yx*3.4+vec2f(0.71)))-0.5;
    let flank = smoothstep(0.,0.047,-in.local.y-10.-select(0.14,0.29,bank));
    let up = vec3f(0.,1.,0.);
    let tilt = (clods*0.64+vec2f(stone-0.5,sand-0.5)*0.22)*detail;
    let soft = normalize(mix(n,up,flank)+vec3f(tilt.x,0.,tilt.y));
    let shade = in.sun*max(0.,dot(soft,frame.sun.xyz))*(1.-street_shade(in.p))+sky_light(soft)+headlamps(in.p);
    let wall = mix(vec3f(0.44,0.56,0.74),vec3f(1.),smoothstep(0.18,0.96,soft.y));
    return snow*wall*shade*(0.89+0.17*stone+0.05*sand+0.12*clods.x);
  }
  if (in.stuff == SHINGLE || in.stuff == MUD) {
    let grey = select(vec3f(0.32,0.36,0.39),vec3f(0.74,0.8,0.86),in.stuff == SHINGLE);
    let powder = smoothstep(0.04,0.21,in.local.y+0.09*(stone-0.5))*cold;
    let base = mix(in.color.rgb,grey,max(powder,0.33*cold));
    return base*light*grain;
  }
  let creek = in.stuff == CREEK;
  let z = p.y-0.65*sin(0.52*p.x);
  let radius = length(vec2f(p.x/12.,z/3.5));
  let shallow = smoothstep(0.49,0.91,radius);
  let bank = radius+0.14*(grit(p*1.7)-0.5)+0.06*(stone-0.5);
  let ice = cold*select(1.,smoothstep(0.69,0.78,bank),creek);
  let moving = frame.sun.w;
  let flow = p-vec2f(moving*0.73,0.);
  let r = vec2f(grit(flow*vec2f(2.4,6.)),grit(flow.yx*vec2f(5.,3.)+0.7))-0.5;
  let ripple = select(vec2f(0.),r*detail*(1.-ice),creek);
  let up = normalize(vec3f(0.17*ripple.x,1.,0.24*ripple.y));
  let ray = reflect(v,up);
  let sky = sky_mirror(normalize(vec3f(ray.x,max(ray.y,0.02),ray.z)),0.04+ice*0.23);
  let glancing = 0.02+0.98*pow(1.-saturate(-dot(up,v)),5.);
  let cobble = smoothstep(0.39,0.62,stone+0.18*ripple.y);
  let bed = mix(vec3f(0.037,0.041,0.038),vec3f(0.169,0.157,0.134),cobble)*grain;
  let depths = mix(in.color.rgb,bed,select(0.,shallow,creek));
  let frost = mix(vec3f(0.21,0.31,0.36),vec3f(0.68,0.75,0.81),smoothstep(0.75,0.91,bank))*grain;
  // At night the banks still reflect diffuse sky into the troughs outside the headlamp beams.
  let night = driving_dark();
  let bounce = sky_light(up)*night*(0.26+0.22*cold)*(1.+1.18*ripple.x);
  let water = mix(depths*light,sky,glancing*0.85)+bounce;
  let broken = smoothstep(0.77,0.96,stone+0.28*ripple.x)*shallow*detail;
  let foam = select(0.,broken*smoothstep(0.52,0.81,bank),creek);
  return mix(mix(water,light*0.81,foam),frost*light+sky*0.13,ice);
}

fn surface(in: V, footprint: vec3f, spread: f32) -> vec4f {
  let v = normalize(in.p);
  var n = normalize(in.n);
  if (dot(n, v) > 0.0 && (in.stuff == FEATHER || in.stuff == BANNER)) { n = -n; }
  if (in.stuff >= CREEK && in.stuff <= DRIFTWOOD) {
    return vec4f(through_air(crossing(in,v,n,footprint),in.p),1.);
  }
  var albedo = in.color.rgb;
  if (in.stuff == STAGE_PANEL && abs(in.local.x)>0.78 && in.local.y>0.33 && in.local.y<0.91 && in.local.z > -1.81 && in.local.z < 1.79) {
    albedo = stage_vinyl(in.local,footprint,albedo);
  } else if (in.stuff == STAGE_PANEL && in.local.z < -1.60 &&
             (in.local.y>1.13 || (in.local.z < -1.81 && abs(in.local.x)<0.77 && in.local.y<0.975))) {
    albedo = stage_tail(in.local,footprint,albedo);
  }
  if (in.stuff == TREAD) { albedo *= rubber(in.local,footprint); }
  if (frame.shift.w > 0.5) {
    let q = frame.eye.xyz + in.p;
    let ripple = sin(0.48*q.x + sin(0.67*q.z) + frame.sun.w) + sin(q.z*0.43 + 0.6*frame.sun.w);
    let light = 0.47 + 1.15 * max(0.0,dot(n,normalize(vec3f(0.48,0.86,-0.3)))) + 0.17*ripple;
    var color = albedo * vec3f(0.96,1.28,1.36) * light + vec3f(0.009,0.065,0.079);
    if (in.lamps < -0.5) {
      // Thin soundings every twenty metres, with bands of broken stone between.
      let seam = abs(fract(q.y/20.0 + 0.5)-0.5);
      let grain = sin(q.x*2.1 + sin(q.z*2.3)) * sin(q.y*3.4 + q.z*1.8);
      let strata = sin(q.y * 0.86 + 1.5*sin(q.z*0.36) + sin(q.x*0.32));
      color = color * (0.84 + 0.12*strata + 0.11*grain) + vec3f(0.08,0.42,0.41)*(1.0-smoothstep(0.0,0.038,seam));
    }
    return vec4f(mix(vec3f(0.014,0.16,0.216),color,exp(-length(in.p)*0.0037)),1.0);
  }
  // A silver backing returns the whole view, even at normal incidence.
  // Share the nearby-car list and skyline of this camera only.
  if (in.stuff == SILVERED) {
    let towing = abs(in.local.x) > 1.05;
    let ray = select(reflect(v,n),n,towing);
    let blur = clamp(sqrt(spread),0.008,0.046);
    var view = roadside(ray,sky_mirror(ray,0.016),blur,length(in.p),true);
    // Falling snow hides the hills and the sky behind the truck as it does those ahead.
    if (frame.white.x > 0.) { view = through_snow(view, ray * 4000.); }
    view = street_return(in.p,ray,view,in.sun,blur);
    let twilight = mix(vec3f(0.002,0.004,0.008),vec3f(0.018,0.038,0.084),smoothstep(0.015,0.16,ray.y));
    view = max(view,twilight*driving_dark());
    if (road_view.header.z > 0.) { view = mirror_road(in.p,ray,view,in.sun,blur); }
    if (road_view.header.x > 0. && road_view.markers[0].foot.w > 0.) { view = race_return(in.p,ray,view,in.sun,blur); }
    if (road_view.header.y > 0.) { view = passing_car(in.p,ray,view,in.sun,blur,true); }
    var edge = select(abs(vec2f((abs(in.local.x)-0.925)/0.071,(in.local.y-1.013)/0.039)),
                      abs((in.local.xy-vec2f(-0.27,1.19))/vec2f(0.078,0.023)),abs(in.local.x)<0.50);
    if (abs(in.local.x)<0.50 && in.local.y>1.5) {
      edge = abs((in.local.xy-vec2f(-0.21,1.605))/vec2f(0.102,0.029));
    }
    if (towing) {
      edge = abs((abs(in.local.xy)-vec2f(1.166,1.29))/vec2f(0.089,0.119));
    }
    // The fixed oval uses its own normalized aperture, independent of
    // the towing and rally housings and the driver's head movement.
    let border = select(max(edge.x,edge.y),length(in.local.xy),in.local.z == -1.);
    let rim = smoothstep(0.78,1.0,border);
    return vec4f(view * vec3f(0.84,0.87,0.88) * (1.-0.43*rim),1.);
  }
  if (in.stuff == INSIDE || in.stuff == TUBE || in.stuff == SUEDE || in.stuff == FASCIA || in.stuff == DIAL || in.stuff == SPOKE || in.stuff == GAUNTLET || in.stuff == CUFF || in.stuff == DOOR_PAD || in.stuff == LOUVRE || in.stuff == BEZEL) {
    // Under a roof neither the sun nor the sky is seen, and what light there is comes from all round.
    // Deep cabin shade warms slightly and never crushes to pure black; tubes stay self-lit at night.
    let sky_open = in.color.a;
    let warm_shade = mix(vec3f(1.16, 1.02, 0.84), vec3f(1.0), sky_open);
    let ao = 0.18 + 0.82 * sky_open;
    let shade_tint = warm_shade * ao;
    let lamps = dot(sky_light(vec3f(0.0, 1.0, 0.0)), vec3f(0.30, 0.50, 0.20)) * vec3f(1.04, 1.0, 0.92);
    let cabin = lamps + driving_dark() * vec3f(0.11, 0.125, 0.155);
    let shaded_cabin = cabin * shade_tint;
    var light = select(albedo * shaded_cabin * (0.88 + 0.12 * n.y), albedo * 6.0 * max(lamps.g, 0.15), in.stuff == TUBE);
    if (in.stuff == LOUVRE) {
      light = shaded_cabin * vent(in.local, footprint, v);
    }
    if (in.stuff == DOOR_PAD) {
      let p = in.local;
      let px = max(0.0003,max(footprint.z,footprint.y));
      let height = p.y+0.034*p.z;
      let top = smoothstep(0.85,0.915,height);
      let seal = smoothstep(0.716,0.729,abs(p.x));
      let grain = grit(vec2f(p.z+p.x,p.y-p.x)*285.)-0.5;
      let detail = 1.-smoothstep(0.0015,0.005,px);
      let distance = abs(height-0.875);
      let welt = 1.-smoothstep(0.001,0.004+px,distance);
      let seam = 1.-smoothstep(0.0005,0.0013+px,abs(distance-0.004));
      let thread = 1.-smoothstep(0.20,0.42,abs(fract(p.z*83.)-0.5));
      let pad = albedo*(0.42+0.84*top)*(1.+0.40*grain*detail-0.64*welt);
      let backlight = saturate(dot(n,frame.sun.xyz))*top;
      let edge = 1.-saturate(abs(dot(n,v)));
      let sheen = vec3f(0.035,0.054,0.082)*(top+edge*edge)*(1.-seal);
      let stitch = vec3f(0.28,0.197,0.098)*thread*seam*detail;
      light = shaded_cabin*(mix(pad,vec3f(0.009,0.012,0.016),seal)+sheen+stitch)
            + in.sun*pad*backlight*0.24*(1.-seal);
    }
    if (in.stuff == CUFF) {
      let p = in.local;
      let px = clamp(footprint.z,0.002,0.032);
      let z = p.z+0.28*p.x;
      let stripe = 1.-smoothstep(0.022-px,0.022+px,abs(z-0.710));
      let trim = 1.-smoothstep(0.008-px,0.008+px,abs(z-0.756));
      let base = mix(albedo,vec3f(0.012,0.017,0.024),smoothstep(0.90,0.93,p.z));
      let weave = grit(vec2f(p.x+p.y,p.z)*116.)-0.5;
      let seam = 1.-smoothstep(0.,0.009+px,abs(p.z-0.89));
      let panel = mix(mix(base,vec3f(0.80,0.068,0.009),stripe),vec3f(0.68,0.70,0.65),trim);
      let rim = 1.-saturate(abs(dot(n,v)));
      light = shaded_cabin*(panel*(0.66+0.40*n.y)*(1.+0.20*weave-0.42*seam)+vec3f(0.052,0.069,0.093)*rim*rim);
      // By night only the dials light it, so a bright sleeve is dim like the rest.
      light *= mix(1.,0.30,driving_dark()*smoothstep(0.08,0.40,max(albedo.r,max(albedo.g,albedo.b))));
    }
    if (in.stuff == GAUNTLET) {
      // Material coordinates stay on the moving hand. Filter the tiny
      // seams away when viewed through a window or from the other car.
      let p = in.local;
      let pixel = max(0.00025,max(footprint.x,max(footprint.y,footprint.z)));
      let detail = 1.-smoothstep(0.001,0.004,pixel);
      let cloth = grit(vec2f(p.x+p.z,p.y)*510.)-0.5;
      let band = p.z+0.26*p.y-0.12*abs(p.x);
      let panel = smoothstep(-0.059,-0.055,band)*(1.-smoothstep(-0.032,-0.026,band));
      let welt = 1.-smoothstep(0.0006,0.0014+pixel,abs(band+0.058));
      let edge = 1.-smoothstep(0.0018,0.0028+pixel,abs(band+0.048));
      let knuckle = smoothstep(0.022,0.036,abs(p.x))*(1.-smoothstep(-0.01,0.012,p.z));
      let pad = 1.-smoothstep(0.005,0.010+pixel,abs(fract((p.y+0.011)/0.022)-0.5)*0.022);
      let piping = vec3f(0.90,0.112,0.024)*edge+vec3f(0.46,0.51,0.56)*welt;
      let base = albedo*(1.+0.65*panel)+vec3f(0.15,0.18,0.21)*knuckle*pad;
      let nap = 1.+0.32*cloth*detail;
      let rim = 1.-saturate(abs(dot(n,v)));
      light = shaded_cabin*((base*nap+piping)*(0.6+0.4*n.y)+vec3f(0.065,0.081,0.098)*rim*rim);
    }
    if (in.stuff == INSIDE) {
      // Cool light through the screen, a fine kick from the window on
      // raised edges and a darker undercut. Keep illuminated legends separate.
      let above = saturate(n.y*0.5+0.5);
      let graze = 1.-saturate(abs(dot(n,v)));
      let daylight = sky_light(normalize(n+vec3f(0.,1.6,0.)));
      let edge = graze*graze*(0.42+above);
      // A broad reflected window and a narrower sunlit rim separate
      // the curved instrument hood, cage padding and glove knuckles.
      let window = reflect(v,n);
      let bounce = smoothstep(-0.16,0.62,window.y);
      let highlight = max(0.,dot(window,frame.sun.xyz));
      let sheen = bounce*(0.09+0.29*graze)*ao+0.44*pow(highlight,18.)*saturate(in.sun.g)*smoothstep(0.15,0.6,sky_open);
      light = light*(0.43+0.76*above)
            + daylight*sqrt(albedo)*vec3f(0.61,0.77,1.)*sheen
            + (daylight+driving_dark()*vec3f(0.09,0.14,0.21))*sqrt(albedo)*edge*0.36*ao;
    }
    if (in.stuff == SUEDE || in.stuff == FASCIA) {
      let wheel = in.stuff == SUEDE;
      let p = in.local;
      let pixel = max(0.0003,max(footprint.x,footprint.y));
      let detail = 1.-smoothstep(0.0018,0.005,pixel);
      let nap = grit(vec2f(p.x,p.y+p.z)*415.)-0.5;
      light *= 1.+detail*nap*0.32;
      var seam = p.y-0.844;
      var turns = p.x*81.;
      if (wheel) {
        seam = length(p.xy)-0.176;
        turns = atan2(p.x,p.y)*17.825354;
        let crown = smoothstep(-0.32,0.84,n.y);
        light *= 0.40+0.62*crown;
        light += shaded_cabin*vec3f(0.024,0.028,0.035)*crown*crown*(1.+nap*detail);
        let grazing = 1.-saturate(abs(dot(n,v)));
        let pile = (0.008+0.074*grazing*grazing) * (0.76+0.36*n.y);
        light += shaded_cabin*pile*(1.+detail*nap*0.55);
      } else {
        // The broad curved dash roll catches the windscreen. The
        // instrument hood shades the roll directly behind it.
        let hood = (1.-smoothstep(0.19,0.25,abs(p.x+0.36)))*(1.-smoothstep(0.52,0.72,p.z));
        let roll = smoothstep(0.803,0.865,p.y)*(1.-smoothstep(0.865,0.89,p.y));
        // Satin twill below the stitched top rail. Fade the weave before
        // it aliases, retaining the broader reflected sweep under the lip.
        let weave = cos((p.x+0.61*p.y)*980.)*cos((p.x-1.46*p.y)*710.);
        let band = 1.-smoothstep(0.759,0.844,p.y);
        let sweep = 0.5+0.5*cos(12.*p.x+5.*v.x);
        light *= 1.+weave*0.19*band*(1.-smoothstep(0.001,0.003,pixel));
        light += shaded_cabin*vec3f(0.014,0.024,0.039)*(0.25+sweep)*band;
        let top = smoothstep(0.816,0.90,p.y);
        let reflected = reflect(v,n);
        let sky = smoothstep(-0.17,0.53,reflected.y);
        let shade = smoothstep(0.48,0.67,abs(p.x)+0.13*(p.z-0.63));
        let grazing = 1.-saturate(abs(dot(v,n)));
        let window = (0.024+0.054*sky+0.052*grazing*grazing)*top;
        let sun = in.sun*saturate(dot(n,frame.sun.xyz))*top*0.014;
        light += shaded_cabin*vec3f(0.58,0.76,1.)*(window+0.027*roll)+sun;
        light *= (1.-0.66*hood)*(1.-0.51*shade);
        if (p.z > 0.55) {
          // Broken, low-gloss flock lit through the windscreen. Occlude the
          // foot of the glass and the cage where they meet the pad.
          let grain = grit(p.xz*188.)-0.5;
          let fleece = 1.-smoothstep(0.002,0.008,max(footprint.x,footprint.z));
          let post = length(vec2f(abs(p.x)-0.654,p.z-0.739));
          let seal = smoothstep(0.778,0.896,p.z+0.12*p.x*p.x);
          let shadow = (1.-0.72*seal)*(0.36+0.64*smoothstep(0.02,0.12,post));
          let crown = smoothstep(0.558,0.638,p.z);
          let pad = light*(1.+0.52*grain*fleece)+shaded_cabin*vec3f(0.012,0.023,0.037)*sky;
          light = mix(light,demister(p,footprint,pad,shaded_cabin)*shadow,crown);
        }
      }
      let thread = 1.-smoothstep(0.0005,0.001+pixel,abs(seam));
      let stitch = 1.-smoothstep(0.22,0.40,abs(fract(turns)-0.5));
      light *= 1.-0.46*(1.-smoothstep(0.001,0.003+pixel,abs(seam)))*detail;
      if (wheel) {
        // Two interlocking rows meet at the inner join. Keep the stitch
        // count integral around the rim so the join never jumps at lock.
        let path = abs(fract(turns)-0.5)*0.009-0.00225;
        let lace = 1.-smoothstep(0.00035,0.0009+pixel,abs(abs(seam)-abs(path)));
        let braid = mix(lace,thread*stitch,smoothstep(0.0008,0.002,pixel));
        light += shaded_cabin*vec3f(0.245,0.162,0.072)*braid*detail;
      } else {
        light += shaded_cabin*vec3f(0.19,0.152,0.11)*thread*stitch*detail;
      }
    } else if (in.stuff == SPOKE) {
      // The countersinks sit in the same plane as the stamped spokes.
      // Resolve a narrow bevel around each opening before the black inset.
      let q = in.local.xy;
      let radius = length(q);
      let px = max(0.0003,length(footprint.xy));
      let ray = reflect(v,n);
      let sky = smoothstep(-0.36,0.45,ray.y);
      var glint = smoothstep(0.65,0.99,abs(dot(q/max(radius,0.001),vec2f(0.6,0.8))));
      if (radius > 0.055) {
        let along = max(abs(q.x),-q.y);
        let across = select(q.x,q.y+0.0292*abs(q.x),abs(q.x) > -q.y);
        let cut = min(min(length(vec2f(along-0.082,across))-0.011,
                          length(vec2f(along-0.117,across))-0.008),
                          length(vec2f(along-0.144,across))-0.005);
        let bevel = 1.-smoothstep(0.0004,0.0017+px,abs(cut));
        let edge = 0.033-0.018*(along-0.02)/0.161-abs(across);
        glint = max(bevel,1.-smoothstep(0.0004,0.0015+px,abs(edge)));
        light *= 0.58+0.42*smoothstep(0.054,0.069,radius);
      }
      light = light*(0.56+0.66*sky)+shaded_cabin*glint*vec3f(0.24,0.29,0.35);
    } else if (in.stuff == BEZEL) {
      // Broad windscreen reflection on satin metal, dark below the lip.
      let ray = reflect(v,n);
      let window = smoothstep(0.08,0.76,ray.y);
      let rim = smoothstep(0.09,0.48,ray.y)*(1.-smoothstep(0.48,0.85,ray.y));
      light = shaded_cabin*albedo*(0.21+0.94*window+1.32*rim);
    } else if (in.stuff == DIAL) {
      let q = vec2f(abs(in.local.x+0.36)-0.096,in.local.y-0.805)/0.063;
      light *= 1.-0.73*smoothstep(0.78,1.,length(q));
      let radius = length(q);
      let arc = 1.-smoothstep(0.008,0.045,abs(radius-0.946));
      let sheen = smoothstep(0.29,0.83,q.y+0.27*q.x-0.15*q.x*q.x);
      let glass_arc = 1.-smoothstep(0.,0.078,abs(radius-0.872));
      let wash = smoothstep(0.29,0.47,q.y+0.16*q.x-0.1*v.x);
      let dial_open = 0.45 + 0.55 * sky_open;
      light += cabin*dial_open*vec3f(0.038,0.059,0.086)*(sheen+arc*(0.56-0.4*q.y));
      light += vec3f(0.017,0.043,0.061)*glass_arc*(0.48+0.52*wash);
      light += vec3f(0.008,0.018,0.030)*wash*(1.-smoothstep(0.52,1.,radius));
    }
    return vec4f(through_air(light, in.p), 1.0);
  }
  if (in.stuff == ARCH_FABRIC) {
    // Thermal welds divide the inflated tube into panels. Pull the
    // highlights inward at the seam and bind both shoulders in ivory.
    let p = in.local;
    let top = p.y > 3.45 && abs(p.x) < 4.15;
    let along = select(p.y,abs(p.x),top);
    let px = max(0.001,select(footprint.y,footprint.x,top));
    let seam = fract(along/1.26)*1.26-0.63;
    let weld = stage_stripe(seam,0.017,px);
    let lip = stage_stripe(seam-0.021,0.006,px);
    let ripple = sin(31.*along + p.z*8.) * (1.-smoothstep(0.025,0.11,px));
    n = normalize(n+vec3f(0.,0.045*ripple+0.16*(lip-weld),0.));
    let sash = select(p.y-1.76-0.45*p.z,abs(p.x)-3.32+0.64*(p.y-4.5),top);
    let width = px + select(0.45*footprint.z,0.64*footprint.y,top);
    let trim = stage_stripe(sash,0.13,width)+stage_stripe(sash-0.25,0.038,width);
    let backing = stage_stripe(sash-0.075,0.31,width);
    albedo = mix(albedo,vec3f(0.012,0.029,0.046),backing);
    albedo = mix(albedo,vec3f(0.76,0.74,0.65),saturate(trim));
    albedo *= 1.+0.035*ripple-0.38*weld+0.20*lip;
  } else if (in.stuff == CHEQUERS) {
    let hem = min(4.1-abs(in.local.x),0.28-abs(in.local.y-3.78));
    let px = max(0.001,max(footprint.x,footprint.y));
    let print = stage_checks(in.local.xy,footprint.xy);
    let field = smoothstep(0.025-0.5*px,0.025+0.5*px,hem);
    albedo = mix(vec3f(0.015,0.023,0.032),albedo,field*print);
    albedo *= 0.76+0.24*smoothstep(0.,0.18,4.06-in.local.y);
  } else if (in.stuff == BANNER) {
    let x = in.local.x;
    let y = in.local.y;
    let px = max(0.003,max(footprint.x,footprint.y));
    albedo = flag_print(x,y,px,albedo);
    // Bias folds stretch out from the three mast ties. Keep the tension
    // creases fixed in the cloth while the larger waves move in pose.
    let tie = min(abs(y-2.21),min(abs(y-0.78),abs(y-3.95)));
    let fold = tie-0.47*x;
    let slack = (1.-smoothstep(0.04,0.21,px))*(1.-smoothstep(0.23,1.05,x));
    albedo *= 1.+slack*(0.17*stage_stripe(fold-0.08,0.039,px)-0.29*stage_stripe(fold,0.05,px));
  }
  let shade = street_shade(in.p);
  let direct = in.sun*(1.-shade);
  let facing = dot(n, frame.sun.xyz);
  let sky_open = in.color.a;
  // Open outdoor surfaces keep full sky and full direct sunlight. Deep enclosed cavities
  // (footwells, under dashboards, panel gaps) warm slightly and never crush to pure black.
  let warm_crevice = mix(vec3f(1.14, 1.01, 0.85), vec3f(1.0), sky_open);
  let sky_floor = 0.16 + 0.84 * sky_open;
  let sky = sky_light(n) * sky_floor * warm_crevice * (1.-0.25*shade);
  let sun_reach = smoothstep(0.0, 0.35, sky_open);
  var color = albedo * (direct * max(facing, 0.0) * sun_reach + sky);
  if (in.stuff == ROTOR_FACE) {
    // The rotor turns in wheel space. Slots end short of the hat and
    // the outer lip. Fade fine grinding marks before they alias.
    let q = in.local.yz;
    let r = length(q);
    let px = max(0.0002,length(footprint.yz));
    let band = smoothstep(0.285,0.306,r)*(1.-smoothstep(0.487,0.504,r));
    let detail = 1.-smoothstep(0.009,0.034,px);
    let angle = atan2(q.y,q.x);
    let cuts = abs(fract(angle*1.9098593+0.86*r+0.5)-0.5);
    let slot = (1.-smoothstep(0.009,0.022+px*2.,cuts))*detail
      * smoothstep(0.315,0.338,r)*(1.-smoothstep(0.456,0.476,r));
    let grain = 1.+0.12*sin(493.*r)*(1.-smoothstep(0.002,0.009,px));
    // The slots turn with the disc. Cancel wheel spin for the sheen.
    let upright = angle-in.lamps;
    let brushed = 0.61+0.46*cos(upright*2.+0.7)+0.12*cos(upright*4.);
    let sky_band = sky_mirror(reflect(v,n),0.34)*brushed;
    let iron = (color*0.54+sky_band*0.22)*grain*(1.-0.92*slot);
    let hat = color*(0.14+0.24*smoothstep(0.242,0.26,r));
    color = mix(hat,iron,band);
  } else if (in.stuff == STONE_GUARD) {
    // Woven protection in front of the radiator. Average each layer
    // separately once the projected wires or fins approach a pixel.
    let xy = in.local.xy;
    let side = abs(xy.x) > 0.48;
    let cell = vec2f(23.,32.);
    let q = xy*cell;
    let phase = abs(fract(vec2f(q.x+q.y,q.x-q.y)+0.5)-0.5);
    let w = dot(footprint.xy,cell);
    let wire = 1.-smoothstep(0.032,0.093+w*0.44,min(phase.x,phase.y));
    let mesh = mix(wire,0.24,smoothstep(0.16,0.5,w));
    let tubes = cos(6.2831853*xy.y*56.)*(1.-smoothstep(0.002,0.009,footprint.y));
    let recess = select(0.35+0.23*tubes,0.075,side);
    let halfSize = select(vec2f(0.412,0.071),vec2f(0.0825,0.049),side);
    let centre = select(vec2f(0.,0.379),vec2f(0.6185,0.379),side);
    let gap = halfSize-abs(abs(xy)-centre);
    let shade = 0.32+0.68*smoothstep(0.,0.038,min(gap.x,gap.y));
    color *= shade*mix(recess,1.12,mesh);
  } else if (in.stuff == FORGING) {
    let r = length(in.local.yz);
    let falloff = 0.62+0.38*smoothstep(0.20,0.33,in.local.x);
    let reflected = sky_mirror(reflect(v,n),0.27);
    color = (color*0.84+reflected*sqrt(albedo)*0.28)*falloff;
    let px = max(length(footprint.yz),0.0001);
    let detail = 1.-smoothstep(0.018,0.065,px);
    if (r < 0.205) {
      // A raised shoulder, recessed seats and five polished hexes.
      let q = in.local.yz;
      let shoulder = smoothstep(0.165,0.20,r);
      color *= 1.-0.48*shoulder;
      if (r > 0.078 && detail > 0.) {
        let a = (fract(atan2(q.y,q.x)*0.7957747+0.5)-0.5)*1.2566371;
        let d = vec2f(r*cos(a)-0.133,r*sin(a));
        let hex = max(abs(d.y),dot(abs(d),vec2f(0.8660254,0.5)));
        let recess = 1.-smoothstep(0.039,0.044+px,length(d));
        let lug = 1.-smoothstep(0.020,0.025+px,hex);
        let facet = 0.32+0.66*smoothstep(-0.015,0.012,d.x-0.4*d.y);
        let bolt = mix(color*0.074,sky*facet+reflected*0.27,lug);
        color = mix(color,bolt,recess*detail);
      }
      let rim = 1.-smoothstep(0.003,0.006+px,abs(r-0.070));
      let mark = (1.-smoothstep(0.004,0.009+px,abs(q.x+0.013-0.53*abs(q.y))))*
        (1.-smoothstep(0.035,0.048,abs(q.y)));
      let cap = color*vec3f(0.032,0.056,0.11)+sky*(0.58*rim+mark*detail);
      color = mix(color,cap,1.-smoothstep(0.074,0.079+px,r));
    }
  } else if (in.stuff == ARCH_FABRIC) {
    let rim = 1.-saturate(-dot(n,v));
    color += sqrt(albedo)*sky*(0.06+0.38*rim*rim);
    color += albedo*direct*max(-facing,0.)*0.19;
  } else if (in.stuff == CHEQUERS) {
    // At night the board is lit through the fabric, including its ink.
    color += albedo * (in.lamps*14.+direct*max(-facing,0.)*0.23);
  } else if (in.stuff == BANNER) {
    color += albedo * direct * max(-facing,0.) * 0.32;
  } else if (in.stuff == FEATHER) {
    // Sunlight glows through a wing.
    color += albedo * direct * max(-facing, 0.0) * 0.45;
  } else if (in.stuff == SHELL) {
    // Curved stitched baffles follow the garment even when the limbs swing.
    let p = in.local;
    let close = 1.0-smoothstep(6.0,16.0,length(in.p));
    let width = max(footprint.y, max(footprint.x,footprint.z));
    let detail = close * (1.0-smoothstep(0.009,0.037,width));
    // The cap is rib knit. Keep the jacket channels below the collar.
    let knit = smoothstep(1.66,1.70,p.y);
    let phase = fract((p.y + 0.18*p.x*p.x + 0.028*sin(p.z*15.0)) * 9.5);
    let seam = smoothstep(0.0,0.085+width*3.0,min(phase,1.0-phase));
    let pleat = sin(92.0*p.y + 17.0*p.x + 2.5*sin(17.0*p.z+8.0*p.x));
    let channel = sin(phase*6.283);
    let slope = -0.39*channel + 0.115*pleat;
    // Tilt light towards the sky across the upper lip of each padded
    // section. Project onto the tangent plane to leave the shoulders round.
    let up = vec3f(0.,1.,0.) - n*n.y;
    let cloth = normalize(n + up*slope*detail*(1.0-knit));
    let grazing = 1.0 - saturate(-dot(v,cloth));
    let rib = cos((p.x-p.z)*346.0)*(1.0-smoothstep(0.002,0.009,width));
    let thread = mix(0.65+0.35*seam,1.0+0.13*rib,knit);
    let sheen = 0.19*pow(max(dot(cloth,normalize(frame.sun.xyz-v)),0.),14.0);
    let bounce = sky * (1.0 + 0.46*(cloth.y-n.y));
    let sunlit = direct * max(dot(cloth,frame.sun.xyz),0.) * sun_reach;
    let nylon = albedo*(bounce+sunlit)+sqrt(albedo)*sunlit*sheen*(1.0-knit);
    color = mix(color,nylon*thread,detail) + sky * 0.14 * grazing*grazing;
    // One broad band on blue, two narrow ones on orange. Measure on
    // the unposed cloth and filter over a pixel as the partner recedes.
    let pair = albedo.r > albedo.b;
    let centre = select(1.722,1.076,in.lamps > 0.);
    let y = p.y-centre;
    let half_px = max(0.0005,0.5*footprint.y);
    let two = tape_coverage(y-0.029,0.012,half_px)+tape_coverage(y+0.029,0.012,half_px);
    let tape = select(tape_coverage(y,0.023,half_px),two,pair)*(1.-smoothstep(0.04,0.13,half_px));
    let night = driving_dark();
    let silver = vec3f(0.81,0.88,0.87)*(sky+sunlit+vec3f(0.092*night));
    color += night*albedo*(0.049+0.062*grazing*grazing)*thread;
    color = mix(color,silver,tape);
    // The final headlight pass should pick up the tape, too.
    albedo = mix(albedo,vec3f(1.45),tape);
  } else if (in.stuff != DULL && in.stuff != TREAD) {
    let glass = in.stuff == GLASS;
    if (in.stuff == ENAMEL) {
      // Slight crown on the pressed doors, deep rocker shadow under the sill.
      let y = in.local.y;
      let side = 1.0 - abs(n.y);
      n = normalize(n + vec3f(0.0,side*clamp((y-0.75)*0.46,-0.17,0.18),0.0));
      color *= mix(0.46,1.0,smoothstep(0.22,1.05,y));
    }
    let lens = in.stuff >= STOP_LENS && in.stuff <= AMBER_LENS;
    let strip = in.stuff == TAIL_LAMP || in.stuff == STOP_STRIP || in.stuff == RUNNING_STRIP;
    let head = in.stuff == HEAD_LENS || in.stuff == SPOT_LENS;
    let coated = in.stuff == CLEARCOAT || in.stuff == STAGE_PANEL;
    let lacquer = coated || lens || strip || head;
    if (lens) { color = optics(in, footprint.xy, color); }
    let metal = in.stuff == BRUSHED;
    let rough = select(select(0.22, 0.086, lacquer), 0.065, glass);
    let nv = clamp(-dot(n,v),0.,1.);
    let mirror = 0.045 + 0.955 * pow(1.0 - nv, 5.0);
    let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
    // Broaden a sun highlight when the pixel spans several normals.
    let r2 = rough * rough + select(0.,min(0.04,0.22*spread),coated || glass || metal);
    let k = h * h * (r2 - 1.0) + 1.0;
    // A bend in the metal too fine for the model always catches the sun somewhere.
    let glint = min(r2 / (k * k) * 0.25 / max(-dot(n, v), 0.15), 60.0) * max(facing, 0.0);
    let ray = reflect(v, n);
    if (head) { color = driving_lens(in,footprint.xy,color,ray,nv); }
    var environment = sky_mirror(ray, rough);
    if (glass || lacquer || metal) {
      let distance = length(in.p);
      let blur = select(select(0.038,0.014,glass),select(0.022,0.009,glass),ULTRA);
      environment = roadside(ray, environment, blur, distance, ULTRA && distance < 23.);
      // Reuse the mirrors' actual cambered road cuts for downward panel rays.
      // Traffic and buildings can still occlude this return.
      if (ULTRA && road_view.header.z > 0. && ray.y < -0.015 && distance < 23.) {
        let bed = mirror_road(in.p,ray,environment,in.sun,blur);
        environment = mix(environment,bed,(1.-smoothstep(15.,23.,distance))*smoothstep(0.015,0.08,-ray.y));
      }
      if (glass || coated || metal) {
        environment = street_return(in.p,ray,environment,in.sun,max(blur,min(0.085,sqrt(spread))));
      }
      if ((RICH || !coated) && road_view.header.y > 0. && distance < 23. && abs(ray.y)<0.83) {
        let traffic = passing_car(in.p, ray, environment, in.sun, blur, false);
        environment = mix(traffic, environment, smoothstep(15.,23.,distance));
      }
    }
    if (glass) {
      environment *= vec3f(0.78,0.88,0.96);
      color *= 0.27;
    }
    // A broad pigment lobe under the clear layer stays tinted even
    // where the reflected sky is white. Darken the return below the doors.
    let tall_rig = coated && in.lamps > 0.001 && in.local.y > 0.55 && in.local.z > -4.8 && in.local.z < 3.8 && (abs(in.local.x) > 1.15 || in.local.z < -3.8);
    if (coated) {
      let flake = 0.108 / (1.0 - 0.892*h*h);
      let base = 0.17 * flake * flake * max(facing,0.0);
      let bounce = 0.10 * smoothstep(-0.5,0.5,ray.y) * sky_open;
      let car_sill = mix(0.44,0.87,smoothstep(0.16,0.81,in.local.y));
      let rig_sill = mix(0.46,0.94,smoothstep(0.72,1.86,in.local.y));
      let sill = select(car_sill, rig_sill, tall_rig);
      color = (color + sqrt(albedo) * (direct * base * sun_reach + environment * bounce)) * sill;
    }
    var fresnel = mix(mirror, 1.0, select(select(0.0,0.087,lacquer), 0.29, glass));
    if (coated || glass) {
      let normal = select(select(0.105, 0.155, tall_rig), 0.135, glass);
      fresnel = mix(normal,1.-rough,pow(1.-nv,select(5.,4.0,tall_rig)));
    }
    let peak = select(glint,glint/(1.+0.22*glint),glass || coated);
    color = color * (1.0 - fresnel) + (environment * in.color.a + direct * peak) * fresnel;
    // On clearcoat the flat signal carries wear instead of a lamp.
    // Cover the reflection as well as the base paint with matte grit.
    if (tall_rig && in.local.y < 1.98) {
      let rf = rig_road_film(in.local, footprint, in.lamps);
      let winter = frame.white.z;
      let crust = smoothstep(0.72, 1.24, rf.y);
      let brine = mix(vec3f(0.15, 0.15, 0.145), vec3f(0.74, 0.78, 0.82), crust);
      let soil = mix(vec3f(0.22, 0.15, 0.09) * rf.y, brine, winter);
      color = mix(color, soil * (sky + direct * max(facing, 0.)), rf.x);
      // Dark wet meltwater streaks dampen paint & keep a subtle wet sheen.
      let wet_tint = vec3f(0.07, 0.08, 0.085) * (sky + direct * max(facing, 0.) * 0.7) + environment * 0.18;
      color = mix(color, wet_tint, rf.z * (0.45 + 0.55 * winter));
      albedo = mix(albedo, soil, rf.x);
    } else if (coated && in.lamps > 0.001 && in.local.y < 1.12) {
      let dust = gravel_film(in.local, footprint, in.lamps);
      // Winter spray dries pale at the wheel arches and across the wake.
      // Reuse the filtered, body-local grit for the broken salt crust.
      let winter = frame.white.z;
      let crust = smoothstep(0.78, 1.27, dust.y);
      let brine = mix(vec3f(0.19,0.18,0.16), vec3f(0.74,0.78,0.81), crust);
      let soil = mix(vec3f(0.235,0.153,0.089) * dust.y, brine, winter);
      color = mix(color, soil * (sky + direct * max(facing,0.)), dust.x);
      albedo = mix(albedo,soil,dust.x);
    }
    if (metal) {
      let specular = mix(albedo, vec3f(1.0), mirror);
      color = albedo * sky * 0.24 + specular * (environment * in.color.a + direct * min(glint, 5.0));
    }
    if (in.stuff == BACKUP_LAMP) { color += vec3f(6.0, 6.3, 6.6) * in.lamps; }
    if (in.stuff == LAMP) { color += vec3f(9.0, 8.4, 7.0) * in.lamps * max(-dot(n, v), 0.0); }
    // Keep the red channel below the highlight roll-off that bleaches
    // saturated colours toward white under night exposure.
    if (strip) {
      // Local spacing keeps the pattern attached to the lens through a turn.
      // Fade each axis separately before the individual emitters alias.
      let pitch = vec3f(38., 45., 38.);
      let weight = vec3f(1.) - smoothstep(vec3f(0.14), vec3f(0.46), footprint * pitch);
      let rib = cos(6.2831853 * in.local * pitch) * weight;
      let diffuser = 1. + dot(rib,vec3f(0.22,0.12,0.11));
      color = color * (0.71 + 0.24*diffuser) + vec3f(1.28, 0.012, 0.004) * min(in.lamps, 1.08) * diffuser;
    }
  }
  let night_fill = headlamps(in.p);
  // Keep direct headlamp beams unattenuated, while deep cabin crevices darken the dim night sky fill.
  let night_dim = driving_dark() * vec3f(0.018, 0.032, 0.063);
  let night_beam = max(night_fill - night_dim, vec3f(0.0));
  color += albedo * (night_beam + night_dim * sky_floor + strip_light(in.p,n));
  if (in.stuff == STAGE_PANEL && dot(in.p,in.p) < 625.) {
    color *= mix(stage_pressing(in.local,footprint),1.,smoothstep(12.,25.,length(in.p)));
  }
  return vec4f(through_air(color, in.p), 1.0);
}

// Depth only, with the same vertex placement as the colour pass.
@fragment fn nearest(in: V) -> @location(0) vec4f {
  return vec4f(0.);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let dn = fwidth(in.n);
  let pixel = fwidth(in.local);
  let color = surface(in,pixel,dot(dn,dn));
  return vec4f(color.rgb,1.-in.cutout);
}

// Curved road and competition glazing. The patterns live on the curved sheet, with
// pixel coverage from its projected derivatives rather than camera range.
fn stage_glass(in: V, px: vec2f, base: vec4f) -> vec4f {
  let uv = in.local.xy;
  let pane = in.local.z;
  let edge = min(uv,1.-uv);
  let light = sky_light(vec3f(0.,1.,0.)) + in.sun * max(0.,dot(normalize(in.n),frame.sun.xyz));
  let seal = vec3f(0.008,0.011,0.016);
  let reveal = vec2f(0.018,0.041);
  let clear = smoothstep(reveal-px*0.5,reveal+px*0.5,edge);
  var mask = 1.-clear.x*clear.y;
  var ink = seal;
  var transmission = base;
  var emission = vec3f(0.);
  if (pane < 1.5 || abs(pane-4.) < 0.1 || abs(pane-7.) < 0.1) {
    // Copper demister wires and the two bus bars bonded to the rear screen.
    let pitch = 0.084;
    let wire = stage_stripe(uv.y-0.5-pitch*clamp(round((uv.y-0.5)/pitch),-5.,5.),0.0019,px.y);
    let bus = stage_stripe(edge.x-0.054,0.0038,px.x)*stage_stripe(uv.y-0.5,0.435,px.y);
    let grid = max(wire*smoothstep(0.048,0.055,edge.x),bus);
    ink = mix(ink,vec3f(0.31,0.14,0.062),grid);
    mask = max(mask,grid*0.84);
    // The estate has a physical stop strip in the spoiler.
    if (abs(pane-4.) > 0.1) {
      // A third stop lamp under the roof lip, visible above the wing.
      let centre = uv-vec2f(0.5,0.885);
      let box = stage_stripe(centre.x,0.154,px.x)*stage_stripe(centre.y,0.062,px.y);
      let lens = stage_stripe(centre.x,0.143,px.x)*stage_stripe(centre.y,0.042,px.y);
      let diode = 0.92+0.08*cos(centre.x*376.99)*(1.-smoothstep(0.003,0.009,px.x));
      ink = mix(ink,seal,box);
      ink = mix(ink,vec3f(0.15,0.003,0.002),lens);
      emission = vec3f(2.8,0.025,0.004)*in.lamps*diode*lens;
      mask = max(mask,box);
    }
  } else if (pane < 2.5) {
    // Opaque sun strip and two blades parked against the scuttle.
    let top = smoothstep(0.855-px.y*0.5,0.855+px.y*0.5,uv.y);
    let slash = stage_stripe(edge.x-0.143-0.29*(uv.y-0.855),0.022,px.x+0.29*px.y);
    ink = mix(ink,mix(vec3f(0.008,0.033,0.108),vec3f(0.81,0.065,0.014),slash),top);
    mask = max(mask,top);
    let u = uv.x-select(0.265,0.724,uv.x>0.495);
    let blade = stage_stripe(uv.y-0.122-0.12*u,0.011,px.y+0.12*px.x)*stage_stripe(u,0.204,px.x);
    let arm = stage_stripe(uv.y-0.115-0.37*u,0.009,px.y+0.37*px.x)*stage_stripe(u+0.111,0.112,px.x);
    mask = max(mask,max(arm,blade));
  } else if (pane < 3.5) {
    // A sliding polycarbonate vent in two channels, with a pull at the front.
    let d = uv-vec2f(0.66,0.345);
    let rail = stage_stripe(abs(d.y)-0.206,0.012,px.y)*stage_stripe(d.x,0.184,px.x);
    let edge_light = stage_stripe(abs(d.y-0.018)-0.206,0.005,px.y)*stage_stripe(d.x,0.184,px.x);
    let lip = stage_stripe(abs(d.x)-0.101,0.0035,px.x)*stage_stripe(d.y,0.208,px.y);
    let pull = stage_stripe(d.x-0.087,0.006,px.x)*stage_stripe(d.y,0.060,px.y);
    let panel = stage_stripe(d.x,0.101,px.x)*stage_stripe(d.y,0.206,px.y);
    transmission = mix(base,vec4f(base.rgb*1.24,0.76),0.65*panel);
    ink = mix(ink,vec3f(0.39,0.46,0.51),max(lip,edge_light));
    mask = max(mask,max(max(rail,edge_light),max(lip*0.86,pull)));
  } else if (pane < 5.5 || pane > 7.5) {
    // Graduated solar tint on the road cars, clear below the header.
    let tint = smoothstep(0.78,0.976,uv.y);
    transmission = mix(base,vec4f(base.rgb*vec3f(0.29,0.51,0.63),0.89),tint);
  }
  let near = 1.-smoothstep(9.,19.,length(in.p));
  return mix(base,mix(transmission,vec4f(through_air(ink*light+emission,in.p),1.),mask),near);
}

// The far pane absorbs the view through the cabin without a second sky
// reflection. Front-facing glass becomes reflective at grazing angles.
// Distances in metres on the raked front pane. Return rubber, spine and
// water removed. The return stroke keeps the arc clear as the blade parks.
fn wipe(q: vec2f, dir: vec2f, phase: f32, aa: f32) -> vec3f {
  let along = dot(q,dir);
  let side = dot(q,vec2f(dir.y,-dir.x));
  let r = length(q);
  let blade = 1.-smoothstep(0.004-aa,0.004+aa,max(abs(side),abs(along-0.378)-0.255));
  let arm = 1.-smoothstep(0.005-aa,0.005+aa,max(abs(side+0.016*sin(8.*along)),abs(along-0.185)-0.185));
  let edge = blade*(1.-smoothstep(0.0005,0.001+aa,abs(side-0.002)));
  let arc = smoothstep(0.105,0.13,r)*(1.-smoothstep(0.628,0.644,r))
    *smoothstep(-aa,aa,-q.x-0.05084*q.y)*smoothstep(-aa,aa,q.y+0.10033*q.x);
  // Invert the cosine drive to find the last crossing of this bead.
  // The two crossings coincide at the tip. Age wraps at the parked end.
  let theta = acos(clamp(-q.x/max(r,0.001),0.,1.));
  let out_time = acos(clamp((0.81-theta)/0.71,-1.,1.))/6.2831853;
  let age = min(fract(phase-out_time),fract(phase+out_time));
  return vec3f(max(arm,blade),edge,arc*(1.-smoothstep(0.08,0.65,age)));
}

fn wet_screen(uv: vec2f, pixel: vec2f, phase: f32, pickup: bool) -> vec4f {
  // Express the blade path in units of one linkage, including the longer
  // pickup blades and the bow from the scuttle to the roof.
  let half = select(0.756-0.166*uv.y, (0.86-0.17*uv.y)/1.16, pickup);
  let rise = select(0.755,0.91/1.16,pickup);
  let p = vec2f((2.*uv.x-1.)*half,rise*uv.y);
  let angle = 0.10+0.71*(1.-cos(6.2831853*phase));
  let dir = vec2f(-cos(angle),sin(angle));
  let aa = max(0.0005,0.65*max(pixel.x*1.45,pixel.y*rise));
  let a = wipe(p-vec2f(select(0.,-0.03,pickup),-0.025),dir,phase,aa);
  let b = wipe(p-vec2f(0.644,-0.025),dir,phase,aa);
  let w = max(a,b);
  // Stable jitter on the glass so the beads stay put during head motion.
  let grid = p*vec2f(37.,31.);
  var seed = fract(floor(grid).xyx*vec3f(0.1031,0.1030,0.0973));
  seed += dot(seed,seed.yzx+33.33);
  let rnd = fract((seed.xxy+seed.yzz)*seed.zyx);
  let offset = fract(grid)-0.5-(rnd.xy-0.5)*0.49;
  let radius = 0.045+0.119*rnd.z*rnd.z;
  let blur = min(0.085,aa*32.);
  let drop = 1.-smoothstep(radius-blur,radius+blur,length(offset));
  let glint = smoothstep(0.10,0.68,(offset.y-0.4*offset.x)/radius);
  let water = drop*(0.19+0.38*glint)*(1.-0.97*w.z)*frame.road.x;
  let bead = mix(vec3f(0.018,0.034,0.044),vec3f(1.1,1.24,1.39),glint);
  let rubber = vec3f(0.008,0.012,0.016)+w.y*vec3f(0.095,0.11,0.128);
  let alpha = w.x+(1.-w.x)*water;
  return vec4f((rubber*w.x+bead*water*(1.-w.x))/max(0.0001,alpha),alpha);
}

@fragment fn window(in: V) -> @location(0) vec4f {
  let pane = glazing_color(in);
  return vec4f(pane.rgb,pane.a*(1.-in.cutout));
}

fn glazing_color(in: V) -> vec4f {
  let dn = fwidth(in.n);
  let px = max(fwidth(in.local.xy),vec2f(0.0001));
  let angle = dot(normalize(in.n), -normalize(in.p));
  if (in.stuff == GLASS && in.lamps < -1.) {
    let pickup = abs(in.local.z-8.) < 0.1;
    if (!pickup && abs(in.local.z-2.) > 0.1 && abs(in.local.z-5.) > 0.1) { discard; }
    let wet = wet_screen(in.local.xy,px,-in.lamps-2.,pickup);
    // The road cars' A-pillars wrap inward over the curved glass.
    // Clip the effect to the daylight opening, including at TV resolution.
    let edge = min(in.local.xy,1.-in.local.xy);
    let seal = select(vec2f(0.018,0.018),vec2f(0.064,0.025),in.local.z>3.5);
    let open_pane = smoothstep(seal-px*0.5,seal+px*0.5,edge);
    return vec4f(wet.rgb,wet.a*open_pane.x*open_pane.y);
  }
  if (in.stuff == 255u) {
    if (angle <= 0.) { discard; }
    let rim = 1.-smoothstep(0.,0.62,angle);
    let light = 0.22 + 0.36*max(0.,in.n.y) + 0.52*rim;
    return vec4f(through_air(light*vec3f(0.27,0.72,0.96),in.p),in.lamps*(0.28+0.39*rim));
  }
  if (angle < 0.0) {
    return vec4f(through_air(vec3f(0.013,0.022,0.032), in.p), 0.69);
  }
  let opacity = mix(select(0.60,0.45,in.local.z>3.5), 0.97, pow(1.0 - min(angle, 1.0), 3.0));
  let base = vec4f(surface(in, vec3f(0.),dot(dn,dn)).rgb, opacity);
  if (in.stuff == GLASS && in.local.z > 0.5 && dot(in.p,in.p)<361.) {
    return stage_glass(in,px,base);
  }
  return base;
}
