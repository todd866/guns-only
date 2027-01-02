// Dust, smoke and spray: soft balls that face the eye, lit as if they were round and full of folds.

@group(1) @binding(0) var folds: texture_2d<f32>;
@group(1) @binding(1) var again: sampler;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) q: vec2f,
  // Above the ground, in its own radii.
  @location(1) above: f32,
  @location(2) uv: vec2f,
  @location(3) @interpolate(flat) thick: f32,
  // The sun in the axes of the disc, and light that comes through it toward the eye.
  @location(4) @interpolate(flat) sun: vec4f,
  @location(5) @interpolate(flat) direct: vec3f,
  @location(6) @interpolate(flat) high: vec3f,
  @location(7) @interpolate(flat) low: vec3f,
  // The air in front of it.
  @location(8) @interpolate(flat) through: vec3f,
  @location(9) @interpolate(flat) haze: vec3f,
}

fn toward(c: f32, g: f32) -> f32 {
  let k = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * k * sqrt(k));
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) color: vec4f, @location(2) more: vec4f) -> V {
  let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  var middle = at.xyz;
  middle.y -= fallen(middle.xz);
  let r = at.w;
  if (more.z < 0.) {
    let streak = more.xy;
    let axis = normalize(streak + vec2f(0.,0.00001));
    let offset = axis * q.x * (r+length(streak)) + vec2f(-axis.y,axis.x) * q.y * r;
    let p = middle + frame.right.xyz*offset.x + frame.up.xyz*offset.y;
    // As bright as snow that lies on nothing: the sky all round it, and what sun there is.
    let light = color.rgb * (sky_light(vec3f(0.,1.,0.)) + sun_light(middle) * 0.25);
    return V(frame.view_proj * vec4f(p,1.),q,0.,vec2f(0.),-color.a,vec4f(0.),
      light,vec3f(0.),vec3f(0.),vec3f(0.),vec3f(0.));
  }
  let away = length(middle);
  let d = middle / away;
  // Drawn out along the way it was raised, which also keeps it from turning with the jet.
  let lies = vec3f(sin(more.w), 0.0, cos(more.w));
  let seen = lies - d * dot(lies, d);
  let right = normalize(seen + vec3f(0.0, 1e-4, 0.0));
  let up = cross(d, right);
  let long = 1.0 + 0.85 * length(seen);
  let p = middle + (right * (q.x * long) + up * q.y) * r;
  // Close by it thins out, because one is inside it.
  let near = smoothstep(0.4 * r + 1.0, 2.2 * r + 6.0, away);
  let uv = vec2f(q.x * long, q.y) * 0.17 + fract(vec2f(more.y * 7.13, more.y * 3.71)) + more.z * vec2f(0.0012, 0.0031);
  let light = sun_light(middle + vec3f(0.0, 0.4 * r, 0.0));
  // Dust throws most of the light on, a little to the side, and glows when the sun is behind it.
  // Powder snow is white through and through: light goes round inside it until it comes out on every side.
  let snow = color.b > 0.85 && color.r > 0.70;
  let on = 1.05 * toward(dot(d, frame.sun.xyz), 0.60) + select(0.10, 0.52, snow);
  let sun = vec4f(dot(frame.sun.xyz, right), dot(frame.sun.xyz, up), -dot(frame.sun.xyz, d), on);
  // Powder just outside the dipped beams catches reflected light from
  // the snow under the high work lamps. Evaluate once at the puff centre.
  var spill = vec3f(0.);
  if (driving_dark()>0. && max(frame.headlights[0].w,frame.headlights[1].w)>1.5) {
    var reach = 0.;
    for (var k=0u;k<2u;k++) {
      let lamp = frame.headlights[k];
      if (lamp.w>1.5) {
        let v = middle-lamp.xyz;
        reach = max(reach,1.-smoothstep(20.,110.,dot(v,v)));
      }
    }
    spill = 0.42*headlamps(middle)+driving_dark()*reach*vec3f(0.13,0.135,0.16);
  } else if (driving_dark()>0. && snow) {
    // Suspended powder catches blue skylight and a little of the dipped beam.
    let ambient = driving_dark()*vec3f(0.018,0.032,0.063);
    spill = ambient*1.6 + 0.24*(headlamps(middle)-ambient);
  }
  // Exhaust smoke & snow spray directly behind braking tail lamps catch a rich deep-red glow.
  spill += brake_spill(middle) * 1.15;
  let clear = through_air(vec3f(1.0), middle);
  let haze = through_air(vec3f(0.0), middle);
  return V(frame.view_proj * vec4f(p, 1.0), q, (more.x + up.y * q.y * r + right.y * q.x * long * r) / r, uv, color.a * near, sun,
    color.rgb * light, color.rgb * (sky_light(vec3f(0.0, 1.0, 0.0))+spill),
    color.rgb * (sky_light(vec3f(0.0, -0.6, 0.0))+spill), clear - haze, haze);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let rr = dot(in.q, in.q);
  if (in.thick < 0.) {
    let share = -in.thick * (1.-smoothstep(0.15,1.,rr));
    return vec4f(in.direct*share,share);
  }
  let large = textureSample(folds, again, in.uv);
  let small = textureSample(folds, again, in.uv * 2.7 + 0.31);
  let billow = large.r * 0.65 + small.r * 0.35;
  // Eaten away from outside, deepest where the folds are.
  let left = 1.0 - rr;
  let body = left * smoothstep(-0.25, 0.75, left * 0.9 + (billow - 0.62) * 1.5) * 1.35;
  let share = min(in.thick * body, 1.0) * smoothstep(-0.05, 0.42, in.above);
  if (rr >= 1.0 || share < 0.003) { discard; }
  let bulge = sqrt(1.0 - rr);
  let n = normalize(vec3f(in.q, bulge) + vec3f((large.gb - 0.5) * 1.3 + (small.gb - 0.5) * 0.7, 0.0));
  let facing = dot(n, in.sun.xyz);
  // The side away from the sun is lit only through the rest of it.
  let lit = mix(0.30, 1.0, smoothstep(-0.75, 0.65, facing)) * mix(0.72, 1.08, billow);
  let color = in.direct * lit * (in.sun.w + 0.42 * max(facing, 0.0)) + mix(in.low, in.high, n.y * 0.5 + 0.5) * mix(0.75, 1.0, billow);
  return vec4f((color * in.through + in.haze) * share, share);
}

