struct Vertex {
  @location(0u) point: vec4<f32>,
  @location(1u) uv: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0u) uv: vec2<f32>,
}

@group(0u) @binding(0u) var color: texture_2d<f32>;
@group(0u) @binding(1u) var filter_: sampler;
@group(0u) @binding(2u) var<uniform> mode: u32;

fn sampleColor_color_filter_(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  return textureSampleGrad(color, filter_, uv, dx, dy);
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point, value.uv);
}

@fragment
fn fragment(value: Varyings) -> @location(0u) vec4<f32> {
  var uv = value.uv;
  if (mode == 0u) {
    return textureSample(color, filter_, uv);
  }
  var _g_conditional_0: f32;
  if (mode == 2u) {
    _g_conditional_0 = 4.0f;
  } else {
    _g_conditional_0 = 1.0f;
  }
  let scale = _g_conditional_0;
  var dx = dpdx(uv) * scale;
  var dy = dpdy(uv) * scale;
  if (uv.x > 32.0f) {
    return sampleColor_color_filter_(uv, dx, dy);
  }
  return sampleColor_color_filter_(uv + vec2<f32>(1.0f, 0.0f), dx, dy);
}
