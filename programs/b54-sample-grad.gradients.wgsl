struct Vertex {
  @location(0u) point: vec4<f32>,
  @location(1u) uv: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0u) uv: vec2<f32>,
}

@group(0u) @binding(0u) var color: texture_2d<f32>;
@group(0u) @binding(1u) var filter_: sampler;

fn sampleColor_color_filter_(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  return textureSampleGrad(color, filter_, uv, dx, dy);
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point, value.uv);
}

@fragment
fn fragment(value: Varyings) -> @location(0u) vec4<f32> {
  var dx = vec2<f32>(0.25f, 0.0f);
  var dy = vec2<f32>(0.0f, 0.25f);
  if (value.uv.x > 0.5f) {
    return textureSampleGrad(color, filter_, value.uv, dx, dy);
  }
  return sampleColor_color_filter_(value.uv, dx, dy);
}
