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

@vertex
fn rampVertex(value: DepthVertex) -> DepthVaryings {
  return DepthVaryings(value.position, value.uv, value.reference);
}

@fragment
fn rampFragment(value: DepthVaryings) -> @location(0u) vec4<f32> {
  return vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f);
}
