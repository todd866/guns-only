// Shared by the live panel and the instrument sheet for a saved pilot view.
// Seven-segment strokes in local digit space. Evaluate only the cell under this pixel.
fn digits(p: vec2f, value: f32, places: u32, footprint: f32, pad: bool) -> f32 {
  let cell = p.x + 0.5 * f32(places);
  if (cell < 0.0 || cell >= f32(places) || abs(p.y) > 0.87) { return 0.0; }
  let power = places - 1u - u32(cell);
  let scales = array<u32, 5>(1u, 10u, 100u, 1000u, 10000u);
  let tens = scales[min(power, 4u)];
  let n = u32(round(max(value, 0.0)));
  if (!pad && power > 0u && n < tens) { return 0.0; }
  let segments = array<u32, 10>(63u,6u,91u,79u,102u,109u,125u,7u,127u,111u);
  let mask = segments[(n / tens) % 10u];
  let x = fract(cell) - 0.5;
  let y = abs(p.y);
  let horizontal = select(select(1u,8u,p.y>0.0),64u,y<0.34);
  let side = select(select(32u,16u,p.y>0.0),select(2u,4u,p.y>0.0),x>0.0);
  // Signed distances to the nearest lit stroke. A projected stroke can be
  // narrower than one pixel when the pilot is looking past the panel.
  let h = max(abs(x)-0.30, min(y,abs(y-0.68))-0.078);
  let v = max(abs(abs(x)-0.33)-0.078, abs(y-0.34)-0.29);
  let d = min(select(1.0,h,(mask & horizontal)!=0u), select(1.0,v,(mask & side)!=0u));
  let aa = clamp(footprint,0.008,0.16);
  return 1.0-smoothstep(-aa,aa,d);
}

// The small legends belong to the display surface. Five columns, four rows
// in the first word and three in the second, read from top to bottom.
const LABEL_A = vec2u(0x7463fu, 0x4631u);
const LABEL_O = vec2u(0x74631u, 0x462eu);
const LABEL_V = vec2u(0x8c631u, 0x4544u);
const LABEL_I = vec2u(0x71084u, 0x108eu);
const LABEL_C = vec2u(0x74610u, 0x422eu);
const LABEL_M = vec2u(0x8eeb5u, 0x4631u);
const LABEL_D = vec2u(0xf4631u, 0x463eu);
const LABEL_P = vec2u(0xf463eu, 0x4210u);
const LABEL_W = vec2u(0x8c635u, 0x5771u);
const LABEL_R = vec2u(0xf463eu, 0x5251u);
const LABEL_T = vec2u(0xf9084u, 0x1084u);
const LABEL_K = vec2u(0x8ca98u, 0x5251u);
const LABEL_B = vec2u(0xf463eu, 0x463eu);
const LABEL_F = vec2u(0xfc21eu, 0x4210u);

const LABEL_L = vec2u(0x84210u, 0x421fu);
const LABEL_S = vec2u(0x7c20eu, 0x043eu);
const LABEL_H = vec2u(0x8c63fu, 0x4631u);
const LABEL_G = vec2u(0x74617u, 0x462eu);

fn legend(p: vec2f, letter: vec2u) -> f32 {
  let cell = vec2i(floor(p + vec2f(2.5,3.5)));
  if (any(cell < vec2i(0)) || cell.x >= 5 || cell.y >= 7) { return 0.0; }
  let bit = select(19,34,cell.y >= 4) - cell.y*5 - cell.x;
  return f32((select(letter.x,letter.y,cell.y>=4) >> u32(bit)) & 1u);
}

fn page_tag(p: vec2f, a: vec2u, b: vec2u, c: vec2u) -> f32 {
  let offset = vec2f(6.0,0.0);
  return max(legend(p+offset,a),max(legend(p,b),legend(p-offset,c)));
}

// Signed distance in screen-face units. The two-unit face spans the UV
// interval [0,1], so one UV pixel covers a half-width on either side.
// MSAA alone only smooths the bezel, not the marks inside a triangle.
fn dial_line(distance: f32, half_width: f32, footprint: f32) -> f32 {
  return 1.0-smoothstep(half_width-footprint,half_width+footprint,abs(distance));
}

