// expected-rule: RN9
// expected-message: binding `offset` is not reached by the vertex kernel

import { renderPipelineDepthL, Uniform, VertexInvocation } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
@ValueType class Offset { constructor(public value: Vec4f) {} }
class Layout { constructor(public offset: Uniform<Offset>) {} }

function vertex(res: Layout, value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.point);
}

const depth = renderPipelineDepthL(vertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});
