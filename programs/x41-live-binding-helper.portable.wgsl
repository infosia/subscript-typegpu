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

@group(0u) @binding(0u) var source: texture_2d<f32>;
@group(0u) @binding(1u) var<storage, read> lights: array<Light>;
@group(0u) @binding(2u) var<uniform> lightCount: LightCount;

fn sourceVertex(vertex: Vertex) -> Varyings {
  return Varyings(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

fn shade_lights_lightCount(color: vec4<f32>) -> vec4<f32> {
  var intensity = 0.0f;
  for (var i = 0u; i < lightCount.count; i += 1u) {
    intensity += lights[i].intensity;
  }
  return vec4<f32>(color.x * intensity, color.y * intensity, color.z * intensity, color.w);
}

@vertex
fn portableVertex(vertex: Vertex) -> Varyings {
  return sourceVertex(vertex);
}

@fragment
fn portableFragment(input: Varyings) -> @location(0u) vec4<f32> {
  var color = textureLoad(source, vec2<i32>(i32(input.position.x), i32(input.position.y)), 0u);
  return shade_lights_lightCount(color);
}
