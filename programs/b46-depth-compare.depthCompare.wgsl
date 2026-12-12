@group(0u) @binding(0u) var source: texture_depth_2d;
@group(0u) @binding(1u) var comparison: sampler_comparison;
@group(1u) @binding(0u) var<storage, read_write> values: array<f32>;

@compute @workgroup_size(1u, 1u, 1u)
fn depthKernel(@builtin(global_invocation_id) globalId: vec3<u32>) {
  var size = textureDimensions(source);
  if (globalId.x >= size.x) {
    return;
  }
  let depth = textureLoad(source, vec2<i32>(i32(globalId.x), 0i), 0u);
  values[globalId.x] = textureSampleCompareLevel(source, comparison, vec2<f32>(0.5f, 0.25f), depth);
}
