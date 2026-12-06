// expected-rule: RN23
// expected-owner: author
// expected-message: a fragment output class must have at least one Vec4f field

import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(vertex: Vertex): Varyings { return new Varyings(vertex.point); }
@ValueType class Colors {}
function frag(): Colors { return new Colors(); }

const tri = renderPipeline(vert, frag, { format: "rgba8unorm", targets: [] });
