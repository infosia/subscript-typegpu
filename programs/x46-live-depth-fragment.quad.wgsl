struct Vertex {
  @location(0u) point: vec4<f32>,
  @location(1u) uv: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0u) uv: vec2<f32>,
}

@group(0u) @binding(0u) var opacity: texture_2d<f32>;
@group(0u) @binding(1u) var nearest: sampler;

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point, value.uv);
}

@fragment
fn fragment(input: Varyings) {
  if (textureSampleLevel(opacity, nearest, input.uv, 0.0f).x < 0.5f) {
    discard;
  }
}
