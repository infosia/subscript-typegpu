struct Offset {
  value: vec4<f32>,
}

struct Vertex {
  @location(0u) point: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var<uniform> offset: Offset;

@vertex
fn shiftedVertex(value: Vertex) -> Varyings {
  return Varyings(value.point + offset.value);
}
