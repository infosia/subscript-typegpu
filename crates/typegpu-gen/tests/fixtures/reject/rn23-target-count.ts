// expected-rule: RN23
// expected-owner: author
// expected-message: one target per field

import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(vertex: Vertex): Varyings { return new Varyings(vertex.point); }
@ValueType class Colors { constructor(public albedo: Vec4f, public normal: Vec4f) {} }
function frag(v: Varyings): Colors { return new Colors(v.position, v.position); }

const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }],
});
