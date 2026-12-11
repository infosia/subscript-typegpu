// expected-rule: K37
// expected-message: binding parameter `output` of `write` cannot have type MutStorage
import { computePipeline, MutStorage } from "./typegpu";
class Layout { constructor(public output: MutStorage<u32>) {} }
function write(output: MutStorage<u32>): void { output[0] = 1; }
function kernel(res: Layout): void { write(res.output); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
