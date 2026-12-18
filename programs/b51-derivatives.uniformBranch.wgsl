struct Vertex {
  @location(0u) point: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

fn log2f(value: f32) -> f32 {
  return log2(value);
}

@group(0u) @binding(0u) var<uniform> size: f32;

fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point);
}

fn leafMip(uv: vec2<f32>, size_: f32) -> f32 {
  let footprint = max(length(dpdx(uv)), length(dpdy(uv)));
  let scaled = size_ * footprint;
  return log2f(max(1.0f, scaled));
}

@vertex
fn materialVertex(value: Vertex) -> Varyings {
  return vertex(value);
}

@fragment
fn materialFragment(value: Varyings) -> @location(0u) vec4<f32> {
  let mip = leafMip(value.position.xy, size);
  var slope = 0.0f;
  if (size > 1.0f) {
    slope = dpdx(value.position.x);
  }
  return vec4<f32>(mip, slope, 0.0f, 1.0f);
}
