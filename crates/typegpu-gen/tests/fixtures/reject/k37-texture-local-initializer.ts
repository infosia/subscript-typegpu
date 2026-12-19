// expected-rule: K37
// expected-message: binding parameter `source` of `read` must be read
import { computePipeline, TextureDepth2d } from "./typegpu";
import { Vec2i } from "./typegpu-types";

class Layout { constructor(public source: TextureDepth2d) {} }

function read(source: TextureDepth2d): f32 {
  const local = source;
  return local.load(new Vec2i(0, 0), 0);
}

function kernel(res: Layout): void { read(res.source); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
