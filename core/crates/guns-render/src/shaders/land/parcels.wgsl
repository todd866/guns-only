// The old field pattern: who owned what, still readable in lanes, hedges and strips. fields.rs works
// out the same borders from the same numbers, and plants hedges and poplars along them.

struct Parcel {
  // Metres to the nearest border.
  away: f32,
  // A number that belongs to that border, the same from both sides.
  border: u32,
  // A number that belongs to the field.
  field: u32,
}

const PARCEL = 430.0;

fn wandered(place: vec2f) -> vec2f {
  return place + 26.0 * sin(place.yx / vec2f(231.0, 197.0)) + 9.0 * sin(place.yx / vec2f(71.0, 83.0) + 1.3);
}

fn parcel(place: vec2f) -> Parcel {
  let q = wandered(place) / PARCEL;
  let first = vec2i(floor(q - 0.5));
  var best = 1e9; var second = 1e9;
  var a = vec2f(0.0); var b = vec2f(0.0);
  var ia = vec2i(0); var ib = vec2i(0);
  for (var k = 0; k < 4; k++) {
    let cell = first + vec2i(k & 1, k >> 1u);
    let h = mixed(cell, 401u);
    let middle = vec2f(cell) + 0.25 + 0.5 * vec2f(chance(h), chance(mixed(cell, 402u)));
    let d = dot(q - middle, q - middle);
    if (d < best) {
      second = best; b = a; ib = ia;
      best = d; a = middle; ia = cell;
    } else if (d < second) {
      second = d; b = middle; ib = cell;
    }
  }
  let away = dot((a + b) * 0.5 - q, normalize(b - a)) * PARCEL;
  return Parcel(away, mixed(ia + ib, 403u), mixed(ia, 404u));
}

fn has_lane(border: u32) -> bool { return (border & 0xffu) < 95u; }
