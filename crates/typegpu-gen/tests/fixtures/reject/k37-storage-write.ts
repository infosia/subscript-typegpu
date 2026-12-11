// expected-rule: S100
// expected-owner: checker
// expected-message: cannot write through a readonly index signature
import { computePipeline, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>) {} }
function write(input: Storage<u32>): void { input[0] = 1; }
function kernel(res: Layout): void { write(res.input); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
