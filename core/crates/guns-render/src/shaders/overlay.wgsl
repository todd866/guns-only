// Lines and lettering over the finished picture. Each instance is one line with round ends, or a box
// with rounded corners lying along its line.
struct Display {
  screen: vec4f, // size in pixels, then its inverse
  drive: vec4f,  // projector setting in x
}
@group(0) @binding(0) var<uniform> display: Display;
@group(1) @binding(0) var plate: texture_2d<f32>;

struct Stroke {
  @builtin(position) clip: vec4f,
  @location(0) at: vec2f,
  @location(1) @interpolate(flat) ends: vec4f,
  @location(2) @interpolate(flat) half: f32,
  @location(3) @interpolate(flat) color: vec4f,
  @location(4) @interpolate(flat) corner: f32,
}

@vertex fn vs(
  @builtin(vertex_index) i: u32,
  @location(0) ends: vec4f,
  @location(1) width: f32,
  @location(2) color: vec4f,
  @location(3) corner: f32,
) -> Stroke {
  let way = ends.zw - ends.xy;
  let long = length(way);
  let along = select(vec2f(1.0, 0.0), way / long, long > 1e-4);
  let half = width * 0.5;
  let grow = select(1.,half+1.,corner == 0.); // room for the soft edge
  let side = vec2f(-along.y, along.x) * select(-half-1., half+1., (i & 1u) == 1u);
  let end = select(ends.xy - along * grow, ends.zw + along * grow, (i & 2u) == 2u);
  let at = end + side;
  let ndc = at * display.screen.zw * 2.0 - 1.0;
  return Stroke(vec4f(ndc.x, -ndc.y, 0.0, 1.0), at, ends, half, color, corner);
}

fn inside(in: Stroke) -> f32 {
  let way = in.ends.zw - in.ends.xy;
  let long = max(length(way), 1e-3);
  if (in.corner != 0.0) {
    let radius = abs(in.corner);
    let from_middle = in.at - (in.ends.xy + in.ends.zw) * 0.5;
    let turned = vec2f(dot(from_middle, way), dot(from_middle, vec2f(-way.y, way.x))) / long;
    let past = abs(turned) - vec2f(long * 0.5, in.half) + radius;
    let away = length(max(past, vec2f(0.0))) + min(max(past.x, past.y), 0.0) - radius;
    return -away;
  }
  let t = clamp(dot(in.at - in.ends.xy, way) / (long * long), 0.0, 1.0);
  let away = distance(in.at, in.ends.xy + way * t);
  return in.half - away;
}

@fragment fn fs(in: Stroke) -> @location(0) vec4f {
  if (in.corner < 0.) {
    let way = in.ends.zw - in.ends.xy;
    let long = max(length(way), 1e-3);
    let radius = abs(in.corner);
    let from_middle = in.at - (in.ends.xy + in.ends.zw) * 0.5;
    let turned = vec2f(dot(from_middle, way), dot(from_middle, vec2f(-way.y, way.x))) / long;
    let past = abs(turned) - vec2f(long * 0.5, in.half) + radius;
    let away = length(max(past, vec2f(0.0))) + min(max(past.x, past.y), 0.0) - radius;
    {
      // Rounded glass under a broad sky source. Use the signed distance
      // gradient to carry a specular edge continuously around the corners.
      let unit = clamp(in.half*0.036,0.85,2.2);
      let edge = max(past,vec2f(0.));
      let normal = sign(turned)*edge/max(length(edge),0.001);
      let facing = dot(normal,vec2f(-0.53,-0.848));
      let light = max(facing,0.);
      let rim = 1.-smoothstep(0.25,unit+0.62,abs(away+0.48*unit));
      let bevel = 1.-smoothstep(0.,5.8*unit,abs(away));
      let uv = turned/vec2f(long*0.5,in.half);
      let sky = 1.-smoothstep(-1.,0.42,uv.y+0.16*uv.x);
      let reflection = 0.07+0.68*light*light+0.25*max(-facing,0.);
      // The lower lip catches the sky again through the curved edge.
      // Keep a dark centre behind glyphs on both snow and asphalt.
      let lip = 1.-smoothstep(0.,1.8*unit,abs(away+2.1*unit));
      let caustic = lip*max(-facing,0.)*(0.56+0.44*uv.x);
      let sweep = 1.-smoothstep(0.,0.56,abs(uv.y+0.46-0.32*uv.x*uv.x+0.24*uv.x));
      let alpha = saturate(in.color.a-0.12*sky+0.14*bevel+0.22*rim);
      let body = in.color.rgb+vec3f(0.023,0.042,0.072)*(sky+0.46*sweep);
      let glint = vec3f(0.81,0.94,1.)*((rim+0.11*bevel)*reflection+0.20*caustic);
      return vec4f(body*alpha+glint,alpha)*saturate(0.5-away);
    }
  }
  let cover = clamp(inside(in) + 0.5, 0.0, 1.0) * in.color.a;
  return vec4f(in.color.rgb * cover, cover);
}

@fragment fn expose(in: Stroke) -> @location(0) f32 {
  let cover = smoothstep(-EDGE_RADIUS, EDGE_RADIUS, inside(in));
  // A one-pixel graduation can straddle two rows with neither at full
  // brightness. Lift partial coverage in daylight, preserving clear gaps,
  // solid cores and the low end of the dimmer.
  let daylight = smoothstep(0.3, 0.6, display.drive.x);
  let fine = 1.0 - smoothstep(0.5, 1.25, in.half);
  let split = 2.0 * cover * (1.0 - cover);
  return (cover + daylight * fine * split * split) * in.color.r * in.color.a;
}

@vertex fn field(@builtin(vertex_index) i: u32, @location(0) rect: vec4f) -> @builtin(position) vec4f {
  let at = vec2f(select(rect.x, rect.z, (i & 1u) == 1u), select(rect.y, rect.w, (i & 2u) == 2u));
  let ndc = at * display.screen.zw * 2.0 - 1.0;
  return vec4f(ndc.x, -ndc.y, 0.0, 1.0);
}

// Reserve room for the green primary and shade the immediate edge of
// each stroke. On dark ground the edge has little effect. Against white
// cloud it separates the luminous core from the background.
@fragment fn project(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let pixel = vec2i(p.xy);
  let mask = textureLoad(plate, pixel, 0).r;
  let neighbour = max(max(textureLoad(plate, pixel + vec2i(1,0), 0).r,
                          textureLoad(plate, pixel - vec2i(1,0), 0).r),
                      max(textureLoad(plate, pixel + vec2i(0,1), 0).r,
                          textureLoad(plate, pixel - vec2i(0,1), 0).r));
  let drive = display.drive.x;
  let light = FULL_LIGHT * drive * drive * mask;
  let weight = light / (1.0 + light);
  let emitted = PHOSPHOR * weight;
  let reserve = min(emitted.g, weight * (2.0 - weight));
  let edge = smoothstep(0.0, 0.3, drive) * smoothstep(0.02, 0.4, neighbour) * 0.94;
  return vec4f(emitted, max(reserve, edge));
}
