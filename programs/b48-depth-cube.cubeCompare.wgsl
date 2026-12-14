@group(0u) @binding(0u) var source: texture_depth_cube;
@group(0u) @binding(1u) var comparison: sampler_comparison;
@group(1u) @binding(0u) var<storage, read> cases: array<vec4<f32>>;
@group(1u) @binding(1u) var<storage, read_write> values: array<f32>;

const SIZE: u32 = 4u;

@compute @workgroup_size(1u, 1u, 1u)
fn compareKernel(@builtin(global_invocation_id) globalId: vec3<u32>) {
  var size = textureDimensions(source);
  if (size.x != SIZE || size.y != SIZE) {
    return;
  }
  let index = globalId.x;
  var point = cases[index];
  values[index] = textureSampleCompareLevel(source, comparison, vec3<f32>(point.x, point.y, point.z), point.w);
}
