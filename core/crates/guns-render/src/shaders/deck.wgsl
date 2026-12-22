// The outside of a ship: as an aircraft's, and with the shadows of aircraft on it. A pilot judges the
// last few metres above a deck by his own shadow. Goes after jet.wgsl and on_ground.wgsl.

@fragment fn fs_deck(in: Lit) -> @location(0) vec4f {
  var lit = in;
  lit.sun *= jet_shadow(in.p);
  return painted(lit);
}
