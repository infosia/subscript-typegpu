struct Vertex {
  @location(0u) point: vec4<f32>,
  @location(1u) side: f32,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0u) side: f32,
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point, value.side);
}

@fragment
fn fragment(value: Varyings) -> @location(0u) vec4<f32> {
  if (value.side < 0.5f) {
    discard;
  }
  return vec4<f32>(0.0f, 1.0f, 0.0f, 1.0f);
}
