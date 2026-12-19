struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var sceneDepth: texture_depth_2d;
@group(0u) @binding(1u) var sceneColor: texture_2d<f32>;
@group(0u) @binding(2u) var nearest: sampler;

const WIDTH: u32 = 2u;
const HEIGHT: u32 = 2u;

fn depthAt_sceneDepth(coords: vec2<i32>) -> f32 {
  return textureLoad(sceneDepth, coords, 0u);
}

fn shade_sceneColor_nearest_sceneDepth(position: vec4<f32>) -> vec4<f32> {
  var uv = vec2<f32>(position.x / f32(WIDTH), position.y / f32(HEIGHT));
  var texel = textureSample(sceneColor, nearest, uv);
  let d = depthAt_sceneDepth(vec2<i32>(i32(position.x), i32(position.y)));
  return vec4<f32>(texel.x, texel.y, d, texel.w);
}

@vertex
fn secondVertex(vertex: Vertex) -> Varyings {
  return Varyings(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn secondFragment(input: Varyings) -> @location(0u) vec4<f32> {
  return shade_sceneColor_nearest_sceneDepth(input.position);
}
