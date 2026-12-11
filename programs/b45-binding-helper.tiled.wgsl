enable chromium_internal_input_attachments;

struct Light {
  intensity: f32,
}

struct LightCount {
  count: u32,
}

struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) @input_attachment_index(0u) var source: input_attachment<f32>;
@group(0u) @binding(1u) var<storage, read> lights: array<Light>;
@group(0u) @binding(2u) var<uniform> lightCount: LightCount;

fn lightSum_lights_lightCount() -> f32 {
  var sum = 0.0f;
  for (var i = 0u; i < lightCount.count; i += 1u) {
    sum += lights[i].intensity;
  }
  return sum;
}

@vertex
fn tiledVertex(vertex: Vertex) -> Varyings {
  return Varyings(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn tiledFragment() -> @location(1u) vec4<f32> {
  var color = inputAttachmentLoad(source);
  let intensity = lightSum_lights_lightCount();
  return vec4<f32>(color.x * intensity, color.y * intensity, color.z * intensity, color.w);
}
