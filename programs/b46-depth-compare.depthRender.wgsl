struct DepthVertex {
  @location(0u) position: vec2<f32>,
}

struct DepthVaryings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var source: texture_depth_2d;
@group(0u) @binding(1u) var comparison: sampler_comparison;

@vertex
fn vertex(value: DepthVertex) -> DepthVaryings {
  return DepthVaryings(vec4<f32>(value.position.x, value.position.y, 0.0f, 1.0f));
}

@fragment
fn fragment(value: DepthVaryings) -> @location(0u) vec4<f32> {
  let result = textureSampleCompare(source, comparison, vec2<f32>(0.5f, 0.5f), 0.5f);
  return vec4<f32>(result, result, result, 1.0f);
}
