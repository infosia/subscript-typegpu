// expected-rule: TX3
// expected-message: Texture2d.sample is legal only in a fragment kernel
import { computePipeline, Sampler, Texture2d } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";

class Layout { constructor(public source: Texture2d<f32>, public filter: Sampler) {} }
function sample(source: Texture2d<f32>, filter: Sampler): Vec4f {
  return source.sample(filter, new Vec2f(0.5, 0.5));
}
function read(source: Texture2d<f32>, filter: Sampler): Vec4f { return sample(source, filter); }
function kernel(res: Layout): void { read(res.source, res.filter); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
