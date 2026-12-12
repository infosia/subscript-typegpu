// expected-rule: TX16
// expected-message: TextureDepth2d.sampleCompare is legal only in a fragment kernel
import { ComparisonSampler, ComputeInvocation, ComputePipelineSpec, TextureDepth2d, computePipeline } from "./typegpu";
import { Vec2f } from "./typegpu-types";

class Layout {
  constructor(public source: TextureDepth2d, public comparison: ComparisonSampler) {}
}

function kernel(res: Layout, ctx: ComputeInvocation): void {
  const result = res.source.sampleCompare(res.comparison, new Vec2f(0.5, 0.5), 0.5);
}

const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
