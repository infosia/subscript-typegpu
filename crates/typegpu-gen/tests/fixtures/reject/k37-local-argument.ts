// expected-rule: K37
// expected-message: argument for binding parameter `input` of `read`
import { computePipeline, MutStorage, Storage } from "./typegpu";
class Layout { constructor(public input: Storage<u32>, public output: MutStorage<u32>) {} }
function read(input: Storage<u32>): u32 { return input[0]; }
function kernel(res: Layout): void {
  const local = res.input;
  res.output[0] = read(local);
}
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
