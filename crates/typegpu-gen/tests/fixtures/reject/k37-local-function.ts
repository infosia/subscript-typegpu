// expected-rule: K37
// expected-message: binding parameter `input` of `read` requires a module-level helper function
import { computePipeline, MutStorage, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>, public output: MutStorage<u32>) {} }
function kernel(res: Layout): void {
  function read(input: Storage<u32>): u32 { return input[0]; }
  res.output[0] = read(res.input);
}
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
