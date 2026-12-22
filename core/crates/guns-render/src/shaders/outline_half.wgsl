// Makes each smaller copy of the outlines, to blur the shadow with.
@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var smaller: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8) fn half(@builtin(global_invocation_id) id: vec3u) {
  let at = id.xy * 2u;
  let sum = textureLoad(larger, at, 0) + textureLoad(larger, at + vec2u(1u, 0u), 0)
    + textureLoad(larger, at + vec2u(0u, 1u), 0) + textureLoad(larger, at + vec2u(1u, 1u), 0);
  textureStore(smaller, id.xy, sum * 0.25);
}