// The shade a puff throws on the ground: a soft blot where the sun's way through it comes down.
struct Blot {
  @builtin(position) clip: vec4f,
  @location(0) q: vec2f,
  @location(1) @interpolate(flat) left: vec3f,
}

@vertex fn vs_blot(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) color: vec4f, @location(2) more: vec4f) -> Blot {
  let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  if (more.z < 0.) { return Blot(vec4f(0.,0.,-1.,1.),q,vec3f(1.)); }
  let r = at.w * 0.95;
  let sun = frame.sun.xyz;
  let way = sun.xz / max(length(sun.xz), 1e-4);
  let long = min(1.0 / max(sun.y, 0.05), 3.5);
  let foot = at.xyz - vec3f(0.0, more.x, 0.0) - vec3f(sun.x, 0.0, sun.z) * (more.x / max(sun.y, 0.2));
  var p = foot + vec3f(way.x * q.x * long - way.y * q.y, 0.0, way.y * q.x * long + way.x * q.y) * r;
  p.y -= fallen(p.xz);
  let away = length(p);
  let weak = color.a * 0.42 * smoothstep(2200.0, 1500.0, away);
  if (weak < 0.012) { return Blot(vec4f(0.0, 0.0, -1.0, 1.0), q, vec3f(1.0)); }
  // It lies on whatever ground is there, which is seldom level, so it is held a little toward the eye.
  let held = p * (1.0 - min(0.5 * r / away, 0.5));
  let clip = frame.view_proj * vec4f(p, 1.0);
  let sky = sky_light(vec3f(0.0, 1.0, 0.0));
  let lit = sun_light(p + vec3f(0.0, 0.5, 0.0)) * sun.y;
  let left = mix(vec3f(1.0), sky / max(sky + lit, vec3f(1e-4)), air_between(p).through * weak);
  return Blot(vec4f(clip.xy, frame.lens.z / dot(held, frame.forward.xyz) * clip.w, clip.w), q, left);
}

@fragment fn fs_blot(in: Blot) -> @location(0) vec4f {
  let a = max(1.0 - dot(in.q, in.q), 0.0);
  return vec4f(mix(vec3f(1.0), in.left, a * a * (3.0 - 2.0 * a)), 1.0);
}
