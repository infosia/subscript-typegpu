struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct CopyPoint {
  @builtin(position) position: vec4<f32>,
}

struct Colors {
  @location(0u) base: vec4<f32>,
  @location(1u) light: vec4<f32>,
}

@vertex
fn vert(vertex: Vertex) -> CopyPoint {
  return CopyPoint(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn pairFrag(input: CopyPoint) -> Colors {
  var _g_conditional_0: f32;
  if (input.position.x < 2.0f) {
    _g_conditional_0 = 0.2f;
  } else {
    _g_conditional_0 = 0.4f;
  }
  let red = _g_conditional_0;
  return Colors(vec4<f32>(red, 0.2f, 0.0f, 1.0f), vec4<f32>(0.2f, 0.0f, 0.6f, 0.0f));
}
