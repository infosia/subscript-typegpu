// expected-rule: K34
// expected-message: default for parameter `input` of `read` is on a binding parameter
import { computePipeline, MutStorage, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>, public output: MutStorage<u32>) {} }
function read(input: Storage<u32> = new Storage<u32>([1])): u32 { return input[0]; }
function kernel(res: Layout): void { res.output[0] = read(res.input); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
