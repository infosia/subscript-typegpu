// expected-rule: RN23
// expected-owner: author
// expected-message: each targets entry must be a descriptor literal

import { ColorTargetSpec, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(vertex: Vertex): Varyings { return new Varyings(vertex.point); }
const target: ColorTargetSpec = { format: "rgba8unorm" };
function frag(v: Varyings): Vec4f { return v.position; }

const tri = renderPipeline(vert, frag, { format: "rgba8unorm", targets: [target] });
