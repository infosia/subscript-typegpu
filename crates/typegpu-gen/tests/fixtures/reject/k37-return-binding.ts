// expected-rule: K37
// expected-message: binding parameter `input` of `preserve` must be read
import { computePipeline, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>) {} }
function preserve(input: Storage<u32>): Storage<u32> { return input; }
function kernel(res: Layout): void { preserve(res.input); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
