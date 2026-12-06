enable chromium_internal_input_attachments;

struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct CopyPoint {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) @input_attachment_index(0u) var base: input_attachment<f32>;
@group(0u) @binding(1u) @input_attachment_index(1u) var light: input_attachment<f32>;

fn vert(vertex: Vertex) -> CopyPoint {
  return CopyPoint(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@vertex
fn sumVert(vertex: Vertex) -> CopyPoint {
  return vert(vertex);
}

@fragment
fn sumFrag() -> @location(2u) vec4<f32> {
  return inputAttachmentLoad(base) + inputAttachmentLoad(light);
}
