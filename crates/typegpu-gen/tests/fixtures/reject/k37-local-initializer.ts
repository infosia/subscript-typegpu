// expected-rule: K37
// expected-message: binding parameter `input` of `read` must be read
import { computePipeline, MutStorage, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>, public output: MutStorage<u32>) {} }
function read(input: Storage<u32>): u32 {
  const local = input;
  return local[0];
}
function kernel(res: Layout): void { res.output[0] = read(res.input); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
