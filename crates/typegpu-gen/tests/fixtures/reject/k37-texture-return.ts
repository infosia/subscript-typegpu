// expected-rule: K37
// expected-message: binding parameter `source` of `preserve` must be read
import { computePipeline, TextureDepthCube } from "./typegpu";

class Layout { constructor(public source: TextureDepthCube) {} }
function preserve(source: TextureDepthCube): TextureDepthCube { return source; }
function kernel(res: Layout): void { preserve(res.source); }
const pipeline = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
