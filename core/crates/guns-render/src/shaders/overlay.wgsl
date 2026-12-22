// Lines and lettering over the finished picture. Each instance is one line with round ends, or a box
// with rounded corners lying along its line.
@group(0) @binding(0) var<uniform> screen: vec4f; // size in pixels, then its inverse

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
  let grow = half + 1.0; // room for the soft edge
  let side = vec2f(-along.y, along.x) * select(-grow, grow, (i & 1u) == 1u);
  let end = select(ends.xy - along * grow, ends.zw + along * grow, (i & 2u) == 2u);
  let at = end + side;
  let ndc = at * screen.zw * 2.0 - 1.0;
  return Stroke(vec4f(ndc.x, -ndc.y, 0.0, 1.0), at, ends, half, color, corner);
}

@fragment fn fs(in: Stroke) -> @location(0) vec4f {
  let way = in.ends.zw - in.ends.xy;
  let long = max(length(way), 1e-3);
  if (in.corner > 0.0) {
    let from_middle = in.at - (in.ends.xy + in.ends.zw) * 0.5;
    let turned = vec2f(dot(from_middle, way), dot(from_middle, vec2f(-way.y, way.x))) / long;
    let past = abs(turned) - vec2f(long * 0.5, in.half) + in.corner;
    let away = length(max(past, vec2f(0.0))) + min(max(past.x, past.y), 0.0) - in.corner;
    let cover = clamp(0.5 - away, 0.0, 1.0) * in.color.a;
    return vec4f(in.color.rgb * cover, cover);
  }
  let t = clamp(dot(in.at - in.ends.xy, way) / (long * long), 0.0, 1.0);
  let away = distance(in.at, in.ends.xy + way * t);
  let cover = clamp(in.half + 0.5 - away, 0.0, 1.0) * in.color.a;
  return vec4f(in.color.rgb * cover, cover);
}
