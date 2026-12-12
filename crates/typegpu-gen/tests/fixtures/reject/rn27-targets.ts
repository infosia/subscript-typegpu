// expected-rule: RN27
// expected-message: depth-only pipeline requires an empty targets array

import { renderPipelineDepth } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

const depth = renderPipelineDepth(vertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
  targets: [{ format: "rgba8unorm" }],
});
