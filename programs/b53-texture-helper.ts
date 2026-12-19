// program: b53-texture-helper
// purpose: share color and depth reads across render pipelines
// exercises: K37, PI14, TX3, TX13, TX16, TX19
// questions: none

import {
  ComparisonSampler, createRenderPipeline, renderPipelineL, Sampler,
  Texture2d, Texture2dArray, TextureDepth2d, TextureDepthCube, Uniform,
} from "./typegpu";
import { Vec2f, Vec2i, Vec3f, Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import {
  first_FRAGMENT_ENTRY, first_LAYOUT0, first_VERTEX_ENTRY, first_VERTEX_LAYOUT0, first_WGSL,
  second_FRAGMENT_ENTRY, second_LAYOUT0, second_VERTEX_ENTRY, second_VERTEX_LAYOUT0, second_WGSL,
  third_FRAGMENT_ENTRY, third_LAYOUT0, third_VERTEX_ENTRY, third_VERTEX_LAYOUT0, third_WGSL,
} from "./b53-texture-helper.typegpu";

@ValueType
class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

@ValueType
class ArrayLayer {
  constructor(public index: i32) {}
}

class FirstInputs {
  constructor(public color: Texture2d<f32>, public filter: Sampler, public depth: TextureDepth2d) {}
}

class SecondInputs {
  constructor(public sceneDepth: TextureDepth2d, public sceneColor: Texture2d<f32>, public nearest: Sampler) {}
}

class ThirdInputs {
  constructor(
    public colorA: Texture2d<f32>,
    public colorB: Texture2d<f32>,
    public layers: Texture2dArray<f32>,
    public cube: TextureDepthCube,
    public comparison: ComparisonSampler,
    public layer: Uniform<ArrayLayer>,
  ) {}
}

function depthAt(depth: TextureDepth2d, coords: Vec2i): f32 {
  return depth.load(coords, 0);
}

function shade(color: Texture2d<f32>, filter: Sampler, depth: TextureDepth2d, position: Vec4f): Vec4f {
  const uv = new Vec2f(position.x / 2.0, position.y / 2.0);
  const texel = color.sample(filter, uv);
  const d = depthAt(depth, new Vec2i(position.x as i32, position.y as i32));
  return new Vec4f(texel.x, texel.y, d, texel.w);
}

function colorAt(color: Texture2d<f32>, coords: Vec2i): Vec4f {
  return color.load(coords, 0);
}

function layerAt(layer: Uniform<ArrayLayer>, layers: Texture2dArray<f32>, coords: Vec2i): Vec4f {
  return layers.load(coords, layer.$.index, 0);
}

function compareCube(cube: TextureDepthCube, comparison: ComparisonSampler): Vec2f {
  const direction = new Vec3f(1.0, 0.0, 0.0);
  return new Vec2f(
    cube.sampleCompare(comparison, direction, 0.5),
    cube.sampleCompareLevel(comparison, direction, 0.5),
  );
}

function firstVertex(res: FirstInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function secondVertex(res: SecondInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function thirdVertex(res: ThirdInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function firstFragment(res: FirstInputs, input: Varyings): Vec4f {
  return shade(res.color, res.filter, res.depth, input.position);
}

function secondFragment(res: SecondInputs, input: Varyings): Vec4f {
  return shade(res.sceneColor, res.nearest, res.sceneDepth, input.position);
}

function thirdFragment(res: ThirdInputs, input: Varyings): Vec4f {
  const coords = new Vec2i(input.position.x as i32, input.position.y as i32);
  const a = colorAt(res.colorA, coords);
  const b = colorAt(res.colorB, coords);
  const layered = layerAt(res.layer, res.layers, coords);
  const compared = compareCube(res.cube, res.comparison);
  return new Vec4f(a.x + b.x, layered.x, compared.x, compared.y);
}

const first = renderPipelineL(firstVertex, firstFragment, { format: "rgba16float" });
const second = renderPipelineL(secondVertex, secondFragment, { format: "rgba16float" });
const third = renderPipelineL(thirdVertex, thirdFragment, { format: "rgba16float" });

export async function main(): Promise<void> {
  const color = new Texture2d<f32>([new Vec4f(1.0, 0.0, 0.0, 1.0)], 1, 1);
  const depth = new TextureDepth2d([0.5], 1, 1);
  const pixel = shade(color, new Sampler("nearest"), depth, new Vec4f(0.5, 0.5, 0.0, 1.0));
  print(`sample=${pixel.x},${pixel.y},${pixel.z},${pixel.w}`);

  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  device.pushErrorScope("validation");
  using firstPipeline = createRenderPipeline(
    device, first_WGSL, first_VERTEX_ENTRY, first_FRAGMENT_ENTRY, [first_LAYOUT0], [first_VERTEX_LAYOUT0], first,
  );
  using secondPipeline = createRenderPipeline(
    device, second_WGSL, second_VERTEX_ENTRY, second_FRAGMENT_ENTRY, [second_LAYOUT0], [second_VERTEX_LAYOUT0], second,
  );
  using thirdPipeline = createRenderPipeline(
    device, third_WGSL, third_VERTEX_ENTRY, third_FRAGMENT_ENTRY, [third_LAYOUT0], [third_VERTEX_LAYOUT0], third,
  );
  if (await device.popErrorScope() != null) { print("pipeline:invalid"); print("FAIL"); return; }
  print("validation=null");
  print("PASS");
}
