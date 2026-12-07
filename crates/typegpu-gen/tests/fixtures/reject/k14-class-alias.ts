// expected-rule: K14
// expected-message: class `Point` in modules `class-names/other` and `reject/k14-class-alias`: the struct alias collides in WGSL
import { computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
import { Point as OtherPoint } from "../class-names/other";

@ValueType
class Point { constructor(public word: u32) {} }
class Output { constructor(public words: MutStorage<u32>) {} }
function Point_class_names_other(): u32 { return new OtherPoint(1).word; }
function write(res: Output): void { res.words[0] = Point_class_names_other(); }
const run: ComputePipelineSpec = computePipeline(write, { name: "run", workgroupSize: [1, 1, 1] });
