// What stands round the car being driven: for its paintwork to show, and for the shade it drives through.

// Ridge elevation, treetops and leaf tint in 256 compass directions.
// Packed by life/coachlight.rs. Positions share the current camera origin.
struct Reflector {
  centre: vec4f,
  inverse: vec4f,
  extent: vec4f,
  paint: vec4f,
}
struct MirrorBed {
  start: vec4f,
  axis: vec4f,
  plane: vec4f,
}
struct Front { centre: vec4f, face: vec4f }
struct StageMarker { foot: vec4f, axis: vec4f, tint: vec4f }
struct RoadView {
  header: vec4f,
  skyline: array<vec4f, 256>,
  snow_line: array<vec4f, 64>,
  walls: array<Front, 8>,
  paint: vec4f,
  receiver: vec4f,
  cars: array<Reflector, 4>,
  beds: array<MirrorBed, 8>,
  markers: array<StageMarker, 7>,
  rally: vec4u,
}
@group(1) @binding(0) var<uniform> road_view: RoadView;
@group(1) @binding(1) var road_shadows: texture_2d<f32>;

// Trace back to the same ground shadow seen beside the tyres. Use a
// short projection at grazing angles and let airborne objects leave it.
fn street_shade(p: vec3f) -> f32 {
  if (road_view.header.x == 0. || dot(p,p)>10000.) { return 0.; }
  let plane = road_view.receiver;
  let height = dot(plane.xyz,p)+plane.w;
  let t = max(0.,height) / max(0.143,dot(plane.xyz,frame.sun.xyz));
  let ground = p.xz-frame.sun.xz*t;
  let uv = (ground-road_view.paint.xy)*road_view.paint.z + 0.5;
  let cover = textureSampleLevel(road_shadows,smooth_clamp,uv,0.).r;
  return cover*road_view.paint.w*(1.-smoothstep(5.,12.,abs(height)))*(1.-smoothstep(60.,100.,length(p)));
}
