struct Vertex {
  @location(0u) point: vec4<f32>,
  @location(1u) ramp: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0u) ramp: vec2<f32>,
}

fn log2f(value: f32) -> f32 {
  return log2(value);
}

fn leafMip(uv: vec2<f32>, size: f32) -> f32 {
  let footprint = max(length(dpdx(uv)), length(dpdy(uv)));
  let scaled = size * footprint;
  return log2f(max(1.0f, scaled));
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point, value.ramp);
}

@fragment
fn fragment(value: Varyings) -> @location(0u) vec4<f32> {
  var ramp = value.ramp;
  return vec4<f32>(dpdx(ramp.x), dpdy(ramp.y), fwidth(ramp.x + ramp.y), leafMip(ramp, 8.0f));
}
