struct Vertex_b49_fragment_discard {
  @location(0u) point: vec4<f32>,
}

struct Varyings_b49_fragment_discard {
  @builtin(position) position: vec4<f32>,
}

struct Colors {
  @location(0u) albedo: vec4<f32>,
  @location(1u) normal: vec4<f32>,
}

@vertex
fn vertex(value: Vertex_b49_fragment_discard) -> Varyings_b49_fragment_discard {
  return Varyings_b49_fragment_discard(value.point);
}

@fragment
fn pairFragment(value: Varyings_b49_fragment_discard) -> Colors {
  if (value.position.x < 1.0f) {
    discard;
  }
  return Colors(vec4<f32>(1.0f, 0.0f, 0.0f, 1.0f), vec4<f32>(0.0f, 1.0f, 0.0f, 1.0f));
}
