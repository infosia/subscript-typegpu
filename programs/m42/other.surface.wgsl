struct Point_m42_other {
  @location(0u) position: vec4<f32>,
  @location(1u) color: vec4<f32>,
}

struct Varyings_m42_other {
  @builtin(position) position: vec4<f32>,
  @location(0u) color: vec4<f32>,
}

@group(0u) @binding(0u) var<uniform> green: vec4<f32>;

@vertex
fn vertex(value: Point_m42_other) -> Varyings_m42_other {
  return Varyings_m42_other(value.position, value.color);
}

@fragment
fn fragment(value: Varyings_m42_other) -> @location(0u) vec4<f32> {
  return vec4<f32>(0.0f, value.color.y * green.y, 0.0f, 1.0f);
}
