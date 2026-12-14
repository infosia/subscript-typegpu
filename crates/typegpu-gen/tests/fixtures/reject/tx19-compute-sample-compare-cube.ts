// expected-rule: TX19
// expected-message: TextureDepthCube.sampleCompare is legal only in a fragment kernel
import { ComparisonSampler, ComputeInvocation, ComputePipelineSpec, TextureDepthCube, computePipeline } from "./typegpu";
import { Vec3f } from "./typegpu-types";

class Layout {
  constructor(public source: TextureDepthCube, public comparison: ComparisonSampler) {}
}

function kernel(res: Layout, ctx: ComputeInvocation): void {
  const result = res.source.sampleCompare(res.comparison, new Vec3f(1.0, 0.0, 0.0), 0.5);
}

const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
