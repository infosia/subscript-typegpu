// expected-rule: K5
// expected-message: reference class `StorageTexture2d<Rgba8unorm>` is not a kernel value type
import { computePipeline, Rgba8unorm, StorageTexture2d } from "./typegpu";
import { Vec2i, Vec4f } from "./typegpu-types";

class Layout { constructor(public target: StorageTexture2d<Rgba8unorm>) {} }
function write(target: StorageTexture2d<Rgba8unorm>): void {
  target.store(new Vec2i(0, 0), new Vec4f(0.0, 0.0, 0.0, 1.0));
}
function kernel(res: Layout): void { write(res.target); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
