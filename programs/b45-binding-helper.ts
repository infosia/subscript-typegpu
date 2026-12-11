// program: b45-binding-helper
// purpose: share binding reads between portable, tiled, and compute kernels
// exercises: K37, PI5, PI6, RN24
// questions: none

import {
  computePipeline, computePipeline2, InputAttachment, MutStorage, renderPipelineL,
  simulateCompute, simulateCompute2, Storage, Texture2d, Uniform,
} from "./typegpu";
import { Vec2f, Vec2i, Vec4f } from "./typegpu-types";
import { samples_HOST_RUNNABLE, words_HOST_RUNNABLE } from "./b45-binding-helper.typegpu";

@ValueType
class Light {
  constructor(public intensity: f32) {}
}

@ValueType
class LightCount {
  constructor(public count: u32) {}
}

@ValueType
class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

class PortableInputs {
  constructor(public source: Texture2d<f32>, public lights: Storage<Light>, public lightCount: Uniform<LightCount>) {}
}

class TiledInputs {
  constructor(public source: InputAttachment<f32>, public lights: Storage<Light>, public lightCount: Uniform<LightCount>) {}
}

function lightSum(lights: Storage<Light>, env: Uniform<LightCount>): f32 {
  let sum: f32 = 0.0;
  for (let i: u32 = 0; i < env.$.count; i += 1) {
    sum += lights[i].intensity;
  }
  return sum;
}

function portableVertex(res: PortableInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function portableFragment(res: PortableInputs, input: Varyings): Vec4f {
  const color = res.source.load(new Vec2i(input.position.x as i32, input.position.y as i32), 0);
  const intensity = lightSum(res.lights, res.lightCount);
  return new Vec4f(color.x * intensity, color.y * intensity, color.z * intensity, color.w);
}

function tiledVertex(res: TiledInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function tiledFragment(res: TiledInputs): Vec4f {
  const color = res.source.load();
  const intensity = lightSum(res.lights, res.lightCount);
  return new Vec4f(color.x * intensity, color.y * intensity, color.z * intensity, color.w);
}

const portable = renderPipelineL(portableVertex, portableFragment, { format: "rgba8unorm" });
const tiled = renderPipelineL(tiledVertex, tiledFragment, { format: "rgba8unorm", location: 1 });

class Words {
  constructor(public words: Storage<u32>, public result: MutStorage<u32>) {}
}

class Samples {
  constructor(public samples: Storage<u32>, public result: MutStorage<u32>) {}
}

class ExtraSamples {
  constructor(public samples: Storage<u32>) {}
}

function readFirst<T>(values: Storage<T>): T {
  return values[0];
}

function firstOr(values: Storage<u32>, fallback: u32): u32 {
  if (values.length() == 0) return fallback;
  return readFirst<u32>(values);
}

function wordsKernel(res: Words): void {
  res.result[0] = firstOr(res.words, 0);
}

function samplesKernel(res: Samples, extra: ExtraSamples): void {
  res.result[0] = firstOr(res.samples, 0) + firstOr(extra.samples, 0);
}

const words = computePipeline(wordsKernel, { name: "words", workgroupSize: [1, 1, 1] });
const samples = computePipeline2(samplesKernel, { name: "samples", workgroupSize: [1, 1, 1] });

export function main(): void {
  const wordValues = new Words(new Storage<u32>([42]), new MutStorage<u32>([0]));
  simulateCompute(wordsKernel, wordValues, words, [1, 1, 1], words_HOST_RUNNABLE);
  print(`host:words=${wordValues.result[0]}`);

  const sampleValues = new Samples(new Storage<u32>([3]), new MutStorage<u32>([0]));
  const extraValues = new ExtraSamples(new Storage<u32>([7]));
  simulateCompute2<Samples, ExtraSamples>(samplesKernel, sampleValues, extraValues, samples, [1, 1, 1], samples_HOST_RUNNABLE);
  print(`host:samples=${sampleValues.result[0]}`);
  print("binding helpers: PASS");
}
