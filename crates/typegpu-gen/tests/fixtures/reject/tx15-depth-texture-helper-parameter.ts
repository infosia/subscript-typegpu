// expected-rule: K5
// expected-message: reference class `TextureDepth2d` is not a kernel value type
import { ComputeInvocation, ComputePipelineSpec, TextureDepth2d, computePipeline } from "./typegpu";
import { Vec2i } from "./typegpu-types";

class Layout {
  constructor(public source: TextureDepth2d) {}
}

function helper(source: TextureDepth2d): f32 {
  return source.load(new Vec2i(0, 0), 0);
}

function kernel(res: Layout, ctx: ComputeInvocation): void {
  const result = helper(res.source);
}

const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
