struct Vertex {
  @location(0u) point: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var opacity: texture_2d<f32>;
@group(0u) @binding(1u) var nearest: sampler;

@vertex
fn cutVertex(value: Vertex) -> Varyings {
  return Varyings(value.point);
}

@fragment
fn cutFragment() {
  if (textureSampleLevel(opacity, nearest, vec2<f32>(0.5f, 0.5f), 0.0f).x < 0.5f) {
    discard;
  }
}
