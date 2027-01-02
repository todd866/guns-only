// The field draw spends five triangles per cell on a spray of grass, scrub
// or one stone. The close draw adds curved stems in three groups. Group
// zero shares the field root. The others fill spaces between the clumps.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) color: vec3f,
  // What the open sky alone would show.
  @location(2) shaded: vec3f,
  @location(3) foliage: vec4f,
}

// Corner k (0..5) of an irregular angular rock footprint in local XZ.
fn rock_rim(k: u32, turn: f32, rx: f32, rz: f32, seed: u32) -> vec2f {
  // Six independent bits per corner. Adjacent faces must use
  // exactly the same rim, including the wrap from five to zero.
  let bits = seed >> (6u * (k % 5u));
  let a = f32(k % 5u) * 1.256637 + turn + (f32(bits & 7u) - 3.5) * 0.059;
  let r = 0.69 + 0.076 * f32((bits >> 3u) & 7u);
  return vec2f(cos(a) * rx * r, sin(a) * rz * r);
}

// Biome-matched foliage base colour so grass and scrub blend seamlessly into meadow, tundra, bog, or woods.
fn ground_foliage_color(lie: vec4f, cover: vec4f, kind: vec4f, ground: f32, laid: vec4f, pick: f32, pick2: f32) -> vec3f {
  let autumn = land.season.y;
  if (land.look.y <= 0.0 && !PACIFIC) {
    var c = field_color(lie.b, lie.a);
    let high = smoothstep(1250.0, 1550.0, ground);
    c = mix(c, vec3f(0.285, 0.205, 0.095), high);
    c = mix(c, vec3f(0.135, 0.165, 0.065), laid.b * 0.7);
    return c * mix(vec3f(0.84, 0.94, 0.76), vec3f(1.12, 1.05, 0.92), pick2);
  }
  // Northern lowlands: golden straw to olive/green grass, matching `open` in north.wgsl.
  var c = mix(vec3f(0.255, 0.215, 0.102), vec3f(0.118, 0.152, 0.056), smoothstep(0.22, 0.75, lie.b + (1.0 - autumn) * 0.6));
  // Alpine tundra & dwarf-birch heath (e.g. Hatcher Pass): warm ochre, russet, crimson, olive sedge.
  let heath_a = mix(vec3f(0.225, 0.155, 0.052), mix(vec3f(0.195, 0.068, 0.032), vec3f(0.118, 0.122, 0.048), pick2), smoothstep(0.32, 0.70, pick));
  let heath = mix(mix(vec3f(0.095, 0.126, 0.044), vec3f(0.148, 0.156, 0.072), pick2), heath_a, autumn);
  c = mix(c, heath, smoothstep(380.0, 680.0, ground + (pick - 0.5) * 90.0));
  c = mix(c, vec3f(0.180, 0.146, 0.100), smoothstep(880.0, 1220.0, ground) * 0.72);
  // Bog: russet and straw sedge.
  let bog = smoothstep(0.25, 0.65, kind.w) * smoothstep(500.0, 350.0, ground);
  let moss = mix(vec3f(0.165, 0.132, 0.054), vec3f(0.245, 0.185, 0.082), pick2);
  c = mix(c, moss, bog * 0.8);
  // Farmed fields and town lawns.
  let farmed = smoothstep(0.42, 0.58, cover.g);
  c = mix(c, field_color(lie.b, lie.a), farmed * 0.85);
  let lawn = max(laid.b, smoothstep(0.30, 0.65, kind.z) * smoothstep(0.35, 0.65, lie.b));
  c = mix(c, mix(vec3f(0.115, 0.148, 0.052), vec3f(0.185, 0.165, 0.076), autumn * 0.55), lawn * 0.75);
  // Woodland edge & shaded understory: warmer fern and forest-floor sedge.
  c = mix(c, vec3f(0.135, 0.112, 0.048), smoothstep(0.22, 0.55, cover.r) * 0.55);
  return c * mix(vec3f(0.84, 0.93, 0.78), vec3f(1.14, 1.04, 0.90), pick2);
}

// A second specialization visits only the seven close roots, sharing
// their placement, clipping and species choices with the visible draw.
override CONTACT: bool = false;

