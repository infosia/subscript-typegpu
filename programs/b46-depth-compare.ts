// program: b46-depth-compare
// purpose: prove depth texture and comparison sampler bindings and host comparisons
// exercises: TX15, TX16, TX17, TX18
// questions: none

import {
  BindGroupLayoutSpec,
  ComparisonSampler,
  ComputeInvocation,
  ComputePipelineSpec,
  FragmentInvocation,
  MutStorage,
  RenderPipelineSpec,
  TextureDepth2d,
  VertexInvocation,
  comparisonSamplerFromDescriptor,
  computePipeline2,
  renderPipelineL,
  simulateCompute2,
} from "./typegpu";
import { Vec2f, Vec2i, Vec4f } from "./typegpu-types";
import { GPUSamplerDescriptor } from "./webgpu";
import { depthCompare_HOST_RUNNABLE, depthCompare_LAYOUT0, depthRender_LAYOUT0 } from "./b46-depth-compare.typegpu";

class DepthLayout {
  constructor(public source: TextureDepth2d, public comparison: ComparisonSampler) {}
}

class DepthResults {
  constructor(public values: MutStorage<f32>) {}
}

@ValueType
class DepthVertex {
  constructor(public position: Vec2f) {}
}

@ValueType
class DepthVaryings {
  constructor(public position: Vec4f) {}
}

function depthKernel(res: DepthLayout, results: DepthResults, ctx: ComputeInvocation): void {
  const size = res.source.dimensions();
  if (ctx.globalId.x >= size.x) return;
  const depth = res.source.load(new Vec2i(ctx.globalId.x as i32, 0), 0);
  results.values[ctx.globalId.x] = res.source.sampleCompareLevel(res.comparison, new Vec2f(0.5, 0.25), depth);
}

const depthCompare: ComputePipelineSpec = computePipeline2<DepthLayout, DepthResults>(
  depthKernel,
  { name: "depthCompare", workgroupSize: [1, 1, 1] },
);

function vertex(res: DepthLayout, value: DepthVertex, ctx: VertexInvocation): DepthVaryings {
  return new DepthVaryings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0));
}

function fragment(res: DepthLayout, value: DepthVaryings, ctx: FragmentInvocation): Vec4f {
  const result = res.source.sampleCompare(res.comparison, new Vec2f(0.5, 0.5), 0.5);
  return new Vec4f(result, result, result, 1.0);
}

const depthRender: RenderPipelineSpec = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });

function printLayout(name: string, layout: BindGroupLayoutSpec): void {
  const source = layout.entries[0];
  const comparison = layout.entries[1];
  print(`${name}.source kind=${source.kind} sampleType=${source.sampleType} viewDimension=${source.viewDimension}`);
  print(`${name}.comparison kind=${comparison.kind} samplerType=${comparison.samplerType}`);
}

export function main(): void {
  printLayout("depthCompare", depthCompare_LAYOUT0);
  printLayout("depthRender", depthRender_LAYOUT0);
  const texture = new TextureDepth2d([0.25, 0.75, 0.75, 0.75], 2, 2);
  const linear = comparisonSamplerFromDescriptor({ compare: "less-equal", magFilter: "linear" });
  const results = new DepthResults(new MutStorage<f32>([0.0, 0.0]));
  simulateCompute2(depthKernel, new DepthLayout(texture, linear), results, depthCompare, [2, 1, 1], depthCompare_HOST_RUNNABLE);
  print(`host:depthCompare=${results.values[0]},${results.values[1]}`);

  const size = texture.dimensions();
  print(`compare:dimensions=${size.x},${size.y}`);
  const depth = texture.load(new Vec2i(1, 0), 0);
  print(`compare:load=${depth}`);
  const outside = texture.load(new Vec2i(2, 0), 0);
  print(`compare:load-outside=${outside}`);

  const functions: GPUCompareFunction[] = [
    "never", "less", "equal", "less-equal", "greater", "not-equal", "greater-equal", "always",
  ];
  const filters: GPUFilterMode[] = ["nearest", "linear"];
  const references: f32[] = [-0.25, 0.25, 1.25];
  for (const compare of functions) {
    for (const filter of filters) {
      const descriptor: GPUSamplerDescriptor = { compare, magFilter: filter };
      const sampler = comparisonSamplerFromDescriptor(descriptor);
      for (const reference of references) {
        const result = texture.sampleCompareLevel(sampler, new Vec2f(0.25, 0.25), reference);
        print(`compare:${compare} ${filter} reference=${reference} result=${result}`);
      }
    }
  }
  const border = texture.sampleCompare(linear, new Vec2f(0.5, 0.25), 0.5);
  print(`compare:less-equal linear border=${border}`);
  const xWeighted = texture.sampleCompare(linear, new Vec2f(0.375, 0.25), 0.5);
  print(`compare:less-equal linear wx=0.25 result=${xWeighted}`);
  const yWeighted = texture.sampleCompare(linear, new Vec2f(0.25, 0.375), 0.5);
  print(`compare:less-equal linear wy=0.25 result=${yWeighted}`);
  print("PASS");
}
