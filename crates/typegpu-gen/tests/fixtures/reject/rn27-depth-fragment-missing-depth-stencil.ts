// expected-rule: RN27
// expected-message: depth-only pipeline requires a non-null depthStencil member

import { renderPipelineDepthFragment } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vertex(value: Vertex): Varyings { return new Varyings(value.point); }
function fragment(): void {}

const depth = renderPipelineDepthFragment(vertex, fragment, { format: "rgba8unorm" });
