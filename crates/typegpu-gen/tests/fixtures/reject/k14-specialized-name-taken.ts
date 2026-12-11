// expected-rule: K14
// expected-message: specialized helper `f_words` collides with another WGSL declaration
import { computePipeline, Storage } from "./typegpu";
class Layout { constructor(public words: Storage<u32>) {} }
function f_words(): u32 { return 1; }
function f(s: Storage<u32>): u32 { return s[0] + f_words(); }
function kernel(res: Layout): void { f(res.words); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
