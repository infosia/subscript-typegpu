struct Point_m42_class_names {
  @location(0u) position: vec4<f32>,
}

struct Varyings_m42_class_names {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var<uniform> red: vec4<f32>;

@vertex
fn vertex(value: Point_m42_class_names) -> Varyings_m42_class_names {
  return Varyings_m42_class_names(value.position);
}

@fragment
fn fragment(value: Varyings_m42_class_names) -> @location(0u) vec4<f32> {
  return red;
}
