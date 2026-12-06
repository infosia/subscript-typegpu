// expected-rule: RN25
// expected-message: in a compute kernel

import { computePipeline, InputAttachment } from "./typegpu";

class Inputs { constructor(public source: InputAttachment<f32>) {} }
function kernel(res: Inputs): void { const color = res.source.load(); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
