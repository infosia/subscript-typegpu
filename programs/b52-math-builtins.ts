// program: b52-math-builtins
// purpose: run scalar math builtins in a compute kernel and on the host
// exercises: K11
// questions: none

import { ComputePipelineSpec, MutStorage, computePipeline, simulateCompute } from "./typegpu";
import { mathBuiltins_HOST_RUNNABLE } from "./b52-math-builtins.typegpu";

class MathLayout {
  constructor(public output: MutStorage<f32>) {}
}

function mathKernel(res: MathLayout): void {
  const positive: f32 = 2.0;
  const negative: f32 = -2.75;
  const fraction: f32 = 0.5;
  res.output[0] = Math.log2(positive as f64) as f32;
  res.output[1] = Math.trunc(negative as f64) as f32;
  res.output[2] = Math.sign(negative as f64) as f32;
  res.output[3] = Math.atan2(fraction as f64, positive as f64) as f32;
  res.output[4] = Math.asin(fraction as f64) as f32;
  res.output[5] = Math.acos(fraction as f64) as f32;
  res.output[6] = Math.atan(fraction as f64) as f32;
  res.output[7] = Math.asinh(fraction as f64) as f32;
  res.output[8] = Math.acosh(positive as f64) as f32;
  res.output[9] = Math.atanh(fraction as f64) as f32;
  res.output[10] = Math.sinh(fraction as f64) as f32;
  res.output[11] = Math.cosh(fraction as f64) as f32;
  res.output[12] = Math.tanh(fraction as f64) as f32;
}

const mathBuiltins: ComputePipelineSpec = computePipeline(mathKernel, {
  name: "mathBuiltins",
  workgroupSize: [1, 1, 1],
});

export function main(): void {
  const values: f32[] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  const layout = new MathLayout(new MutStorage(values));
  simulateCompute(mathKernel, layout, mathBuiltins, [1, 1, 1], mathBuiltins_HOST_RUNNABLE);
  const scaled: i32[] = [];
  for (let i: u32 = 0; i < 13; i++) {
    scaled.push(Math.round((layout.output[i] as f64) * 1000.0) as i32);
  }
  print(`host:out-x1000=${scaled.join(",")}`);
}
