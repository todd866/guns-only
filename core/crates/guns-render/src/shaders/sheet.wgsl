// Apply the very same display programs to the model's texture rectangles.
// The atlas is stored top row first. The flight deck uses the same convention.
@group(0) @binding(0) var<uniform> panel: array<vec4f,8>;

struct Page {
  @builtin(position) position: vec4f,
  @location(0) uv: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Page {
  let uv = vec2f(f32((i<<1u)&2u),f32(i&2u));
  return Page(vec4f(uv*vec2f(2.0,-2.0)+vec2f(-1.0,1.0),0.0,1.0),uv);
}

@fragment fn fs(p: Page) -> @location(0) vec4f {
  let pixel = fwidth(p.uv);
  for (var i=0u; i<6u; i++) {
    let face = SCREEN_RECTS[i];
    let uv = (p.uv-face.xy)/face.zw;
    if (all(uv>=vec2f(0.0)) && all(uv<vec2f(1.0))) {
      let step = pixel/face.zw;
      return vec4f(flight_display(uv,i,max(step.x,step.y),panel[3].xyz,panel[0],panel[1],panel[2],panel[4],panel[5],panel[6],panel[7]),1.0);
    }
  }
  return vec4f(0.0,0.0,0.0,1.0);
}
