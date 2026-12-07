struct Point_b42_class_names {
  @location(0u) position: vec2<f32>,
}

struct Varyings_b42_class_names {
  @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(value: Point_b42_class_names) -> Varyings_b42_class_names {
  return Varyings_b42_class_names(vec4<f32>(value.position.x, value.position.y, 0.0f, 1.0f));
}

@fragment
fn fragment(value: Varyings_b42_class_names) -> @location(0u) vec4<f32> {
  return vec4<f32>(0.0f, 0.0f, 1.0f, 1.0f);
}