// Lower pedestal. The compass card rotates under the fixed aircraft and
// lubber marks. Inbound course and lateral error share the approach receiver
// with the right display. Glide guidance stays on the electronic display.
fn course_indicator(p: vec2f, heading: f32, approach: vec4f, aa: f32) -> vec3f {
  let r = length(p);
  let paper = vec3f(0.85,0.81,0.68);
  let yellow = vec3f(1.0,0.60,0.065);
  var c = vec3f(0.006,0.007,0.008);
  let thin = max(0.009,0.65*aa);
  if (r > 0.58 && r < 0.94) {
    let bearing = atan2(p.x,-p.y+0.000001)+heading;
    let tick = round(bearing*36.0/3.14159265);
    let major = tick == 2.0*round(tick*0.5);
    let depth = select(0.876,0.813,major);
    let t = r * abs(bearing-tick*(3.14159265/36.0));
    let mark = max(t-select(thin*0.62,thin,major),depth-r);
    c=mix(c,paper,1.0-smoothstep(-aa,aa,mark));
    // Rotate each legend with its 30 degree sector. Compass numbers are
    // tens of degrees. Use cardinal letters at the four quadrants.
    let sector = round(bearing*6.0/3.14159265);
    let n = u32(sector+12.0)%12u;
    let delta = bearing-sector*(3.14159265/6.0);
    let q = vec2f(r*sin(delta),0.693-r*cos(delta));
    var ink = 0.0;
    if (n%3u == 0u) {
      let cardinals = array<vec2u,4>(vec2u(0x8e6b5u,0x4e31u),vec2u(0xfc21eu,0x421fu),
                                      vec2u(0x7c20eu,0x043eu),LABEL_W);
      ink=legend(q/0.027,cardinals[n/3u]);
    } else {
      let count = select(1u,2u,n>3u);
      ink=digits(q/0.112,f32(n*3u),count,aa/0.112,false);
    }
    c=mix(c,paper,ink);
  }
  // Two fixed white pointers outside the card and a recessed centre.
  let pointer = max(abs(p.x)-0.64*(abs(p.y)-0.846),r-0.986);
  c=mix(c,paper,1.0-smoothstep(-aa,aa,pointer));
  c=mix(c,paper*0.42,dial_line(r-0.571,thin,aa));
  if (dot(approach.xy,approach.xy)>0.5) {
    let along = dot(p,vec2f(approach.x,-approach.y));
    let across = dot(p,approach.yx);
    let shaft = max(abs(across)-0.021,abs(abs(along)-0.424)-0.132);
    let arrow = max(abs(across)-0.58*(0.58-along),0.414-along);
    let dots = length(vec2f(abs(abs(across)-0.291)-0.097,along));
    let bar = max(abs(across-0.388*approach.z)-0.021,abs(along)-0.27);
    c=mix(c,paper,dial_line(dots,0.026,aa));
    c=mix(c,yellow,1.0-smoothstep(-aa,aa,min(bar,min(shaft,arrow))));
  }
  let fuselage = max(abs(p.x)-0.021,abs(p.y)-0.208);
  let wing = max(abs(p.y+0.035)-0.018,abs(p.x)-0.183);
  let tail = max(abs(p.y-0.152)-0.016,abs(p.x)-0.078);
  let plane = min(fuselage,min(wing,tail));
  c=mix(c,vec3f(0.003),1.0-smoothstep(0.009-aa,0.009+aa,plane));
  return mix(c,paper,1.0-smoothstep(-aa,aa,plane));
}

// F-16 flight instruments workbook, figures 1 and 2. Clock angles
// estimated from the drawing (judgement). The long approach arc and
// compressed upper range must agree for the pointer and every tick.
fn speed_angle(knots: f32) -> f32 {
  let k = clamp(knots,80.0,850.0);
  if (k <= 200.0) { return 90.0 + (k-150.0)*1.02; }
  if (k <= 300.0) { return 141.0 + (k-200.0)*0.51; }
  if (k <= 400.0) { return 192.0 + (k-300.0)*0.39; }
  return 231.0 + (k-400.0)*0.24;
}

fn speed_face(p: vec2f, knots: f32, mach: f32, aa: f32) -> vec3f {
  let r = length(p);
  let white = vec3f(0.87,0.84,0.72);
  let angle = atan2(p.x,-p.y+0.000001);
  let clock = degrees(angle)+select(0.0,360.0,angle<0.0);
  var c = vec3f(0.003);
  if (r>0.59) {
    var k = 150.0+(clock-90.0)/1.02;
    if (clock>231.0) { k=400.0+(clock-231.0)/0.24; }
    else if (clock>192.0) { k=300.0+(clock-192.0)/0.39; }
    else if (clock>141.0) { k=200.0+(clock-141.0)/0.51; }
    let step = select(10.0,50.0,k>400.0);
    let tick = clamp(round(k/step)*step,80.0,850.0);
    let delta = radians(clock-speed_angle(tick));
    let major = tick==100.0*round(tick/100.0);
    let tooth = max(abs(delta)-0.31*(r-0.79),r-0.955);
    let mark = max(abs(delta)-0.009,abs(r-0.906)-0.049);
    c=mix(c,white,1.0-smoothstep(-aa,aa,select(mark,tooth,major)));
    let number = clamp(round(k/100.0),1.0,8.0);
    let a = radians(speed_angle(100.0*number));
    let q = p-vec2f(sin(a),-cos(a))*0.727;
    var label = digits(q/0.112,number,1u,aa/0.112,true);
    // The intermediate 150 knot mark is at three o'clock.
    if (abs(clock-90.0)<14.0) {
      let f = p-vec2f(0.731,0.0);
      let point = dial_line(length(f-vec2f(-0.021,0.058)),0.022,aa);
      let one = digits((f+vec2f(0.095,0.0))/0.091,1.0,1u,aa/0.091,true);
      let five = digits((f-vec2f(0.054,0.0))/0.091,5.0,1u,aa/0.091,true);
      label = max(point,max(one,five));
    }
    c=mix(c,white,label);
  }
  // The fixed index reads the moving scale in the top window. Only show
  // graduations in the documented range. No extrapolated Mach numbers.
  let window = abs(angle)<0.62 && r>0.16;
  if (r<0.61 && !window) { c=vec3f(0.022,0.024,0.025); }
  c=mix(c,white*0.5,dial_line(r-0.609,0.006,aa));
  if (window && r<0.61) {
    let value = mach+angle/3.6;
    let mark = round(value*50.0)/50.0;
    if (mark>=0.5 && mark<=2.2) {
      let major = abs(mark*10.0-round(mark*10.0))<0.01;
      let line = max(abs(angle-(mark-mach)*3.6)-0.013,select(0.552,0.511,major)-r);
      c=mix(c,white,1.0-smoothstep(-aa,aa,line));
    }
  }
  // Keep the moving graduations, but read their value at a fixed position
  // so the neighbouring numbers do not merge at phone resolution.
  if (mach>=0.5 && mach<=2.2 && abs(p.y+0.362)<0.11) {
    let q = p+vec2f(0.0,0.362);
    let hundredths = round(mach*100.0);
    let decimal = dial_line(length(q+vec2f(0.052,-0.064)),0.021,aa);
    let whole = digits((q+vec2f(0.139,0.0))/0.106,floor(hundredths/100.0),1u,aa/0.106,true);
    let fraction = digits((q-vec2f(0.085,0.0))/0.106,hundredths%100.0,2u,aa/0.106,true);
    c=mix(c,white,max(decimal,max(whole,fraction)));
  }
  let index = max(abs(p.x)-0.51*(-p.y-0.59),-p.y-0.689);
  c=mix(c,white,1.0-smoothstep(-aa,aa,index));
  c=mix(c,white,legend((p+vec2f(0.0,0.818))/0.027,LABEL_M));
  // Extra direct speed readout for small screens (judgement).
  let counter = (p-vec2f(-0.071,0.314))/vec2f(0.117,0.137);
  c=mix(c,white,digits(counter,knots,select(3u,4u,knots>=999.5),aa/0.117,false));
  let tag=(p-vec2f(0.235,0.316))/0.023;
  c=mix(c,white*0.8,max(legend(tag+vec2f(3.0,0.0),LABEL_K),legend(tag-vec2f(3.0,0.0),LABEL_T)));
  let phase = radians(speed_angle(knots));
  let along = dot(p,vec2f(sin(phase),-cos(phase)));
  let across = abs(dot(p,vec2f(cos(phase),sin(phase))));
  let tip = max(across-0.39*(0.94-along),0.792-along);
  let stem = max(across-0.012,abs(along-0.466)-0.34);
  let base = max(across-0.038,abs(along)-0.148);
  // A fine wire crosses the face. Keep the window and digits legible.
  let over_counter = abs(p.y-0.31)<0.12 && abs(p.x)<0.39;
  let wire = select(0.82,0.14,window || r>0.61 || over_counter);
  c=mix(c,white,wire*(1.0-smoothstep(-aa,aa,stem)));
  c=mix(c,white,1.0-smoothstep(-aa,aa,min(tip,base)));
  return c;
}