fn contact_quad(vi: u32, at: vec2f, ground: f32, climb: vec2f, radius: f32, height: f32, strength: f32) -> V {
  let k = array(0u,1u,2u,2u,1u,3u)[vi % 6u];
  let uv = vec2f(f32(k & 1u), f32(k >> 1u))*2.-1.;
  let sun = frame.sun.xyz;
  let stretch = -sun.xz * height / max(0.46, sun.y - dot(sun.xz,climb));
  let delta = uv * (radius + abs(stretch)*0.5) + stretch*0.5;
  let p = vec3f(at.x+delta.x, ground-frame.eye.y + dot(climb,delta)+0.018, at.y+delta.y);
  return V(frame.view_proj*vec4f(p,1.),p,vec3f(strength,0.,0.),vec3f(0.),vec4f(delta,stretch)/radius);
}

@fragment fn contact(in: V) -> @location(0) vec4f {
  let q = in.foliage.xy;
  let stretch = in.foliage.zw;
  let t = saturate(dot(q,stretch)/max(dot(stretch,stretch),0.0001));
  let root = 1.-smoothstep(0.05,1.,length(q));
  let shade = (1.-smoothstep(0.,0.89,length(q-t*stretch))) * (1.-0.75*t);
  return vec4f(0.,0.,0.,in.color.x * max(root,shade * smoothstep(0.,0.35,frame.sun.y)));
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
  let nowhere = V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec3f(0.0),vec4f(0.));
  // The second draw is centred on the eye, irrespective of heading.
  // Both grids address the same world cells, including west of zero.
  let close = CONTACT || vi >= 15u;
  var vertex = vi - select(0u, 15u, vi >= 15u);
  if (CONTACT) {
    let quad = vi / 6u;
    vertex = select(0u, 45u + 15u*(quad-1u), quad > 0u);
    if (quad > 0u && land.look.y <= 0. && !PACIFIC) { return nowhere; }
  }
  let group = vertex / 45u;
  let side = u32(select(land.grass.w, land.grass_cell.z, close));
  var offset = vec2i(i32(i % side), i32(i / side));
  if (close) {
    offset += vec2i(floor(-land.grass.xy / land.grass.z)) - vec2i(i32(side / 2u));
  }
  // Reject whole field cells before sampling the land. Allow for cell
  // jitter, bent stems, rotor wash and the subpixel projection shift.
  // The close grid and its contact shadows always stay together.
  if (!close) {
    let centre = land.grass.xy + (vec2f(offset)+0.5)*land.grass.z;
    if (min(dot(centre,land.grass_planes.xy),dot(centre,land.grass_planes.zw)) < -14.) { return nowhere; }
  }
  let cell = vec2i(land.grass_cell.xy) + offset;
  // Keep the stone rim and the field spray intact. Split the two
  // secondary fans into six smaller tufts across the northern cell.
  let spread = group > 0u && (land.look.y > 0. || PACIFIC);
  let tuft = select(0u, vertex % 45u / 15u, spread);
  let root = group + 2u * tuft;
  let seed_root = 501u + root*17u;
  let h = mixed(cell,seed_root);
  var jitter = heath_root(cell,seed_root,h);
  if (spread) {
    jitter = (vec2f(f32(tuft), f32(group-1u)) + jitter) / vec2f(3.,2.);
  }
  let at = land.grass.xy + (vec2f(offset) + jitter) * land.grass.z;
  let place = at + frame.eye.xz;
  let away = length(vec3f(at.x, land.grass_cell.w, at.y));
  let reach = 0.5 * land.grass.w * land.grass.z;
  let edge = length(at - (land.grass.xy + reach)) / reach + 0.3 * chance(h >> 3u) - 0.15;
  let radius = (0.5 * land.grass_cell.z - 1.) * land.grass.z;
  let detail = 1. - smoothstep(0.51, 1., away / radius);
  // Facing away and back must not regrow the grass under the car.
  let field = max(1. - smoothstep(0.75,1.,edge),detail);
  let grown = select(field,detail,close);
  if (grown <= 0.0 || dot(vec3f(at.x, -land.grass_cell.w, at.y), frame.forward.xyz) < -2.0) { return nowhere; }
  let uv = place / (2.0 * NEAR_HALF) + 0.5;
  let cover = textureSampleLevel(near_cover, blended, uv, 0.0);
  let laid = textureSampleLevel(paint, blended, (at - land.paint.xy) * land.paint.z + 0.5, 0.0);
  if (laid.a > 0.3) { return nowhere; }
  let runway_at = on_runway(vec3f(at.x, 0.0, at.y));
  let old_fields = land.look.y == 0.0 && !PACIFIC;
  let mown = old_fields && runway_at.x > -70.0 && runway_at.x < 300.0 && runway_at.y > -100.0 && runway_at.y < 2900.0;
  let soil_kind = select(vec4f(0.0), textureSampleLevel(kinds, blended, uv, 0.0), !old_fields);
  // The lawns of the coast's towns are mown, and their streets are paved.
  // In winter the lawns of a town lie under the snow.
  if ((PACIFIC || land.look.w > 0.) && soil_kind.z > 0.30) { return nowhere; }
  if (cover.b > 0.22 || soil_kind.r > 0.25 || soil_kind.g > 0.30 || mown) { return nowhere; }
  if (old_fields) {
    let lot = parcel(place);
    if (has_lane(lot.border) && lot.away < 2.2) { return nowhere; }
  }

  let lie = textureSampleLevel(near_land, blended, uv, 0.0);
  let kind = chance(mixed(cell, 503u + root * 17u));
  let ground = ground_height(place);
  let climb = undone(lie.xy);
  let pick = chance(mixed(cell, 504u + root * 17u));
  // Sand of the shore and of the dunes behind it: loose ground that is neither high nor a wall.
  let dunes = PACIFIC && cover.a > 0.4 && ground < 80.0 && length(climb) < 0.7 && (ground < 12.0 || coast_zone(place) < 3.6);
  let wild = !old_fields && !dunes && soil_kind.z < 0.30 && laid.b < 0.30 && cover.g < 0.35 && cover.r < 0.55;
  let alpine = smoothstep(370.,740.,ground);
  let scree = max(smoothstep(0.16,0.45,length(climb)), smoothstep(0.25,0.6,cover.a));
  var grove = 0.;
  var bed = vec2f(0.5);
  if (wild && alpine > 0. && laid.g < 0.45) {
    bed = textureSampleLevel(strokes,repeats,heath_region(place),0.).rg;
    grove = heath_cover(bed,ground,length(climb)) * (1.-smoothstep(0.015,0.21,max(laid.g,laid.a)));
  }
  if (wild && group == 0u && pick < (0.025 + 0.14*alpine + 0.34*scree)*(1.-0.72*grove)) {
    // The field holds the core. Close up, the first five indexed
    // sprays build a broken shoulder around that same stone.
    if (close && vertex >= 25u) { return nowhere; }
    // Both draws use the same scale all the way through the handoff.
    let scale = (1. - smoothstep(1.10,2.35,away/radius)) * field;
    if (scale <= 0.) { return nowhere; }
    let size = (0.09 + 0.28*kind*kind + 0.12*scree + 0.32*alpine*kind*kind*kind) * scale;
    if (CONTACT) {
      return contact_quad(vi,at,ground,climb,size*1.6,0.52*size,mix(0.50,0.24,winter_at(place))*detail);
    }
    let turn = jitter.x * 6.283;
    let rx = size * (0.81 + 0.57*jitter.y);
    let rz = size * (1.18 - 0.59*jitter.y);
    let face = vertex / select(3u,5u,close);
    let a = rock_rim(face, turn, rx, rz, h);
    let b = rock_rim(face + 1u, turn, rx, rz, h);
    let left = vec3f(a.x, dot(climb,a)-0.04, a.y);
    let right = vec3f(b.x, dot(climb,b)-0.04, b.y);
    let centre = (jitter-0.5)*vec2f(rx*0.63,rz*0.59);
    let relief = size*(0.28 + 0.28*chance(h >> 5u));
    let peak = vec3f(centre.x, dot(climb,centre) + relief, centre.y);
    let cap = select(vertex % 3u == 2u,vertex % 5u == 4u,close);
    var local = select(select(left,right,vertex % 3u == 1u),peak,cap);
    var contact = select(0.,1.,cap);
    // Which way the stone faces as a whole, without its edges: out at the foot, up at the top.
    let ground_up = normalize(vec3f(-climb.x,1.,-climb.y));
    var round = vec3f(local.xz-centre,0.).xzy/size;
    // A drift begins level with the snow round it, and a bare stone does not.
    let cold = winter_at(place);
    var steep = select(mix(1.15,0.10,cold),0.,cap);
    if (close) {
      let point = vertex % 5u;
      // Lift the shoulders towards a broken plateau. Each shoulder
      // takes its height from the shared rim corner, including the wrap.
      let lift = vec3f(0.,relief*detail,0.);
      let l = mix(left,peak,0.31) + lift*(0.24 + 0.34*chance(h ^ (face*0x9E3779B1u)));
      let r = mix(right,peak,0.31) + lift*(0.24 + 0.34*chance(h ^ (((face+1u)%5u)*0x9E3779B1u)));
      local = array(left,right,l,r,peak)[point];
      if (point == 2u || point == 3u) {
        // Start at the same 31% along the coarse face in both colour
        // and position. Expose the broken upper surface as it rises.
        let height = local.y-dot(climb,local.xz);
        contact = mix(0.31,smoothstep(-0.025,0.20*size,height),detail);
        steep = mix(0.79,0.62,cold);
      }
      round = vec3f(local.x-centre.x,0.,local.z-centre.y)/size;
    }
    let p = vec3f(at.x,ground-frame.eye.y,at.y) + local;
    let sun = open_sun_light(p) * past_hills(outlook(place),ground);
    // The stone is lit where it is drawn: see `stone_lit`.
    return V(frame.view_proj * vec4f(p,1.),p,sun,normalize(ground_up + round*steep),
      vec4f(chance(h >> 7u),contact,dot(round.xz/max(length(round),0.02),SWEPT)*select(1.,0.,cap && !close),STONE + 0.98*cold));
  }
  // Deep snow leaves a few dry stalks standing out of it.
  let snowy = winter_at(place) > select(0.0, chance(h >> 9u), PACIFIC);
  if (snowy && (group > 0u || chance(h >> 5u) > 0.16)) { return nowhere; }
  let scrub = wild && !snowy && pick > 0.92 - alpine*0.16 - grove*0.66 && laid.g < 0.45;
  let blade = vertex / select(3u,5u,close);
  let seed = mixed(cell, 609u + blade + group*19u + select(0u,41u,close));
  // Split the spray seed so turning a branch does not also lengthen it.
  let twist = f32(seed & 255u) / 255.;
  let breadth = f32((seed >> 8u) & 255u) / 255.;
  let lengthen = f32((seed >> 16u) & 255u) / 255.;
  let turn = f32(blade)*2.399 + kind*6.283 + 0.72*twist;
  let out = vec2f(cos(turn), sin(turn));
  let lateral = vec2f(-out.y,out.x);
  let dry = f32(seed >> 24u) / 255.;
  let stalk = smoothstep(0.83,0.99,kind);
  // Sparse edges carry low, spreading stems. A few taller bushes
  // break through the canopy in the sheltered middle of the bed.
  // A few low isolated cushions survive beyond the sheltered beds.
  let cushion = alpine*smoothstep(0.86,1.,kind)*(1.-scree)*0.43;
  let crown = select(0.,max(cushion,grove*(0.49 + 0.51*kind)),scrub);
  let leader = smoothstep(0.69,0.98,jitter.y);
  let stature = 1. + crown*(0.38 + 0.86*grove + 1.46*leader);
  let mat = select(0., alpine*(1.-0.78*scree)*(1.-smoothstep(0.01,0.28,laid.g)), wild && !scrub);
  // Beach grass holds the sand in clumps, with bare sand between them. It grows in the hollows, not on the moving crests.
  if (dunes && (ground < 1.0 || kind > 7.0 * (textureSampleLevel(strokes, repeats, place / 140.0, 0.0).r - 0.50)
    - 7.0 * smoothstep(11.0, 19.0, ground))) { return nowhere; }
  let arid = PACIFIC && coast_zone(place) > 3.5;
  let fern = PACIFIC && !snowy && cover.r > 0.35 && coast_zone(place) > 1.5 && coast_zone(place) < 3.6;
  let tall = select(0.22 + 0.31*kind + 0.26*stalk,0.12 + 0.18*kind + 0.13*lengthen,scrub) * (0.55 + 0.55*dry)
    * select(0.65,1.,group == 0u) * stature * grown * (1.-0.35*mat);
  // Two vertices at the root, two at the knee and one at the tip.
  var tip = select(0.,1.,vertex % 3u == 2u);
  var hand = select(-1.,1.,vertex % 3u == 0u);
  if (close) {
    let point = vertex % 5u;
    tip = f32(point / 2u)*0.5;
    hand = select(-1.,1.,point % 2u == 0u);
  }
  // Give the nearest meadow stems a fan of narrow leaves. The same
  // curved strip still carries the gust, wheel deflection and fading.
  let fan = select(0., detail*(1.-alpine), close && !old_fields && !scrub);
  let wide = select(mix(0.051,0.012,detail),0.009 + 0.012*breadth,close) * (1.+(1.2+0.85*dry)*fan);
  let arch = select(0.28,0.72,scrub) + 0.60*lengthen;
  // A willow has spreading lower boughs and a compact, uneven crown.
  // Its distant triangles close around the centre instead of opening
  // out into a star. The close sprays break up that silhouette.
  let leafy = smoothstep(0.12,0.52,crown);
  if (CONTACT) {
    if (!scrub || (PACIFIC && coast_zone(place) > 4.5 && kind < 0.9)) { return nowhere; }
    let span = (0.24 + 0.43*leafy) * (0.78+0.28*kind);
    return contact_quad(vi,at,ground,climb,span,0.78*tall,(0.32+0.26*leafy)*detail);
  }
  let branch = select(0.12 + 0.07*breadth,0.08+0.24*breadth,close) + (0.22*dry-0.10)*tip;
  let reach_out = mix((0.025 + 0.086*breadth + mat*(0.08+0.22*kind))*grown + tall*arch*tip*tip,
    branch*grown*(0.8 + 0.6*kind),leafy);
  // Leafy sprays are widest at the knee. The curved tips still meet
  // at a single point and take the same wind and tyre press as grass.
  let width = select(1.0, 0.45, snowy) * select(wide,(0.016 + 0.023*breadth)*select(1.-0.83*detail,1.,close),scrub);
  let spray = width * select(1.,0.58 + 1.6*tip,scrub);
  let bush = select(0.62,0.25+0.11*tip,close) * (0.65+0.69*kind+0.35*jitter.x);
  let across = hand * mix(spray,bush,leafy) * (1. - tip*tip) * grown;
  let lean = vec2f(0.29,0.11) * (0.3+0.7*jitter.x) * leafy * tall * tip;
  let xz = out*reach_out + lateral*(across + 0.06*tip*tip*(dry-0.5)) + lean;
  var q = vec3f(xz.x, tall*tip*(1.24-0.24*tip+0.45*leafy) - 0.06*(1.-tip), xz.y);
  let willow = !arid && leafy > 0.;
  if (willow) {
    // Bring the stems back to one crown. A leader stands among spreading
    // side branches even in the five-triangle field tuft. The extra knee
    // carries the leaf mass out along the branch, away from the root.
    let leader_shoot = blade % 3u == 0u;
    let span = select(0.19+0.27*breadth,0.055+0.08*breadth,leader_shoot);
    let reach_side = grown*span*tip*(1.45-0.45*tip);
    let breadth_at = select(0.55,0.068+0.56*tip,close)*(0.72+0.53*twist+0.22*kind);
    let spread_out = hand*grown*breadth_at*(1.-tip*tip);
    let axis = out*reach_side + lateral*spread_out + lean;
    let rise = tall*tip*(1.90-0.45*tip)*select(0.92,1.14,leader_shoot);
    q = mix(q,vec3f(axis.x,rise-0.06*(1.-tip),axis.y),leafy);
  }
  // The high desert also falls in the alpine willow altitude band.
  let sage = arid && scrub && leafy > 0.;
  if (sage) {
    let arch_out = tip*(1.-tip);
    // One upright stem per three-blade tuft fills the centre between
    // the two arching outer sprays, including in the coarse field.
    let upright = blade % 3u == 0u;
    let reach_side = grown * select((0.10 + 0.21 * lengthen)*tip + 0.24*arch_out,0.04*tip,upright);
    let fan_width = select(0.74,0.34,close) * (0.79+0.42*breadth);
    let spread_out = hand * grown * fan_width * (1.-tip*tip) * select(1.,0.60+1.84*tip,close);
    let spray_at = out*reach_side + lateral*spread_out;
    let rise = max(tall,0.33*grown)*tip*(1.52-0.48*tip)*select(1.,1.27,upright);
    q = mix(q, vec3f(spray_at.x, rise-0.065*(1.-tip), spray_at.y), leafy);
  }
  if (dunes) { q.y *= 1.7; }
  if (fern) {
    // Share a crown size across detail levels. Smaller daughter plants
    // nest between the mature crowns instead of repeating their outline.
    let size = grown * (0.68 + 0.65 * kind) * select(1., 0.87, spread);
    let span = size * (0.39 + 0.47 * lengthen);
    let droop = 0.52 + 0.4 * lengthen;
    let rise = size * tip * (1.16 - droop * tip) * (0.72 + 0.34 * twist);
    // A narrow stem opens into a broad arch. Collapse the entire ribbon
    // with distance so the last knee never leaves a strip on the soil.
    let profile = select(1., 0.55 + 2.4 * tip * (1. - tip), close);
    let frond = lateral * hand * size * (0.075 + 0.048 * breadth) * profile * (1. - tip * tip);
    let axis = out * span * tip + frond;
    q = vec3f(axis.x, rise - 0.035 * (1. - tip), axis.y);
  }
  if (tip > 0.) {
    let push = blown(at);
    let shiver = sin(frame.sun.w * (19.0 + 9.0 * kind) + f32(blade) * 2.0 + dot(place, vec2f(1.7, 2.3))) * 0.22;
    let gust = sin(frame.sun.w*1.8 + dot(place,vec2f(0.94,0.51))) * 0.068 + shiver*0.045;
    var bend = push * (1.1 + shiver) + vec2f(1.,0.37) * gust;
    var flat = 0.72 * length(push) * (1.+shiver);
    if (land.trees.w > 1.0) {
      let wash = clamp(washed(at)*1.6,vec2f(-1.),vec2f(1.));
      bend += wash;
      flat += 0.55 * min(length(wash),1.);
    }
    q = vec3f(q.x + bend.x*tall*tip*tip, q.y*(1.-min(flat,0.94)*tip), q.z + bend.y*tall*tip*tip);
  }
  // Only loaded wheels contribute, including the other local driver.
  // Height separates an overpass from the ground below. Use the strongest
  // influence so a rear tyre cannot press a stem twice through the soil.
  if (tip > 0. && away < 21. && land.tyres[0][0].w > 0.) {
    var press = 0.;
    var lay = vec2f(0.);
    for (var k = 0u; k < 8u; k++) {
      let foot = land.tyres[k][0];
      if (foot.w <= 0.) { break; }
      let delta = at - foot.xz;
      if (dot(delta,delta) > 12.25) { continue; }
      let strip = land.tyres[k][1];
      let t = clamp(dot(delta,strip.xy)*strip.z,0.,1.);
      let off = delta - strip.xy*t;
      let height = abs(ground - frame.eye.y - foot.y);
      let weight = foot.w * (1.-smoothstep(0.28,0.85,height)) * (1.-smoothstep(0.15,1.,t));
      let pressure = weight * (1.-smoothstep(0.45,1.,length(off)/strip.w));
      if (pressure > press) {
        press = pressure;
        let dir = off*2. - strip.xy*0.55;
        lay = dir / max(length(dir),0.16);
      }
    }
    let swept = lay*press*tall*tip*0.78;
    q = vec3f(q.x+swept.x, q.y*(1.-0.94*press), q.z+swept.y);
  }
  q.y += dot(climb,q.xz);
  let p = vec3f(at.x, ground - frame.eye.y, at.y) + q;

  var color = ground_foliage_color(lie,cover,soil_kind,ground,laid,kind,chance(h >> 7u));
  if (scrub) {
    let russet = mix(vec3f(0.154,0.054,0.023),vec3f(0.28,0.168,0.048),dry*dry);
    let leaves = mix(vec3f(0.093,0.104,0.031),russet,0.6*kind + 0.4*dry);
    color = mix(color,leaves,0.72*land.season.y) * (0.58 + 0.49*tip);
  }
  color = mix(color,sedge_color(bed,kind),mat*0.78);
  color *= mix(vec3f(0.65,0.70,0.50),vec3f(1.28,1.12,0.92),dry) * (0.36 + 0.80*tip + 0.15*mat*(1.-tip));
  if (snowy) { color = mix(vec3f(0.150, 0.108, 0.066), vec3f(0.330, 0.255, 0.150), dry) * (0.55 + 0.5 * tip); }
  let n = normalize(vec3f(-climb.x, 1.0, -climb.y) + vec3f(out.x, 0.0, out.y) * (0.35 + 0.62*leafy*(1.-tip)));
  // Cool olive stems turn together, with a few early and late sprays.
  if (leafy > 0.) {
    let leaves = select(willow_color(bed.x,0.52*kind + 0.48*dry), mix(vec3f(0.105,0.108,0.070),vec3f(0.185,0.178,0.128),dry), arid);
    color = mix(color,leaves*(0.24+1.15*tip),leafy);
  }
  if (dunes) { color = mix(vec3f(0.200, 0.215, 0.090), vec3f(0.330, 0.290, 0.140), dry) * (0.5 + 0.7 * tip); }
  // Summer has dried the grass of the southern hills to the colour of the ground under it.
  if (arid && !scrub && !dunes) { color = mix(vec3f(0.260, 0.200, 0.090), vec3f(0.480, 0.385, 0.205), dry) * (0.62 + 0.50 * tip); }
  if (PACIFIC && coast_zone(place) > 4.5 && kind < 0.9) { return nowhere; }
  // Where the rain falls the grass is a deep green, as the ground under it.
  if (PACIFIC && !snowy && !arid && !scrub && !dunes) { color *= mix(vec3f(1.0), vec3f(0.66, 0.84, 0.80), smoothstep(1.0, 2.0, coast_zone(place))); }
  if (fern) { color = mix(vec3f(0.060, 0.112, 0.030), vec3f(0.108, 0.150, 0.044), dry) * (0.31 + 0.89 * tip + 0.15 * kind); }
  let sun = open_sun_light(p) * past_hills(outlook(place), ground);
  let open = mix(0.36+0.23*mat, 1.0, tip);
  // Keep the foot inside the cutout so the foliage cannot hover.
  var uv_leaf = vec2f(hand*(1.-tip*tip)*select(1.82,1.04,close),
                      select((tip-0.37)*2.75,(tip-0.31)*1.68,sage));
  if (willow) {
    uv_leaf.y = (tip-0.43)*2.32;
    uv_leaf.x *= select(1.,0.22+1.53*tip,close);
  }
  return V(frame.view_proj * vec4f(p, 1.0), p, shown(color, n, normalize(p), sun, 0.55, open),
    color * sky_light(n) * open,vec4f(uv_leaf,leafy-fan,select(select(dry,0.58+0.42*dry,arid),-1.-dry,willow)));
}

