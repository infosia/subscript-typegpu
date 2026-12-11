// expected-rule: K37
// expected-message: binding parameter `input` of `read` requires a module-level helper function
import { computePipeline, MutStorage, Storage } from "./typegpu";
@ValueType class Reader {
  constructor(public bias: u32) {}
  read(input: Storage<u32>): u32 { return input[0] + this.bias; }
}
class Layout { constructor(public input: Storage<u32>, public output: MutStorage<u32>) {} }
function kernel(res: Layout): void {
  const reader = new Reader(1);
  res.output[0] = reader.read(res.input);
}
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
