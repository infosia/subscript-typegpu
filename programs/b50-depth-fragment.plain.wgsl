struct Vertex {
  @location(0u) point: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point);
}

@fragment
fn fragment() {
}
