// expected-rule: RN23
// expected-owner: author
// expected-message: fragment result must be Vec4f or a @ValueType class of Vec4f fields

import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(vertex: Vertex): Varyings { return new Varyings(vertex.point); }
function frag(): f32 { return 1.0; }

const tri = renderPipeline(vert, frag, { format: "rgba8unorm" });
