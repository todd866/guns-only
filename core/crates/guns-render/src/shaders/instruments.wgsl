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
  // Signed distances to the nearest lit stroke. Widen strokes gently when projected
  // smaller than a pixel so thin numerals never break into dots at 720p/1080p.
  let fp = clamp(footprint, 0.008, 0.28);
  let sw = clamp(0.088 + fp * 0.42, 0.092, 0.148);
  let h = max(abs(x) - 0.31, min(y, abs(y - 0.68)) - sw);
  let v = max(abs(abs(x) - 0.33) - sw, abs(y - 0.34) - 0.30);
  let d = min(select(1.0, h, (mask & horizontal) != 0u), select(1.0, v, (mask & side) != 0u));
  let aa = clamp(fp * 0.85, 0.014, 0.16);
  return 1.0 - smoothstep(-aa, aa, d);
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
const LABEL_E = vec2u(0xfc21eu, 0x421fu);
const LABEL_N = vec2u(0x8e6b5u, 0x4e31u);
const LABEL_U = vec2u(0x8c631u, 0x462eu);
const LABEL_Q = vec2u(0x74631u, 0x564du);
const LABEL_Y = vec2u(0x8c544u, 0x1084u);
const LABEL_X = vec2u(0x8c544u, 0x2a31u);

fn legend_dot(cell: vec2i, letter: vec2u) -> f32 {
  if (any(cell < vec2i(0)) || cell.x >= 5 || cell.y >= 7) { return 0.0; }
  let bit = select(19,34,cell.y >= 4) - cell.y*5 - cell.x;
  return f32((select(letter.x,letter.y,cell.y>=4) >> u32(bit)) & 1u);
}

// A dot of a letter is often about as large as a dot of the picture. Taking whichever is nearest loses strokes, and a T turns
// into a 7, so each place takes its share of the four around it.
fn legend(p: vec2f, letter: vec2u) -> f32 {
  let q = p + vec2f(2.0,3.0);
  if (any(q < vec2f(-1.0)) || q.x >= 5.0 || q.y >= 7.0) { return 0.0; }
  let cell = vec2i(floor(q));
  let share = smoothstep(vec2f(0.12),vec2f(0.88),fract(q));
  return mix(mix(legend_dot(cell,letter),legend_dot(cell+vec2i(1,0),letter),share.x),
             mix(legend_dot(cell+vec2i(0,1),letter),legend_dot(cell+vec2i(1,1),letter),share.x),share.y);
}

fn page_tag(p: vec2f, a: vec2u, b: vec2u, c: vec2u) -> f32 {
  let offset = vec2f(6.0,0.0);
  return max(legend(p+offset,a),max(legend(p,b),legend(p-offset,c)));
}

