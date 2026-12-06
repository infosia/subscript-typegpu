// expected-rule: RN23
// expected-owner: author
// expected-message: fragment output field `Colors.normal` must be Vec4f

import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(vertex: Vertex): Varyings { return new Varyings(vertex.point); }
@ValueType class Colors { constructor(public albedo: Vec4f, public normal: f32) {} }
function frag(v: Varyings): Colors { return new Colors(v.position, 1.0); }

const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
});
