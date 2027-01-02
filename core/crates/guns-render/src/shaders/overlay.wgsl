// Lines and lettering over the finished picture. Each instance is one line with round ends, or a box
// with rounded corners lying along its line.
struct Display {
  screen: vec4f, // size in pixels, then its inverse
  drive: vec4f,  // projector setting in x
  face: vec4f,   // a texel of the typeface in 1/1024 em, how far in texels a distance runs, and the atlas's width and height
  spare: vec4f,
  cells: array<vec4f, 256>, // every letter's cell in the atlas: x, y, width and height in texels
}
@group(0) @binding(0) var<uniform> display: Display;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var fine: sampler;
@group(0) @binding(3) var photo: texture_2d<f32>;
@group(1) @binding(0) var plate: texture_2d<f32>;

// A stroke whose corner is this or more is a letter: the rest is its glyph's number.
const LETTER = 4096.0;
// And this one is the page's picture: its color is the part of it that is shown, left, top, right and bottom.
const PHOTO = 8192.0;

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
  @location(3) corner_in: f32,
) -> Stroke {
  let way = ends.zw - ends.xy;
  let long = length(way);
  let along = select(vec2f(1.0, 0.0), way / long, long > 1e-4);
  let half = width * 0.5;
  let grow = select(1.,half+1.,corner_in == 0.); // room for the soft edge
  let side = vec2f(-along.y, along.x) * select(-half-1., half+1., (i & 1u) == 1u);
  let end = select(ends.xy - along * grow, ends.zw + along * grow, (i & 2u) == 2u);
  // A letter is the box of its cell, and a pixel more for the soft edge of its last row.
  let quad = select(ends.xy - 1.0, ends.zw + 1.0, vec2<bool>((i & 1u) == 1u, (i & 2u) == 2u));
  let at = select(end + side, quad, corner_in >= LETTER);
  let ndc = at * display.screen.zw * 2.0 - 1.0;
  return Stroke(vec4f(ndc.x, -ndc.y, 0.0, 1.0), at, ends, half, color, corner_in);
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
  if (in.corner >= PHOTO) {
    let share = (in.at - in.ends.xy) / (in.ends.zw - in.ends.xy);
    let past = max(in.ends.xy - in.at, in.at - in.ends.zw);
    let cover = clamp(0.5 - max(past.x, past.y), 0.0, 1.0);
    return vec4f(textureSampleLevel(photo, fine, mix(in.color.xy, in.color.zw, share), 0.0).rgb * cover, cover);
  }
  if (in.corner >= LETTER) {
    // How far the pixel is outside the letter's edge, in pixels of the screen: the distance the atlas keeps,
    // which is in texels of the letter, by the texel's size here. Its cover follows in a pixel, in linear light,
    // and so the edge is sharp and has no halo, at any size.
    let cell = display.cells[u32(in.corner - LETTER)];
    let box = in.ends.zw - in.ends.xy;
    // The pixel's place in the box is its place in the cell, and the cell's is in the atlas. The pixel of margin
    // round the box reads the cell's own edge and never the letter beside it.
    let uv = (clamp((in.at - in.ends.xy) / box, vec2f(0.0), vec2f(1.0)) * cell.zw + cell.xy) / display.face.zw;
    let far = (textureSampleLevel(atlas, fine, uv, 0.0).r * 255.0 - 128.0) / 127.0;
    let cover = clamp(0.5 - far * display.face.y * box.y / cell.w, 0.0, 1.0) * in.color.a;
    return vec4f(in.color.rgb * cover, cover);
  }
  if (in.corner < 0.) {
    // The one card: flat dark glass, the same from top to bottom, as opaque as its ink says, with a hairline of a
    // fifth of white half a pixel inside its edge. Nothing else: no gradient, no bevel, no glint.
    let way = in.ends.zw - in.ends.xy;
    let long = max(length(way), 1e-3);
    let radius = abs(in.corner);
    let from_middle = in.at - (in.ends.xy + in.ends.zw) * 0.5;
    let turned = vec2f(dot(from_middle, way), dot(from_middle, vec2f(-way.y, way.x))) / long;
    let past = abs(turned) - vec2f(long * 0.5, in.half) + radius;
    let away = length(max(past, vec2f(0.0))) + min(max(past.x, past.y), 0.0) - radius;
    let cover = saturate(0.5 - away);
    let hair = (1.0 - smoothstep(0.0, 1.0, abs(away + 0.5))) * cover;
    let alpha = in.color.a * cover;
    // The hairline goes when the card does, or an empty frame is left standing.
    return vec4f(in.color.rgb * alpha + vec3f(0.2) * hair * saturate(in.color.a * 4.0), alpha);
  }
  let cover = clamp(inside(in) + 0.5, 0.0, 1.0) * in.color.a;
  return vec4f(in.color.rgb * cover, cover);
}

@fragment fn expose(in: Stroke) -> @location(0) f32 {
  if (in.corner >= LETTER) { return 0.0; } // a letter is not light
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