// Signed distance in screen-face units. The two-unit face spans the UV
// interval [0,1], so one UV pixel covers a half-width on either side.
// MSAA alone only smooths the bezel, not the marks inside a triangle.
fn dial_line(distance: f32, half_width: f32, footprint: f32) -> f32 {
  let w = max(half_width, footprint * 0.55);
  let e = max(footprint * 0.75, 0.002);
  return 1.0 - smoothstep(w - e, w + e, abs(distance));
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

// Crisp military attack-helicopter MFD / EUFD / TEDAC pages (data.w == 5.0).
// data: [power(torque), pitch, bank, 5.0]
// readings: [cas_kt, agl_ft, heading_rad, rotor_nr_pct]
// air: [pos_x, pos_z, vsi_fpm, throttle]
// approach: [vel_x, vel_z, baro_ft, split_scale (0=wide solo, 1=narrow TV split)]
fn gunship_flt(q: vec2f, pixel: f32, data: vec4f, readings: vec4f, air: vec4f, split: f32) -> vec3f {
  let pq = pixel * 2.0;
  let aa = clamp(pixel * 1.4, 0.004, 0.028);
  let lw = max(0.0075 * mix(1.0, 1.30, split), aa * 0.85);
  let bg = vec3f(0.006, 0.016, 0.012);
  let phos = vec3f(0.18, 1.05, 0.42);
  let cyan = vec3f(0.32, 0.92, 1.05);
  let amber = vec3f(1.05, 0.72, 0.12);
  let white = vec3f(0.92, 0.96, 0.90);
  var c = bg;

  // Inner attitude display frame (slightly narrower in TV split mode so side readouts can be larger!)
  let att_hw = mix(0.52, 0.39, split);
  let att_top = mix(-0.56, -0.49, split);
  let att_bot = mix(0.48, 0.40, split);
  let att_cy = 0.5 * (att_top + att_bot);
  let att_hh = 0.5 * (att_bot - att_top);
  let in_att = abs(q.x) < att_hw && q.y > att_top && q.y < att_bot;
  if (in_att) {
    let ap = q - vec2f(0.0, att_cy);
    let sb = sin(data.z);
    let cb = cos(data.z);
    // Positive bank = right wing down -> ground rises on the right (+ap.x), sky on the left (-ap.x).
    let r_x = ap.x * cb - ap.y * sb;
    let r_y = ap.x * sb + ap.y * cb;
    let pitch_off = data.y * 1.15;
    let h = r_y - pitch_off;
    let sky_c = vec3f(0.018, 0.088, 0.165);
    let gnd_c = vec3f(0.095, 0.058, 0.024);
    c = mix(gnd_c, sky_c, smoothstep(-aa, aa, -h));
    c = mix(c, white, dial_line(h, lw * 1.15, aa));
    let pitch_step = 0.1745 * 1.15;
    let rung_idx = floor(h / pitch_step + 0.5);
    let rung_y = h - rung_idx * pitch_step;
    let is_zero = abs(rung_idx) < 0.5;
    let half_w = select(0.18, 0.09, abs(rung_idx - floor(rung_idx * 0.5) * 2.0) > 0.25);
    let dash_gap = (h > 0.0) && (abs(abs(r_x) - 0.10) < 0.022);
    if (!is_zero && abs(r_x) < half_w && abs(r_x) > 0.045 && !dash_gap) {
      c = mix(c, phos, dial_line(rung_y, lw * 0.85, aa));
    }
    let rr = length(ap);
    let r_ang = atan2(ap.x, -ap.y + 0.00001);
    let r_in = mix(0.41, 0.33, split);
    let r_out = mix(0.48, 0.39, split);
    if (rr > r_in && rr < r_out && abs(r_ang) < 1.08) {
      let tick = abs(sin(r_ang * 6.0)) / 6.0;
      c = mix(c, phos, dial_line(tick, lw * 1.2, aa));
    }
    // Sky-pointer roll triangle tilts toward the sky zenith (-bank).
    let b_diff = abs(r_ang + data.z);
    if (rr > r_in - 0.05 && rr < r_in + 0.01 && b_diff < (r_in + 0.01 - rr) * 0.9) {
      c = amber;
    }
    let wing_l = max(abs(ap.y) - lw * 1.4, abs(abs(ap.x) - 0.14) - 0.07);
    let center_dot = length(ap) - 0.022;
    c = mix(c, amber, 1.0 - smoothstep(-aa, aa, min(wing_l, center_dot)));
  }
  let att_box = max(abs(q.x) - att_hw, abs(q.y - att_cy) - att_hh);
  c = mix(c, phos * 0.65, dial_line(att_box, lw * 0.75, aa));

  // Top Heading Tape & enlarged boxed heading readout in split mode (clear of top recessed bezel!)
  let hdg_deg = ((degrees(readings.z) % 360.0) + 360.0) % 360.0;
  let hdg_y = mix(-0.69, -0.68, split);
  let hdg_hw = mix(0.16, 0.25, split);
  let hdg_hh = mix(0.085, 0.125, split);
  if (q.y < mix(-0.58, -0.53, split) && q.y > -0.84 && abs(q.x) < 0.72) {
    c = vec3f(0.004, 0.012, 0.010);
    let deg_here = hdg_deg + q.x * 75.0;
    let tick5 = abs(fract(deg_here / 10.0 + 0.5) - 0.5) * 10.0 / 75.0;
    let major = abs(fract(deg_here / 30.0 + 0.5) - 0.5) < 0.18;
    if (q.y > select(-0.67, -0.71, major) && q.y < mix(-0.60, -0.55, split)) {
      c = mix(c, phos, dial_line(tick5, lw * 0.75, aa));
    }
    let hbox = max(abs(q.x) - hdg_hw, abs(q.y - hdg_y) - hdg_hh);
    if (hbox < 0.0) { c = bg; }
    c = mix(c, phos, dial_line(hbox, lw * 0.9, aa));
    let h_sz = mix(vec2f(0.078, 0.082), vec2f(0.114, 0.122), split);
    c = mix(c, white, digits((q - vec2f(0.0, hdg_y)) / h_sz, hdg_deg, 3u, pq / min(h_sz.x, h_sz.y), true));
  }

  // Left Airspeed box (knots) & Torque %
  let ias_c = vec2f(mix(-0.74, -0.68, split), mix(-0.18, -0.14, split));
  let ias_box = max(abs(q.x - ias_c.x) - mix(0.17, 0.25, split), abs(q.y - ias_c.y) - mix(0.095, 0.140, split));
  if (ias_box < 0.0) { c = bg; }
  c = mix(c, phos, dial_line(ias_box, lw * 0.85, aa));
  let ias_sz = mix(vec2f(0.078, 0.085), vec2f(0.112, 0.130), split);
  c = mix(c, white, digits((q - ias_c) / ias_sz, readings.x, 3u, pq / min(ias_sz.x, ias_sz.y), false));
  c = mix(c, cyan, page_tag((q - vec2f(ias_c.x, mix(-0.34, -0.39, split))) / mix(0.015, 0.019, split), LABEL_I, LABEL_A, LABEL_S));

  // Left Torque vertical bar + digital %
  let trq = clamp(data.x, 0.0, 1.15);
  let trq_bar_x = mix(-0.76, -0.84, split);
  let trq_box = max(abs(q.x - trq_bar_x) - mix(0.055, 0.048, split), abs(q.y - mix(0.24, 0.21, split)) - mix(0.22, 0.16, split));
  let trq_col = select(phos, amber, trq > 1.00);
  if (trq_box < 0.0 && q.y > mix(0.46, 0.37, split) - trq * mix(0.40, 0.30, split)) { c = trq_col * 0.85; }
  c = mix(c, phos * 0.7, dial_line(trq_box, lw * 0.75, aa));
  let trq_dc = vec2f(mix(-0.74, -0.66, split), mix(0.58, 0.51, split));
  let trq_sz = mix(vec2f(0.068, 0.074), vec2f(0.106, 0.122), split);
  c = mix(c, trq_col, digits((q - trq_dc) / trq_sz, trq * 100.0, 3u, pq / min(trq_sz.x, trq_sz.y), false));
  c = mix(c, cyan, page_tag((q - vec2f(trq_dc.x, mix(0.70, 0.70, split))) / mix(0.014, 0.018, split), LABEL_T, LABEL_R, LABEL_Q));

  // Right Radar Altitude (AGL ft) & Rotor RPM % (NR) + VSI bar
  let alt_c = vec2f(mix(0.74, 0.68, split), mix(-0.18, -0.14, split));
  let alt_box = max(abs(q.x - alt_c.x) - mix(0.18, 0.26, split), abs(q.y - alt_c.y) - mix(0.095, 0.140, split));
  if (alt_box < 0.0) { c = bg; }
  c = mix(c, phos, dial_line(alt_box, lw * 0.85, aa));
  let alt_sz = mix(vec2f(0.066, 0.082), vec2f(0.094, 0.126), split);
  c = mix(c, white, digits((q - alt_c) / alt_sz, readings.y, 4u, pq / min(alt_sz.x, alt_sz.y), false));
  c = mix(c, cyan, page_tag((q - vec2f(alt_c.x, mix(-0.34, -0.39, split))) / mix(0.015, 0.019, split), LABEL_A, LABEL_G, LABEL_L));

  let vsi_x = mix(0.64, 0.86, split);
  let vsi_bar = max(abs(q.x - vsi_x) - 0.025, abs(q.y - 0.21) - mix(0.20, 0.16, split));
  c = mix(c, phos * 0.55, dial_line(vsi_bar, lw * 0.7, aa));
  let vsi_n = clamp(air.z / 2000.0, -1.0, 1.0);
  let vsi_y = 0.21 - vsi_n * mix(0.18, 0.14, split);
  if (abs(q.x - vsi_x) < 0.022 && q.y >= min(0.21, vsi_y) && q.y <= max(0.21, vsi_y)) {
    c = cyan;
  }
  let nr = clamp(readings.w, 0.0, 130.0);
  let nr_col = select(phos, amber, nr < 95.0 || nr > 105.0);
  let nr_dc = vec2f(mix(0.75, 0.66, split), mix(0.58, 0.51, split));
  c = mix(c, nr_col, digits((q - nr_dc) / trq_sz, nr, 3u, pq / min(trq_sz.x, trq_sz.y), false));
  c = mix(c, cyan, page_tag((q - vec2f(nr_dc.x, mix(0.70, 0.70, split))) / mix(0.014, 0.018, split), LABEL_R, LABEL_P, LABEL_M));

  // Soft-key page tabs cleanly spaced across bottom edge (never touching each other!)
  let tab_s = mix(0.013, 0.0155, split);
  let tab_y = mix(0.855, 0.860, split);
  let tx_out = mix(0.49, 0.62, split);
  let tx_in = mix(0.16, 0.21, split);
  c = mix(c, white, page_tag((q - vec2f(-tx_out, tab_y)) / tab_s, LABEL_F, LABEL_L, LABEL_T));
  c = mix(c, phos * 0.85, page_tag((q - vec2f(-tx_in, tab_y)) / tab_s, LABEL_T, LABEL_S, LABEL_D));
  c = mix(c, phos * 0.85, page_tag((q - vec2f( tx_in, tab_y)) / tab_s, LABEL_E, LABEL_N, LABEL_G));
  c = mix(c, phos * 0.85, page_tag((q - vec2f( tx_out, tab_y)) / tab_s, LABEL_C, LABEL_O, LABEL_M));
  if (split < 0.5) {
    c = mix(c, phos * 0.75, page_tag((q - vec2f(-0.56, -0.855)) / tab_s, LABEL_N, LABEL_A, LABEL_V));
    c = mix(c, phos * 0.75, page_tag((q - vec2f( 0.56, -0.855)) / tab_s, LABEL_A, LABEL_S, LABEL_E));
  }
  return c;
}

fn gunship_tsd(q: vec2f, pixel: f32, data: vec4f, readings: vec4f, air: vec4f, split: f32) -> vec3f {
  let aa = clamp(pixel * 1.4, 0.004, 0.028);
  let lw = max(0.0065 * mix(1.0, 1.35, split), aa * 0.85);
  let phos = vec3f(0.20, 1.08, 0.48);
  let cyan = vec3f(0.28, 0.90, 1.05);
  let amber = vec3f(1.10, 0.76, 0.14);
  let white = vec3f(0.92, 0.96, 0.90);

  let coast = array<vec2f, 9>(
    vec2f(-42.0, -18.0), vec2f(-35.0, -29.0), vec2f(-31.0, -33.0),
    vec2f(-27.0, -35.0), vec2f(-23.0, -36.6), vec2f(-19.0, -36.5),
    vec2f(-15.0, -39.0), vec2f(-10.0, -43.0), vec2f(0.0, -42.0)
  );
  let scale_km = 10.0;
  let pt = air.xy * 0.001 + q * vec2f(scale_km, -scale_km);
  var c = vec3f(0.010, 0.042, 0.028);
  for (var i = 1u; i < 9u; i++) {
    let a = coast[i - 1u];
    let b = coast[i];
    if (pt.x >= a.x && pt.x < b.x) {
      let y = mix(a.y, b.y, (pt.x - a.x) / (b.x - a.x));
      if (pt.y < y) { c = vec3f(0.008, 0.048, 0.105); }
      c = mix(c, cyan * 0.85, dial_line((pt.y - y) / scale_km, lw * 1.15, aa));
    }
  }
  let gx = abs(fract(pt.x * 0.5 + 0.5) - 0.5) * 2.0 / scale_km;
  let gy = abs(fract(pt.y * 0.5 + 0.5) - 0.5) * 2.0 / scale_km;
  c += phos * 0.09 * max(dial_line(gx, lw * 0.4, aa), dial_line(gy, lw * 0.4, aa));

  let r = length(q);
  c = mix(c, phos * 0.55, dial_line(r - 0.36, lw * 0.65, aa));
  c = mix(c, phos * 0.65, dial_line(r - 0.72, lw * 0.75, aa));
  if (r > 0.66 && r < 0.74) {
    let ang = atan2(q.x, -q.y + 0.00001);
    let tick = abs(sin(ang * 18.0)) / 18.0;
    c = mix(c, phos * 0.8, dial_line(tick, lw * 0.75, aa));
  }
  c = mix(c, white, legend((q - vec2f(0.0, mix(-0.74, -0.52, split))) / mix(0.015, 0.020, split), LABEL_N));

  let along = vec2f(sin(readings.z), -cos(readings.z));
  let right = vec2f(along.y, -along.x);
  let f = dot(q, along);
  let s = abs(dot(q, right));
  if (f > 0.0 && f < 0.68) {
    c = mix(c, phos * 0.75, dial_line(s, lw * 0.55, aa));
  }
  let fuse = max(s - 0.014, abs(f - 0.01) - 0.085);
  let rotor = abs(length(q) - 0.068) - 0.009;
  let tail = max(abs(f + 0.075) - 0.010, s - 0.042);
  c = mix(c, amber, 1.0 - smoothstep(-aa, aa, min(fuse, min(rotor, tail))));

  let wpts = array<vec2f, 3>(vec2f(-36.53, -6.81), vec2f(32.86, 30.30), vec2f(-27.0, -35.5));
  for (var w = 0u; w < 3u; w++) {
    let d = abs(pt - wpts[w]) / scale_km;
    let diam = abs(d.x + d.y - 0.036);
    c = mix(c, cyan, dial_line(diam, lw * 0.9, aa));
  }

  // Top & bottom status strips tucked cleanly inside the recessed bezel lip (never clipped!)
  let top_cut = mix(-0.76, -0.60, split);
  let bot_cut = mix(0.76, 0.74, split);
  if (q.y < top_cut) { c = vec3f(0.004, 0.012, 0.010); }
  if (q.y > bot_cut) { c = vec3f(0.004, 0.012, 0.010); }
  let pq = pixel * 2.0;
  let hdg_deg = ((degrees(readings.z) % 360.0) + 360.0) % 360.0;
  let top_y = mix(-0.835, -0.735, split);
  let h_sz = mix(vec2f(0.062, 0.066), vec2f(0.096, 0.106), split);
  let s_sz = mix(vec2f(0.058, 0.062), vec2f(0.088, 0.102), split);
  c = mix(c, white, digits((q - vec2f(0.0, top_y)) / h_sz, hdg_deg, 3u, pq / min(h_sz.x, h_sz.y), true));
  c = mix(c, cyan, digits((q - vec2f(mix(-0.60, -0.62, split), top_y)) / s_sz, readings.x, 3u, pq / min(s_sz.x, s_sz.y), false));
  c = mix(c, phos, digits((q - vec2f(mix(0.60, 0.66, split), top_y)) / s_sz, scale_km, 2u, pq / min(s_sz.x, s_sz.y), false));
  let tab_s = mix(0.013, 0.0155, split);
  let tab_y = mix(0.855, 0.860, split);
  let tx_out = mix(0.49, 0.62, split);
  let tx_in = mix(0.16, 0.21, split);
  c = mix(c, phos * 0.85, page_tag((q - vec2f(-tx_out, tab_y)) / tab_s, LABEL_F, LABEL_L, LABEL_T));
  c = mix(c, white, page_tag((q - vec2f(-tx_in, tab_y)) / tab_s, LABEL_T, LABEL_S, LABEL_D));
  c = mix(c, phos * 0.85, page_tag((q - vec2f( tx_in, tab_y)) / tab_s, LABEL_M, LABEL_A, LABEL_P));
  c = mix(c, phos * 0.85, page_tag((q - vec2f( tx_out, tab_y)) / tab_s, LABEL_R, LABEL_N, LABEL_G));
  return c;
}

fn gunship_eng(q: vec2f, pixel: f32, data: vec4f, readings: vec4f, motion: vec4f, systems: vec4f, split: f32) -> vec3f {
  let pq = pixel * 2.0;
  let aa = clamp(pixel * 1.4, 0.004, 0.028);
  let lw = max(0.007 * mix(1.0, 1.35, split), aa * 0.85);
  let phos = vec3f(0.18, 1.05, 0.42);
  let cyan = vec3f(0.32, 0.92, 1.05);
  let amber = vec3f(1.08, 0.72, 0.12);
  let white = vec3f(0.92, 0.96, 0.90);
  var c = vec3f(0.006, 0.015, 0.011);

  let trq1 = clamp(motion.x, 0.0, 1.30);
  let trq2 = clamp(motion.y, 0.0, 1.30);
  let ng1 = clamp(motion.z, 0.0, 1.15);
  let ng2 = clamp(motion.w, 0.0, 1.15);
  let nr = clamp(readings.w, 0.0, 130.0) * 0.01;
  let vals = array<f32, 4>(trq1, trq2, ng1, ng2);
  let xs = array<f32, 4>(mix(-0.58, -0.63, split), mix(-0.22, -0.21, split),
                         mix( 0.18,  0.21, split), mix( 0.54,  0.63, split));
  let bar_cy = mix(-0.04, 0.01, split);
  let bar_hh = mix(0.44, 0.35, split);
  let bar_bot = bar_cy + bar_hh;
  let dig_y = mix(-0.62, -0.64, split);
  let dig_sz = mix(vec2f(0.062, 0.068), vec2f(0.088, 0.112), split);
  for (var i = 0u; i < 4u; i++) {
    let bx = xs[i];
    let frame_d = max(abs(q.x - bx) - 0.085, abs(q.y - bar_cy) - bar_hh);
    let fill_h = clamp(vals[i], 0.0, 1.0) * (bar_hh * 1.9);
    let col = select(phos, amber, vals[i] > 1.00 || (i >= 2u && vals[i] < 0.25));
    if (frame_d < 0.0 && q.y > bar_bot - fill_h) { c = col * 0.82; }
    c = mix(c, phos * 0.75, dial_line(frame_d, lw * 0.8, aa));
    c = mix(c, select(white, amber, vals[i] > 1.00 || (i >= 2u && vals[i] < 0.25)),
            digits((q - vec2f(bx, dig_y)) / dig_sz, vals[i] * 100.0, 3u, pq / min(dig_sz.x, dig_sz.y), false));
  }
  let lbl_s = mix(0.013, 0.016, split);
  let lbl_y = mix(0.53, 0.47, split);
  c = mix(c, cyan, page_tag((q - vec2f(-0.42, lbl_y)) / lbl_s, LABEL_T, LABEL_R, LABEL_Q));
  c = mix(c, cyan, page_tag((q - vec2f( 0.36, lbl_y)) / lbl_s, LABEL_R, LABEL_P, LABEL_M));

  let nr_y = mix(0.71, 0.68, split);
  let nr_hh = mix(0.055, 0.085, split);
  let nr_box = max(abs(q.x) - 0.78, abs(q.y - nr_y) - nr_hh);
  let nr_warn = nr < 0.95 || nr > 1.05;
  if (nr_box < 0.0 && q.x < -0.78 + clamp(nr, 0.0, 1.0) * 1.56) { c = select(phos, amber, nr_warn) * 0.58; }
  // Clean dark pill behind center NR digits so 100 pops crisply over the green bar!
  let nr_pill = max(abs(q.x) - mix(0.16, 0.22, split), abs(q.y - nr_y) - nr_hh * 0.86);
  if (nr_pill < 0.0) { c = vec3f(0.005, 0.016, 0.010); }
  c = mix(c, phos * 0.75, dial_line(nr_box, lw * 0.75, aa));
  let nr_sz = mix(vec2f(0.058, 0.055), vec2f(0.098, 0.104), split);
  c = mix(c, select(white, amber, nr_warn), digits((q - vec2f(0.0, nr_y)) / nr_sz, nr * 100.0, 3u, pq / min(nr_sz.x, nr_sz.y), false));
  let tab_y = mix(0.87, 0.86, split);
  let tx_out = mix(0.49, 0.62, split);
  let tx_in = mix(0.16, 0.21, split);
  c = mix(c, phos * 0.85, page_tag((q - vec2f(-tx_out, tab_y)) / lbl_s, LABEL_F, LABEL_L, LABEL_T));
  c = mix(c, phos * 0.85, page_tag((q - vec2f(-tx_in, tab_y)) / lbl_s, LABEL_T, LABEL_S, LABEL_D));
  c = mix(c, white, page_tag((q - vec2f( tx_in, tab_y)) / lbl_s, LABEL_E, LABEL_N, LABEL_G));
  c = mix(c, phos * 0.85, page_tag((q - vec2f( tx_out, tab_y)) / lbl_s, LABEL_S, LABEL_Y, LABEL_S));
  return c;
}

fn gunship_eufd(q: vec2f, pixel: f32, data: vec4f, readings: vec4f, systems: vec4f, split: f32) -> vec3f {
  let pq = pixel * 2.0;
  let aa = clamp(pixel * 1.6, 0.005, 0.032);
  let lw = max(0.008 * mix(1.0, 1.30, split), aa * 0.9);
  let phos = vec3f(0.22, 1.12, 0.40);
  let amber = vec3f(1.08, 0.76, 0.14);
  var c = vec3f(0.005, 0.018, 0.008);
  c = mix(c, phos * 0.55, dial_line(q.y + 0.02, lw, aa));
  c = mix(c, phos * 0.55, dial_line(q.x - 0.10, lw, aa));
  let t_sz = mix(vec2f(0.022, 0.044), vec2f(0.027, 0.056), split);
  let d_sz = mix(vec2f(0.088, 0.170), vec2f(0.108, 0.215), split);
  let r_sz = mix(vec2f(0.082, 0.160), vec2f(0.104, 0.210), split);
  // Fixed Elmendorf tower VHF/UHF radio presets.
  c = mix(c, phos, page_tag((q - vec2f(-0.68, -0.45)) / t_sz, LABEL_V, LABEL_H, LABEL_F));
  c = mix(c, phos, digits((q - vec2f(-0.22, -0.45)) / d_sz, 124.0, 3u, pq / d_sz.x, true));
  c = mix(c, phos, page_tag((q - vec2f(-0.68,  0.46)) / t_sz, LABEL_U, LABEL_H, LABEL_F));
  c = mix(c, phos, digits((q - vec2f(-0.22,  0.46)) / d_sz, 253.0, 3u, pq / d_sz.x, true));
  let trq_col = select(phos, amber, data.x > 1.00);
  c = mix(c, trq_col, page_tag((q - vec2f(0.35, -0.45)) / t_sz, LABEL_T, LABEL_R, LABEL_Q));
  c = mix(c, trq_col, digits((q - vec2f(0.75, -0.45)) / r_sz, data.x * 100.0, 3u, pq / r_sz.x, false));
  let nr_col = select(phos, amber, readings.w < 95.0 || readings.w > 105.0);
  c = mix(c, nr_col, page_tag((q - vec2f(0.35,  0.46)) / t_sz, LABEL_R, LABEL_P, LABEL_M));
  c = mix(c, nr_col, digits((q - vec2f(0.75,  0.46)) / r_sz, readings.w, 3u, pq / r_sz.x, false));
  return c;
}

fn gunship_tedac(q: vec2f, pixel: f32, data: vec4f, readings: vec4f, air: vec4f, split: f32) -> vec3f {
  let pq = pixel * 2.0;
  let aa = clamp(pixel * 1.4, 0.004, 0.028);
  let lw = max(0.007 * mix(1.0, 1.32, split), aa * 0.85);
  let phos = vec3f(0.20, 1.15, 0.42);
  let tbg = vec3f(0.005, 0.020, 0.010);
  var c = gunship_tsd(q, pixel, data, readings, air, 0.0) * vec3f(0.26, 0.68, 0.32);
  // Keep top/bottom bands clean of TSD tabs so TEDAC reticle & enlarged corner figures never collide!
  if (q.y < -0.74 || q.y > 0.54) { c = tbg; }
  let h_cross = max(abs(q.y) - lw, abs(abs(q.x) - 0.16) - 0.11);
  let v_cross = max(abs(q.x) - lw, abs(abs(q.y) - 0.16) - 0.11);
  c = mix(c, phos, 1.0 - smoothstep(-aa, aa, min(h_cross, v_cross)));
  let bx = abs(q.x) - 0.42;
  let by = abs(q.y) - 0.34;
  let brk_h = max(abs(by) - lw, abs(abs(q.x) - 0.37) - 0.05);
  let brk_v = max(abs(bx) - lw, abs(abs(q.y) - 0.29) - 0.05);
  c = mix(c, phos, 1.0 - smoothstep(-aa, aa, min(brk_h, brk_v)));
  c = mix(c, phos, 1.0 - smoothstep(-aa, aa, length(q) - 0.015));
  let border_d = max(abs(q.x) - 0.90, abs(q.y) - 0.90);
  c = mix(c, phos * 0.65, dial_line(border_d, lw * 0.85, aa));
  let sb = sin(data.z);
  let cb = cos(data.z);
  let hor_y = (q.x * sb + q.y * cb) - data.y * 0.9;
  if (abs(q.x) > 0.46 && abs(q.x) < 0.72) {
    c = mix(c, phos * 0.75, dial_line(hor_y, lw * 0.75, aa));
  }
  // High-contrast backing chips for bottom TRQ & AGL readouts (enlarged cleanly in split screen)
  let ty = mix(0.72, 0.70, split);
  let tl_x = mix(-0.62, -0.55, split);
  let tr_x = mix( 0.60,  0.53, split);
  let tl_box = max(abs(q.x - tl_x) - mix(0.16, 0.24, split), abs(q.y - ty) - mix(0.085, 0.135, split));
  let tr_box = max(abs(q.x - tr_x) - mix(0.18, 0.25, split), abs(q.y - ty) - mix(0.085, 0.135, split));
  if (tl_box < 0.0 || tr_box < 0.0) { c = tbg; }
  c = mix(c, phos * 0.75, dial_line(min(tl_box, tr_box), lw * 0.75, aa));
  let t_l_sz = mix(vec2f(0.068, 0.072), vec2f(0.104, 0.122), split);
  let t_r_sz = mix(vec2f(0.062, 0.072), vec2f(0.090, 0.122), split);
  c = mix(c, phos, digits((q - vec2f(tl_x, ty)) / t_l_sz, data.x * 100.0, 3u, pq / min(t_l_sz.x, t_l_sz.y), false));
  c = mix(c, phos, digits((q - vec2f(tr_x, ty)) / t_r_sz, readings.y, 4u, pq / min(t_r_sz.x, t_r_sz.y), false));
  return c;
}

// Attack helicopter mechanical standby gauges (horizon, airspeed 0..200 kt, altimeter 100/1000 ft, wet compass).
fn gunship_standby_att(p: vec2f, pitch: f32, bank: f32, powered: bool, pixel: f32) -> vec3f {
  let r = length(p);
  let aa = clamp(pixel * 1.35, 0.006, 0.045);
  let thin = max(0.014, aa * 1.0);
  var c = vec3f(0.012, 0.014, 0.016);
  if (r > 0.94) { return c; }
  let white = vec3f(0.86, 0.85, 0.78);
  let amber = vec3f(0.95, 0.62, 0.08);
  let sb = sin(bank);
  let cb = cos(bank);
  let rx = p.x * cb - p.y * sb;
  let ry = p.x * sb + p.y * cb;
  let h = ry - pitch * 1.15;
  let sky = vec3f(0.035, 0.18, 0.36);
  let gnd = vec3f(0.20, 0.11, 0.045);
  c = mix(gnd, sky, smoothstep(-aa, aa, -h));
  c = mix(c, white, dial_line(h, thin * 1.1, aa));
  let step = 0.1745 * 1.15;
  let idx = floor(h / step + 0.5);
  let bar = h - idx * step;
  if (abs(idx) >= 0.5 && abs(idx) <= 3.5 && abs(rx) < select(0.32, 0.18, abs(idx - floor(idx * 0.5) * 2.0) > 0.25)) {
    c = mix(c, white * 0.9, dial_line(bar, thin * 0.85, aa));
  }
  // Bank ticks along the upper rim and sky pointer.
  let ang = atan2(p.x, -p.y + 0.00001);
  if (r > 0.78 && r < 0.93 && abs(ang) < 1.12) {
    let major = abs(sin(ang * 6.0)) < 0.16;
    if (major || r > 0.84) {
      c = mix(c, white, dial_line(sin(ang * 18.0) / 18.0, thin * 1.1, aa));
    }
  }
  let pa = ang + bank;
  if (abs(pa) < 0.18 && r > 0.68 && r < 0.80) {
    let tri = abs(pa) * r - (0.80 - r) * 0.65;
    c = mix(c, amber, 1.0 - smoothstep(-aa, aa, tri));
  }
  // Fixed amber miniature aircraft reference.
  let wing = max(abs(p.y) - 0.028, abs(abs(p.x) - 0.28) - 0.15);
  let dot_c = length(p) - 0.048;
  c = mix(c, amber, 1.0 - smoothstep(-aa, aa, min(wing, dot_c)));
  if (!powered) {
    // Small red OFF flag in upper-right quadrant when switched off.
    let flag = max(abs(p.x - 0.42) - 0.18, abs(p.y + 0.42) - 0.11);
    c = mix(c, vec3f(0.55, 0.07, 0.05), 1.0 - smoothstep(-aa, aa, flag));
  }
  return c;
}

fn gunship_standby_ias(p: vec2f, knots: f32, pixel: f32) -> vec3f {
  let r = length(p);
  let aa = clamp(pixel * 1.35, 0.006, 0.045);
  let thin = max(0.013, aa * 1.0);
  var c = vec3f(0.014, 0.016, 0.018);
  if (r > 0.94) { return c; }
  let white = vec3f(0.86, 0.85, 0.78);
  let red = vec3f(0.82, 0.10, 0.07);
  let ang = atan2(p.x, -p.y + 0.00001);
  let clock = degrees(ang) + select(0.0, 360.0, ang < 0.0);
  // 0..200 kt -> 0..320 deg (1.6 deg/kt), matching gunship_cockpit.py.
  if (r > 0.68 && r < 0.92 && clock <= 325.0) {
    let kt = clamp(round(clock / 10.0 / 1.6) * 10.0, 0.0, 200.0);
    let major = kt == round(kt / 20.0) * 20.0;
    let delta = radians(clock - kt * 1.6);
    if (r > select(0.78, 0.70, major)) {
      c = mix(c, white, dial_line(delta * r, select(thin * 0.8, thin * 1.15, major), aa));
    }
  }
  // Red VNE line at 150 kt (240 deg).
  if (r > 0.66 && r < 0.93) {
    let dv = radians(clock - 240.0);
    c = mix(c, red, dial_line(dv * r, thin * 1.6, aa));
  }
  // 40, 80, 120, 160, 200 kt numerals (as 4, 8, 12, 16, 20 x10).
  if (r > 0.36 && r < 0.72) {
    let idx = clamp(round(clock / 64.0), 1.0, 5.0);
    let a = radians(idx * 64.0);
    let q = (p - vec2f(sin(a), -cos(a)) * 0.54) / 0.115;
    c = mix(c, white, digits(q, idx * 4.0, select(1u, 2u, idx >= 3.0), pixel / 0.115, false));
  }
  c = mix(c, white * 0.75, page_tag((p - vec2f(0.0, -0.24)) / 0.028, LABEL_I, LABEL_A, LABEL_S));
  // Live airspeed pointer, stopped at 0 and 200 kt.
  let phase = radians(clamp(knots, 0.0, 200.0) * 1.6);
  let along = dot(p, vec2f(sin(phase), -cos(phase)));
  let across = abs(dot(p, vec2f(cos(phase), sin(phase))));
  let needle = max(across - mix(0.042, 0.014, clamp(along / 0.82, 0.0, 1.0)), abs(along - 0.34) - 0.46);
  c = mix(c, white, 1.0 - smoothstep(-aa, aa, needle));
  c = mix(c, vec3f(0.06, 0.065, 0.07), 1.0 - smoothstep(-aa, aa, r - 0.11));
  return c;
}

fn gunship_standby_alt(p: vec2f, feet: f32, pixel: f32) -> vec3f {
  let r = length(p);
  let aa = clamp(pixel * 1.35, 0.006, 0.045);
  let thin = max(0.013, aa * 1.0);
  var c = vec3f(0.014, 0.016, 0.018);
  if (r > 0.94) { return c; }
  let white = vec3f(0.86, 0.85, 0.78);
  let turn = 6.2831853;
  let ang = atan2(p.x, -p.y + 0.00001);
  if (r > 0.70 && r < 0.92) {
    let major = abs(fract(ang * 10.0 / turn + 0.5) - 0.5) < 0.06;
    if (major || r > 0.80) {
      c = mix(c, white, dial_line(sin(ang * 25.0) / 25.0 * r, select(thin * 0.75, thin * 1.15, major), aa));
    }
  }
  if (r > 0.38 && r < 0.72) {
    let sector = fract(ang / turn + 1.05) * 10.0;
    let num = u32(floor(sector));
    let axis = f32(num) * turn / 10.0;
    let q = (p - vec2f(sin(axis), -cos(axis)) * 0.55) / 0.125;
    c = mix(c, white, digits(q, f32(num), 1u, pixel / 0.125, true));
  }
  c = mix(c, white * 0.75, page_tag((p - vec2f(0.0, -0.24)) / 0.028, LABEL_A, LABEL_L, LABEL_T));
  // Short thousands needle (1 turn / 10,000 ft).
  let p_th = feet * turn / 10000.0;
  let al_t = dot(p, vec2f(sin(p_th), -cos(p_th)));
  let ac_t = abs(dot(p, vec2f(cos(p_th), sin(p_th))));
  let short_n = max(ac_t - 0.055, abs(al_t - 0.24) - 0.26);
  c = mix(c, white * 0.85, 1.0 - smoothstep(-aa, aa, short_n));
  // Long hundreds needle (1 turn / 1,000 ft).
  let p_h = feet * turn / 1000.0;
  let al_h = dot(p, vec2f(sin(p_h), -cos(p_h)));
  let ac_h = abs(dot(p, vec2f(cos(p_h), sin(p_h))));
  let long_n = max(ac_h - mix(0.040, 0.014, clamp(al_h / 0.82, 0.0, 1.0)), abs(al_h - 0.34) - 0.46);
  c = mix(c, white, 1.0 - smoothstep(-aa, aa, long_n));
  c = mix(c, vec3f(0.06, 0.065, 0.07), 1.0 - smoothstep(-aa, aa, r - 0.11));
  return c;
}

fn gunship_standby_compass(uv: vec2f, heading_rad: f32, pixel: f32) -> vec3f {
  let q = uv * 2.0 - 1.0;
  let aa = clamp(pixel * 1.4, 0.008, 0.05);
  var c = vec3f(0.010, 0.012, 0.014);
  let white = vec3f(0.86, 0.85, 0.78);
  let yellow = vec3f(0.95, 0.78, 0.16);
  let hdg = ((degrees(heading_rad) % 360.0) + 360.0) % 360.0;
  let deg_here = hdg + q.x * 45.0;
  if (q.y > 0.05 && q.y < 0.60) {
    let t10 = abs(fract(deg_here / 10.0 + 0.5) - 0.5) * 10.0 / 45.0;
    let major = abs(fract(deg_here / 30.0 + 0.5) - 0.5) < 0.18;
    if (q.y > select(0.28, 0.10, major)) {
      c = mix(c, white, dial_line(t10, max(0.015, aa), aa));
    }
  }
  // Center lubber line.
  c = mix(c, yellow, dial_line(q.x, max(0.022, aa), aa));
  return c;
}

fn heron_bar(q: vec2f, frac: f32, warn: f32, danger: f32, aa: f32) -> vec3f {
  let box_d = max(abs(q.x) - 0.32, abs(q.y) - 0.85);
  var c = vec3f(0.012, 0.022, 0.026);
  let fill_h = clamp(frac, 0.0, 1.15) * 1.66;
  let from_bot = 0.83 - q.y;
  if (abs(q.x) < 0.25 && from_bot >= 0.0 && from_bot <= fill_h) {
    let col = select(select(vec3f(0.12, 0.94, 0.44), vec3f(1.0, 0.66, 0.08), frac >= warn),
                     vec3f(1.0, 0.16, 0.08), frac >= danger);
    c = col;
  }
  c = mix(c, vec3f(0.45, 0.72, 0.78), dial_line(box_d, 0.04, aa));
  let tick_y = 0.83 - warn * 1.66;
  if (abs(q.x) < 0.42 && abs(q.y - tick_y) < 0.035) { c = vec3f(1.0, 0.66, 0.08); }
  return c;
}

// Rescue helicopter four-display glass cockpit (PFD, Tactical Moving Map, EICAS Engine/Rotor).
fn heron_display(uv: vec2f, screen: u32, pixel: f32,
                 data: vec4f, readings: vec4f, air: vec4f, approach: vec4f, motion: vec4f, systems: vec4f) -> vec3f {
  let q = uv * 2.0 - 1.0;
  let pq = pixel * 2.0;
  let aa = clamp(pixel * 1.35, 0.004, 0.025);
  let thin = max(0.008, aa * 1.1);
  let bg = vec3f(0.007, 0.014, 0.018);
  let cyan = vec3f(0.24, 0.92, 0.96);
  let green = vec3f(0.16, 0.96, 0.46);
  let amber = vec3f(1.0, 0.68, 0.08);
  let white = vec3f(0.92, 0.95, 0.96);
  let dim = vec3f(0.14, 0.34, 0.38);
  var c = bg;

  let edge = max(abs(q.x), abs(q.y));
  if (edge > 0.975) { return bg * 0.4; }
  c = mix(c, dim, dial_line(edge - 0.965, thin * 0.9, aa));

  if (screen == 1u) {
    // Pilot Inboard MFD: Tactical Moving Map (top 72%) + Engine/Rotor Strip (bottom 28%).
    if (q.y < 0.42) {
      let mp = vec2f(q.x, (q.y + 0.27) / 0.69);
      let hdg = readings.z;
      let point = air.xy * 0.001 + vec2f(mp.x, -mp.y) * 14.0;
      // Turnagain Arm and Knik Arm Alaska shoreline sketch for orientation.
      let south_arm = array<vec2f, 9>(vec2f(-48.0, -18.0), vec2f(-38.0, -28.0), vec2f(-32.0, -33.0),
        vec2f(-26.0, -35.5), vec2f(-20.0, -36.5), vec2f(-14.0, -39.0), vec2f(-8.0, -43.0), vec2f(2.0, -42.0), vec2f(14.0, -40.0));
      let north_arm = array<vec2f, 7>(vec2f(-48.0, -12.0), vec2f(-34.0, -6.0), vec2f(-22.0, 2.0),
        vec2f(-10.0, 12.0), vec2f(4.0, 22.0), vec2f(20.0, 30.0), vec2f(42.0, 36.0));
      var map_c = vec3f(0.016, 0.056, 0.038);
      for (var i = 1u; i < 9u; i++) {
        let a = south_arm[i - 1u];
        let b = south_arm[i];
        if (point.x >= a.x && point.x < b.x) {
          let sy = mix(a.y, b.y, (point.x - a.x) / (b.x - a.x));
          if (point.y < sy) { map_c = vec3f(0.010, 0.068, 0.145); }
          if (abs(point.y - sy) < 0.24) { map_c = cyan * 0.72; }
        }
      }
      for (var i = 1u; i < 7u; i++) {
        let a = north_arm[i - 1u];
        let b = north_arm[i];
        if (point.x >= a.x && point.x < b.x) {
          let ny = mix(a.y, b.y, (point.x - a.x) / (b.x - a.x));
          if (abs(point.y - ny) < 1.8) { map_c = vec3f(0.012, 0.072, 0.155); }
          if (abs(abs(point.y - ny) - 1.8) < 0.22) { map_c = cyan * 0.65; }
        }
      }
      // Subtle grid lines every 10 km.
      let grid = min(abs(fract(point.x * 0.1 + 0.5) - 0.5), abs(fract(point.y * 0.1 + 0.5) - 0.5));
      map_c = mix(map_c, dim * 0.7, dial_line(grid, 0.008, aa));
      // Range rings and compass rose ticks.
      let r = length(mp);
      map_c = mix(map_c, cyan * 0.45, dial_line(min(abs(r - 0.40), abs(r - 0.80)), thin * 0.8, aa));
      let ang = atan2(mp.x, -mp.y + 0.00001);
      if (r > 0.73 && r < 0.86) {
        let major = abs(sin(ang * 6.0)) < 0.12;
        if (major || r > 0.77) {
          map_c = mix(map_c, cyan * 0.75, dial_line(sin(ang * 18.0) / 24.0, thin, aa));
        }
      }
      // Airfield markers (Elmendorf / Anchorage / Palmer).
      let base_d = min(distance(point, vec2f(-36.53, -6.81)), min(distance(point, vec2f(32.86, 30.30)), distance(point, vec2f(0.0, 0.0))));
      if (base_d < 0.55) { map_c = mix(map_c, green, 1.0 - smoothstep(0.32, 0.55, base_d)); }
      // Velocity track vector.
      let vel_h = length(approach.xy);
      if (vel_h > 2.0) {
        let vd = vec2f(approach.x, -approach.y) / vel_h;
        let along = dot(mp, vd);
        let across = abs(dot(mp, vec2f(-vd.y, vd.x)));
        if (along > 0.0 && along < 0.42) {
          map_c = mix(map_c, green, dial_line(across, thin * 1.1, aa));
        }
      }
      // Own-ship helicopter chevron aligned with heading.
      let fwd = vec2f(sin(hdg), -cos(hdg));
      let side = vec2f(fwd.y, -fwd.x);
      let fa = dot(mp, fwd);
      let sa = abs(dot(mp, side));
      let heli = min(max(sa - 0.018, abs(fa) - 0.09), max(abs(fa - 0.02) - 0.016, sa - 0.085));
      map_c = mix(map_c, amber, 1.0 - smoothstep(-aa, aa, heli));
      // Top corner digital overlays: HDG left, RAD right.
      let hdg_deg = (degrees(hdg) % 360.0 + 360.0) % 360.0;
      if (q.y < -0.74 && q.x < -0.45) {
        map_c = bg;
        map_c = mix(map_c, green, digits((q - vec2f(-0.70, -0.84)) / 0.095, hdg_deg, 3u, pq / 0.095, true));
      }
      if (q.y < -0.74 && q.x > 0.40) {
        map_c = bg;
        map_c = mix(map_c, cyan, digits((q - vec2f(0.68, -0.84)) / 0.095, readings.y, 4u, pq / 0.095, false));
      }
      c = map_c;
    } else {
      // Bottom 28%: compact TRQ, NR, TGT, FUEL strip.
      c = vec3f(0.010, 0.018, 0.022);
      c = mix(c, dim, dial_line(q.y - 0.44, thin, aa));
      let trq = clamp(data.x * 100.0, 0.0, 140.0);
      let nr = clamp(air.z * 100.0, 0.0, 130.0);
      let running_eng = max(motion.z, motion.w) > 0.1;
      let tgt = select(0.0, clamp(420.0 + data.x * 380.0, 350.0, 920.0), running_eng);
      let unmetered = approach.w < 0.0;
      let fuel = clamp(approach.w * 100.0, 0.0, 100.0);
      let col_idx = u32(clamp(floor((q.x + 1.0) * 2.0), 0.0, 3.0));
      let cx = -0.75 + f32(col_idx) * 0.50;
      let val = select(select(select(trq, nr, col_idx == 1u), tgt, col_idx == 2u), fuel, col_idx == 3u);
      let bar_f = select(select(select(data.x, air.z, col_idx == 1u), select(0.0, (tgt - 350.0) / 550.0, running_eng), col_idx == 2u), max(approach.w, 0.0), col_idx == 3u);
      let fuel_low = !unmetered && systems.x < 400.0;
      let bar_col = select(green, amber,
          (col_idx == 0u && data.x > 1.00)
          || (col_idx == 1u && (air.z < 0.95 || air.z > 1.05))
          || (col_idx == 3u && fuel_low));
      let lx = q.x - cx;
      if (abs(lx) < 0.19 && abs(q.y - 0.62) < 0.045) {
        c = vec3f(0.025, 0.040, 0.045);
        if (!(col_idx == 3u && unmetered) && lx + 0.19 < clamp(bar_f, 0.0, 1.0) * 0.38) { c = bar_col; }
      }
      if (col_idx == 3u && unmetered) {
        let dash = select(0.0, 1.0, abs(q.y - 0.78) < 0.014 && abs(lx) < 0.12);
        c = mix(c, white * 0.7, dash);
      } else {
        c = mix(c, select(white, amber, (col_idx == 1u && (air.z < 0.95 || air.z > 1.05)) || (col_idx == 3u && fuel_low)),
                digits((q - vec2f(cx, 0.78)) / 0.088, val, 3u, pq / 0.088, false));
      }
      let t_p = (q - vec2f(cx, 0.52)) / 0.014;
      if (col_idx == 0u) { c = mix(c, cyan, page_tag(t_p, LABEL_T, LABEL_R, LABEL_Q)); }
      else if (col_idx == 1u) { c = mix(c, cyan, max(legend(t_p + vec2f(3.0, 0.0), LABEL_N), legend(t_p - vec2f(3.0, 0.0), LABEL_R))); }
      else if (col_idx == 2u) { c = mix(c, cyan, page_tag(t_p, LABEL_T, LABEL_G, LABEL_T)); }
      else { c = mix(c, cyan, page_tag(t_p, LABEL_F, LABEL_U, LABEL_L)); }
    }
    return c * (1.0 - 0.18 * dot(q, q));
  }

  if (screen == 2u) {
    // Co-pilot Inboard MFD: Full EICAS Engine / Rotor / Systems Page.
    let trq1 = clamp(motion.x, 0.0, 1.30);
    let trq2 = clamp(motion.y, 0.0, 1.30);
    let nr = clamp(air.z, 0.0, 1.30);
    let tgt1 = select(0.0, clamp(0.42 + trq1 * 0.48, 0.0, 1.15), motion.z > 0.1);
    let tgt2 = select(0.0, clamp(0.42 + trq2 * 0.48, 0.0, 1.15), motion.w > 0.1);
    let ng = max(motion.z, motion.w);
    let title = page_tag((q - vec2f(0.0, -0.84)) / 0.018, LABEL_E, LABEL_N, LABEL_G);
    c = mix(c, cyan, title);
    if (q.y > -0.72 && q.y < 0.38) {
      let col = u32(clamp(floor((q.x + 0.90) / 0.30), 0.0, 5.0));
      let cx = -0.75 + f32(col) * 0.30;
      let local = vec2f((q.x - cx) / 0.13, (q.y + 0.17) / 0.50);
      if (abs(local.x) < 1.0 && abs(local.y) < 1.0) {
        let f = select(select(select(select(select(trq1, trq2, col == 1u), nr, col == 2u), tgt1, col == 3u), tgt2, col == 4u), ng, col == 5u);
        c = heron_bar(local, f, 1.00, 1.15, aa / 0.13);
      }
    }
    if (q.y >= 0.38 && q.y < 0.62) {
      let col = u32(clamp(floor((q.x + 0.90) / 0.30), 0.0, 5.0));
      let cx = -0.75 + f32(col) * 0.30;
      let num = select(select(select(select(select(trq1 * 100.0, trq2 * 100.0, col == 1u), nr * 100.0, col == 2u),
                tgt1 * 800.0, col == 3u), tgt2 * 800.0, col == 4u), ng * 100.0, col == 5u);
      c = mix(c, white, digits((q - vec2f(cx, 0.49)) / 0.068, num, 3u, pq / 0.068, false));
    }
    // Bottom fuel bar and status strip.
    c = mix(c, dim, dial_line(q.y - 0.65, thin, aa));
    let fuel_p = (q - vec2f(-0.62, 0.80)) / 0.016;
    c = mix(c, cyan, page_tag(fuel_p, LABEL_F, LABEL_U, LABEL_L));
    let unmetered = systems.x < 0.0;
    let fuel_low = !unmetered && systems.x < 400.0;
    let fuel_col = select(green, amber, fuel_low);
    if (q.x > -0.35 && q.x < 0.45 && abs(q.y - 0.80) < 0.06) {
      c = vec3f(0.025, 0.042, 0.048);
      if (!unmetered && q.x + 0.35 < clamp(approach.w, 0.0, 1.0) * 0.80) { c = fuel_col; }
    }
    if (unmetered) {
      let dash = select(0.0, 1.0, abs(q.y - 0.80) < 0.015 && abs(q.x - 0.70) < 0.14);
      c = mix(c, white * 0.7, dash);
    } else {
      c = mix(c, fuel_col, digits((q - vec2f(0.70, 0.80)) / 0.082, systems.x, 4u, pq / 0.082, false));
    }
    return c * (1.0 - 0.18 * dot(q, q));
  }

  // Pilot & Co-pilot Outboard MFDs (screen == 0u || screen == 3u): Primary Flight Display (PFD).
  // Central Attitude Indicator.
  if (abs(q.x) < 0.60 && q.y > -0.66 && q.y < 0.56) {
    let ap = vec2f(q.x, q.y + 0.05);
    let sb = sin(data.z);
    let cb = cos(data.z);
    // Positive bank = right wing down -> ground rises on the right (+ap.x), sky on the left (-ap.x).
    // Positive pitch = nose up -> horizon shifts down (+ap.y), showing more blue sky (hy < 0).
    let rx = ap.x * cb - ap.y * sb;
    let ry = ap.x * sb + ap.y * cb;
    let hy = ry - data.y * 1.35;
    c = select(vec3f(0.19, 0.10, 0.036), vec3f(0.026, 0.17, 0.38), hy < 0.0);
    // Horizon line.
    c = mix(c, white, dial_line(hy, thin * 1.2, aa));
    // Pitch ladder every 10 degrees (solid above horizon, dashed below).
    let step = 0.236;
    let p_tick = abs(fract(hy / step + 0.5) - 0.5) * step;
    let p_band = abs(hy) > 0.08 && abs(hy) < 0.72;
    let solid_or_dash = hy < 0.0 || abs(abs(rx) - 0.14) > 0.035;
    if (p_band && abs(rx) < 0.24 && abs(rx) > 0.045 && solid_or_dash) {
      c = mix(c, white * 0.9, dial_line(p_tick, thin * 0.9, aa));
    }
    // Bank scale arc at top of ADI.
    let ar = length(ap);
    let a_ang = atan2(ap.x, -ap.y + 0.00001);
    if (abs(a_ang) < 0.85 && ar > 0.45 && ar < 0.54) {
      c = mix(c, white, dial_line(ar - 0.49, thin * 0.7, aa));
      if (abs(sin(a_ang * 6.0)) < 0.14) { c = mix(c, white, dial_line(sin(a_ang * 6.0) / 8.0, thin, aa)); }
    }
    // Sky-pointer roll triangle tilts toward the sky zenith (-bank).
    let pa = a_ang + data.z;
    if (abs(pa) < 0.15 && ar > 0.40 && ar < 0.48) {
      let tri = abs(pa) * ar - (0.48 - ar) * 0.65;
      c = mix(c, amber, 1.0 - smoothstep(-aa, aa, tri));
    }
    // Fixed aircraft boresight symbol.
    let wing = max(abs(ap.y) - 0.016, abs(abs(ap.x) - 0.18) - 0.11);
    let dot_c = length(ap) - 0.022;
    let sym = min(wing, dot_c);
    c = mix(c, vec3f(0.01), 1.0 - smoothstep(0.014 - aa, 0.014 + aa, sym));
    c = mix(c, amber, 1.0 - smoothstep(-aa, aa, sym));
  }

  // Left Airspeed Tape.
  if (q.x <= -0.60 && q.y > -0.66 && q.y < 0.56) {
    c = vec3f(0.012, 0.020, 0.026);
    c = mix(c, dim, dial_line(q.x + 0.60, thin, aa));
    let kts = readings.x;
    let k_at = kts - (q.y + 0.05) * 65.0;
    if (k_at >= 0.0 && q.x > -0.74) {
      let t_dist = abs(fract(k_at * 0.1 + 0.5) - 0.5) * 10.0 / 65.0;
      c = mix(c, white * 0.85, dial_line(t_dist, thin * 0.85, aa));
    }
    // Digital airspeed box.
    if (abs(q.y + 0.05) < 0.115 && q.x > -0.95 && q.x < -0.61) {
      c = bg;
      let bd = max(abs(q.x + 0.78) - 0.16, abs(q.y + 0.05) - 0.105);
      c = mix(c, white, dial_line(bd, thin * 0.9, aa));
      c = mix(c, green, digits((q - vec2f(-0.78, -0.05)) / 0.088, kts, 3u, pq / 0.088, false));
    }
    c = mix(c, cyan, page_tag((q - vec2f(-0.78, -0.58)) / 0.014, LABEL_I, LABEL_A, LABEL_S));
  }

  // Right Altitude Tape + Radar Altitude Box + VSI bar.
  if (q.x >= 0.60 && q.y > -0.66 && q.y < 0.56) {
    c = vec3f(0.012, 0.020, 0.026);
    c = mix(c, dim, dial_line(q.x - 0.60, thin, aa));
    let alt_msl = max(readings.w, 0.0);
    let a_at = alt_msl - (q.y + 0.05) * 600.0;
    if (q.x < 0.72) {
      let t_dist = abs(fract(a_at * 0.01 + 0.5) - 0.5) * 100.0 / 600.0;
      c = mix(c, white * 0.85, dial_line(t_dist, thin * 0.85, aa));
    }
    // Vertical speed bar on far right.
    let vsi_f = clamp(air.w / 2000.0, -1.0, 1.0);
    if (q.x > 0.90 && q.x < 0.95) {
      let vy = -(q.y + 0.05) / 0.50;
      if ((vsi_f > 0.0 && vy > 0.0 && vy < vsi_f) || (vsi_f < 0.0 && vy < 0.0 && vy > vsi_f)) {
        c = cyan;
      }
    }
    // Digital MSL altitude box.
    if (abs(q.y + 0.05) < 0.115 && q.x > 0.61 && q.x < 0.95) {
      c = bg;
      let bd = max(abs(q.x - 0.78) - 0.16, abs(q.y + 0.05) - 0.105);
      c = mix(c, white, dial_line(bd, thin * 0.9, aa));
      c = mix(c, white, digits((q - vec2f(0.78, -0.05)) / 0.068, alt_msl, 4u, pq / 0.068, false));
    }
    // Radar altitude AGL box at bottom of right tape.
    if (q.y > 0.28 && q.y < 0.52 && q.x > 0.62 && q.x < 0.95) {
      c = bg;
      let bd = max(abs(q.x - 0.785) - 0.155, abs(q.y - 0.40) - 0.105);
      c = mix(c, green, dial_line(bd, thin * 0.9, aa));
      let agl_col = select(green, amber, readings.y < 100.0);
      c = mix(c, agl_col, digits((q - vec2f(0.785, 0.40)) / 0.072, readings.y, 4u, pq / 0.072, false));
    }
    c = mix(c, cyan, page_tag((q - vec2f(0.78, -0.58)) / 0.014, LABEL_A, LABEL_L, LABEL_T));
  }

  // Top Heading Tape.
  if (q.y <= -0.66) {
    c = vec3f(0.010, 0.018, 0.024);
    c = mix(c, dim, dial_line(q.y + 0.66, thin, aa));
    let hdg_deg = (degrees(readings.z) % 360.0 + 360.0) % 360.0;
    let h_at = hdg_deg + q.x * 55.0;
    if (q.y > -0.78) {
      let t_dist = abs(fract(h_at * 0.1 + 0.5) - 0.5) * 10.0 / 55.0;
      c = mix(c, white * 0.85, dial_line(t_dist, thin * 0.85, aa));
    }
    // Digital heading box.
    if (abs(q.x) < 0.20 && q.y > -0.94 && q.y < -0.72) {
      c = bg;
      let bd = max(abs(q.x) - 0.19, abs(q.y + 0.83) - 0.10);
      c = mix(c, white, dial_line(bd, thin * 0.9, aa));
      c = mix(c, green, digits((q - vec2f(0.0, -0.83)) / 0.088, hdg_deg, 3u, pq / 0.088, true));
    }
  }

  // Bottom Torque + Rotor NR Strip.
  if (q.y >= 0.56) {
    c = vec3f(0.010, 0.018, 0.024);
    c = mix(c, dim, dial_line(q.y - 0.56, thin, aa));
    let trq_pct = clamp(data.x * 100.0, 0.0, 140.0);
    let nr_pct = clamp(air.z * 100.0, 0.0, 130.0);
    c = mix(c, cyan, page_tag((q - vec2f(-0.76, 0.72)) / 0.015, LABEL_T, LABEL_R, LABEL_Q));
    let trq_col = select(green, amber, data.x > 1.00);
    c = mix(c, trq_col, digits((q - vec2f(-0.42, 0.72)) / 0.090, trq_pct, 3u, pq / 0.090, false));
    if (q.x > -0.90 && q.x < -0.08 && abs(q.y - 0.88) < 0.036) {
      c = vec3f(0.025, 0.040, 0.045);
      if (q.x + 0.90 < clamp(data.x, 0.0, 1.0) * 0.82) { c = trq_col; }
    }
    let nr_p = (q - vec2f(0.24, 0.72)) / 0.015;
    c = mix(c, cyan, max(legend(nr_p + vec2f(3.0, 0.0), LABEL_N), legend(nr_p - vec2f(3.0, 0.0), LABEL_R)));
    let nr_col = select(green, amber, air.z < 0.95 || air.z > 1.05);
    c = mix(c, nr_col, digits((q - vec2f(0.60, 0.72)) / 0.090, nr_pct, 3u, pq / 0.090, false));
    if (q.x > 0.08 && q.x < 0.90 && abs(q.y - 0.88) < 0.036) {
      c = vec3f(0.025, 0.040, 0.045);
      if (q.x - 0.08 < clamp(air.z, 0.0, 1.15) * 0.71) { c = nr_col; }
    }
  }
  return c * (1.0 - 0.18 * dot(q, q));
}

// True Alaska Cook Inlet / Knik Arm / Turnagain Arm shoreline in world km (x east, y north).
// Evaluated for the Fighter heading-up tactical map beneath the compass rose.
fn alaska_coast_map(pt: vec2f, edge: f32) -> vec3f {
  let sea = vec3f(0.009, 0.044, 0.088);
  let land = vec3f(0.014, 0.040, 0.030);
  let shore = vec3f(0.10, 0.56, 0.44);
  // East shoreline of Knik Arm & Cook Inlet (Anchorage side) as x(y) from y=-40..+32 km.
  let east_y = array<f32, 7>(-40.0, -24.0, -16.0, -8.0, 2.0, 14.0, 32.0);
  let east_x = array<f32, 7>(-37.0, -43.5, -49.5, -41.5, -33.0, -22.5, -13.0);
  // West shoreline of Knik Arm / Susitna Flats as x(y).
  let west_x = array<f32, 7>(-62.0, -56.0, -55.0, -48.5, -39.5, -28.0, -17.0);
  // Turnagain Arm north & south shores as y(x) from x=-42..+2 km.
  let arm_x = array<f32, 6>(-42.0, -34.0, -26.0, -18.0, -8.0, 2.0);
  let arm_n = array<f32, 6>(-25.0, -30.5, -34.5, -35.8, -40.0, -40.5);
  let arm_s = array<f32, 6>(-36.0, -39.5, -42.5, -43.5, -45.5, -43.5);

  var col = land;
  var d_shore = 99.0;
  // Knik Arm & Upper Cook Inlet channel.
  if (pt.y >= -40.0 && pt.y <= 32.0) {
    for (var i = 1u; i < 7u; i++) {
      if (pt.y >= east_y[i - 1u] && pt.y <= east_y[i]) {
        let f = (pt.y - east_y[i - 1u]) / (east_y[i] - east_y[i - 1u]);
        let ex = mix(east_x[i - 1u], east_x[i], f);
        let wx = mix(west_x[i - 1u], west_x[i], f);
        if (pt.x < ex && pt.x > wx) { col = sea; }
        d_shore = min(d_shore, min(abs(pt.x - ex), abs(pt.x - wx)));
      }
    }
  }
  // Turnagain Arm fjord running SE toward Girdwood.
  if (pt.x >= -42.0 && pt.x <= 2.0) {
    for (var i = 1u; i < 6u; i++) {
      if (pt.x >= arm_x[i - 1u] && pt.x <= arm_x[i]) {
        let f = (pt.x - arm_x[i - 1u]) / (arm_x[i] - arm_x[i - 1u]);
        let yn = mix(arm_n[i - 1u], arm_n[i], f);
        let ys = mix(arm_s[i - 1u], arm_s[i], f);
        if (pt.y < yn && pt.y > ys) { col = sea; }
        d_shore = min(d_shore, min(abs(pt.y - yn), abs(pt.y - ys)));
      }
    }
  }
  col = mix(col, shore, 1.0 - smoothstep(0.18, 0.45 + edge * 12.0, d_shore));
  // Subtle airfield markers for Elmendorf (-37.3,-6.6), Anchorage (-48.0,-15.5) and Palmer (3.3,30.9).
  let jber = length(pt - vec2f(-37.27, -6.64));
  let anc = length(pt - vec2f(-48.06, -15.52));
  let palm = length(pt - vec2f(3.32, 30.93));
  let apt = min(jber, min(anc, palm));
  col = mix(col, vec3f(0.15, 0.82, 0.55), 1.0 - smoothstep(0.35, 0.70, apt));
  return col;
}

// Avionics in panel UV space. Keep the external display atlas available for authored pages.
fn flight_display(uv: vec2f, screen: u32, pixel: f32, vertical: vec3f,
                  data: vec4f, readings: vec4f, air: vec4f, approach: vec4f, motion: vec4f, systems: vec4f,
                  extra: vec4f) -> vec3f {
  // An unpowered Eagle screen reflects ambient light but emits none.
  if (data.w == -2.0) { return vec3f(0.0); }
  if (data.w == 6.0) {
    if (systems.y < 0.05) { return vec3f(0.0); }
    return heron_display(uv, screen, pixel, data, readings, air, approach, motion, systems);
  }
  if (data.w == 5.0) {
    if (systems.y < 0.05) { return vec3f(0.0); }
    let q = uv * 2.0 - 1.0;
    let split = clamp(approach.w, 0.0, 1.0);
    if (screen == 1u) { return gunship_tsd(q, pixel, data, readings, air, split); }
    if (screen == 2u) { return gunship_tedac(q, pixel, data, readings, air, split); }
    if (screen == 3u) { return gunship_eng(q, pixel, data, readings, motion, systems, split); }
    if (screen == 4u) { return gunship_eufd(q, pixel, data, readings, systems, split); }
    return gunship_flt(q, pixel, data, readings, air, split);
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
    // Live gun rounds counter in the upper centre gap (between heading and altitude) for the Fighter wide display.
    if (extra.w > 0.5 && upper && p.x > -0.27 && p.x < 0.01) {
      let gp = vec2f(p.x + 0.13, y);
      let gun_low = extra.z < 60.0;
      let gun_digits = digits((gp - vec2f(0.025, 0.0)) / vec2f(0.052, 0.22), extra.z, 3u, aa * 6.0, false);
      let g_tag = legend((gp + vec2f(0.088, 0.0)) / vec2f(0.012, 0.038), LABEL_G);
      c = mix(c, select(mint, amber, gun_low), max(gun_digits, g_tag * 0.85));
    }
  } else if (engine) {
    // Three auxiliary dials share the upper strip above the right display.
    let index = min(floor(uv.x*3.0),2.0);
    let q = (uv-vec2f(index/3.0,0.0))/0.16-1.0;
    let a = atan2(q.x,-q.y+0.000001);
    let r = length(q);
    // During start the power gauge shows progress, then the actual
    // lagged output. The other two are commanded power and Mach.
    let starting = index>0.5 && index<1.5 && systems.y<1.0;
    let empty = (systems.x==0.0 || systems.w>0.5) && index>0.5 && index<1.5 && !starting;
    let output = select(select(data.x,0.0,systems.x==0.0),systems.y*2.0,starting);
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
    // True Alaska coast tactical map inside the compass ring for the Fighter wide display.
    if (extra.w > 0.5 && r < 0.68) {
      let hdg = data.z;
      let ch = cos(hdg);
      let sh = sin(hdg);
      // Heading-up 24 km radius map rotated into true east/north world km.
      let map_km = extra.xy * 0.001 + vec2f(rose.x * ch - rose.y * sh, -rose.x * sh - rose.y * ch) * 34.0;
      c = alaska_coast_map(map_km, aa);
    }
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
