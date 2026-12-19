// expected-rule: K37
// expected-message: binding parameter `sampler` of `check` must be read
import { ComparisonSampler, computePipeline } from "./typegpu";

class Layout { constructor(public sampler: ComparisonSampler) {} }
function check(sampler: ComparisonSampler): boolean { return sampler == sampler; }
function kernel(res: Layout): void { check(res.sampler); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
