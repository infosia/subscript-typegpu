@group(0u) @binding(0u) var source: texture_depth_cube;
@group(0u) @binding(1u) var comparison: sampler_comparison;
@group(0u) @binding(2u) var<storage, read_write> values: array<f32>;

const SIZE: u32 = 4u;
const CENTER_REFERENCES: u32 = 7u;
const CASES_PER_FACE: u32 = 11u;

fn baseDepth(face: u32) -> f32 {
  return 0.125f * f32(face + 1u);
}

fn depthAt(base: f32, px: f32, py: f32) -> f32 {
  return base + 0.004f * px + 0.008f * py;
}

fn faceDirection(face: u32, sc: f32, tc: f32) -> vec3<f32> {
  if (face == 0u) {
    return vec3<f32>(1.0f, -tc, -sc);
  }
  if (face == 1u) {
    return vec3<f32>(-1.0f, -tc, sc);
  }
  if (face == 2u) {
    return vec3<f32>(sc, 1.0f, tc);
  }
  if (face == 3u) {
    return vec3<f32>(sc, -1.0f, -tc);
  }
  if (face == 4u) {
    return vec3<f32>(sc, -tc, 1.0f);
  }
  return vec3<f32>(-sc, -tc, -1.0f);
}

fn comparePoint(face: u32, index: u32) -> vec4<f32> {
  if (index < CENTER_REFERENCES) {
    var direction = faceDirection(face, 0.0f, 0.0f);
    let reference = 0.125f * f32(index) + 0.0625f;
    return vec4<f32>(direction.x, direction.y, direction.z, reference);
  }
  let texelCase = index - CENTER_REFERENCES;
  var _g_conditional_0: f32;
  if (texelCase < 2u) {
    _g_conditional_0 = 0.0f;
  } else {
    _g_conditional_0 = 3.0f;
  }
  let px = _g_conditional_0;
  var _g_conditional_1: f32;
  if (texelCase < 2u) {
    _g_conditional_1 = 1.0f;
  } else {
    _g_conditional_1 = 2.0f;
  }
  let py = _g_conditional_1;
  let sc = 2.0f * (px + 0.5f) / f32(SIZE) - 1.0f;
  let tc = 2.0f * (py + 0.5f) / f32(SIZE) - 1.0f;
  var direction = faceDirection(face, sc, tc);
  var _g_conditional_2: f32;
  if (texelCase % 2u == 0u) {
    _g_conditional_2 = -0.002f;
  } else {
    _g_conditional_2 = 0.002f;
  }
  let delta = _g_conditional_2;
  let reference = depthAt(baseDepth(face), px, py) + delta;
  return vec4<f32>(direction.x, direction.y, direction.z, reference);
}

@compute @workgroup_size(1u, 1u, 1u)
fn compareKernel(@builtin(global_invocation_id) globalId: vec3<u32>) {
  let index = globalId.x;
  let face = globalId.y;
  var point = comparePoint(face, index);
  values[face * CASES_PER_FACE + index] = textureSampleCompareLevel(source, comparison, vec3<f32>(point.x, point.y, point.z), point.w);
}
