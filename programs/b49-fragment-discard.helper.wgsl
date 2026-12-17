struct Vertex_b49_fragment_discard {
  @location(0u) point: vec4<f32>,
}

struct Varyings_b49_fragment_discard {
  @builtin(position) position: vec4<f32>,
}

fn discardLeft(x: f32) {
  if (x < 1.0f) {
    discard;
  }
}

@vertex
fn vertex(value: Vertex_b49_fragment_discard) -> Varyings_b49_fragment_discard {
  return Varyings_b49_fragment_discard(value.point);
}

@fragment
fn helperFragment(value: Varyings_b49_fragment_discard) -> @location(0u) vec4<f32> {
  discardLeft(value.position.x);
  return vec4<f32>(0.0f, 1.0f, 0.0f, 1.0f);
}
