// Last pass: ordinary film response (with smoke blinding when inside a plume), or LWIR thermal
// heat view built from the scene and the 3D heat emitters (Fire::cells, people, animals, engines).

struct ThermalSpot {
  at: vec4f,
  info: vec4f,
}

struct HeatField {
  // x: 1.0 thermal on, y: smoke blinding in normal view, z: active spot count, w: time seconds
  mode: vec4f,
  spots: array<ThermalSpot, 128>,
}

@group(0) @binding(8) var<uniform> heat: HeatField;

@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

fn hash12(p: vec2f) -> f32 {
  var p3 = fract(vec3f(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

fn scene_lum(px: vec2i, dims: vec2i) -> f32 {
  let c = textureLoad(scene, clamp(px, vec2i(0), dims - 1), 0).rgb * meter.z;
  let y = dot(c, vec3f(0.2126, 0.7152, 0.0722));
  return y / (1.0 + y);
}

fn thermal_view(uv: vec2f, ndc: vec2f) -> vec3f {
  let dims = vec2i(textureDimensions(scene));
  let px = clamp(vec2i(uv * vec2f(dims)), vec2i(0), dims - 1);
  let raw = textureLoad(scene, px, 0).rgb;
  let exposed = raw * meter.z;
  let lum = dot(exposed, vec3f(0.2126, 0.7152, 0.0722));
  let l = lum / (1.0 + lum);

  // Subtle microbolometer edge contrast so trees, roofs, roads and hills remain legible by day and night.
  let gx = scene_lum(px + vec2i(1, 0), dims) - scene_lum(px + vec2i(-1, 0), dims);
  let gy = scene_lum(px + vec2i(0, 1), dims) - scene_lum(px + vec2i(0, -1), dims);
  let edge = clamp(sqrt(gx * gx + gy * gy) * 1.25, 0.0, 0.14);

  let ray = normalize(view_ray(ndc));
  let night = 1.0 - smoothstep(-0.04, 0.06, frame.sun.y);

  // Cold sky overhead -> near pure black; faint atmospheric warmth right on the horizon.
  let cool_ratio = exposed.b / max(exposed.r + 0.012, 0.012);
  let sky_by_day = smoothstep(0.01, 0.12, ray.y) * smoothstep(0.95, 1.22, cool_ratio);
  let sky_by_night = smoothstep(0.015, 0.10, ray.y) * (1.0 - smoothstep(0.08, 0.28, l));
  let is_sky = clamp(mix(sky_by_day, sky_by_night, night), 0.0, 1.0);

  // Snow (sunlit white OR cool blue shadow!) is never red-warm: both map cleanly to BLACK without shadow-edge halos.
  let cool_or_white = 1.0 - smoothstep(0.08, 0.28, (exposed.r - exposed.b) / max(lum + 0.03, 0.03));
  let snow_day = smoothstep(0.055, 0.22, l) * cool_or_white;
  let warm_wall = smoothstep(0.06, 0.26, (exposed.r - exposed.b) / max(lum + 0.04, 0.04)) * (1.0 - is_sky);
  // By day: snow is ink-black (0.045), dark spruce/asphalt/buildings are charcoal-grey (0.19..0.30).
  let day_ground = mix(0.21, 0.045, snow_day) + warm_wall * 0.12 + edge * 0.30;
  // By night: cold snow is uniformly ink-black (0.055) whether under headlights or dark, with crisp edges for trees & roads.
  let night_ground = 0.055 + edge * 0.45 + warm_wall * 0.14;
  let ground_temp = mix(day_ground, night_ground, night);
  let sky_temp = 0.018 + 0.042 * exp(-max(ray.y, 0.0) * 9.0);
  let base_temp = mix(ground_temp, sky_temp, is_sky);

  // Warm visible sources in the HDR scene (active flames, lit windows in town at night).
  let warmth = max(exposed.r - exposed.b * 1.20, 0.0) / (1.0 + exposed.b * 0.8);
  let hdr_fire = smoothstep(0.45, 1.90, warmth) * smoothstep(0.40, 1.50, exposed.r) * 0.85;
  let warm_lamp = night * smoothstep(0.18, 0.80, warmth) * smoothstep(0.14, 0.65, lum) * 0.45;

  // Project 3D thermal emitters (Fire::cells heat/coals/flames + people, animals, engines, drones).
  var fire_add = 0.0;
  var body_add = 0.0;
  let snow_mask = mix(snow_day, 0.0, night);
  let n = u32(clamp(heat.mode.z, 0.0, 128.0));
  for (var i = 0u; i < n; i++) {
    let sp = heat.spots[i];
    let p = sp.at.xyz;
    let rad = max(sp.at.w, 0.15);
    let along = dot(p, ray);
    if (along <= 0.15) { continue; }
    var perp = p - ray * along;
    perp.y /= max(sp.info.z, 0.5);
    let u2 = dot(perp, perp) / (rad * rad);
    if (u2 < 6.0) {
      let window = smoothstep(6.0, 1.8, u2);
      let temp = sp.info.x;
      if (sp.info.y > 0.5) {
        // Fire and glowing coals shine right through smoke and roofs as crisp bright hotspots.
        let core = exp(-u2 * 2.4) * temp * window;
        let halo = exp(-u2 * 0.55) * temp * 0.12 * window;
        fire_add = max(fire_add, core) + halo * 0.22;
      } else {
        // People, animals, engines: crisp warm grey silhouettes against black snow.
        let silhouette = 0.52 + 0.55 * (1.0 - snow_mask);
        let core = exp(-u2 * 2.3) * temp * silhouette * window;
        body_add = max(body_add, core);
      }
    }
  }

  let grain = (hash12(vec2f(px) + fract(heat.mode.w * 7.3) * 97.0) - 0.5) * 0.014;
  let t = clamp(base_temp + max(body_add, warm_lamp) + fire_add + hdr_fire + grain, 0.0, 1.0);

  let shaped = pow(t, 2.05);
  let tint = mix(vec3f(0.88, 0.92, 1.0), vec3f(1.0, 0.99, 0.96), smoothstep(0.25, 0.85, t));
  let col = clamp(vec3f(shaped) * tint, vec3f(0.0), vec3f(1.0));
  let vig = 0.90 + 0.10 * clamp(1.0 - 0.34 * dot(ndc, ndc), 0.0, 1.0);
  return sqrt(max(col * vig, vec3f(0.0)));
}

// Square root of display light, which is roughly even to the eye.
fn developed(in: FullScreen) -> vec3f {
  let uv = vec2f(in.ndc.x, -in.ndc.y) * 0.5 + 0.5;
  if (HEAT_VIEW) {
    return thermal_view(uv, in.ndc);
  }
  // Same size as the target, so no filtering is wanted, except where hot air bends the view.
  let bent = shimmered(in.ndc);
  var light = textureLoad(scene, vec2i(uv * vec2f(textureDimensions(scene))), 0).rgb;
  if (any(bent != in.ndc)) { light = textureSampleLevel(scene, film_sampler, bent * vec2f(0.5, -0.5) + 0.5, 0.0).rgb; }
  var root = develop_light(light, uv, in.ndc);
  // Thick smoke blinds the ordinary camera when flying straight into the plume.
  if (heat.mode.y > 0.001) {
    let wisp = 0.88 + 0.12 * sin(in.ndc.x * 5.0 + heat.mode.w * 1.4) * cos(in.ndc.y * 4.0 - heat.mode.w * 1.1);
    let blind = clamp(heat.mode.y * wisp, 0.0, 0.94);
    let smoke_col = vec3f(0.24, 0.23, 0.22);
    root = mix(root, smoke_col, blind);
  }
  return root;
}

// To be enlarged by the next pass.
@fragment fn keep(in: FullScreen) -> @location(0) vec4f { return vec4f(developed(in), 1.0); }

// Straight to the display, when the scene is drawn at full size.
@fragment fn show(in: FullScreen) -> @location(0) vec4f { return displayed(developed(in), in.clip.xy); }
