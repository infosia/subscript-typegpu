struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct ColorPoint {
  @builtin(position) position: vec4<f32>,
  @location(0u) color: vec4<f32>,
}

@group(0u) @binding(0u) var<storage, read> colors: array<vec4<f32>>;

@vertex
fn sceneVert(vertex: Vertex, @builtin(instance_index) instanceIndex: u32) -> ColorPoint {
  let instance = f32(instanceIndex);
  return ColorPoint(vec4<f32>(vertex.point.x + instance * 0.5f, vertex.point.y, 0.25f + instance * 0.5f, 1.0f), colors[instanceIndex]);
}

@fragment
fn sceneFrag(input: ColorPoint) -> @location(0u) vec4<f32> {
  return input.color;
}
