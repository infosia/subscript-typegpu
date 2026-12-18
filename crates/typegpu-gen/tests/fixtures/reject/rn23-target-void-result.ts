// expected-rule: RN23
// expected-message: use renderPipelineDepthFragment or renderPipelineDepthFragmentL for a void result

import { renderPipelineL, Uniform } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
class Layout { constructor(public offset: Uniform<Vec4f>) {} }
function vertex(res: Layout, value: Vertex): Varyings {
  return new Varyings(value.point.add(res.offset.$));
}
function fragment(res: Layout, input: Varyings): void {}

const pipeline = renderPipelineL(vertex, fragment, {
  format: "rgba8unorm",
  targets: [],
});
