enable chromium_internal_input_attachments;

struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct CopyPoint {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) @input_attachment_index(0u) var source: input_attachment<f32>;

@vertex
fn copyVert(vertex: Vertex) -> CopyPoint {
  return CopyPoint(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn copyFrag() -> @location(1u) vec4<f32> {
  return inputAttachmentLoad(source);
}