// Figure 4 and figure 10 in the flight instruments workbook. The card
// slides past fixed white arrowheads. Values increase towards the top.
// The long dimension runs across the spare strip beside each indexer lamp.
fn vertical_tape(p: vec2f, alpha: bool, motion: vec4f, pixel: f32) -> vec3f {
  let paper = vec3f(0.77,0.75,0.66);
  let black = vec3f(0.003);
  let aa = clamp(pixel/0.186,0.009,0.06);
  let value = select(clamp(motion.y,-6000.0,6000.0)/100.0,clamp(motion.x,-5.0,32.0),alpha);
  let pitch = select(0.1,0.145,alpha);
  let here = value-p.y/pitch;
  let inside = select(abs(here)<=60.5,here>=-5.5 && here<=32.5,alpha);
  let positive = !alpha && here>0.0;
  let ink = select(paper,black,positive);
  var c = select(black,paper,positive && inside);
  let x = p.x;
  if (inside) {
    let major = round(here/5.0)*5.0;
    let y = (major-here)*pitch;
    let half_step = !alpha && abs(major)%10.0>1.0;
    let zero = abs(major)<0.1;
    let tick = abs(round(here)-here)*pitch;
    let long = abs(y)<0.5*pitch;
    let end = select(-0.21,0.02,long);
    let left = select(-0.65,-0.50,alpha);
    if (x>left && x<end) {
      c=mix(c,ink,dial_line(tick,select(0.010,0.017,long),aa));
    }
    if (alpha) {
      let offset = here-motion.z;
      if (x>0.43 && x<0.61 && abs(offset)<=4.0) {
        let band = select(vec3f(1.0,0.64,0.008),vec3f(1.0,0.025,0.004),offset>0.0);
        c=select(band,vec3f(0.02,0.88,0.23),abs(offset)<=1.0);
      }
    }
    // Above and below zero the VVI repeats the half-thousand mark
    // as .5 and the whole thousands as a single numeral.
    let centre = select(0.33,0.19,alpha);
    let q = vec2f((x-centre)/0.241,y/0.155);
    let label = select(select(abs(major)*0.1,5.0,half_step),abs(major),alpha);
    let numeral = digits(q,label,select(1u,2u,alpha && label>=10.0),aa/0.15,false);
    let dot = length(vec2f((q.x+0.68)*0.65,q.y-0.64));
    let minus = max(abs(q.x+0.76)-0.29,abs(q.y)-0.08);
    let prefix = select(select(0.0,1.0-smoothstep(0.08,0.20,dot),half_step),
                        1.0-smoothstep(0.0,0.10,minus),alpha && major<0.0);
    if (!alpha && zero && abs(y)<0.15 && x>0.13) { c=black; }
    c=mix(c,select(ink,paper,zero),max(numeral,prefix));
  }
  // Thin stationary hairline and opposing pointers on the bezel.
  if (abs(x)>0.66) {
    c=mix(vec3f(0.019),paper,1.0-smoothstep(-aa,aa,abs(p.y)-(abs(x)-0.66)*0.32));
    if (x<0.0 && p.y< -0.16) {
      let names = array<vec2u,6>(LABEL_A,LABEL_O,LABEL_A,LABEL_V,LABEL_V,LABEL_I);
      let row = clamp(round((p.y+0.77)/0.234),0.0,2.0);
      let cell = vec2f((x+0.83)/0.044,(p.y+0.77-row*0.234)/0.021);
      c=mix(c,paper,legend(cell,names[u32(row)+select(3u,0u,alpha)]));
    }
  } else {
    c=mix(c,paper,0.76*dial_line(p.y,0.009,aa));
  }
  return c;
}

