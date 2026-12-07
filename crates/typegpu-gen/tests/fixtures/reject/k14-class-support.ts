// expected-rule: K14
// expected-message: class `Inputs` in modules `class-names/other` and `reject/k14-class-support`: both require exports in `reject/k14-class-support.typegpu`
import { computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
import { writeOther } from "../class-names/other";

class Inputs { constructor(public words: MutStorage<u32>) {} }
function write(res: Inputs): void { res.words[0] = 2; }
const first: ComputePipelineSpec = computePipeline(writeOther, { name: "first", workgroupSize: [1, 1, 1] });
const second: ComputePipelineSpec = computePipeline(write, { name: "second", workgroupSize: [1, 1, 1] });
