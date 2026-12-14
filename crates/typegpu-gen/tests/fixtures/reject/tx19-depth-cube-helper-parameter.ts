// expected-rule: K5
// expected-message: reference class `TextureDepthCube` is not a kernel value type
import { ComputeInvocation, ComputePipelineSpec, TextureDepthCube, computePipeline } from "./typegpu";

class Layout {
  constructor(public source: TextureDepthCube) {}
}

function helper(source: TextureDepthCube): u32 {
  return source.dimensions().x;
}

function kernel(res: Layout, ctx: ComputeInvocation): void {
  const result = helper(res.source);
}

const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
