struct CubeVertex {
  @location(0u) point: vec2<f32>,
}

struct CubeVaryings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var source: texture_depth_cube;
@group(0u) @binding(1u) var comparison: sampler_comparison;

@vertex
fn vertex(value: CubeVertex) -> CubeVaryings {
  return CubeVaryings(vec4<f32>(value.point.x, value.point.y, 0.0f, 1.0f));
}

@fragment
fn fragment(value: CubeVaryings) -> @location(0u) vec4<f32> {
  let result = textureSampleCompare(source, comparison, vec3<f32>(1.0f, 0.0f, 0.0f), 0.5f);
  return vec4<f32>(result, result, result, 1.0f);
}
