// expected-rule: K38
// expected-message: compute entry `compute` reaches `discard()`
import { ComputeInvocation, MutStorage, computePipeline, discard } from "./typegpu";

class Layout { constructor(public output: MutStorage<u32>) {} }

function stopFragment(): void {
  discard();
}

function compute(res: Layout, ctx: ComputeInvocation): void {
  stopFragment();
  res.output[ctx.globalId.x] = 1;
}

const pipeline = computePipeline(compute, { name: "pipeline", workgroupSize: [1, 1, 1] });