// Avionics in panel UV space. Keep the external display atlas available for authored pages.
fn flight_display(uv: vec2f, screen: u32, pixel: f32, vertical: vec3f,
                  data: vec4f, readings: vec4f, air: vec4f, approach: vec4f, motion: vec4f, systems: vec4f) -> vec3f {
  // An unpowered Eagle screen reflects ambient light but emits none.
  if (data.w == -2.0) { return vec3f(0.0); }
  if (data.w == 5.0) {
    let q = uv*2.0-1.0;
    let ink = vec3f(0.35,1.3,0.82);
    let gold = vec3f(1.3,0.86,0.18);
    let edge = clamp(pixel,0.006,0.03);
    // The left display in the back seat, and the one between the grips in front.
    if (screen == 1u || screen == 2u) {
      // North-up strip map. The shoreline follows the highway survey along Turnagain Arm.
      let coast = array<vec2f,9>(vec2f(-42,-18),vec2f(-35,-29),vec2f(-31,-33),vec2f(-27,-35),
        vec2f(-23,-36.6),vec2f(-19,-36.5),vec2f(-15,-39),vec2f(-10,-43),vec2f(0,-42));
      let point = air.xy*0.001 + q*vec2f(10,-10);
      var color = vec3f(0.015,0.075,0.057);
      for (var i=1u;i<9u;i++) {
        let a = coast[i-1u];
        let b = coast[i];
        if (point.x>=a.x && point.x<b.x) {
          let y = mix(a.y,b.y,(point.x-a.x)/(b.x-a.x));
          if (point.y<y) { color = vec3f(0.014,0.093,0.19); }
          if (abs(point.y-y)<0.12) { color = ink*0.7; }
        }
      }
      let r = length(q);
      if (abs(r-0.44)<edge || abs(r-0.89)<edge) { color += ink*0.31; }
      let along = vec2f(sin(readings.z),-cos(readings.z));
      let f = dot(q,along);
      if (abs(f)<0.14 && abs(dot(q,vec2f(along.y,-along.x))) < (0.15-f)*0.38) { color=gold; }
      if (distance(point,vec2f(-36.53,-6.81))<0.42 || distance(point,vec2f(32.86,30.30))<0.42) { color=ink; }
      return color;
    }
    let y = dot(q,vec2f(-sin(data.z),cos(data.z)))-data.y*1.65;
    var c = select(vec3f(0.17,0.093,0.041),vec3f(0.035,0.18,0.37),y<0.0);
    if (abs(y)<edge || (abs(q.x)<0.22 && abs(fract(y*3.5+0.5)-0.5)<edge*3.5)) { c=ink; }
    if (abs(q.y)<0.024 && abs(q.x)<0.32) { c=gold; }
    if (abs(q.y)>0.68) { c=vec3f(0.012,0.032,0.038); }
    c += ink*digits((q-vec2f(-0.57,-0.83))/0.157,readings.x,3u,edge*5.0,false);
    c += ink*digits((q-vec2f(0.5,-0.83))/0.157,readings.y,5u,edge*5.0,false);
    c += gold*digits((q-vec2f(-0.67,0.83))/0.157,data.x*100.0,3u,edge*5.0,false);
    if (abs(q.y-0.83)<0.052 && q.x> -0.32 && q.x<data.x*1.15-0.32) { c=gold; }
    return c;
  }
  // The data window and left MFD occupy disjoint parts of one sheet.
  let window = screen == 1u && uv.y < 0.25;
  var p = uv * 2.0 - 1.0;
  if (screen == 1u || screen == 6u) {
    p.y = select((uv.y-0.26)/0.74,uv.y/0.24,window)*2.0-1.0;
  }
  let engine = screen == 2u && uv.y < 0.325;
  if (screen == 2u) {
    p.y = (uv.y-0.33)/0.67*2.0-1.0;
  }
  let mint = vec3f(0.12, 0.95, 0.58);
  let ice = vec3f(0.63, 0.92, 1.0);
  let amber = vec3f(1.0, 0.58, 0.06);
  let thin = clamp(pixel * 1.05, 0.009, 0.038);
  let aa = clamp(pixel,0.001,0.05);
  let dark = vec3f(0.004, 0.016, 0.022);
  var c = dark;
  if (screen == 0u) {
    if (uv.y<0.135) {
      if (uv.x>0.81) {
        let r = length((uv-vec2f(0.90,0.065))/0.058);
        let lens_colour = mix(vec3f(0.017,2.0,0.20),vec3f(0.003,0.28,0.045),smoothstep(0.52,1.0,r));
        return select(vec3f(0.001,0.009,0.003),lens_colour,motion.w>0.0);
      }
      let lens = floor(uv.x*3.0);
      let strip = vec2f((uv.y-0.065)/0.043,(uv.x-lens/3.0-0.233)/0.093);
      if (lens<2.0 && all(abs(strip)<=vec2f(1.0))) {
        return vertical_tape(strip,lens==0.0,motion,pixel);
      }
      let q = (uv-vec2f(lens/3.0,0.0))/0.065-1.0;
      let stroke = select(abs(q.y - (0.42-abs(q.x))*sign(1.0-lens)),abs(length(q)-0.64),lens==1.0);
      let mark = max(stroke-0.18,abs(q.x)-0.8);
      let glow = select(select(vec3f(3.0,0.04,0.01),amber*2.2,lens>1.5),mint*2.0,lens==1.0);
      let edge = clamp(pixel/0.065,0.02,0.32);
      return glow * select(0.0,1.0-smoothstep(-edge,edge,mark),data.w==lens+2.0);
    }
    p.y = (uv.y-0.14)/0.86*2.0-1.0;
    let dial = p;
    c = vec3f(0.003);
    let ray = normalize(vec3f(dial.x, -dial.y, 1.65));
    let h = dot(ray, vertical);
    let pitch = degrees(asin(clamp(h,-1.0,1.0)));
    let r = length(dial);
    let bank = atan2(vertical.x, vertical.y + 0.000001);
    let clock = atan2(dial.x, -dial.y + 0.000001);
    let scale = abs(clock) < 1.10 && r > 0.84 && r < 0.96;
    if (r < 0.82) {
      c = mix(vec3f(0.22,0.09,0.028),vec3f(0.014,0.22,0.47),smoothstep(-aa,aa,h));
      let across = abs(dial.x*cos(bank) + dial.y*sin(bank));
      let bar = abs(fract(pitch/10.0+0.5)-0.5) * 10.0;
      let rung = across < 0.34 && across > 0.065 && (pitch > 0.0 || abs(across-0.20)>0.035);
      let ladder = select(0.0,dial_line(bar/32.0,thin,aa),rung);
      c=mix(c,ice,max(ladder,dial_line(h,thin,aa)));
    }
    let major = abs(sin(clock*6.0)) < 0.14;
    let ticks = select(0.0,dial_line(sin(clock*18.0)/20.0,thin*1.25,aa),scale && (major || r<0.90));
    c=mix(c,ice,max(dial_line(r-0.82,thin,aa),ticks));
    if (r>0.84 && r<0.99 && cos(clock-bank)>0.0) {
      c=mix(c,amber,dial_line(sin(clock-bank),(r-0.81)*0.45,aa));
    }
    // The attitude ball turns behind the face. The two approach bars
    // travel on the case axes, independent of bank (workbook figure 14).
    let tracking = data.w >= 0.0 && dot(approach.xy,approach.xy)>0.5;
    if (tracking) {
      let gold = vec3f(1.0,0.73,0.035);
      let lateral = abs(p.x-0.43*approach.z);
      let vertical_error = abs(p.y-0.43*approach.w);
      let bar = min(lateral,vertical_error);
      if (r < 0.81) {
        c=mix(c,vec3f(0.002),1.0-smoothstep(0.023-aa,0.023+aa,bar));
        c=mix(c,gold,dial_line(bar,0.013,aa));
      }
      // Glide dots to the left, course dots beneath the aircraft.
      let tick = abs(abs(p.y)-0.3225)-0.1075;
      let glides = length(vec2f(p.x+0.85,tick));
      let courses = length(vec2f(abs(abs(p.x)-0.3225)-0.1075,p.y-0.59));
      c=mix(c,ice,dial_line(min(glides,courses),0.023,aa));
    }
    // Fixed white aircraft drawn last, with a dark keyline over the bars.
    let wing = abs(p.x);
    let arm = max(abs(p.y)-0.018,abs(wing-0.392)-0.244);
    let vee = max(abs(p.y-abs(wing-0.148))-0.022,wing-0.16);
    let symbol = min(arm,vee);
    c=mix(c,vec3f(0.002),1.0-smoothstep(0.016-aa,0.016+aa,symbol));
    c=mix(c,vec3f(0.97,0.95,0.84),1.0-smoothstep(-aa,aa,symbol));
  } else if (window) {
    // The lower air-data window is 210 x 76 mm. Units stay fixed as
    // the values change. Blank quantity for unmetered training flights.
    let upper = p.y < 0.0;
    let right = p.x > -0.12;
    let y = p.y-select(0.46,-0.46,upper);
    let fuel = right && !upper;
    let value = select(select(readings.x,readings.z,upper),select(systems.x,readings.y,upper),right);
    let label = select(select(LABEL_K,LABEL_M,upper),select(LABEL_L,LABEL_F,upper),right);
    let suffix = select(LABEL_B,LABEL_T,upper);
    let origin = select(select(-0.65,-0.69,upper),0.25,right);
    let tag = vec2f(p.x-select(-0.36,0.735,right),y)/vec2f(0.020,0.056);
    let unit = max(legend(tag,label),select(0.0,legend(tag-vec2f(6.,0.),suffix),right));
    let q = vec2f(p.x-origin,y)/vec2f(select(0.134,0.147,upper||right),0.38);
    let missing = fuel && systems.x<0.0;
    let dash = select(0.0,1.0,abs(q.y)<0.08 && abs(q.x)<1.35);
    let number = select(digits(q,abs(value),select(select(4u,3u,upper),5u,right),aa*4.0,upper&&!right),dash,missing);
    // Keep the sign inside the altitude cell, beside its first visible digit.
    let feet = round(abs(value));
    let places = 1.0 + dot(step(vec4f(10.,100.,1000.,10000.),vec4f(feet)),vec4f(1.));
    let minus = right && upper && value<0.0 && feet>0.0 && abs(q.x-(2.0-places))<0.27 && abs(q.y)<0.08;
    let low = fuel && !missing && systems.x<3000.0;
    let line = low && abs(q.x)<2.45 && abs(y-0.385)<0.025;
    c=mix(dark,ice*0.80,unit);
    c=mix(c,select(mint,amber,low),max(number,select(0.0,1.0,minus||line)));
  } else if (engine) {
    // Three auxiliary dials share the upper strip above the right display.
    let index = min(floor(uv.x*3.0),2.0);
    let q = (uv-vec2f(index/3.0,0.0))/0.16-1.0;
    let a = atan2(q.x,-q.y+0.000001);
    let r = length(q);
    // During start the power gauge shows progress, then the actual
    // lagged output. The other two are commanded power and Mach.
    let starting = index>0.5 && index<1.5 && systems.y<1.0;
    let empty = systems.x==0.0 && index>0.5 && index<1.5 && !starting;
    let output = select(select(data.x,0.0,empty),systems.y*2.0,starting);
    let level = select(select(data.y,output,index>0.5),readings.w,index>1.5);
    let phase = clamp(level*0.5,0.0,1.0)*4.71239-2.35619;
    let w = clamp(pixel*3.0,0.018,0.12);
    let stroke = vec3f(0.73,0.71,0.61);
    c=vec3f(0.003);
    if (r>0.71 && r<0.93 && abs(a)<2.42) {
      c=mix(c,stroke,dial_line(sin(a*6.666667)*0.15,w,w));
    }
    // Reserve the centre for a numeric reading. The pointer widens
    // towards its base and stays clear of the digits through the sweep.
    let along = r*cos(a-phase);
    let pointer = max(abs(along-0.684)-0.152,abs(r*sin(a-phase))-0.31*(0.86-along));
    // Same scale as the simulation lever, 1.00 dry and 2.00 full burner.
    // During start show completion as a fraction. Mach has its own units.
    let reading = select(level,systems.y,starting);
    let cell = (q-vec2f(0.,0.018))/0.24;
    let offset = select(-0.23,0.23,cell.x < -0.5);
    let glyph = digits(cell+vec2f(offset,0.),reading*100.,3u,w/0.24,true);
    let number = select(glyph,0.0,abs(cell.x+0.5)<0.23);
    let point = dial_line(length(cell-vec2f(-0.50,0.62)),0.148,w/0.24);
    c=mix(c,select(mint,amber,empty),max(number,point));
    // Keep the legend in the unused sector below the needle sweep.
    let tag = (q-vec2f(0.0,0.74))/0.040;
    var label = legend(tag,LABEL_M);
    if (index<1.5) {
      label = max(legend(tag+vec2f(6.,0.),select(LABEL_C,LABEL_P,index>0.5)),
                  legend(tag,select(LABEL_M,LABEL_W,index>0.5)));
      label = max(label,legend(tag-vec2f(6.,0.),select(LABEL_D,LABEL_R,index>0.5)));
    }
    if (starting) {
      label = page_tag(tag,LABEL_S,LABEL_T,LABEL_A);
      let caution = abs(q.x)<0.48*systems.w && abs(q.y-0.50)<0.042;
      c=select(c,amber,caution);
    } else if (index>0.5 && index<1.5 && !empty && systems.z>0.0) {
      let arc = a>0.0 && a<systems.z*2.35619;
      c=mix(c,amber,select(0.0,dial_line(r-0.67,0.042,w),arc));
    }
    c=mix(c,ice,1.0-smoothstep(-w,w,pointer));
    return mix(c,stroke,label);
  } else if (screen == 3u) {
    return course_indicator(p,data.z,select(approach,vec4f(0.0),data.w<0.0),aa);
  } else if (screen == 2u) {
    // Heading-up compass, magnetic north in amber. Tick marks rotate with the compass card.
    let rose = p + vec2f(0.0, 0.195);
    let angle = atan2(rose.x,-rose.y+0.00001)+data.z;
    let r = length(rose);
    c=mix(c,mint*0.48,dial_line(min(abs(r-0.68),abs(r-0.35)),thin,aa));
    let major = abs(sin(angle*6.0)) < 0.13;
    if (r<0.69 && r>select(0.61,0.54,major)) {
      c=mix(c,ice,dial_line(sin(angle*18.0)/27.0,thin*1.1,aa));
    }
    let north = rose-vec2f(-sin(data.z),-cos(data.z))*0.68;
    c=mix(c,amber,dial_line(length(north),0.065,aa));
    let centre = min(max(abs(rose.x)-thin,abs(rose.y)-0.22),max(abs(rose.y)-thin,abs(rose.x)-0.19));
    c=mix(c,ice,1.0-smoothstep(-aa,aa,centre));
    // Fixed lubber line. The course arrow rotates with the card, while
    // the centre bar slides perpendicular to the extended runway line.
    if (rose.y < -0.69 && rose.y > -0.79) {
      c=mix(c,ice,dial_line(rose.x,thin*1.6,aa));
    }
    if (data.w < 0.0) {
      let runway = rose - approach.xy;
      let contact = rose - approach.zw;
      c=mix(c,mint,dial_line(max(abs(runway.x)-0.036,abs(runway.y)-0.075),thin,aa));
      c=mix(c,amber,dial_line(abs(contact.x)+abs(contact.y)-0.06,thin,aa));
    } else if (dot(approach.xy,approach.xy)>0.5) {
      let along = dot(rose,vec2f(approach.x,-approach.y));
      let across = dot(rose,approach.yx);
      let shaft = max(abs(across)-thin*1.35,abs(abs(along)-0.415)-0.102);
      let head = max(abs(across)-0.62*(0.57-along),0.405-along);
      let bar = max(abs(across-0.34*approach.z)-1.65*thin,abs(along)-0.26);
      let tick = abs(abs(across)-0.255)-0.085;
      let dots = length(vec2f(tick,along))-0.023;
      c=mix(c,ice,1.0-smoothstep(-aa,aa,dots));
      c=mix(c,mint,1.0-smoothstep(-aa,aa,min(min(shaft,head),bar)));
      // The glide reference stays vertical even with a crosswind.
      let glide = rose-vec2f(0.85,0.0);
      let step = abs(glide.y-round(glide.y/0.23)*0.23);
      if (abs(glide.y)<0.5) {
        c=mix(c,ice,dial_line(length(vec2f(glide.x,step)),0.022,aa));
      }
      let diamond = abs(glide.x)+abs(glide.y-0.46*approach.w);
      c=mix(c,mint,dial_line(diamond-0.098,thin*1.8,aa));
    }
    // Two-digit magnetic bearings every thirty degrees. Keep the card
    // readable heading-up, leaving room for the inbound pointer on approach.
    if (r>0.39 && r<0.56 && data.w>=0.0 && dot(approach.xy,approach.xy)<0.5) {
      let step = 0.52359878;
      let index = round(angle/step);
      let bearing = index*step-data.z;
      let q = rose-0.464*vec2f(sin(bearing),-cos(bearing));
      let label = (index-12.0*floor((index-1.0)/12.0))*3.0;
      c=mix(c,ice,digits(q/0.072,label,2u,aa/0.072,true));
    }
    let heading = page_tag((p-vec2f(-0.675,0.735))/0.014,LABEL_H,LABEL_D,LABEL_G);
    c=mix(c,ice,heading);
    // Round on the CPU alongside the HUD so a half-degree boundary agrees.
    c=mix(c,mint,digits((p-vec2f(-0.11,0.735))/0.22,readings.z,3u,pixel/0.22,true));
    c=mix(c,ice,legend((p-vec2f(0.37,0.735))/0.041,LABEL_M));
  } else if (screen == 1u) {
    // Flight controls. Outboard gauges show ailerons, inboard gauges
    // show the stabilators. Each has a fixed neutral index and end stops.
    // Leave a perimeter for the page name and control legends.
    let q_page = (p-vec2f(0.0,0.012))/0.81;
    let x = abs(q_page.x);
    let y = q_page.y;
    // Eagle plan, in metres from tools/art/f15.py. Mirror the airframe,
    // but sample each wing and stabilator separately after the brake mix.
    let span = x*10.5;
    let station = 0.72-y*10.5;
    let left = p.x<0.0;
    let roll = clamp(select(air.y,air.x,left),-1.0,1.0);
    let pitch = clamp(select(air.w,air.z,left),-1.0,1.0);
    let nose = max(span-min(0.74,min((10.45-station)*0.67,0.29+(10.45-station)*0.22)),1.5-station);
    let intake = max(span-1.94,max(station-4.74+0.55*span,-7.55-station));
    let nozzle = max(abs(span-0.83)-0.59,abs(station+7.84)-0.69);
    let lead = 2.96-span;
    let trail = max(-4.75-0.28*max(span-4.1,0.0),-5.24+1.78*(span-6.0));
    let wing = max(span-6.65,max(station-lead,trail-station));
    let tail = max(max(1.72-span,span-4.42),max(station+5.65+1.02*(span-1.82),max(-8.98,-8.98+2.1*(span-4.1))-station));
    let shape = min(min(nose,intake),min(wing,min(nozzle,tail)))/10.5;
    c=mix(c,mint*0.036,1.0-smoothstep(-aa,aa,shape));
    c=mix(c,mint*0.78,dial_line(shape,thin,aa));
    let canopy = length(vec2f(span,(station-4.92)*0.25))-0.55;
    let fin = max(abs(span-1.65)-0.02,abs(station+6.92)-1.53);
    c=mix(c,ice*0.62,dial_line(min(canopy,fin)/10.5,thin*0.72,aa));
    // Keep the physical outline fixed. Sweep a white travel bar across
    // each surface. Positive deflection is down on both the bar and scale.
    let neutral = mix(lead,trail,0.79);
    let aileron = max(abs(span-5.04)-0.94,abs(station-neutral));
    let hinge = max(abs(span-2.58)-0.66,abs(station+7.24));
    c=mix(c,mint*0.58,dial_line(min(aileron,hinge)/10.5,thin*0.55,aa));
    let wing_mark = max(abs(span-5.04)-0.86,abs(station-neutral+0.16*(lead-trail)*roll)-0.10);
    let tail_mark = max(abs(span-2.58)-0.62,abs(station+7.24+0.78*pitch)-0.10);
    c=mix(c,ice,1.0-smoothstep(-aa,aa,min(wing_mark,tail_mark)/10.5));
    let aft = y>0.515;
    let surface = select(roll,pitch,aft);
    let q = vec2f(x,y)-select(vec2f(0.865,0.24),vec2f(0.65,0.79),aft);
    let limit = select(0.24,0.18,aft);
    let spine = max(abs(q.x)-thin,abs(q.y)-limit);
    let mark = max(abs(q.x)-0.066,min(abs(q.y),abs(abs(q.y)-limit))-thin);
    c=mix(c,ice*0.6,1.0-smoothstep(-aa,aa,min(spine,mark)));
    // Filled wedge points inboard at the current mixed position.
    let pointer = max(abs(q.x-0.065)-0.094,abs(q.y-limit*surface)-0.43*(q.x+0.029));
    let tag = page_tag((p-vec2f(0.0,-0.892))/0.018,LABEL_F,LABEL_C,LABEL_S);
    let ail = page_tag((p-vec2f(select(-0.71,0.71,p.x>0.0),-0.12))/0.014,LABEL_A,LABEL_I,LABEL_L);
    let t = (p-vec2f(select(-0.56,0.56,p.x>0.0),0.887))/0.014;
    let stab = max(legend(t+vec2f(9.0,0.0),LABEL_T),page_tag(t-vec2f(3.0,0.0),LABEL_A,LABEL_I,LABEL_L));
    c=mix(c,mint,max(tag,max(ail,stab)));
    c=mix(c,ice,1.0-smoothstep(-aa,aa,pointer));
  } else if (screen == 6u) {
    // Flight controls. Outboard gauges show ailerons, inboard gauges
    // show the stabilators. Each has a fixed neutral index and end stops.
    // Leave a perimeter for the page name and control legends.
    let q_page = (p-vec2f(0.0,0.012))/0.81;
    let x = abs(q_page.x);
    let y = q_page.y;
    // Plan view in the same proportions as viper.rs. Nose up,
    // a single centreline exhaust, and the strake ahead of each wing.
    let body = max(max(x-0.13,x*2.7-y-0.94),max(-0.94-y,y-0.82));
    let strake = max(max(x-0.3,0.07-x),max(x*2.3-y-0.72,y-0.09));
    let wing = max(max(x-0.62,0.09-x),max(x*0.82-y-0.38,y-0.37+x*0.03));
    let tail = max(max(x-0.36,0.08-x),max(x*0.86+0.42-y,y-0.83-x*0.10));
    let outline = min(body,min(strake,min(wing,tail)));
    c=mix(c,mint*0.018,1.0-smoothstep(-aa,aa,outline));
    c=mix(c,mint*0.72,dial_line(outline,thin,aa));
    let nozzle = max(x-0.069,abs(y-0.87)-0.07);
    c=mix(c,ice*0.6,dial_line(nozzle,thin,aa));
    let fin = max(x-0.012,abs(y-0.59)-0.28);
    c=mix(c,ice*0.6,dial_line(fin,thin,aa));
    let canopy = length(vec2f(x*2.9,y+0.42))-0.195;
    c=mix(c,mint*0.47,dial_line(canopy,thin,aa));
    let aft = y>0.335;
    let surface = select(select(air.y,air.x,p.x<0.0),select(air.w,air.z,p.x<0.0),aft);
    let q = vec2f(x,y)-select(vec2f(0.865,0.015),vec2f(0.65,0.64),aft);
    let limit = select(0.27,0.23,aft);
    let spine = max(abs(q.x)-thin,abs(q.y)-limit);
    let mark = max(abs(q.x)-0.066,min(abs(q.y),abs(abs(q.y)-limit))-thin);
    c=mix(c,ice*0.6,1.0-smoothstep(-aa,aa,min(spine,mark)));
    // Filled wedge points inboard at the current mixed position.
    let pointer = max(abs(q.x-0.065)-0.094,abs(q.y-limit*surface)-0.43*(q.x+0.029));
    let tag = page_tag((p-vec2f(0.0,-0.892))/0.018,LABEL_F,LABEL_C,LABEL_S);
    let ail = page_tag((p-vec2f(select(-0.71,0.71,p.x>0.0),-0.34))/0.014,LABEL_A,LABEL_I,LABEL_L);
    let t = (p-vec2f(select(-0.56,0.56,p.x>0.0),0.829))/0.014;
    let stab = max(legend(t+vec2f(9.0,0.0),LABEL_T),page_tag(t-vec2f(3.0,0.0),LABEL_A,LABEL_I,LABEL_L));
    c=mix(c,mint,max(tag,max(ail,stab)));
    c=mix(c,ice,1.0-smoothstep(-aa,aa,pointer));
  } else if (screen == 4u) {
    c=speed_face(p,readings.x,readings.w,aa);
  } else {
    // One turn per thousand feet. The window stays readable under the
    // pointer. Do not invent an altimeter setting from geometric height.
    let value = readings.y;
    let angle = atan2(p.x,-p.y+0.000001);
    let radius = length(p);
    let white = vec3f(0.76,0.74,0.64);
    let turn = 6.2831853;
    let sector = fract(angle/turn+1.05)*10.0;
    let number = u32(floor(sector));
    let axis = f32(number)*turn/10.0;
    let label = p-vec2f(sin(axis),-cos(axis))*0.663;
    let large = abs(fract(angle*10.0/turn+0.5)-0.5)<0.055;
    let mark = dial_line(sin(angle*25.0)/25.0,thin*0.74,aa);
    c=vec3f(0.003);
    if (radius<0.965 && radius>select(0.86,0.78,large)) { c=mix(c,white,mark); }
    if (radius<0.81 && radius>0.5) {
      c=mix(c,white,digits(label/0.119,f32(number),1u,pixel/0.119,true));
    }
    let phase = value*turn/1000.0;
    let along = dot(p,vec2f(sin(phase),-cos(phase)));
    let across = abs(dot(p,vec2f(cos(phase),sin(phase))));
    let tip = max(across-0.068*(1.0-abs(along-0.65)/0.24),abs(along-0.65)-0.24);
    let wire = max(across-0.009,abs(along-0.23)-0.258);
    c=mix(c,white,1.0-smoothstep(-aa,aa,min(tip,wire)));
    let q = p+vec2f(0.096,0.0);
    let frame = max(abs(q.x)-0.415,abs(q.y)-0.146);
    c=mix(c,vec3f(0.009),1.0-smoothstep(-aa,aa,frame));
    c=mix(c,white*0.38,dial_line(frame,0.009,aa));
    let counter = q/vec2f(0.155,0.157);
    c=mix(c,white,digits(counter,abs(value),5u,aa/0.155,false));
    if (value < -0.5) {
      let minus = max(abs(q.x+0.31)-0.05,abs(q.y)-0.014);
      c=mix(c,white,1.0-smoothstep(-aa,aa,minus));
    }
    let tag = (p-vec2f(0.13,-0.29))/0.031;
    let units = max(legend(tag+vec2f(3.0,0.0),LABEL_F),legend(tag-vec2f(3.0,0.0),LABEL_T));
    c=mix(c,white*0.88,units);
  }
  if (!window && (screen==1u || screen==2u)) {
    let edge = max(abs(p.x),abs(p.y));
    c *= 1.0-0.66*smoothstep(0.90,1.0,edge);
  }
  return c * (1.0 - 0.25 * dot(p,p));
}
