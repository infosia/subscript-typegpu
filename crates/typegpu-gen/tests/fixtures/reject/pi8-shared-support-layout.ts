// expected-rule: PI8
// expected-message: layout `SharedLayout` is used by
import { computePipeline, ComputePipelineSpec } from "./typegpu";
import { writeWord } from "../module-pipelines/shared";

const second: ComputePipelineSpec = computePipeline(writeWord, { name: "second", workgroupSize: [1, 1, 1] });
