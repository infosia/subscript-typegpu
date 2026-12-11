struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@vertex
fn sourceVertex(vertex: Vertex) -> Varyings {
  return Varyings(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn sourceFragment(input: Varyings) -> @location(0u) vec4<f32> {
  if (input.position.x < 32.0f) {
    return vec4<f32>(1.0f, 0.0f, 0.0f, 1.0f);
  }
  return vec4<f32>(0.0f, 1.0f, 0.0f, 1.0f);
}
