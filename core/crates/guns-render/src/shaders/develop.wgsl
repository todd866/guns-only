@vertex fn vs(@builtin(vertex_index) i: u32) -> FullScreen { return full_screen(i, 0.0); }

// Square root of display light, which is roughly even to the eye.
fn developed(in: FullScreen) -> vec3f {
  let uv = vec2f(in.ndc.x, -in.ndc.y) * 0.5 + 0.5;
  // Same size as the target, so no filtering is wanted, except where hot air bends the view.
  let bent = shimmered(in.ndc);
  var light = textureLoad(scene, vec2i(uv * vec2f(textureDimensions(scene))), 0).rgb;
  if (any(bent != in.ndc)) { light = textureSampleLevel(scene, film_sampler, bent * vec2f(0.5, -0.5) + 0.5, 0.0).rgb; }
  return develop_light(light,uv,in.ndc);
}

// To be enlarged by the next pass.
@fragment fn keep(in: FullScreen) -> @location(0) vec4f { return vec4f(developed(in), 1.0); }

// Straight to the display, when the scene is drawn at full size.
@fragment fn show(in: FullScreen) -> @location(0) vec4f { return displayed(developed(in), in.clip.xy); }
