struct Vertex {
  @location(0u) position: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@vertex
fn unlitVertex(value: Vertex) -> Varyings {
  return Varyings(value.position);
}

@fragment
fn unlitColor(value: Varyings) -> @location(0u) vec4<f32> {
  return vec4<f32>(1.0f, 0.0f, 0.0f, 1.0f);
}
