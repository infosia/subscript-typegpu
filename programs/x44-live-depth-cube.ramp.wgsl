struct FaceDepths {
  base: array<vec4<f32>, 6u>,
}

struct RampVertex {
  @location(0u) point: vec2<f32>,
}

struct RampVaryings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var<uniform> depths: FaceDepths;

const SIZE: u32 = 4u;

fn depthAt(base: f32, px: f32, py: f32) -> f32 {
  return base + 0.004f * px + 0.008f * py;
}

@vertex
fn rampVertex(value: RampVertex, @builtin(instance_index) instanceIndex: u32) -> RampVaryings {
  let halfSize = f32(SIZE) * 0.5f;
  let px = (value.point.x + 1.0f) * halfSize - 0.5f;
  let py = (1.0f - value.point.y) * halfSize - 0.5f;
  let z = depthAt(depths.base[i32(instanceIndex)].x, px, py);
  return RampVaryings(vec4<f32>(value.point.x, value.point.y, z, 1.0f));
}
