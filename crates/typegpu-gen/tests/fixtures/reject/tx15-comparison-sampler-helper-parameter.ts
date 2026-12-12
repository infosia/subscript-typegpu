// expected-rule: K5
// expected-message: reference class `ComparisonSampler` is not a kernel value type
import { ComparisonSampler, ComputeInvocation, ComputePipelineSpec, computePipeline } from "./typegpu";

class Layout {
  constructor(public comparison: ComparisonSampler) {}
}

function helper(comparison: ComparisonSampler): f32 {
  return 0.0;
}

function kernel(res: Layout, ctx: ComputeInvocation): void {
  const result = helper(res.comparison);
}

const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