// A stone hands over the sun that reaches it, which way it faces as a whole, and then its tone, how far up it this is, how far
// into the wind, and the snow.
const STONE = 4.;
const SWEPT = vec2f(0.80,0.60);

// Lit at every pixel, by its own broken faces. In winter the wind keeps one side bare, and the snow lies over the rest of it as a
// smooth drift that runs out into the ground.
fn stone_lit(in: V, along: vec3f, down: vec3f, lit: f32) -> vec3f {
  let tone = in.foliage.x;
  let up = in.foliage.y;
  var face = normalize(cross(along,down) + vec3f(0.,1e-9,0.));
  face *= select(1.,-1.,dot(face,in.p) > 0.);
  let whole = normalize(in.shaded);
  // One sample, seen from above or from the side that this face is nearest to, so that it draws out on none of them.
  let way = abs(face);
  let at = vec3f(in.p.x+frame.eye.x, in.p.y+frame.eye.w, in.p.z+frame.eye.z);
  let above = way.y > 0.72;
  let across = way.x > way.z;
  let uv = select(select(at.xy,at.zy,across),at.xz,above)/1.7;
  let du = select(select(along.xy,along.zy,across),along.xz,above)/1.7;
  let dv = select(select(down.xy,down.zy,across),down.xz,above)/1.7;
  let grain = textureSampleGrad(tops,repeats,uv,du,dv);
  let bare = smoothstep(0.02,0.40,in.foliage.z + 0.9*(grain.r-0.5)) * (1.-smoothstep(0.66,1.02,up + 0.5*(grain.g-0.5)));
  let snow = saturate((in.foliage.w-STONE)/0.98) * (1.-bare);
  let rock = mix(vec3f(0.072,0.081,0.104),vec3f(0.251,0.213,0.175),tone) * (0.50 + 0.98*grain.r);
  let bump = 1.-2.*grain.ba;
  let rough = select(select(vec3f(bump,0.),vec3f(0.,bump.y,bump.x),across),vec3f(bump.x,0.,bump.y),above);
  let n = normalize(mix(normalize(mix(whole,face,0.66) + 0.34*rough),whole,snow));
  // The foot of bare stone is dark where it goes into the ground. A drift has no foot.
  let open = mix(0.30+0.70*up,1.,snow);
  let albedo = mix(rock,SNOW*(0.80+0.08*grain.r),snow);
  // In the beam a stone and its drift get the same light as the bank below them.
  var lamps = vec3f(0.);
  if (driving_dark() > 0.) { lamps = headlamps(in.p)*open; }
  else if (frame.fires[0].w > 0.) { lamps = fire_light(in.p)*open; }
  return albedo * (in.color * lit * max(dot(n,frame.sun.xyz),0.) * mix(0.55+0.45*up,1.,snow) + sky_light(n)*open + lamps);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let shade = textureSampleLevel(paint, blended, (in.p.xz - land.paint.xy) * land.paint.z + 0.5, 0.0).r;
  let lit = (1.0 - shade) * jet_shadow(in.p);
  let along = dpdx(in.p);
  let down = dpdy(in.p);
  var color = mix(in.shaded,in.color,lit);
  // Keep the leaf pattern attached to the bough as the wind moves it.
  // Sample the existing sheet only for foliage. Merge the small gaps
  // when a pixel covers several leaves.
  let uv = in.foliage.xy;
  let dx = dpdx(uv);
  let dy = dpdy(uv);
  if (in.foliage.w > 0.5*STONE) { return vec4f(through_air(stone_lit(in,along,down,lit),in.p),1.); }
  if (in.foliage.z < 0.) {
    // Two tapered cuts leave a long centre blade and shorter side tips.
    // Fade the slots before they narrow below a pixel on a moving camera.
    let t = uv.y/2.75+0.37;
    let x = abs(uv.x + (in.foliage.w-0.5)*0.23*t);
    let gap = abs(x-(0.17+0.2*t));
    let reach = 0.56+0.21*in.foliage.w+0.08*sign(uv.x);
    let resolved = 1.-smoothstep(0.09,0.32,abs(dx.x)+abs(dy.x));
    let split = -in.foliage.z * resolved * smoothstep(0.05,0.64,t);
    let taper = smoothstep(reach-0.32,reach,t);
    let edge = 1.-split*(0.29+0.45*taper);
    if (gap < 0.17*split || x > edge) { discard; }
    let rib = 1.-smoothstep(0.,0.11,gap);
    color *= 1. + resolved*(0.12-0.34*rib-0.14*x);
  } else if (in.foliage.z > 0.) {
    // Negative seed tags willow. Resolve the small sprays only when their
    // silhouette spans enough pixels. Keep the root and main stem connected.
    let willow = in.foliage.w < 0.;
    let seed = select(in.foliage.w,-1.-in.foliage.w,willow);
    let resolved = select(0.,1.-smoothstep(0.055,0.22,max(length(dx),length(dy))),willow);
    let scale = select(0.15,0.24,willow);
    let leaf = textureSampleGrad(tops,repeats,uv*scale+seed,dx*scale,dy*scale);
    let fleck = leaf.r*0.55 + leaf.g*0.45;
    var edge = dot(uv,uv) + (0.5-fleck)*2.5;
    if (willow) {
      let rib = abs(uv.x+0.11*uv.y*(seed-0.5));
      // Offset the two rows of side shoots. The tips turn up away
      // from the rib, with filtered gaps between neighbouring sprays.
      let shoot = uv.y*2.45-rib*1.18+seed+0.38*step(0.,uv.x);
      let notch = abs(fract(shoot)-0.5);
      let gap = smoothstep(0.20,0.5,notch)*smoothstep(0.06,0.32,rib);
      let crown = 1.+0.55*max(0.,-uv.y);
      edge += resolved*(1.08*gap+0.85*(0.5-leaf.g)+rib*rib*crown);
      edge = min(edge,0.73+rib*3.2+max(0.,uv.y-0.60));
      color *= 1.+resolved*(0.72*(leaf.b-0.5)+0.39*(leaf.a-0.5)+0.32-0.41*gap);
    }
    if (edge > mix(4.6,0.91,smoothstep(0.,0.50,in.foliage.z))) { discard; }
    let olive = vec3f(0.40,0.63,0.46);
    let rust = vec3f(1.14,1.02,0.95);
    let hue = mix(olive,rust,smoothstep(0.19,0.83,seed));
    color *= mix(vec3f(1.),hue*(0.36 + 1.72*fleck),in.foliage.z);
  }
  return vec4f(through_air(color, in.p), 1.0);
}
