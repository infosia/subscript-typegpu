struct DepthVertex {
  @location(0u) position: vec4<f32>,
  @location(1u) uv: vec2<f32>,
  @location(2u) reference: f32,
}

struct DepthVaryings {
  @builtin(position) position: vec4<f32>,
  @location(0u) uv: vec2<f32>,
  @location(1u) reference: f32,
}

@group(0u) @binding(0u) var source: texture_depth_2d;
@group(0u) @binding(1u) var linearSampler: sampler_comparison;
@group(0u) @binding(2u) var nearestSampler: sampler_comparison;

@vertex
fn compareVertex(value: DepthVertex) -> DepthVaryings {
  return DepthVaryings(value.position, value.uv, value.reference);
}

@fragment
fn compareFragment(value: DepthVaryings) -> @location(0u) vec4<f32> {
  return vec4<f32>(textureSampleCompare(source, linearSampler, value.uv, value.reference), textureSampleCompareLevel(source, linearSampler, value.uv, value.reference), textureSampleCompare(source, nearestSampler, value.uv, value.reference), textureSampleCompareLevel(source, nearestSampler, value.uv, value.reference));
}
