struct ArrayLayer {
  index: i32,
}

struct Vertex {
  @location(0u) point: vec2<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@group(0u) @binding(0u) var colorA: texture_2d<f32>;
@group(0u) @binding(1u) var colorB: texture_2d<f32>;
@group(0u) @binding(2u) var layers: texture_2d_array<f32>;
@group(0u) @binding(3u) var cube: texture_depth_cube;
@group(0u) @binding(4u) var comparison: sampler_comparison;
@group(0u) @binding(5u) var<uniform> layer: ArrayLayer;

fn colorAt_colorA(coords: vec2<i32>) -> vec4<f32> {
  return textureLoad(colorA, coords, 0u);
}

fn colorAt_colorB(coords: vec2<i32>) -> vec4<f32> {
  return textureLoad(colorB, coords, 0u);
}

fn compareCube_cube_comparison() -> vec2<f32> {
  var direction = vec3<f32>(1.0f, 0.0f, 0.0f);
  return vec2<f32>(textureSampleCompare(cube, comparison, direction, 0.5f), textureSampleCompareLevel(cube, comparison, direction, 0.5f));
}

fn layerAt_layer_layers(coords: vec2<i32>) -> vec4<f32> {
  return textureLoad(layers, coords, layer.index, 0u);
}

@vertex
fn thirdVertex(vertex: Vertex) -> Varyings {
  return Varyings(vec4<f32>(vertex.point.x, vertex.point.y, 0.0f, 1.0f));
}

@fragment
fn thirdFragment(input: Varyings) -> @location(0u) vec4<f32> {
  var coords = vec2<i32>(i32(input.position.x), i32(input.position.y));
  var a = colorAt_colorA(coords);
  var b = colorAt_colorB(coords);
  var layered = layerAt_layer_layers(coords);
  var compared = compareCube_cube_comparison();
  return vec4<f32>(a.x + b.x, layered.x, compared.x, compared.y);
}
