struct Tint {
  color: vec4<f32>,
}

struct Vertex {
  @location(0u) position: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var<uniform> tint: Tint;

@vertex
fn highlightVertex(value: Vertex) -> Varyings {
  return Varyings(value.position);
}

@fragment
fn highlightColor(value: Varyings) -> @location(0u) vec4<f32> {
  return tint.color;
}
