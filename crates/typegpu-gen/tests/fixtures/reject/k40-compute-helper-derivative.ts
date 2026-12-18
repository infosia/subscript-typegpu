// expected-rule: K40
// expected-message: compute entry `compute` reaches `dpdyFine()`
import { ComputeInvocation, MutStorage, computePipeline, dpdyFine } from "./typegpu";

class Layout { constructor(public output: MutStorage<f32>) {} }

function slope(value: f32): f32 {
  return dpdyFine(value);
}

function compute(res: Layout, ctx: ComputeInvocation): void {
  res.output[ctx.globalId.x] = slope(ctx.globalId.x as f32);
}

const pipeline = computePipeline(compute, { name: "pipeline", workgroupSize: [1, 1, 1] });
