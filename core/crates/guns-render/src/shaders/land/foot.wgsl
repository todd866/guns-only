// Height of the ground on the triangle that is drawn there.
fn ground_height(place: vec2f) -> f32 {
  let q = (place + NEAR_HALF) / 30.0;
  let c = vec2i(floor(q));
  let f = fract(q);
  let h = vec2f(f32(textureLoad(near_heights, c + vec2i(1, 0), 0).r), f32(textureLoad(near_heights, c + vec2i(0, 1), 0).r));
  if (f.x + f.y <= 1.0) {
    let a = f32(textureLoad(near_heights, c, 0).r);
    return (a + dot(h - a, f)) * land.look.x;
  }
  let e = f32(textureLoad(near_heights, c + vec2i(1, 1), 0).r);
  return (e + dot(h.yx - e, 1.0 - f)) * land.look.x;
}
