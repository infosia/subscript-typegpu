struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct CopyPoint {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var source: texture_2d<f32>;

@vertex
fn sampledVert(vertex: Vertex) -> CopyPoint {
  return CopyPoint(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn sampledFrag(input: CopyPoint) -> @location(0u) vec4<f32> {
  return textureLoad(source, vec2<i32>(i32(input.position.x), i32(input.position.y)), 0u);
}
